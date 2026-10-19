//! Hit-shape body creation from a model's collision descriptors
//! (0x009FDB60, 0x009FDD80, "Engine: Physics wrappers").
#![allow(dead_code)]

/// Which body a hit-shape is attached to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitBone {
    Object,
    Bone(usize),
    /// Out-of-range bone index: the exe passes null.
    None,
}

/// One hit-shape descriptor (shorts: [0] bone, [1] material, [2] first
/// entry, [3] entry count; byte [4] enabled).
pub struct HitShapeDesc {
    pub bone: i16,
    pub material: i16,
    pub first: usize,
    pub count: usize,
    pub enabled: u8,
}

/// The mesh creation request (verts, first, count / 3 triangles, material).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HitMeshRequest {
    pub entry: usize,
    pub bone: HitBone,
    pub filter: u32,
    pub triangles: usize,
    pub material: i16,
}

/// Original: 0x009FDB60. `entry_kinds` are the +0x54 kind bytes of the 0x60
/// stride entries; `has_some` is model+0xCC > 0; `group` is 0x009F8B60().
/// (The 0x009F8CE0 call for objects other than 0x2020C is left to the caller.)
pub fn build_hit_shapes(desc: &HitShapeDesc, entry_kinds: &[u8], has_some: bool, bone_count: usize, group: u32) -> Vec<HitMeshRequest> {
    let mut out = Vec::new();
    if desc.enabled == 0 {
        return out;
    }
    let bone = if desc.bone == -1 {
        HitBone::Object
    } else if (desc.bone as usize) < bone_count && desc.bone >= 0 {
        HitBone::Bone(desc.bone as usize)
    } else {
        HitBone::None
    };
    for i in 0..desc.count {
        let e = desc.first + i;
        let create = match entry_kinds.get(e).copied() {
            Some(0) => true,
            Some(2) => has_some,
            Some(3) => !has_some,
            _ => false,
        };
        if create {
            out.push(HitMeshRequest { entry: e, bone, filter: (group << 16) | 0xB, triangles: desc.count / 3, material: desc.material });
        }
    }
    out
}

/// Original: 0x009FDD80 (build all hit shapes; None when the model is null).
pub fn build_all(descs: Option<&[HitShapeDesc]>, entry_kinds: &[u8], has_some: bool, bone_count: usize, group: u32) -> Option<Vec<HitMeshRequest>> {
    let descs = descs?;
    Some(descs.iter().flat_map(|d| build_hit_shapes(d, entry_kinds, has_some, bone_count, group)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_filter_on_has_some() {
        let d = HitShapeDesc { bone: 1, material: 2, first: 0, count: 3, enabled: 1 };
        let kinds = [0, 2, 3];
        let a = build_hit_shapes(&d, &kinds, true, 2, 5);
        assert_eq!(a.iter().map(|r| r.entry).collect::<Vec<_>>(), vec![0, 1]);
        assert_eq!(a[0].filter, (5 << 16) | 0xB);
        assert_eq!(a[0].bone, HitBone::Bone(1));
        let b = build_hit_shapes(&HitShapeDesc { bone: 9, ..d }, &kinds, false, 2, 5);
        assert_eq!(b.iter().map(|r| r.entry).collect::<Vec<_>>(), vec![0, 2]);
        assert_eq!(b[0].bone, HitBone::None);
        assert!(build_all(None, &kinds, false, 0, 0).is_none());
    }
}
