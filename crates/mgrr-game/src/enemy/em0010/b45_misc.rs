//! Em0010 foot-dust gate and position (`0x00B45FD0`, partial).

/// One foot's dust candidate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FootDust {
    /// 0 = left foot (bone 0x11), 1 = right foot (bone 0x15)
    pub right: bool,
    /// bone position and w
    pub pos: [f32; 4],
}

/// Left foot fires when `w598 == 1` or event 0x11 is raised and bone 0x11 exists.
/// Right foot fires when `w594 == 1` or event 0x12 is raised and bone 0x15 exists.
/// Original: 0x00B45FD0 (partial: gate and position only)
pub fn foot_gate(left: bool, right: bool, bone_l: Option<[f32; 4]>, bone_r: Option<[f32; 4]>) -> Vec<FootDust> {
    let mut v = Vec::new();
    if left {
        if let Some(p) = bone_l {
            v.push(FootDust { right: false, pos: p });
        }
    }
    if right {
        if let Some(p) = bone_r {
            v.push(FootDust { right: true, pos: p });
        }
    }
    v
}

/// Ray used to find the ground below a foot: start one unit above, end five below.
pub fn foot_ray(pos: [f32; 4]) -> ([f32; 3], [f32; 3]) {
    ([pos[0], pos[1] + 1.0, pos[2]], [pos[0], pos[1] - 5.0, pos[2]])
}

/// Dust position: the ground hit point when the ray hit, else the bone position; w is kept.
pub fn foot_pos(bone: [f32; 4], hit: Option<[f32; 3]>) -> [f32; 4] {
    match hit {
        Some(h) => [h[0], h[1], h[2], bone[3]],
        None => bone,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gate() {
        let b = Some([1.0, 2.0, 3.0, 4.0]);
        assert_eq!(foot_gate(true, false, b, b).len(), 1);
        assert!(foot_gate(true, true, None, None).is_empty());
        let (s, e) = foot_ray([1.0, 2.0, 3.0, 4.0]);
        assert_eq!((s[1], e[1]), (3.0, -3.0));
        assert_eq!(foot_pos([1.0, 2.0, 3.0, 4.0], Some([9.0, 8.0, 7.0])), [9.0, 8.0, 7.0, 4.0]);
    }
}
