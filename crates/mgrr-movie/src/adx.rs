//! CRI ADX audio (the `@SFA` streams of MGR:R's USMs): 4-bit ADPCM in
//! 18-byte frames (2-byte scale + 32 nibbles), channels interleaved frame by
//! frame, a fixed second-order predictor derived from the header's
//! high-pass frequency.
//!
//! ```text
//! header (big-endian): 0x00 u16 0x8000   0x02 u16 data offset − 4 ("(c)CRI" ends there)
//!   0x04 u8 encoding (3 = standard ADX)   0x05 u8 frame size (18)   0x06 u8 bits (4)
//!   0x07 u8 channels   0x08 u32 sample rate   0x0C u32 total samples
//!   0x10 u16 high-pass cut-off (Hz)   0x12 u8 version (4)   0x13 u8 flags (0: not encrypted)
//! ```
//! MGR:R's movie audio is all encoding 3, version 4, flags 0 (no key in the
//! exe is needed): channel 0 = a 5.1 mix, channel 1 = the English voice
//! (mono), both 48 kHz (`docs/formats/adx.md`).

#[derive(Debug, thiserror::Error)]
pub enum AdxError {
    #[error("ADX: {0}")]
    Invalid(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdxHeader {
    pub data_offset: usize,
    pub encoding: u8,
    pub frame_size: usize,
    pub bits: u8,
    pub channels: usize,
    pub sample_rate: u32,
    pub total_samples: u32,
    pub highpass: u16,
    pub version: u8,
    pub flags: u8,
}

impl AdxHeader {
    pub fn parse(b: &[u8]) -> Result<AdxHeader, AdxError> {
        if b.len() < 0x14 || b[0] != 0x80 || b[1] != 0x00 {
            return Err(AdxError::Invalid("no 0x8000 header".into()));
        }
        let be16 = |o: usize| u16::from_be_bytes([b[o], b[o + 1]]);
        let be32 = |o: usize| u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
        let h = AdxHeader {
            data_offset: be16(2) as usize + 4,
            encoding: b[4],
            frame_size: b[5] as usize,
            bits: b[6],
            channels: b[7] as usize,
            sample_rate: be32(8),
            total_samples: be32(0xC),
            highpass: be16(0x10),
            version: b[0x12],
            flags: b[0x13],
        };
        if h.encoding != 3 || h.bits != 4 || h.frame_size != 18 {
            return Err(AdxError::Invalid(format!("unsupported ADX encoding {} / {} bits / frame {}", h.encoding, h.bits, h.frame_size)));
        }
        if h.flags != 0 {
            return Err(AdxError::Invalid(format!("encrypted ADX (flags {:#x})", h.flags)));
        }
        if h.channels == 0 || h.channels > 8 {
            return Err(AdxError::Invalid(format!("{} channels", h.channels)));
        }
        Ok(h)
    }

    /// Predictor coefficients (×4096) from the high-pass cut-off.
    pub fn coefficients(&self) -> (i32, i32) {
        let z = (2.0 * std::f64::consts::PI * self.highpass as f64 / self.sample_rate as f64).cos();
        let a = std::f64::consts::SQRT_2 - z;
        let b = std::f64::consts::SQRT_2 - 1.0;
        let c = (a - ((a + b) * (a - b)).sqrt()) / b;
        ((c * 8192.0) as i32, (c * c * -4096.0) as i32)
    }
}

/// Streaming decoder: push frame bytes (any split), pull interleaved i16.
pub struct AdxDecoder {
    pub header: AdxHeader,
    coef: (i32, i32),
    hist: Vec<(i32, i32)>,
    pending: Vec<u8>,
    /// Samples (per channel) produced so far.
    pub produced: u64,
    ended: bool,
}

impl AdxDecoder {
    pub fn new(header: AdxHeader) -> AdxDecoder {
        AdxDecoder { coef: header.coefficients(), hist: vec![(0, 0); header.channels], pending: Vec::new(), produced: 0, header, ended: false }
    }

    /// Whether the end-of-stream frame was seen.
    pub fn ended(&self) -> bool {
        self.ended
    }

    /// Decodes the frame data in `data` (after the header), appending
    /// interleaved samples to `out`. Stops at the end marker (scale 0x8001)
    /// and at `total_samples`.
    pub fn push(&mut self, data: &[u8], out: &mut Vec<i16>) {
        if self.ended {
            return;
        }
        self.pending.extend_from_slice(data);
        let ch = self.header.channels;
        let group = 18 * ch;
        let mut used = 0;
        let mut tmp = [[0i16; 32]; 8];
        while self.pending.len() - used >= group {
            let g = &self.pending[used..used + group];
            // End marker: the scale's top bit.
            if g[0] & 0x80 != 0 {
                self.ended = true;
                break;
            }
            for (c, frame) in g.as_chunks::<18>().0.iter().enumerate() {
                let scale = i16::from_be_bytes([frame[0], frame[1]]) as i32 + 1;
                let (mut h1, mut h2) = self.hist[c];
                for i in 0..32 {
                    let byte = frame[2 + i / 2];
                    let nib = if i % 2 == 0 { byte >> 4 } else { byte & 0xF };
                    let nib = ((nib as i8) << 4 >> 4) as i32;
                    let pred = (self.coef.0 * h1 + self.coef.1 * h2) >> 12;
                    let s = (nib * scale + pred).clamp(-32768, 32767);
                    tmp[c][i] = s as i16;
                    h2 = h1;
                    h1 = s;
                }
                self.hist[c] = (h1, h2);
            }
            used += group;
            let left = (self.header.total_samples as u64).saturating_sub(self.produced).min(32) as usize;
            for i in 0..left {
                for t in tmp.iter().take(ch) {
                    out.push(t[i]);
                }
            }
            self.produced += left as u64;
            if self.produced >= self.header.total_samples as u64 {
                self.ended = true;
                break;
            }
        }
        self.pending.drain(..used);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(ch: u8) -> Vec<u8> {
        let mut h = vec![0u8; 0x20];
        h[0] = 0x80;
        h[3] = 0x1C;
        h[4] = 3;
        h[5] = 18;
        h[6] = 4;
        h[7] = ch;
        h[8..12].copy_from_slice(&48000u32.to_be_bytes());
        h[0xC..0x10].copy_from_slice(&64u32.to_be_bytes());
        h[0x10..0x12].copy_from_slice(&500u16.to_be_bytes());
        h[0x12] = 4;
        h
    }

    #[test]
    fn coefficients_match_known_values() {
        let h = AdxHeader::parse(&header(2)).unwrap();
        // 500 Hz at 48 kHz: the usual ADX pair.
        let (c1, c2) = h.coefficients();
        assert!((7395..7405).contains(&c1), "{c1}");
        assert!((-3346..-3338).contains(&c2), "{c2}");
    }

    #[test]
    fn decodes_and_stops_at_total() {
        let h = AdxHeader::parse(&header(1)).unwrap();
        let mut d = AdxDecoder::new(h);
        let mut frame = vec![0u8; 18];
        frame[1] = 9; // scale 10
        frame[2] = 0x70; // +7, 0
        let mut out = Vec::new();
        for _ in 0..3 {
            d.push(&frame, &mut out);
        }
        assert_eq!(out.len(), 64);
        assert_eq!(out[0], 70);
        assert!(d.ended());
    }
}
