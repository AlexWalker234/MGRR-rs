//! The Wwise Vorbis codebook library.
//!
//! Wwise strips the codebooks out of every Vorbis setup header and stores
//! only a 10-bit index into a fixed library of packed codebooks (the aoTuV
//! 6.03 books). ww2ogg ships that library as `packed_codebooks_aoTuV_603.bin`.
//! We do **not** embed it: the retail executable contains the same library
//! (the Wwise runtime needs it to decode), so it is read at runtime from the
//! user's own `METAL GEAR RISING REVENGEANCE.exe`.
//!
//! In the exe the library is an array of 599 pointers (598 books + end) (`.rdata`, file offset
//! `0x0172FD68` in the Steam build) to consecutive packed codebooks
//! (`0x0180F1C8..`). We find it without hard-coded addresses: the longest run
//! of ≥ 500 strictly increasing pointers with small strides into one section
//! whose first entry parses as a packed codebook.
//!
//! Packed codebook (bit fields, LSB first) → Vorbis codebook:
//! dimensions 4 → 16, entries 14 → 24, sync `0x564342` added; ordered flag;
//! codeword lengths with a 3-bit length width (→ 5 bits); lookup type 1 bit
//! (→ 4 bits); type-1 lookup values copied.

use crate::bits::{ilog, BitReader, BitWriter};
use crate::{AudioError, Result};
use std::path::Path;

pub struct CodebookLibrary {
    data: Vec<u8>,
    /// Offsets of each codebook in `data`; `offsets[i+1]` is the end of `i`.
    offsets: Vec<usize>,
}

struct Section {
    va: u32,
    vsize: u32,
    raw: u32,
    raw_size: u32,
}

fn pe_sections(exe: &[u8]) -> Result<(u32, Vec<Section>)> {
    let rd16 = |o: usize| exe.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let rd32 = |o: usize| exe.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let bad = || AudioError::Codebooks("not a PE executable".into());
    if exe.get(..2) != Some(b"MZ") {
        return Err(bad());
    }
    let pe = rd32(0x3C).ok_or_else(bad)? as usize;
    if exe.get(pe..pe + 4) != Some(b"PE\0\0") {
        return Err(bad());
    }
    let nsec = rd16(pe + 6).ok_or_else(bad)? as usize;
    let opt = pe + 24;
    let opt_size = rd16(pe + 20).ok_or_else(bad)? as usize;
    let image_base = rd32(opt + 28).ok_or_else(bad)?;
    let mut secs = Vec::new();
    for i in 0..nsec {
        let s = opt + opt_size + i * 40;
        secs.push(Section {
            vsize: rd32(s + 8).ok_or_else(bad)?,
            va: rd32(s + 12).ok_or_else(bad)?,
            raw_size: rd32(s + 16).ok_or_else(bad)?,
            raw: rd32(s + 20).ok_or_else(bad)?,
        });
    }
    Ok((image_base, secs))
}

impl CodebookLibrary {
    /// Loads the library from the game executable in the install root.
    pub fn from_install(root: &Path) -> Result<Self> {
        let exe = root.join("METAL GEAR RISING REVENGEANCE.exe");
        let bytes = std::fs::read(&exe).map_err(|e| AudioError::Codebooks(format!("{}: {e}", exe.display())))?;
        Self::from_exe(&bytes)
    }

    /// Finds the packed codebook table in a 32-bit PE image.
    pub fn from_exe(exe: &[u8]) -> Result<Self> {
        let (base, secs) = pe_sections(exe)?;
        let va_to_file = |va: u32| -> Option<usize> {
            let rva = va.checked_sub(base)?;
            let s = secs.iter().find(|s| rva >= s.va && rva < s.va + s.vsize.max(s.raw_size))?;
            let off = rva - s.va;
            (off < s.raw_size).then(|| (s.raw + off) as usize)
        };
        let words: Vec<u32> = exe.as_chunks::<4>().0.iter().map(|w| u32::from_le_bytes(*w)).collect();
        let mut best: Option<(usize, usize)> = None; // (start word, len)
        let mut i = 0;
        while i + 1 < words.len() {
            let mut j = i + 1;
            while j < words.len() && words[j] > words[j - 1] && words[j] - words[j - 1] < 3000 {
                j += 1;
            }
            let len = j - i;
            if (500..=1000).contains(&len) && va_to_file(words[i]).is_some() && best.is_none_or(|b| len > b.1) {
                best = Some((i, len));
            }
            i = j;
        }
        let (start, len) = best.ok_or_else(|| AudioError::Codebooks("codebook pointer table not found in exe".into()))?;
        let ptrs = &words[start..start + len];
        let first = va_to_file(ptrs[0]).unwrap();
        let last = va_to_file(ptrs[len - 1]).ok_or_else(|| AudioError::Codebooks("codebook table points outside the image".into()))?;
        // The last pointer is the end of the library (like the offset table of
        // ww2ogg's .bin), so there are len - 1 books.
        let data = exe[first..last].to_vec();
        let offsets: Vec<usize> = ptrs.iter().map(|&p| (p - ptrs[0]) as usize).collect();
        let lib = CodebookLibrary { data, offsets };
        let len = len - 1;
        // Sanity: every book must rebuild and use (about) its byte range.
        for k in 0..len {
            let mut w = BitWriter::new();
            let used = lib.rebuild(k as u32, &mut w).map_err(|e| AudioError::Codebooks(format!("codebook {k}/{len}: {e}")))?;
            let size = lib.offsets[k + 1] - lib.offsets[k];
            if used > size * 8 || size - used.div_ceil(8) > 3 {
                return Err(AudioError::Codebooks(format!("codebook {k}: {used} bits used of {size} bytes")));
            }
        }
        log::info!("Wwise Vorbis codebook library: {len} books from exe offset {first:#x}");
        Ok(lib)
    }

    pub fn len(&self) -> usize {
        self.offsets.len() - 1
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Writes codebook `id` as a standard Vorbis codebook; returns the
    /// number of packed bits consumed.
    pub fn rebuild(&self, id: u32, w: &mut BitWriter) -> Result<usize> {
        let id = id as usize;
        if id + 1 >= self.offsets.len() {
            return Err(AudioError::Corrupt("codebook id out of range"));
        }
        let mut r = BitReader::new(&self.data[self.offsets[id]..self.offsets[id + 1]]);
        rebuild_packed(&mut r, w)?;
        Ok(r.bits_read())
    }
}

/// `_book_maptype1_quantvals` from libvorbis.
fn maptype1_quantvals(entries: u32, dims: u32) -> u32 {
    if dims == 0 {
        return 0;
    }
    let mut vals = (entries as f64).powf(1.0 / dims as f64).floor() as u32;
    loop {
        let acc = (vals as u64).saturating_pow(dims);
        let acc1 = (vals as u64 + 1).saturating_pow(dims);
        if acc <= entries as u64 && acc1 > entries as u64 {
            return vals;
        }
        if acc > entries as u64 {
            vals -= 1;
        } else {
            vals += 1;
        }
    }
}

fn rebuild_packed(r: &mut BitReader, w: &mut BitWriter) -> Result<()> {
    let dims = r.read(4)?;
    let entries = r.read(14)?;
    w.write(0x564342, 24);
    w.write(dims, 16);
    w.write(entries, 24);
    let ordered = r.read(1)?;
    w.write(ordered, 1);
    if ordered != 0 {
        let initial = r.read(5)?;
        w.write(initial, 5);
        let mut cur = 0;
        while cur < entries {
            let bits = ilog(entries - cur);
            let n = r.read(bits)?;
            w.write(n, bits);
            cur += n;
        }
        if cur > entries {
            return Err(AudioError::Corrupt("ordered codebook overflow"));
        }
    } else {
        let len_bits = r.read(3)?;
        let sparse = r.read(1)?;
        if len_bits == 0 || len_bits > 5 {
            return Err(AudioError::Corrupt("bad codeword length width"));
        }
        w.write(sparse, 1);
        for _ in 0..entries {
            let present = if sparse != 0 {
                let p = r.read(1)?;
                w.write(p, 1);
                p != 0
            } else {
                true
            };
            if present {
                let l = r.read(len_bits)?;
                w.write(l, 5);
            }
        }
    }
    let lookup = r.read(1)?;
    w.write(lookup, 4);
    if lookup == 1 {
        let min = r.read(32)?;
        let max = r.read(32)?;
        let value_bits = r.read(4)?;
        let seq = r.read(1)?;
        w.write(min, 32);
        w.write(max, 32);
        w.write(value_bits, 4);
        w.write(seq, 1);
        for _ in 0..maptype1_quantvals(entries, dims) {
            let v = r.read(value_bits + 1)?;
            w.write(v, value_bits + 1);
        }
    } else if lookup != 0 {
        return Err(AudioError::Corrupt("codebook lookup type 2"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantvals() {
        assert_eq!(maptype1_quantvals(81, 4), 3);
        assert_eq!(maptype1_quantvals(80, 4), 2);
        assert_eq!(maptype1_quantvals(1, 2), 1);
        assert_eq!(maptype1_quantvals(169, 2), 13);
    }
}
