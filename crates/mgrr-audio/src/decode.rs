//! wem → PCM decoding.
//!
//! * PCM: s16 little-endian, interleaved.
//! * Wwise IMA ADPCM: blocks of `block_align` bytes holding one 0x24-byte
//!   sub-block per channel (not nibble-interleaved): `s16 first sample,
//!   u8 step index, u8 reserved`, then 32 bytes of nibbles, low nibble first
//!   → 65 samples per channel per block (the first is the header sample).
//! * Wwise Vorbis: the stripped setup header and audio packets are rebuilt
//!   into standard Vorbis packets (the ww2ogg procedure, re-implemented) and
//!   decoded with lewton. No Ogg container is needed.

use crate::bits::{ilog, BitReader, BitWriter};
use crate::codebook::CodebookLibrary;
use crate::{AudioError, Result};
use mgrr_formats::wem::{Codec, VorbisInfo, Wem};

/// Decoded audio: interleaved f32 in [-1, 1].
#[derive(Debug, Clone, Default)]
pub struct Pcm {
    pub sample_rate: u32,
    pub channels: u16,
    pub samples: Vec<f32>,
    /// Loop region from the wem (`smpl`), in frames.
    pub loop_region: Option<(u32, u32)>,
}

impl Pcm {
    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels.max(1) as usize
    }
    pub fn duration_secs(&self) -> f64 {
        self.frames() as f64 / self.sample_rate.max(1) as f64
    }
    /// RMS over all samples.
    pub fn rms(&self) -> f32 {
        if self.samples.is_empty() {
            return 0.0;
        }
        (self.samples.iter().map(|s| s * s).sum::<f32>() / self.samples.len() as f32).sqrt()
    }
    pub fn peak(&self) -> f32 {
        self.samples.iter().fold(0.0f32, |a, s| a.max(s.abs()))
    }
}

/// Decodes a complete `.wem` file.
pub fn decode_wem(file: &[u8], codebooks: Option<&CodebookLibrary>) -> Result<Pcm> {
    let wem = Wem::parse(file)?;
    let data = wem.data(file);
    let mut pcm = match wem.codec {
        Codec::Pcm => decode_pcm(&wem, data)?,
        Codec::ImaAdpcm => decode_ima(&wem, data)?,
        Codec::Vorbis => {
            let cb = codebooks.ok_or_else(|| AudioError::Codebooks("no codebook library loaded".into()))?;
            decode_vorbis(&wem, data, cb)?
        }
        c => return Err(AudioError::Unsupported(format!("codec {c:?}"))),
    };
    pcm.loop_region = wem.smpl_loop;
    Ok(pcm)
}

fn decode_pcm(w: &Wem, data: &[u8]) -> Result<Pcm> {
    if w.bits_per_sample != 16 {
        return Err(AudioError::Unsupported(format!("{}-bit PCM", w.bits_per_sample)));
    }
    let samples = data.as_chunks::<2>().0.iter().map(|s| i16::from_le_bytes(*s) as f32 / 32768.0).collect();
    Ok(Pcm { sample_rate: w.sample_rate, channels: w.channels, samples, loop_region: None })
}

const IMA_STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118,
    130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963, 1060,
    1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132,
    7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];
const IMA_INDEX: [i32; 16] = [-1, -1, -1, -1, 2, 4, 6, 8, -1, -1, -1, -1, 2, 4, 6, 8];

/// One IMA nibble step (standard expansion).
fn ima_step(nibble: u8, hist: &mut i32, idx: &mut i32) -> i16 {
    let step = IMA_STEPS[*idx as usize];
    let mut diff = step >> 3;
    if nibble & 1 != 0 {
        diff += step >> 2;
    }
    if nibble & 2 != 0 {
        diff += step >> 1;
    }
    if nibble & 4 != 0 {
        diff += step;
    }
    if nibble & 8 != 0 {
        *hist -= diff;
    } else {
        *hist += diff;
    }
    *hist = (*hist).clamp(-32768, 32767);
    *idx = (*idx + IMA_INDEX[nibble as usize]).clamp(0, 88);
    *hist as i16
}

/// Decodes Wwise IMA ADPCM (`fmt` tag 0x0002).
pub fn decode_ima(w: &Wem, data: &[u8]) -> Result<Pcm> {
    let ch = w.channels as usize;
    let block = w.block_align as usize;
    if ch == 0 || block == 0 || !block.is_multiple_of(ch) || block / ch < 5 {
        return Err(AudioError::Corrupt("bad ADPCM block align"));
    }
    let sub = block / ch;
    let per_block = (sub - 4) * 2 + 1;
    let mut out = Vec::with_capacity(data.len().div_ceil(block) * per_block * ch);
    for blk in data.chunks(block) {
        if blk.len() < block {
            break;
        }
        let start = out.len();
        out.resize(start + per_block * ch, 0.0);
        for c in 0..ch {
            let s = &blk[c * sub..(c + 1) * sub];
            let mut hist = i16::from_le_bytes([s[0], s[1]]) as i32;
            let mut idx = (s[2] as i32).clamp(0, 88);
            out[start + c] = hist as f32 / 32768.0;
            for (k, &b) in s[4..].iter().enumerate() {
                for (h, nib) in [(0, b & 0xF), (1, b >> 4)] {
                    let v = ima_step(nib, &mut hist, &mut idx);
                    out[start + (1 + k * 2 + h) * ch + c] = v as f32 / 32768.0;
                }
            }
        }
    }
    Ok(Pcm { sample_rate: w.sample_rate, channels: w.channels, samples: out, loop_region: None })
}

/// Encodes PCM to Wwise IMA ADPCM (test helper for the decoder round trip).
pub fn encode_ima_block(samples: &[i16]) -> Vec<u8> {
    // One channel, 65 samples → 0x24 bytes.
    let mut out = vec![0u8; 0x24];
    out[0..2].copy_from_slice(&samples[0].to_le_bytes());
    let mut hist = samples[0] as i32;
    let mut idx = 40i32;
    out[2] = 40;
    for i in 0..64 {
        let target = samples[1 + i] as i32;
        // Greedy nibble choice.
        let mut best = (i32::MAX, 0u8);
        for nib in 0..16u8 {
            let (mut h, mut x) = (hist, idx);
            let v = ima_step(nib, &mut h, &mut x) as i32;
            let e = (v - target).abs();
            if e < best.0 {
                best = (e, nib);
            }
        }
        ima_step(best.1, &mut hist, &mut idx);
        out[4 + i / 2] |= best.1 << ((i & 1) * 4);
    }
    out
}

/// Builds the Vorbis identification header packet.
fn ident_packet(w: &Wem, v: &VorbisInfo) -> Vec<u8> {
    let mut b = BitWriter::new();
    b.write(1, 8);
    b.write_bytes(b"vorbis");
    b.write(0, 32);
    b.write(w.channels as u32, 8);
    b.write(w.sample_rate, 32);
    b.write(0, 32);
    b.write(w.avg_bytes_per_sec.wrapping_mul(8), 32);
    b.write(0, 32);
    b.write(v.blocksize_0_exp as u32, 4);
    b.write(v.blocksize_1_exp as u32, 4);
    b.write(1, 1);
    b.finish()
}

/// Rebuilt setup header plus what packet rebuilding needs.
struct Setup {
    packet: Vec<u8>,
    mode_blockflag: Vec<bool>,
    mode_bits: u32,
}

/// Rebuilds the stripped Wwise setup header (ww2ogg `generate_ogg`, external
/// codebooks, no full setup).
fn rebuild_setup(input: &[u8], channels: u32, cb: &CodebookLibrary) -> Result<Setup> {
    let mut r = BitReader::new(input);
    let mut w = BitWriter::new();
    w.write(5, 8);
    w.write_bytes(b"vorbis");
    let books = r.read(8)? + 1;
    w.write(books - 1, 8);
    for _ in 0..books {
        let id = r.read(10)?;
        cb.rebuild(id, &mut w)?;
    }
    // Time domain transforms: one dummy.
    w.write(0, 6);
    w.write(0, 16);
    // Floors (all type 1, type not stored).
    let floors = r.read(6)? + 1;
    w.write(floors - 1, 6);
    for _ in 0..floors {
        w.write(1, 16);
        let partitions = r.read(5)?;
        w.write(partitions, 5);
        let mut classes = Vec::with_capacity(partitions as usize);
        let mut max_class = 0;
        for _ in 0..partitions {
            let c = r.read(4)?;
            w.write(c, 4);
            max_class = max_class.max(c);
            classes.push(c);
        }
        let mut dims = vec![0u32; max_class as usize + 1];
        for d in dims.iter_mut() {
            let dl = r.read(3)?;
            w.write(dl, 3);
            *d = dl + 1;
            let sub = r.read(2)?;
            w.write(sub, 2);
            if sub != 0 {
                let mb = r.read(8)?;
                w.write(mb, 8);
            }
            for _ in 0..(1u32 << sub) {
                let b = r.read(8)?;
                w.write(b, 8);
            }
        }
        let mult = r.read(2)?;
        w.write(mult, 2);
        let range_bits = r.read(4)?;
        w.write(range_bits, 4);
        for c in classes {
            for _ in 0..dims[c as usize] {
                let x = r.read(range_bits)?;
                w.write(x, range_bits);
            }
        }
    }
    // Residues (type stored in 2 bits → 16).
    let residues = r.read(6)? + 1;
    w.write(residues - 1, 6);
    for _ in 0..residues {
        let ty = r.read(2)?;
        if ty > 2 {
            return Err(AudioError::Corrupt("residue type"));
        }
        w.write(ty, 16);
        for n in [24, 24, 24] {
            let v = r.read(n)?;
            w.write(v, n);
        }
        let classifications = r.read(6)? + 1;
        w.write(classifications - 1, 6);
        let classbook = r.read(8)?;
        w.write(classbook, 8);
        let mut cascade = Vec::with_capacity(classifications as usize);
        for _ in 0..classifications {
            let low = r.read(3)?;
            w.write(low, 3);
            let flag = r.read(1)?;
            w.write(flag, 1);
            let high = if flag != 0 {
                let h = r.read(5)?;
                w.write(h, 5);
                h
            } else {
                0
            };
            cascade.push(high * 8 + low);
        }
        for c in cascade {
            for k in 0..8 {
                if c & (1 << k) != 0 {
                    let b = r.read(8)?;
                    w.write(b, 8);
                }
            }
        }
    }
    // Mappings (type 0 not stored).
    let mappings = r.read(6)? + 1;
    w.write(mappings - 1, 6);
    for _ in 0..mappings {
        w.write(0, 16);
        let submaps_flag = r.read(1)?;
        w.write(submaps_flag, 1);
        let submaps = if submaps_flag != 0 {
            let s = r.read(4)?;
            w.write(s, 4);
            s + 1
        } else {
            1
        };
        let square_polar = r.read(1)?;
        w.write(square_polar, 1);
        if square_polar != 0 {
            let steps = r.read(8)? + 1;
            w.write(steps - 1, 8);
            let bits = ilog(channels - 1);
            for _ in 0..steps {
                let m = r.read(bits)?;
                let a = r.read(bits)?;
                w.write(m, bits);
                w.write(a, bits);
                if m == a || m >= channels || a >= channels {
                    return Err(AudioError::Corrupt("coupling channels"));
                }
            }
        }
        let reserved = r.read(2)?;
        w.write(reserved, 2);
        if reserved != 0 {
            return Err(AudioError::Corrupt("mapping reserved bits"));
        }
        if submaps > 1 {
            for _ in 0..channels {
                let mux = r.read(4)?;
                w.write(mux, 4);
            }
        }
        for _ in 0..submaps {
            for _ in 0..3 {
                let v = r.read(8)?;
                w.write(v, 8);
            }
        }
    }
    // Modes (window/transform types not stored).
    let modes = r.read(6)? + 1;
    w.write(modes - 1, 6);
    let mut mode_blockflag = Vec::with_capacity(modes as usize);
    for _ in 0..modes {
        let bf = r.read(1)?;
        w.write(bf, 1);
        mode_blockflag.push(bf != 0);
        w.write(0, 16);
        w.write(0, 16);
        let mapping = r.read(8)?;
        w.write(mapping, 8);
    }
    w.write(1, 1);
    Ok(Setup { packet: w.finish(), mode_blockflag, mode_bits: ilog(modes - 1) })
}

/// Splits the data chunk into packets starting at `offset` (2-byte size
/// headers, or 6/8-byte headers with granule).
fn packets(data: &[u8], offset: usize, v: &VorbisInfo) -> Vec<(usize, usize)> {
    let hdr = if v.old_packet_headers {
        8
    } else if v.no_granule {
        2
    } else {
        6
    };
    let mut out = Vec::new();
    let mut o = offset;
    while o + hdr <= data.len() {
        let size = if v.old_packet_headers {
            u32::from_le_bytes(data[o..o + 4].try_into().unwrap()) as usize
        } else {
            u16::from_le_bytes([data[o], data[o + 1]]) as usize
        };
        let start = o + hdr;
        if start + size > data.len() {
            break;
        }
        out.push((start, size));
        o = start + size;
    }
    out
}

/// Decodes Wwise Vorbis (`fmt` tag 0xFFFF).
pub fn decode_vorbis(w: &Wem, data: &[u8], cb: &CodebookLibrary) -> Result<Pcm> {
    let v = w.vorbis.as_ref().ok_or(AudioError::Corrupt("vorbis wem without vorb"))?;
    if v.header_triad_present {
        return Err(AudioError::Unsupported("Wwise Vorbis with header triad (old vorb layout)".into()));
    }
    let ident = lewton::header::read_header_ident(&ident_packet(w, v)).map_err(|e| AudioError::Vorbis(format!("ident: {e:?}")))?;
    let setup_pk = packets(data, v.setup_packet_offset as usize, v);
    let &(s0, sn) = setup_pk.first().ok_or(AudioError::Corrupt("no setup packet"))?;
    let setup = rebuild_setup(&data[s0..s0 + sn], w.channels as u32, cb)?;
    let lsetup = lewton::header::read_header_setup(&setup.packet, ident.audio_channels, (ident.blocksize_0, ident.blocksize_1))
        .map_err(|e| AudioError::Vorbis(format!("setup: {e:?}")))?;
    let audio = packets(data, v.first_audio_packet_offset as usize, v);
    let ch = w.channels as usize;
    let mut out: Vec<f32> = Vec::with_capacity(v.sample_count as usize * ch);
    let mut pwr = lewton::audio::PreviousWindowRight::new();
    let mut prev_blockflag = false;
    let mode_mask = (1u32 << setup.mode_bits) - 1;
    for (k, &(start, size)) in audio.iter().enumerate() {
        let pk = &data[start..start + size];
        if pk.is_empty() {
            continue;
        }
        let packet: std::borrow::Cow<[u8]> = if v.mod_packets {
            let mut r = BitReader::new(pk);
            let mut b = BitWriter::new();
            b.write(0, 1);
            let mode = r.read(setup.mode_bits)?;
            b.write(mode, setup.mode_bits);
            let rem_bits = 8 - setup.mode_bits;
            let rem = r.read(rem_bits)?;
            let blockflag = *setup.mode_blockflag.get(mode as usize).ok_or(AudioError::Corrupt("mode number"))?;
            if blockflag {
                let next = audio.get(k + 1).filter(|n| n.1 > 0).map(|n| data[n.0] as u32 & mode_mask);
                let next_flag = next.and_then(|m| setup.mode_blockflag.get(m as usize).copied()).unwrap_or(false);
                b.write(prev_blockflag as u32, 1);
                b.write(next_flag as u32, 1);
            }
            prev_blockflag = blockflag;
            b.write(rem, rem_bits);
            b.write_bytes(&pk[1..]);
            b.finish().into()
        } else {
            pk.into()
        };
        let dec: Vec<Vec<f32>> = lewton::audio::read_audio_packet_generic(&ident, &lsetup, &packet, &mut pwr)
            .map_err(|e| AudioError::Vorbis(format!("packet {k}: {e:?}")))?;
        if dec.len() != ch {
            continue;
        }
        let n = dec[0].len();
        for i in 0..n {
            for c in dec.iter() {
                out.push(c[i]);
            }
        }
    }
    out.truncate(v.sample_count as usize * ch);
    Ok(Pcm { sample_rate: w.sample_rate, channels: w.channels, samples: out, loop_region: None })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adpcm_wem(blocks: &[u8]) -> Vec<u8> {
        let mut f = Vec::new();
        f.extend_from_slice(b"RIFF");
        f.extend_from_slice(&((4 + 8 + 0x14 + 8 + blocks.len()) as u32).to_le_bytes());
        f.extend_from_slice(b"WAVEfmt ");
        f.extend_from_slice(&0x14u32.to_le_bytes());
        f.extend_from_slice(&2u16.to_le_bytes()); // IMA
        f.extend_from_slice(&1u16.to_le_bytes());
        f.extend_from_slice(&48000u32.to_le_bytes());
        f.extend_from_slice(&0u32.to_le_bytes());
        f.extend_from_slice(&0x24u16.to_le_bytes());
        f.extend_from_slice(&4u16.to_le_bytes());
        f.extend_from_slice(&[2, 0, 0x41, 0]);
        f.extend_from_slice(b"data");
        f.extend_from_slice(&(blocks.len() as u32).to_le_bytes());
        f.extend_from_slice(blocks);
        f
    }

    #[test]
    fn ima_roundtrip_sine() {
        let src: Vec<i16> = (0..65 * 4).map(|i| ((i as f32 * 0.07).sin() * 12000.0) as i16).collect();
        let mut blocks = Vec::new();
        for b in src.chunks(65) {
            blocks.extend(encode_ima_block(b));
        }
        let pcm = decode_wem(&adpcm_wem(&blocks), None).unwrap();
        assert_eq!(pcm.frames(), 65 * 4);
        let err: f32 = pcm.samples.iter().zip(&src).map(|(a, &b)| (a * 32768.0 - b as f32).abs()).fold(0.0, f32::max);
        assert!(err < 1500.0, "max error {err}");
        assert!(pcm.rms() > 0.2);
    }
}
