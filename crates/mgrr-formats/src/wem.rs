//! Wwise encoded media (`.wem`): a RIFF/WAVE container whose `fmt ` codec
//! tag selects the codec. Found embedded in banks (`DIDX`/`DATA`) and as
//! files in `GameData/sound/stream*.cpk`.
//!
//! | tag | codec |
//! |---|---|
//! | `0x0001` / `0xFFFE` | PCM s16 (WAVE_FORMAT_EXTENSIBLE for the latter) |
//! | `0x0002` | Wwise IMA ADPCM (0x24-byte blocks per channel) |
//! | `0xFFFF` | Wwise Vorbis (custom packets, setup header stripped) |
//! | `0x0166` | XMA2 (console only, not used on PC) |
//!
//! Wwise Vorbis keeps its extra header (`vorb`) either as its own chunk or,
//! as in every MGR:R file, at `fmt+0x18` when the `fmt ` chunk is 0x42 bytes.
//! The layout per size follows ww2ogg (hcs). See `docs/formats/wem.md`.

use crate::error::{check_magic, slice, Error, Result};
use byteorder::{ByteOrder, LittleEndian as LE};
use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Codec {
    Pcm,
    ImaAdpcm,
    Vorbis,
    Xma,
    Unknown(u16),
}

impl Codec {
    pub fn from_tag(tag: u16) -> Self {
        match tag {
            0x0001 | 0xFFFE => Codec::Pcm,
            0x0002 => Codec::ImaAdpcm,
            0xFFFF => Codec::Vorbis,
            0x0165 | 0x0166 => Codec::Xma,
            t => Codec::Unknown(t),
        }
    }
}

/// The Wwise Vorbis extension header (`vorb`).
#[derive(Debug, Clone, PartialEq)]
pub struct VorbisInfo {
    pub sample_count: u32,
    /// Audio packets lack the Vorbis packet-type bit and window flags
    /// (`mod_signal` not one of 0x4A/0x4B/0x69/0x70).
    pub mod_packets: bool,
    /// Packet headers are 2 bytes (size only), no granule.
    pub no_granule: bool,
    /// Old 8-byte packet headers (size u32 + granule u32), triad present.
    pub old_packet_headers: bool,
    /// Identification/comment/setup headers are present in full.
    pub header_triad_present: bool,
    pub loop_start: u32,
    pub loop_end: u32,
    /// Offsets relative to the `data` chunk start.
    pub setup_packet_offset: u32,
    pub first_audio_packet_offset: u32,
    pub uid: u32,
    pub blocksize_0_exp: u8,
    pub blocksize_1_exp: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Wem {
    pub codec: Codec,
    pub format_tag: u16,
    pub channels: u16,
    pub sample_rate: u32,
    pub avg_bytes_per_sec: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
    /// Channel mask from the extensible part of `fmt ` (0 if absent).
    pub channel_mask: u32,
    pub vorbis: Option<VorbisInfo>,
    /// `data` chunk range in the file.
    pub data: Range<usize>,
    /// The `data` chunk is cut short: a prefetch head kept in a bank (the
    /// full file is in a stream archive).
    pub truncated: bool,
    /// `smpl` loop (start, end) in samples, inclusive end.
    pub smpl_loop: Option<(u32, u32)>,
    /// Chunk tags in file order.
    pub chunks: Vec<[u8; 4]>,
}

impl Wem {
    pub fn parse(d: &[u8]) -> Result<Self> {
        if d.get(..4) == Some(b"RIFX") {
            return Err(Error::Invalid("big-endian RIFX wem (console) not supported".into()));
        }
        check_magic(d, b"RIFF", "RIFF")?;
        if slice(d, 8, 4)? != b"WAVE" {
            return Err(Error::Invalid("RIFF is not WAVE".into()));
        }
        let riff_end = (LE::read_u32(&d[4..]) as usize + 8).min(d.len());
        let mut fmt: Option<&[u8]> = None;
        let mut vorb: Option<&[u8]> = None;
        let mut data = None;
        let mut truncated = false;
        let mut smpl_loop = None;
        let mut chunks = Vec::new();
        let mut o = 12usize;
        while o + 8 <= riff_end {
            let tag: [u8; 4] = d[o..o + 4].try_into().unwrap();
            let size = LE::read_u32(&d[o + 4..]) as usize;
            let start = o + 8;
            chunks.push(tag);
            match &tag {
                b"fmt " => fmt = Some(slice(d, start, size)?),
                b"vorb" => vorb = Some(slice(d, start, size)?),
                b"data" => {
                    // Streamed files may be truncated in a prefetch; clamp.
                    truncated = start + size > d.len();
                    data = Some(start..(start + size).min(d.len()));
                }
                b"smpl" => {
                    let s = slice(d, start, size)?;
                    if s.len() >= 0x2C + 16 && LE::read_u32(&s[0x1C..]) > 0 {
                        smpl_loop = Some((LE::read_u32(&s[0x2C..]), LE::read_u32(&s[0x30..])));
                    }
                }
                _ => {}
            }
            o = start + size + (size & 1);
        }
        let fmt = fmt.ok_or_else(|| Error::Invalid("wem without fmt chunk".into()))?;
        let data = data.ok_or_else(|| Error::Invalid("wem without data chunk".into()))?;
        if fmt.len() < 0x10 {
            return Err(Error::Invalid(format!("fmt chunk too small ({:#x})", fmt.len())));
        }
        let format_tag = LE::read_u16(fmt);
        let codec = Codec::from_tag(format_tag);
        let channel_mask = if fmt.len() >= 0x18 && LE::read_u16(&fmt[0x10..]) >= 6 { LE::read_u32(&fmt[0x14..]) } else { 0 };
        let mut w = Wem {
            codec,
            format_tag,
            channels: LE::read_u16(&fmt[2..]),
            sample_rate: LE::read_u32(&fmt[4..]),
            avg_bytes_per_sec: LE::read_u32(&fmt[8..]),
            block_align: LE::read_u16(&fmt[12..]),
            bits_per_sample: LE::read_u16(&fmt[14..]),
            channel_mask,
            vorbis: None,
            data,
            truncated,
            smpl_loop,
            chunks,
        };
        if codec == Codec::Vorbis {
            let v = match vorb {
                Some(v) => v,
                None if fmt.len() == 0x42 => &fmt[0x18..],
                None => return Err(Error::Invalid(format!("Wwise Vorbis without vorb (fmt size {:#x})", fmt.len()))),
            };
            w.vorbis = Some(parse_vorb(v)?);
        }
        if w.channels == 0 || w.sample_rate == 0 {
            return Err(Error::Invalid("wem with zero channels or sample rate".into()));
        }
        Ok(w)
    }

    /// Bytes of the `data` chunk.
    pub fn data<'a>(&self, file: &'a [u8]) -> &'a [u8] {
        &file[self.data.clone()]
    }

    /// Sample frames per channel as declared by the header (Vorbis: `vorb`
    /// sample count; PCM: data size; ADPCM: 65 samples per 0x24-byte block).
    pub fn declared_samples(&self) -> u64 {
        let len = self.data.len() as u64;
        match self.codec {
            Codec::Vorbis => self.vorbis.as_ref().map_or(0, |v| v.sample_count as u64),
            Codec::Pcm => len / (self.channels as u64 * (self.bits_per_sample.max(8) as u64 / 8)),
            Codec::ImaAdpcm => {
                let ba = self.block_align.max(1) as u64;
                let per_block = (ba / self.channels as u64).saturating_sub(4) * 2 + 1;
                len.div_ceil(ba) * per_block
            }
            _ => 0,
        }
    }

    pub fn duration_secs(&self) -> f64 {
        self.declared_samples() as f64 / self.sample_rate as f64
    }
}

/// `vorb` chunk layouts by size (ww2ogg): 0x28/0x2C (old, triad present),
/// 0x2A (no granule, modified packets — MGR:R), 0x32/0x34.
fn parse_vorb(v: &[u8]) -> Result<VorbisInfo> {
    let size = v.len();
    let rd = |o: usize| -> Result<u32> { Ok(LE::read_u32(slice(v, o, 4)?)) };
    let sample_count = rd(0)?;
    let mut info = VorbisInfo {
        sample_count,
        mod_packets: false,
        no_granule: false,
        old_packet_headers: false,
        header_triad_present: false,
        loop_start: 0,
        loop_end: 0,
        setup_packet_offset: 0,
        first_audio_packet_offset: 0,
        uid: 0,
        blocksize_0_exp: 0,
        blocksize_1_exp: 0,
    };
    let off = match size {
        0x2A => {
            info.no_granule = true;
            let mod_signal = rd(4)?;
            info.mod_packets = !matches!(mod_signal, 0x4A | 0x4B | 0x69 | 0x70);
            0x10
        }
        0x28 | 0x2C | 0x32 | 0x34 => 0x18,
        _ => return Err(Error::Invalid(format!("unknown vorb size {size:#x}"))),
    };
    if size == 0x28 || size == 0x2C {
        info.header_triad_present = true;
        info.old_packet_headers = true;
    }
    if size != 0x28 && size != 0x2C {
        info.loop_start = rd(off - 0x08).unwrap_or(0);
        info.loop_end = rd(off - 0x04).unwrap_or(0);
    }
    info.setup_packet_offset = rd(off)?;
    info.first_audio_packet_offset = rd(off + 4)?;
    let tail = match size {
        0x2A => Some(0x24),
        0x32 | 0x34 => Some(0x2C),
        _ => None,
    };
    if let Some(t) = tail {
        info.uid = rd(t)?;
        info.blocksize_0_exp = *v.get(t + 4).ok_or(Error::Eof(t + 4))?;
        info.blocksize_1_exp = *v.get(t + 5).ok_or(Error::Eof(t + 5))?;
    }
    Ok(info)
}
