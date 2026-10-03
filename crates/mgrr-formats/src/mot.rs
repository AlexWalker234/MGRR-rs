//! MGR:R motion format `.mot` (magic `mot\0`, version `0x20120405`).
//!
//! Layout re-derived from the public description of the Bayonetta 2 / MGR:R
//! motion format in Kerilk's `bayonetta_tools` (`lib/bayonetta/mot.rb`,
//! "MOT2File") and checked against every `.mot` in the retail install
//! (`cargo test -p mgrr-formats --test motions -- --include-ignored`). Field
//! tables and open questions: `docs/formats/mot.md`.
//!
//! A motion is a list of records, one per (bone id, track). A track is one
//! scalar channel: 0..2 translation x/y/z, 3..5 euler rotation x/y/z
//! (radians), 7..9 scale x/y/z. Each record holds a curve in one of several
//! encodings (constant, per-frame floats, per-frame quantised values, or
//! cubic Hermite key frames with f32, u16- or u8-quantised values).
//!
//! Bone ids are the game's global bone ids (`Wmb::bone_by_id` maps them to
//! a model's local bones); id `-1` (0xFFFF) is the object's root motion.

use crate::error::{check_magic, slice, Error, Result};
use byteorder::{ByteOrder, LittleEndian as LE};

/// Header version of most MGR:R motions (`05 04 12 20` on disk).
pub const MOT_VERSION: u32 = 0x2012_0405;
/// Every version found in the retail install. They share the record layout;
/// `0x20110412` has a short (0x14-byte) header without name.
pub const MOT_VERSIONS: [u32; 3] = [0x2011_0412, 0x2011_1109, MOT_VERSION];
/// Bone id of the record table terminator.
pub const TERMINATOR_BONE: i16 = 0x7FFF;
/// Bone id of the root-motion records (whole-object movement).
pub const ROOT_MOTION_BONE: i16 = -1;

/// Scalar channel animated by a record.
pub mod track {
    pub const TRANSLATE_X: u8 = 0;
    pub const TRANSLATE_Y: u8 = 1;
    pub const TRANSLATE_Z: u8 = 2;
    pub const ROTATE_X: u8 = 3;
    pub const ROTATE_Y: u8 = 4;
    pub const ROTATE_Z: u8 = 5;
    pub const SCALE_X: u8 = 7;
    pub const SCALE_Y: u8 = 8;
    pub const SCALE_Z: u8 = 9;
}

/// PlatinumGames 16-bit float ("pghalf"): 1 sign bit, 6 exponent bits
/// (bias 47), 9 mantissa bits. Used for the quantisation bases of the
/// compact curve encodings.
pub fn pghalf_to_f32(h: u16) -> f32 {
    let sign = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exp = ((h >> 9) & 0x3F) as i32;
    let man = (h & 0x1FF) as f32 / 512.0;
    let v = if exp == 0 {
        if h & 0x1FF == 0 {
            0.0
        } else {
            man * 2f32.powi(1 - 47)
        }
    } else {
        (1.0 + man) * 2f32.powi(exp - 47)
    };
    sign * v
}

/// One Hermite key frame, already de-quantised.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HermiteKey {
    /// Absolute frame number of the key.
    pub frame: u16,
    pub value: f32,
    /// Incoming tangent (used by the segment ending at this key).
    pub tangent_in: f32,
    /// Outgoing tangent (used by the segment starting at this key).
    pub tangent_out: f32,
}

/// A decoded curve.
#[derive(Debug, Clone, PartialEq)]
pub enum Curve {
    /// Type 0: one value for the whole motion (stored in the record itself).
    Constant(f32),
    /// Types 1, 2, 3: one value per frame from frame 0; the last value holds
    /// after the end.
    Frames(Vec<f32>),
    /// Types 4..8: cubic Hermite segments between key frames; the first /
    /// last value hold outside the keyed range.
    Hermite(Vec<HermiteKey>),
}

impl Curve {
    /// Samples the curve at a (fractional) frame number.
    ///
    /// Hermite segments are evaluated with `t = (frame - k0) / (k1 - k0)` and
    /// the stored tangents used unscaled (they are per segment already).
    /// Per-frame curves are linearly interpolated between whole frames.
    pub fn sample(&self, frame: f32) -> f32 {
        match self {
            Curve::Constant(v) => *v,
            Curve::Frames(v) => {
                if v.is_empty() {
                    return 0.0;
                }
                let f = frame.max(0.0);
                let i = f.floor() as usize;
                if i + 1 >= v.len() {
                    return *v.last().unwrap();
                }
                let t = f - i as f32;
                v[i] + (v[i + 1] - v[i]) * t
            }
            Curve::Hermite(keys) => {
                let Some(first) = keys.first() else { return 0.0 };
                let last = keys.last().unwrap();
                if frame <= first.frame as f32 {
                    return first.value;
                }
                if frame >= last.frame as f32 {
                    return last.value;
                }
                // Keys ascend; find the segment [k0, k1] containing `frame`.
                let i = keys.partition_point(|k| k.frame as f32 <= frame).saturating_sub(1);
                let (k0, k1) = (&keys[i], &keys[(i + 1).min(keys.len() - 1)]);
                let span = k1.frame as f32 - k0.frame as f32;
                if span <= 0.0 {
                    return k0.value;
                }
                let t = (frame - k0.frame as f32) / span;
                hermite(k0.value, k0.tangent_out, k1.value, k1.tangent_in, t)
            }
        }
    }
}

/// Cubic Hermite basis: `p0`, `m0` at t = 0 and `p1`, `m1` at t = 1.
pub fn hermite(p0: f32, m0: f32, p1: f32, m1: f32, t: f32) -> f32 {
    let t2 = t * t;
    let t3 = t2 * t;
    (2.0 * t3 - 3.0 * t2 + 1.0) * p0 + (t3 - 2.0 * t2 + t) * m0 + (-2.0 * t3 + 3.0 * t2) * p1 + (t3 - t2) * m1
}

#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    /// Global bone id, `-1` = root motion.
    pub bone: i16,
    /// Channel, see [`track`].
    pub track: u8,
    /// On-disk encoding (0..8); kept for statistics.
    pub encoding: i8,
    /// Key count field as stored (0 for constants).
    pub key_count: u16,
    /// i16 at record +0x06; always 0 in retail.
    pub unknown: i16,
    pub curve: Curve,
}

#[derive(Debug, Clone)]
pub struct Mot {
    pub version: u32,
    /// Header +0x08; motion flags (loop etc., meaning unconfirmed).
    pub flags: u16,
    /// Number of frames (60 per second).
    pub frame_count: u16,
    /// Header +0x14 (4 bytes, meaning unknown).
    pub unknown_14: u32,
    /// Motion name, e.g. `pl0010_0000` (16 bytes, NUL padded).
    pub name: String,
    /// Records in file order (terminator excluded). Records with encoding -1
    /// ("no curve") are dropped.
    pub records: Vec<Record>,
}

impl Mot {
    pub fn parse(data: &[u8]) -> Result<Self> {
        check_magic(data, b"mot\0", "mot")?;
        let h = slice(data, 0, 0x14)?;
        let version = LE::read_u32(&h[4..]);
        if !MOT_VERSIONS.contains(&version) {
            return Err(Error::Invalid(format!("mot: unsupported version {version:#x}")));
        }
        let flags = LE::read_u16(&h[8..]);
        let frame_count = LE::read_u16(&h[0xA..]);
        let rec_off = LE::read_u32(&h[0xC..]) as usize;
        let rec_count = LE::read_u32(&h[0x10..]) as usize;
        // The oldest version (2011-04-12) stops the header at 0x14 and puts
        // the records right after it; the later ones add +0x14 and a name.
        let (unknown_14, name) = if rec_off >= 0x28 {
            let x = slice(data, 0x14, 0x14)?;
            let raw_name = &x[4..];
            let name_end = raw_name.iter().position(|&b| b == 0).unwrap_or(raw_name.len());
            (LE::read_u32(x), String::from_utf8_lossy(&raw_name[..name_end]).into_owned())
        } else {
            (0, String::new())
        };
        if rec_count.saturating_mul(12) > data.len() {
            return Err(Error::Invalid(format!("mot: {rec_count} records exceed file size")));
        }
        let mut records = Vec::with_capacity(rec_count);
        for i in 0..rec_count {
            let at = rec_off + i * 12;
            let r = slice(data, at, 12)?;
            let bone = LE::read_i16(r);
            let track = r[2];
            let encoding = r[3] as i8;
            let key_count = LE::read_u16(&r[4..]);
            let unknown = LE::read_i16(&r[6..]);
            let field = LE::read_u32(&r[8..]);
            if bone == TERMINATOR_BONE {
                break;
            }
            let n = key_count as usize;
            // Data offsets are relative to the record itself.
            let d = at.wrapping_add(field as usize);
            let curve = match encoding {
                -1 => continue,
                0 => Curve::Constant(f32::from_bits(field)),
                1 => Curve::Frames(slice(data, d, n * 4)?.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect()),
                2 => {
                    let b = slice(data, d, 8 + n * 2)?;
                    let (p, dp) = (LE::read_f32(b), LE::read_f32(&b[4..]));
                    Curve::Frames(b[8..].as_chunks::<2>().0.iter().map(|c| p + u16::from_le_bytes(*c) as f32 * dp).collect())
                }
                3 => {
                    let b = slice(data, d, 4 + n)?;
                    let (p, dp) = (pghalf_to_f32(LE::read_u16(b)), pghalf_to_f32(LE::read_u16(&b[2..])));
                    Curve::Frames(b[4..].iter().map(|&c| p + c as f32 * dp).collect())
                }
                4 => {
                    let b = slice(data, d, n * 16)?;
                    Curve::Hermite(
                        b.as_chunks::<16>()
                            .0
                            .iter()
                            .map(|k| HermiteKey {
                                frame: LE::read_u16(k),
                                value: LE::read_f32(&k[4..]),
                                tangent_in: LE::read_f32(&k[8..]),
                                tangent_out: LE::read_f32(&k[12..]),
                            })
                            .collect(),
                    )
                }
                5 => {
                    let b = slice(data, d, 24 + n * 8)?;
                    let q: [f32; 6] = std::array::from_fn(|i| LE::read_f32(&b[i * 4..]));
                    Curve::Hermite(
                        b[24..]
                            .as_chunks::<8>()
                            .0
                            .iter()
                            .map(|k| HermiteKey {
                                frame: LE::read_u16(k),
                                value: q[0] + LE::read_u16(&k[2..]) as f32 * q[1],
                                tangent_in: q[2] + LE::read_u16(&k[4..]) as f32 * q[3],
                                tangent_out: q[4] + LE::read_u16(&k[6..]) as f32 * q[5],
                            })
                            .collect(),
                    )
                }
                6..=8 => {
                    // 6: u8 absolute frame, 7: u8 frame delta, 8: big-endian
                    // u16 absolute frame. Then u8 value / in / out codes.
                    let ks = if encoding == 8 { 5 } else { 4 };
                    let b = slice(data, d, 12 + n * ks)?;
                    let q: [f32; 6] = std::array::from_fn(|i| pghalf_to_f32(LE::read_u16(&b[i * 2..])));
                    let mut frame = 0u16;
                    let mut keys = Vec::with_capacity(n);
                    for k in b[12..].chunks_exact(ks) {
                        let (f, c) = match encoding {
                            6 => (k[0] as u16, &k[1..]),
                            7 => (frame.wrapping_add(k[0] as u16), &k[1..]),
                            _ => (u16::from_be_bytes([k[0], k[1]]), &k[2..]),
                        };
                        frame = f;
                        keys.push(HermiteKey {
                            frame: f,
                            value: q[0] + c[0] as f32 * q[1],
                            tangent_in: q[2] + c[1] as f32 * q[3],
                            tangent_out: q[4] + c[2] as f32 * q[5],
                        });
                    }
                    Curve::Hermite(keys)
                }
                e => return Err(Error::Invalid(format!("mot: record {i}: unknown encoding {e}"))),
            };
            if let Curve::Hermite(k) = &curve {
                if k.windows(2).any(|w| w[1].frame < w[0].frame) {
                    return Err(Error::Invalid(format!("mot: record {i}: key frames not ascending")));
                }
            }
            records.push(Record { bone, track, encoding, key_count, unknown, curve });
        }
        Ok(Mot { version, flags, frame_count, unknown_14, name, records })
    }

    /// Motion length in seconds at the game's 60 frames per second.
    pub fn duration_secs(&self) -> f32 {
        self.frame_count as f32 / 60.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pghalf() {
        assert_eq!(pghalf_to_f32(0), 0.0);
        // exponent 47, mantissa 0 -> 1.0
        assert_eq!(pghalf_to_f32(47 << 9), 1.0);
        assert_eq!(pghalf_to_f32(0x8000 | (48 << 9) | 256), -3.0);
    }

    #[test]
    fn hermite_endpoints() {
        assert_eq!(hermite(1.0, 5.0, 2.0, -3.0, 0.0), 1.0);
        assert_eq!(hermite(1.0, 5.0, 2.0, -3.0, 1.0), 2.0);
        let c = Curve::Hermite(vec![
            HermiteKey { frame: 10, value: 0.0, tangent_in: 0.0, tangent_out: 0.0 },
            HermiteKey { frame: 20, value: 1.0, tangent_in: 0.0, tangent_out: 0.0 },
        ]);
        assert_eq!(c.sample(0.0), 0.0);
        assert_eq!(c.sample(15.0), 0.5);
        assert_eq!(c.sample(99.0), 1.0);
    }

    #[test]
    fn synthetic_file() {
        // header + 2 records (constant, type 6 with 2 keys) + terminator + data
        let mut d = vec![0u8; 0x2C];
        d[..4].copy_from_slice(b"mot\0");
        d[4..8].copy_from_slice(&MOT_VERSION.to_le_bytes());
        d[0xA..0xC].copy_from_slice(&31u16.to_le_bytes());
        d[0xC..0x10].copy_from_slice(&0x2Cu32.to_le_bytes());
        d[0x10..0x14].copy_from_slice(&2u32.to_le_bytes());
        d[0x18..0x1B].copy_from_slice(b"abc");
        let rec = |bone: i16, track: u8, enc: i8, n: u16, field: u32| {
            let mut r = Vec::new();
            r.extend_from_slice(&bone.to_le_bytes());
            r.push(track);
            r.push(enc as u8);
            r.extend_from_slice(&n.to_le_bytes());
            r.extend_from_slice(&0i16.to_le_bytes());
            r.extend_from_slice(&field.to_le_bytes());
            r
        };
        d.extend(rec(0, 1, 0, 0, 1.5f32.to_bits()));
        // record 1 at 0x38, data at 0x50 -> relative 0x18
        d.extend(rec(0, 3, 6, 2, 0x18));
        d.extend(rec(TERMINATOR_BONE, 0, 0, 0, 0));
        let one = 47u16 << 9;
        for q in [0u16, one, 0, 0, 0, 0] {
            d.extend_from_slice(&q.to_le_bytes());
        }
        d.extend_from_slice(&[0, 0, 0, 0, 30, 2, 0, 0]);
        let m = Mot::parse(&d).unwrap();
        assert_eq!(m.name, "abc");
        assert_eq!(m.frame_count, 31);
        assert_eq!(m.records.len(), 2);
        assert_eq!(m.records[0].curve, Curve::Constant(1.5));
        assert_eq!(m.records[1].curve.sample(30.0), 2.0);
        assert_eq!(m.records[1].curve.sample(15.0), 1.0);
    }
}
