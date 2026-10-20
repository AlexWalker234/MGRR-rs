//! Blade engine model drawing helpers (`0x00A10xxx`..`0x00A19xxx`, `0x00AC9xxx`).
//!
//! Pure ports of the small decision functions that sit around the model draw
//! path: LOD choice, shadow-cascade masks, draw permission, bone dirty
//! propagation, batch alpha and mesh hide/show by name. Engine queries
//! (frustum tests, option flag lookups) come in as closures or plain inputs.

pub mod batches;
pub mod bounds;
pub mod helpers;
pub mod materials;
/// Level-of-detail table (`this` of `0x00A10850`): switch distances at +0x0..+0x8,
/// cull distance +0xC, cull scale +0x14, highest allowed level +0x1C.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LodTable {
    pub dist: [f32; 3],
    pub cull: f32,
    pub cull_scale: f32,
    pub max_level: i32,
}

/// Original: 0x00A10850 (LOD pick with 10 % hysteresis; -1 = culled).
/// `dist` is the camera distance, `fov` the vertical field of view, `size`
/// the projected size, `prev` the previous level (-1 for none) and
/// `no_cull` is bit 11 of the debug option word `DAT_01B7B39C`.
pub fn lod_pick(t: &LodTable, dist: f32, fov: f32, size: f32, prev: i32, no_cull: bool) -> i32 {
    let mut cull = t.cull;
    if 0.5235988 < fov && !no_cull && 0.0 < cull {
        if prev == -1 {
            cull *= t.cull_scale;
        }
        if cull < dist {
            return -1;
        }
    }
    let mut lvl = 2;
    for (i, d) in t.dist.iter().enumerate() {
        if *d < size {
            lvl = i as i32;
            break;
        }
    }
    if prev != -1 {
        if prev - lvl == 1 {
            let d = t.dist[lvl as usize];
            if size < d * 0.1 + d {
                lvl = prev;
            }
        } else if lvl - prev == 1 {
            let d = t.dist[prev as usize];
            if d - d * 0.1 < size {
                lvl = prev;
            }
        }
    }
    lvl.min(t.max_level)
}

/// Original: 0x00A10ED0 (camera-occlusion probe box). Returns `(max, min)` corners.
/// `mode == 1` uses `p3` (the caller's position), otherwise `p5` (matrix row 3).
pub fn occlusion_box(mode: i32, p3: [f32; 4], p5: [f32; 4]) -> ([f32; 4], [f32; 4]) {
    let (p, h, up) = if mode == 1 { (p3, 0.35, 0.9) } else { (p5, 0.42, 0.45) };
    let w = p[3] + 1.0;
    (
        [h + p[0], p[1] + up, p[2] + h, w],
        [-h + p[0], p[1] - 0.85, p[2] - h, w],
    )
}

/// Original: 0x00A11250 (tail: alpha fade step, 0.05 per frame).
/// `cur` is `this[0]`, `min_alpha` is `this[1]`, `blocked` the occlusion query result.
pub fn fade_step(cur: f32, min_alpha: f32, blocked: bool) -> f32 {
    let target = if blocked { min_alpha } else { 1.0 };
    if target == cur {
        return cur;
    }
    let next = if cur <= target {
        let n = cur + 0.05;
        if n <= target { n } else { target }
    } else {
        let n = cur - 0.05;
        if target <= n { n } else { target }
    };
    if next < 0.0 {
        0.0
    } else if next > 1.0 {
        1.0
    } else {
        next
    }
}

/// Original: 0x00A13F90 (draw permission by object id class).
/// `id` is the word at +0x4B0, `opt` is `DAT_01BEA09C`, `q(n)` is `FUN_009CEF70(n)`.
pub fn draw_permission(id: u32, opt: u32, q: impl Fn(u32) -> u32) -> bool {
    let cls = id & 0xf0000;
    match cls {
        0x10000 => return (opt >> 30) & 1 == 0,
        0x20000 => return (opt >> 29) & 1 == 0,
        0x50000 => return (opt >> 27) & 1 == 0,
        _ => {}
    }
    if id.wrapping_sub(0x30000) < 0x100 {
        return q(0xb) == 0;
    }
    if id.wrapping_sub(0x30100) < 0xff00 {
        return q(2) == 0;
    }
    let u = if cls == 0xd0000 {
        opt & 0x80000
    } else if cls != 0xf0000 {
        return q(3) == 0;
    } else {
        q(0xd)
    };
    u == 0 && q(5) == 0 && q(3) == 0
}

/// Bone record fields used by the dirty-flag walk (flags +0xA2, parent +0xA8).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BoneFlags {
    pub flags: u16,
    pub parent: Option<usize>,
}

fn dirty_step(bones: &mut [BoneFlags], i: usize, update: &mut impl FnMut(&mut [BoneFlags], usize)) {
    let mut parent_done = match bones[i].parent {
        Some(p) => bones[p].flags & 0x20 != 0,
        None => false,
    };
    let f = bones[i].flags;
    if f & 0x20 != 0 {
        parent_done = false;
    }
    if f & 0x10 != 0 || parent_done {
        if f & 0x8004 == 0 {
            update(bones, i);
        }
        bones[i].flags |= 0x20;
    }
}

/// Original: 0x00A165B0 (propagate the "updated" bit 0x20 down the bone list).
/// `root` is the extra bone passed first, then the `n` bones in order;
/// `update` is the world-matrix rebuild `0x00A15310`.
pub fn propagate_dirty(
    bones: &mut [BoneFlags],
    root: usize,
    n: usize,
    mut update: impl FnMut(&mut [BoneFlags], usize),
) {
    dirty_step(bones, root, &mut update);
    for i in 0..n {
        dirty_step(bones, i, &mut update);
    }
}

/// Inputs of the shadow-cascade mask (`0x00A10AE0`).
pub struct CascadeIn {
    /// `DAT_01B7B39C`.
    pub opt: u32,
    /// Model flag word +0x364.
    pub flags: u32,
    /// Model LOD level +0x198.
    pub lod: i32,
    /// Cascade state byte +3 (signed, -1 = none).
    pub last_level: i8,
    pub center: [f32; 3],
    /// Extent vector +0x140..+0x148.
    pub extent: [f32; 3],
    pub cam: [f32; 3],
}

fn len3(v: [f32; 3]) -> f32 {
    (v[2] * v[2] + v[0] * v[0] + v[1] * v[1]).sqrt()
}

/// Original: 0x00A10AE0 (shadow-cascade visibility mask, byte +2 of the cascade state).
/// `in_cascade(i)` is the per-cascade frustum test (`0x00DE5650` or `0x00DE57B0`).
pub fn cascade_mask(c: &CascadeIn, count: i32, mut in_cascade: impl FnMut(i32) -> bool) -> u8 {
    let off = c.opt & 0x2000_0000 != 0 || c.opt & 0x10000 != 0;
    if c.flags & 2 == 0 || off {
        return 0;
    }
    let mut mask = 0xffu8;
    if c.last_level == -1 || c.lod <= c.last_level as i32 {
        let r = len3(c.extent);
        let d = len3([c.center[0] - c.cam[0], c.center[1] - c.cam[1], c.center[2] - c.cam[2]]);
        if (r > 1.0 || d <= 40.0) && (r > 10.0 || d <= 120.0) {
            for i in 0..count {
                if in_cascade(i) {
                    mask &= !((1u32 << (i as u32 & 31)) | 0x80) as u8;
                }
            }
        }
    }
    mask
}

/// Original: 0x00A10A00 (shadow-caster visibility pair: `[0]` = outside frustum,
/// `[1]` = farther than 40). `inside` is the frustum test (`0x00DE5710` / `0x00DE58E0`).
pub fn caster_visibility(
    out: &mut [u8; 2],
    flags: u32,
    opt: u32,
    center: [f32; 3],
    cam: [f32; 3],
    inside: bool,
) {
    if flags & 2 != 0 && (opt >> 29) & 1 == 0 {
        out[0] = (!inside) as u8;
        if out[0] == 0 {
            let d = len3([center[0] - cam[0], center[1] - cam[1], center[2] - cam[2]]);
            out[1] = (d >= 40.0) as u8;
        }
    } else {
        *out = [0, 0];
    }
}

/// Original: 0x00A11BE0 and 0x00A13340 (set every batch's alpha at +0x504:
/// 1.0 when shown, 0.0 when `hide`). `None` slots (null batch pointers) are skipped.
pub fn set_batch_alpha(slots: &mut [Option<&mut f32>], hide: bool) {
    let v = if hide { 0.0 } else { 1.0 };
    for s in slots.iter_mut().flatten() {
        **s = v;
    }
}

/// Which model's bone table a lookup resolves in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoneRef {
    /// The owner model itself (parent model if set, else this one).
    Owner,
    /// Bone index in the owner's table (record size 0xB0).
    Bone(usize),
    /// Null.
    None,
}

/// Original: 0x00A12290 (bone by id). `owner_bones` = bone count (+0x358) of the
/// owner (parent at +0x360 if set), `has_map` = word +0x330 non-null, and
/// `map(id)` is `FUN_00A06DE0`.
pub fn bone_by_id(id: i32, owner_bones: i16, has_map: bool, map: impl Fn(i32) -> i32) -> BoneRef {
    if id < 0 || (owner_bones == 0 && id == 0) {
        return BoneRef::Owner;
    }
    let idx = if has_map { map(id) } else { 0xfff };
    if idx >= 0 && idx < owner_bones as i32 {
        BoneRef::Bone(idx as usize)
    } else {
        BoneRef::None
    }
}

/// Original: 0x00A12750 (shadow draw-record sizing). `c4`, `c_c`, `c14`, `c1c`
/// are the words at +0x4, +0xC, +0x14 and +0x1C of the shadow mesh table.
/// Returns `(total records, has_shadow_meshes flag)`; `None` when there is
/// nothing to allocate. Records are 0x44 bytes and start with +0x34 = -1.
pub fn shadow_record_plan(c4: i32, c_c: i32, c14: i32, c1c: i32) -> Option<(u32, bool)> {
    let n = c4.max(0).max(c_c).max(c14);
    if n > 0 || c1c > 0 {
        Some(((n + c1c) as u32, c1c > 0))
    } else {
        None
    }
}

/// Original: 0x00A14650 (rebuild the draw-record free list: each 0x1F0-byte
/// record's link at +0x1E0 points to the previously pushed one). Returns
/// `(head, links, count)`.
pub fn build_free_list(n: usize) -> (Option<usize>, Vec<Option<usize>>, usize) {
    let mut links = vec![None; n];
    let mut head = None;
    for (i, l) in links.iter_mut().enumerate() {
        *l = head;
        head = Some(i);
    }
    (head, links, n)
}

fn strstr(h: &[u8], p: &[u8]) -> bool {
    p.is_empty() || h.windows(p.len()).any(|w| w == p)
}

/// Mesh hidden bit (`+0x38` bit 0).
pub const MESH_HIDDEN: u32 = 1;

/// One mesh (0x70-byte record): its name (+0x60 -> +0x40, NUL-terminated C
/// string without the NUL) and flag word (+0x38).
#[derive(Debug, Clone, Default)]
pub struct MeshRef {
    pub name: Option<Vec<u8>>,
    pub flags: u32,
}

/// Original: 0x00AC9210 (hide meshes whose name equals `name` exactly, strcmp).
pub fn hide_meshes_named(meshes: &mut [MeshRef], name: &[u8]) {
    for m in meshes.iter_mut() {
        if m.name.as_deref() == Some(name) {
            m.flags |= MESH_HIDDEN;
        }
    }
}

/// Original: 0x00AC9300 (show meshes whose name equals `name` exactly).
pub fn show_meshes_named(meshes: &mut [MeshRef], name: &[u8]) {
    for m in meshes.iter_mut() {
        if m.name.as_deref() == Some(name) {
            m.flags &= !MESH_HIDDEN;
        }
    }
}

/// Original: 0x00AC9420 (hide meshes whose name contains `pat`, `strstr`).
pub fn hide_meshes_containing(meshes: &mut [MeshRef], pat: &[u8]) {
    for m in meshes.iter_mut() {
        if m.name.as_deref().map_or(false, |n| strstr(n, pat)) {
            m.flags |= MESH_HIDDEN;
        }
    }
}

/// Original: 0x00AC94E0 (show meshes whose name contains `pat`).
pub fn show_meshes_containing(meshes: &mut [MeshRef], pat: &[u8]) {
    for m in meshes.iter_mut() {
        if m.name.as_deref().map_or(false, |n| strstr(n, pat)) {
            m.flags &= !MESH_HIDDEN;
        }
    }
}

/// Original: 0x00AC95A0 (`hide != 0` -> hide, else show, by substring).
pub fn set_meshes_hidden_containing(meshes: &mut [MeshRef], hide: bool, pat: &[u8]) {
    if hide {
        hide_meshes_containing(meshes, pat)
    } else {
        show_meshes_containing(meshes, pat)
    }
}

/// Original: 0x00A15BC0 (first part: palette double-buffer flip, bytes +0x8E/+0x8F).
pub fn palette_flip(idx: &mut u8, age: &mut u8) {
    *idx = idx.wrapping_sub(1) & 1;
    if *age < 2 {
        *age += 1;
    }
}

/// Original: 0x00A15BC0 (palette frame update). Flips the double buffer
/// ([`palette_flip`]); with matrices present (+0x8A) runs `0x00A15760` on
/// +0x80 and then `0x00A0C1A0` (`rebuild`). The source matrix is entry
/// `bone` (+0x8C) of the 0xB0-byte bone array when in range, else `fallback`;
/// its matrix (+0x10) is stored transposed into slot +0x8E.
pub fn palette_update(
    slots: &mut [[f32; 16]; 2],
    idx: &mut u8,
    age: &mut u8,
    n_mats: i16,
    bone: i16,
    bones: &[[f32; 16]],
    fallback: &[f32; 16],
    rebuild: impl FnOnce(),
) {
    palette_flip(idx, age);
    if n_mats != 0 {
        rebuild();
    }
    let src = if bone >= 0 && (bone as usize) < bones.len() { &bones[bone as usize] } else { fallback };
    let dst = &mut slots[*idx as usize];
    for r in 0..4 {
        for c in 0..4 {
            dst[r * 4 + c] = src[c * 4 + r];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab() -> LodTable {
        LodTable { dist: [50.0, 20.0, 5.0], cull: 100.0, cull_scale: 2.0, max_level: 2 }
    }

    #[test]
    fn palette_update_transposes_into_flipped_slot() {
        let mut slots = [[0.0; 16]; 2];
        let (mut idx, mut age) = (0u8, 0u8);
        let mut m = [0.0f32; 16];
        m[1] = 5.0;
        let mut ran = false;
        palette_update(&mut slots, &mut idx, &mut age, 1, 3, &[], &m, || ran = true);
        assert!(ran);
        assert_eq!((idx, age), (1, 1));
        assert_eq!(slots[1][4], 5.0);
    }

    #[test]
    fn lod_levels_and_hysteresis() {
        let t = tab();
        assert_eq!(lod_pick(&t, 10.0, 0.4, 60.0, -1, false), 0);
        assert_eq!(lod_pick(&t, 10.0, 0.4, 30.0, -1, false), 1);
        assert_eq!(lod_pick(&t, 10.0, 0.4, 1.0, -1, false), 2);
        // previously coarser (1), now slightly into level 0: stay at 1 within 10 %
        assert_eq!(lod_pick(&t, 10.0, 0.4, 52.0, 1, false), 1);
        assert_eq!(lod_pick(&t, 10.0, 0.4, 56.0, 1, false), 0);
        // culled
        assert_eq!(lod_pick(&t, 250.0, 0.8, 60.0, -1, false), -1);
        assert_eq!(lod_pick(&t, 150.0, 0.8, 60.0, -1, false), 0);
        assert_eq!(lod_pick(&t, 250.0, 0.8, 60.0, -1, true), 0);
    }

    #[test]
    fn fade_moves_by_005() {
        assert!((fade_step(1.0, 0.3, true) - 0.95).abs() < 1e-6);
        assert!((fade_step(0.32, 0.3, true) - 0.3).abs() < 1e-6);
        assert!((fade_step(0.5, 0.3, false) - 0.55).abs() < 1e-6);
        assert_eq!(fade_step(1.0, 0.3, false), 1.0);
    }

    #[test]
    fn permission_classes() {
        let q = |_n: u32| 0;
        assert!(draw_permission(0x10000, 0, q));
        assert!(!draw_permission(0x10000, 1 << 30, q));
        assert!(draw_permission(0x30010, 0, q));
        assert!(!draw_permission(0x30010, 0, |n| (n == 0xb) as u32));
        assert!(draw_permission(0x70000, 0, q));
        assert!(!draw_permission(0x70000, 0, |n| (n == 3) as u32));
    }

    #[test]
    fn dirty_walk_marks_children() {
        let mut b = vec![
            BoneFlags { flags: 0x10, parent: None },
            BoneFlags { flags: 0, parent: Some(0) },
            BoneFlags { flags: 0, parent: Some(1) },
            BoneFlags { flags: 0, parent: None },
        ];
        let mut upd = vec![];
        propagate_dirty(&mut b, 3, 3, |_, i| upd.push(i));
        assert_eq!(upd, vec![0, 1, 2]);
        assert!(b[..3].iter().all(|x| x.flags & 0x20 != 0));
    }

    #[test]
    fn cascade_and_bone_lookup() {
        let c = CascadeIn {
            opt: 0,
            flags: 2,
            lod: 0,
            last_level: -1,
            center: [0.0; 3],
            extent: [2.0, 0.0, 0.0],
            cam: [10.0, 0.0, 0.0],
        };
        assert_eq!(cascade_mask(&c, 3, |i| i == 1), 0xff & !0x82);
        let off = CascadeIn { flags: 0, ..c };
        assert_eq!(cascade_mask(&off, 3, |_| true), 0);
        assert_eq!(bone_by_id(-1, 5, true, |_| 0), BoneRef::Owner);
        assert_eq!(bone_by_id(2, 5, true, |i| i + 1), BoneRef::Bone(3));
        assert_eq!(bone_by_id(2, 5, false, |i| i), BoneRef::None);
    }

    #[test]
    fn meshes_and_misc() {
        let mut m = vec![
            MeshRef { name: Some(b"head".to_vec()), flags: 0 },
            MeshRef { name: Some(b"head_hair".to_vec()), flags: 0 },
            MeshRef { name: None, flags: 0 },
        ];
        hide_meshes_named(&mut m, b"head");
        assert_eq!((m[0].flags, m[1].flags), (1, 0));
        hide_meshes_containing(&mut m, b"hair");
        assert_eq!(m[1].flags, 1);
        show_meshes_containing(&mut m, b"head");
        assert!(m.iter().all(|x| x.flags == 0));
        assert_eq!(shadow_record_plan(-1, 2, 3, 4), Some((7, true)));
        assert_eq!(shadow_record_plan(-1, 0, 0, 0), None);
        let (h, l, n) = build_free_list(3);
        assert_eq!((h, l[2], l[0], n), (Some(2), Some(1), None, 3));
        let (mut i, mut a) = (0u8, 0u8);
        palette_flip(&mut i, &mut a);
        assert_eq!((i, a), (1, 1));
        let mut x = 5.0;
        set_batch_alpha(&mut [Some(&mut x), None], false);
        assert_eq!(x, 1.0);
        let (mx, mn) = occlusion_box(1, [1.0, 2.0, 3.0, 0.0], [0.0; 4]);
        assert!((mx[1] - 2.9).abs() < 1e-6 && (mn[1] - 1.15).abs() < 1e-6);
    }
}
