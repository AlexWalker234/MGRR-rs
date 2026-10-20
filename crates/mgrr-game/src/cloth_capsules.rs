//! Cloth collision spheres placed from bone pairs each frame
//! (`0x009FBC50`). The records are the 0x40-byte `CLOTH_AT_WK_LIST` entries
//! of the cloth work (count `+0x24`, list `+0x28`); `cloth_work.rs` pushes
//! particles out of the resulting `Sphere`s.

use crate::cloth_work::Sphere;
use crate::cobj_e3::Rows;

/// One collision record: bones `+0x00` / `+0x02`, `weight` `+0x04`,
/// `radius` `+0x08`, `offset1` `+0x10`, `offset2` `+0x20`; the sphere
/// written to `+0x0C` (scaled radius) and `+0x30` (centre).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ClothAt {
    pub bones: [u16; 2],
    pub weight: f32,
    pub radius: f32,
    pub offsets: [[f32; 3]; 2],
    pub sphere: Sphere,
}

fn bone_point(m: &Rows, v: [f32; 3]) -> [f32; 3] {
    let mut o = [0.0; 3];
    for (i, oi) in o.iter_mut().enumerate() {
        *oi = v[0] * m[0][i] + v[1] * m[1][i] + v[2] * m[2][i] + m[3][i];
    }
    o
}

/// Original: 0x009FBC50 (collision spheres from bone pairs). Returns the
/// "spheres valid" word `+0x04`: false without records or owner (`+0xAFC`),
/// when the owner hides (`+0x4C8 & 3`, which also drops the owner) or when a
/// bone is missing (`0x00A12210`; the records before it are already
/// updated). Each centre is `p2 + (p1 - p2) * weight` with `pN` the offset
/// through its bone matrix; the radius is scaled by `+0xB14`.
pub fn update_spheres(ats: &mut [ClothAt], owner: &mut Option<u32>, owner_hidden: bool, scale: f32, bone: impl Fn(u16) -> Option<Rows>) -> bool {
    if ats.is_empty() || owner.is_none() {
        return false;
    }
    if owner_hidden {
        *owner = None;
        return false;
    }
    for a in ats.iter_mut() {
        let (Some(m1), Some(m2)) = (bone(a.bones[0]), bone(a.bones[1])) else {
            return false;
        };
        let p1 = bone_point(&m1, a.offsets[0]);
        let p2 = bone_point(&m2, a.offsets[1]);
        let w = a.weight;
        // inferred: the w lane comes from unwritten stack words in the exe; 0 here.
        a.sphere.centre = [(p1[0] - p2[0]) * w + p2[0], (p1[1] - p2[1]) * w + p2[1], (p1[2] - p2[2]) * w + p2[2], 0.0];
        a.sphere.radius = scale * a.radius;
    }
    true
}

/// The debug-line handles of one 0x100-byte cloth debug record (`+0xB0`,
/// `+0xB4`, `+0xC0` with its enable `+0xC4`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DebugLines {
    pub b0: u32,
    pub b4: u32,
    pub c0: u32,
    pub c4: u32,
}

/// Original: 0x009F7A90 (release the cloth work's debug lines): when the
/// work is on, every set handle goes to `0x00F95F40(+0x50 list, h, -1, 0)`
/// (`release`); `+0xC0` only with `+0xC4`.
pub fn release_debug_lines(on: bool, recs: &[DebugLines], mut release: impl FnMut(u32)) {
    if !on {
        return;
    }
    for r in recs {
        if r.b0 != 0 {
            release(r.b0);
        }
        if r.b4 != 0 {
            release(r.b4);
        }
        if r.c0 != 0 && r.c4 != 0 {
            release(r.c0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spheres_lerp_between_bones() {
        let id = |t: f32| -> Rows { [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [t, 0.0, 0.0, 1.0]] };
        let mut ats = [ClothAt { bones: [1, 2], weight: 0.25, radius: 2.0, ..Default::default() }];
        let mut owner = Some(1);
        assert!(update_spheres(&mut ats, &mut owner, false, 0.5, |b| Some(id(if b == 1 { 4.0 } else { 0.0 }))));
        assert_eq!(ats[0].sphere.centre[0], 1.0);
        assert_eq!(ats[0].sphere.radius, 1.0);
        assert!(!update_spheres(&mut ats, &mut owner, true, 0.5, |_| None));
        assert_eq!(owner, None);
    }
}
