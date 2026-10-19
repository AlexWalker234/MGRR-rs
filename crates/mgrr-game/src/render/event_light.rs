//! Event light parameter copy and blend (`0x00A28BD0`, `0x00A28C40`).
//!
//! The parameter block runs from +4 to +0x44: three words (+4..+0x10)
//! that are copied but not blended, then 13 floats (+0x10..+0x44).  +0x44
//! is a word the blend takes from the target.

/// The block copied by 0x00A28BD0 (+4..+0x44) plus +0x44.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EventLight {
    /// +4..+0x10.
    pub head: [u32; 3],
    /// +0x10..+0x44 (13 floats).
    pub floats: [f32; 13],
    /// +0x44.
    pub tail: u32,
}

/// Original: 0x00A28BD0 (copy the parameter words +4..+0x44; +0x44 stays).
pub fn copy_params(dst: &mut EventLight, src: &EventLight) {
    dst.head = src.head;
    dst.floats = src.floats;
}

/// Original: 0x00A28C40 (blend `a` to `b` by `t`).  Does nothing unless
/// both are present.  Returns the new +0x9C value (always 0).
pub fn blend(dst: &mut EventLight, a: Option<&EventLight>, b: Option<&EventLight>, t: f32) -> Option<u32> {
    let (a, b) = (a?, b?);
    copy_params(dst, a);
    for i in 0..13 {
        dst.floats[i] += (b.floats[i] - a.floats[i]) * t;
    }
    dst.tail = b.tail;
    Some(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blend_halfway() {
        let a = EventLight { head: [1, 2, 3], floats: [0.0; 13], tail: 5 };
        let b = EventLight { head: [7, 7, 7], floats: [2.0; 13], tail: 9 };
        let mut d = EventLight::default();
        assert_eq!(blend(&mut d, Some(&a), Some(&b), 0.5), Some(0));
        assert_eq!(d.head, [1, 2, 3]);
        assert_eq!(d.floats, [1.0; 13]);
        assert_eq!(d.tail, 9);
        let before = d;
        assert_eq!(blend(&mut d, None, Some(&b), 0.5), None);
        assert_eq!(d, before);
    }
}
