//! Lock-on part record helpers and the segment-vs-capsule test
//! (`0x00C15xxx`, `0x00C1Cxxx`).

/// Epsilon of the segment-capsule test (`DAT_0164AFB0`, `1.1920929e-7`).
pub const CAPSULE_EPS: f32 = 1.1920929e-7;

/// The part record fields the helpers touch (offsets in the doc lines).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartRec {
    /// `+0x08`: bone index (`-1` none).
    pub bone: i32,
    /// `+0x10`.
    pub f10: i32,
    /// `+0x14`: radius.
    pub radius: f32,
    /// `+0x18`.
    pub f18: i32,
    /// `+0x20..+0x2C`: the offset vector (xyz, w).
    pub offset: [f32; 4],
    /// `+0x30`, `+0x34`, `+0x38`.
    pub f30: f32,
    pub f34: f32,
    pub f38: f32,
    /// `+0x58`: kind.
    pub kind: i32,
    /// `+0x5C`.
    pub f5c: i32,
}

impl Default for PartRec {
    /// The field values `0x00C15320` writes (after the base reset).
    fn default() -> Self {
        Self { bone: -1, f10: 0, radius: 0.5, f18: 0, offset: [0.0; 4], f30: 0.0, f34: 0.0, f38: std::f32::consts::PI, kind: -1, f5c: 0 }
    }
}

impl PartRec {
    /// Original: 0x00C15320 (the field writes; the base `0x00A7C950` reset
    /// of the handle is not ported)
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Original: 0x00C15420 (the field writes; the base handle set
    /// `0x00A7C950` / `0x00A7C7F0` / `0x00A7C960` is not ported)
    #[allow(clippy::too_many_arguments)]
    pub fn set(&mut self, bone: i32, offset: [f32; 4], radius: f32, f30: f32, f34: f32, f38: f32, kind: i32, f5c: i32) {
        self.bone = bone;
        self.f10 = 0;
        self.offset = offset;
        self.kind = kind;
        self.f5c = f5c;
        self.radius = radius;
        self.f30 = f30;
        self.f34 = f34;
        self.f38 = f38;
    }

    /// Original: 0x00C15520
    ///
    /// Kind below `0x1000`.
    pub fn is_low_kind(&self) -> bool {
        self.kind < 0x1000
    }

    /// Original: 0x00C15530
    ///
    /// Kind in `0x1000..0x100C`.
    pub fn is_high_kind(&self) -> bool {
        (0x1000..0x100C).contains(&self.kind)
    }

    /// Original: 0x00C15760
    pub fn clear_link(&mut self) {
        self.f10 = 0;
        self.offset[0] = 0.0;
        self.f18 = 0;
    }

    /// Original: 0x00C15370 (the world-space part; the owner lookups are not
    /// ported)
    ///
    /// The offset turned by the 3x3 of `m` (row vectors,
    /// `D3DXVec3TransformNormal`) plus the matrix translation.
    pub fn world_offset(&self, m: &[[f32; 4]; 4]) -> [f32; 3] {
        let o = self.offset;
        let mut r = [0.0; 3];
        for (k, v) in r.iter_mut().enumerate() {
            *v = o[0] * m[0][k] + o[1] * m[1][k] + o[2] * m[2][k] + m[3][k];
        }
        r
    }
}

/// Original: 0x00C15BB0
///
/// A packed record: `{ 3, v.xyz, a, b }`.
pub fn pack_c15bb0(v: [f32; 3], a: u32, b: u32) -> [u32; 6] {
    [3, v[0].to_bits(), v[1].to_bits(), v[2].to_bits(), a, b]
}

/// Original: 0x00C1BD80
///
/// Any of the low four bits set.
pub fn low_nibble_set(flags: u32) -> bool {
    flags & 0xF != 0
}

/// Original: 0x00C1C880
///
/// The sub-block at `+0x11C` of a record.
pub fn sub_block_offset(base: usize) -> usize {
    base + 0x11C
}

/// Original: 0x00C16430
///
/// The first non-zero slot of the 32 at `+0x68`: it is cleared and its index
/// returned (`32` when none).
pub fn take_first_used(slots: &mut [i32; 32]) -> usize {
    for (i, s) in slots.iter_mut().enumerate() {
        if *s != 0 {
            *s = 0;
            return i;
        }
    }
    32
}

/// Original: 0x00C1CB90
///
/// Segment `p1 -> p2` against the capsule `a -> b` of `radius`. Returns the
/// hit and the written `t` (`None` when the exe leaves the out value alone).
pub fn segment_vs_capsule(p1: [f32; 3], p2: [f32; 3], a: [f32; 3], b: [f32; 3], radius: f32) -> (bool, Option<f32>) {
    let (ax, ay, az) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    let (wx, wy, wz) = (p1[0] - a[0], p1[1] - a[1], p1[2] - a[2]);
    let (sx, sy, sz) = (p2[0] - p1[0], p2[1] - p1[1], p2[2] - p1[2]);
    let wa = wz * az + wy * ay + wx * ax;
    let sa = sz * az + sy * ay + sx * ax;
    let aa = ax * ax + ay * ay + az * az;
    if wa < 0.0 && sa + wa < 0.0 {
        return (false, None);
    }
    if aa < wa && aa < sa + wa {
        return (false, None);
    }
    let ss = sz * sz + sx * sx + sy * sy;
    let ws = sy * wy + sx * wx + sz * wz;
    let den = ss * aa - sa * sa;
    let c = (wz * wz + wx * wx + wy * wy) - radius * radius;
    let e = c * aa - wa * wa;
    if den.abs() < CAPSULE_EPS {
        if 0.0 < e {
            return (false, None);
        }
        if 0.0 <= wa {
            if wa <= aa {
                return (true, Some(0.0));
            }
            return (true, Some((sa - ws) / ss));
        }
        return (true, Some(-(ws / ss)));
    }
    let h = ws * aa - sa * wa;
    let disc = h * h - e * den;
    if disc < 0.0 {
        return (false, None);
    }
    let t = (-h - disc.sqrt()) / den;
    if (0.0..=1.0).contains(&t) {
        let v = t * sa + wa;
        if 0.0 <= v {
            if v <= aa {
                return (true, Some(t));
            }
            if 0.0 <= sa {
                return (false, Some(t));
            }
            let t2 = (aa - wa) / sa;
            let q = (t2 * ss + (ws - sa) * 2.0) * t2 + ((c + aa) - 2.0 * wa);
            return (q <= 0.0, Some(t2));
        }
        if sa <= 0.0 {
            return (false, Some(t));
        }
        let t2 = -(wa / sa);
        let c2 = (t2 + t2) * (ss * t2 + ws) + c;
        return (c2 <= 0.0, Some(t2));
    }
    (false, Some(t))
}

/// Original: 0x00C1AE60
///
/// The record with the greatest `value >= min` that has a matching entry in
/// either of its two lists (later records win ties: the threshold is raised to
/// the found value and compared with `<=`). Returns the record index.
pub fn best_record<T>(records: &[(u32, &[T], &[T])], mut min: u32, matches: impl Fn(&T) -> bool) -> Option<usize> {
    let mut best = None;
    for (i, (value, la, lb)) in records.iter().enumerate() {
        if min <= *value && (la.iter().any(&matches) || lb.iter().any(&matches)) {
            min = *value;
            best = Some(i);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_the_reset_state() {
        let mut p = PartRec { kind: 5, ..Default::default() };
        p.reset();
        assert_eq!((p.bone, p.kind, p.radius), (-1, -1, 0.5));
        assert!((p.f38 - std::f32::consts::PI).abs() < 1e-7);
        assert!(p.is_low_kind() == false || p.kind < 0x1000);
        p.kind = 0x100B;
        assert!(p.is_high_kind() && !p.is_low_kind());
        p.kind = 0x100C;
        assert!(!p.is_high_kind());
    }

    #[test]
    fn capsule_hits_and_misses() {
        // A vertical capsule at the origin, radius 1; a segment crossing it.
        let (hit, t) = segment_vs_capsule([-5.0, 0.0, 0.5], [5.0, 0.0, 0.5], [0.0; 3], [0.0, 0.0, 2.0], 1.0);
        assert!(hit);
        assert!((t.unwrap() - 0.4).abs() < 1e-5);
        let (hit, _) = segment_vs_capsule([-5.0, 3.0, 0.5], [5.0, 3.0, 0.5], [0.0; 3], [0.0, 0.0, 2.0], 1.0);
        assert!(!hit);
    }

    #[test]
    fn first_used_slot_is_taken() {
        let mut s = [0; 32];
        assert_eq!(take_first_used(&mut s), 32);
        s[3] = 9;
        s[5] = 1;
        assert_eq!(take_first_used(&mut s), 3);
        assert_eq!(s[3], 0);
    }

    #[test]
    fn best_record_prefers_the_largest_then_later() {
        let a: [i32; 1] = [1];
        let b: [i32; 1] = [2];
        let e: [i32; 0] = [];
        let recs: [(u32, &[i32], &[i32]); 3] = [(5, &a, &e), (9, &e, &b), (9, &a, &e)];
        assert_eq!(best_record(&recs, 0, |x| *x == 1), Some(2));
        assert_eq!(best_record(&recs, 0, |x| *x == 2), Some(1));
        assert_eq!(best_record(&recs, 10, |x| *x == 1), None);
    }
}
