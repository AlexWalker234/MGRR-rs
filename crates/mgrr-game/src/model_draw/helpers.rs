//! Blade engine model drawing helpers, second batch (`0x00A10920`..`0x00A19A90`).
//!
//! Ports of the model / mesh / batch bookkeeping around the draw path: LOD
//! update, shader-constant uploads, batch and mesh setup and teardown, bone
//! world-matrix rebuilds, the draw-record red-black tree and the shared
//! draw-cache list. Pointers become arena indices or opaque `u32` handles;
//! engine and GPU callees come in as closures or small traits whose methods
//! are named after the callee address.

use super::{lod_pick, LodTable};
use crate::camera_core::{mul, transform_normal, Mat, IDENTITY};
use crate::engine_math::{euler_to_quat, scale_matrix};
use bevy::prelude::Vec3;

/// `D3DXMatrixRotationQuaternion` for a quaternion (x, y, z, w).
pub fn rotation_quaternion(q: [f32; 4]) -> Mat {
    let [x, y, z, w] = q;
    let mut m = IDENTITY;
    m[0] = 1.0 - 2.0 * (y * y + z * z);
    m[1] = 2.0 * (x * y + z * w);
    m[2] = 2.0 * (x * z - y * w);
    m[4] = 2.0 * (x * y - z * w);
    m[5] = 1.0 - 2.0 * (x * x + z * z);
    m[6] = 2.0 * (y * z + x * w);
    m[8] = 2.0 * (x * z + y * w);
    m[9] = 2.0 * (y * z - x * w);
    m[10] = 1.0 - 2.0 * (x * x + y * y);
    m
}

// ---------------------------------------------------------------------------
// LOD context (model +0x130)
// ---------------------------------------------------------------------------

/// LOD context at model +0x130: the [`LodTable`] fields, projected size +0x10,
/// current level +0x18 and the enable word +0x20.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LodCtx {
    pub table: LodTable,
    pub size: f32,
    pub lod: i32,
    pub enable: bool,
}

/// Original: 0x00A10920 (LOD update). `sphere` is the bounding record
/// (centre xyz at 0..2, half extents at 4..6), `cam` the camera position
/// (+0x1B0), `attach_lod` the level of the model this one is attached to
/// (`param_4 + 0x198`, `None` when `param_4` is null).
/// `tan_term` is the `fptan` result whose operand Ghidra lost (the camera
/// half-FOV term); `no_cull` is bit 11 of `DAT_01B7B39C` as in [`lod_pick`].
pub fn lod_update(ctx: &mut LodCtx, sphere: &[f32; 7], cam: Vec3, attach_lod: Option<i32>, tan_term: f32, no_cull: bool) {
    if let Some(l) = attach_lod {
        ctx.lod = l.min(ctx.table.max_level);
        return;
    }
    let d = Vec3::new(sphere[0] - cam.x, sphere[1] - cam.y, sphere[2] - cam.z).length();
    let ext = (sphere[6] * sphere[6] + sphere[4] * sphere[4] + sphere[5] * sphere[5]).sqrt();
    let size = ext / (tan_term * d) * 100.0;
    ctx.size = size;
    if ctx.enable {
        ctx.lod = lod_pick(&ctx.table, d, 0.872, size, ctx.lod, no_cull);
    }
}

/// Original: 0x00A11350 (apply an effect-record pair by id). `lookup` is
/// `FUN_00A0C240` (returns the two words it writes), `f91fc0` / `f92020`
/// take one word each. The exe's `(id & 0xffff) != 0xffffffff` guard is
/// always true, so only the lookup gates the calls.
pub fn apply_record_pair(
    id: u32,
    second: bool,
    lookup: impl FnOnce(u32) -> Option<(u32, u32)>,
    mut f91fc0: impl FnMut(u32),
    mut f92020: impl FnMut(u32),
) {
    if let Some((a, b)) = lookup(id) {
        f91fc0(a);
        if second {
            f92020(b);
        }
    }
}

// ---------------------------------------------------------------------------
// Shader constants
// ---------------------------------------------------------------------------

/// Vertex / pixel shader constant cache (`FUN_00F994A0` / `FUN_00F995E0` for
/// VS, `FUN_00F99540` / `FUN_00F99620` for PS). `*_same` returns true when
/// the cached registers already hold `v` (then nothing is uploaded).
pub trait ShaderConsts {
    fn vs_same(&mut self, reg: u32, v: &[f32]) -> bool;
    fn vs_set(&mut self, reg: u32, v: &[f32]);
    fn ps_same(&mut self, reg: u32, v: &[f32]) -> bool;
    fn ps_set(&mut self, reg: u32, v: &[f32]);
}

fn vs_upload(sc: &mut impl ShaderConsts, reg: u32, v: &[f32]) {
    if !sc.vs_same(reg, v) {
        sc.vs_set(reg, v);
    }
}

fn ps_upload(sc: &mut impl ShaderConsts, reg: u32, v: &[f32]) {
    if !sc.ps_same(reg, v) {
        sc.ps_set(reg, v);
    }
}

/// Original: 0x00A113F0 (upload `mats[sel] * DAT_01F6C830` to VS c24..c27).
/// The multiply order follows the push order of `D3DXMatrixMultiply`.
pub fn upload_view_proj(sc: &mut impl ShaderConsts, sel_mat: &Mat, view_proj: &Mat) {
    let m = mul(sel_mat, view_proj);
    vs_upload(sc, 0x18, &m);
}

/// Original: 0x00A11460 (upload `mats[sel] * DAT_01F6C7F0` to VS c20..c23).
pub fn upload_view(sc: &mut impl ShaderConsts, sel_mat: &Mat, view: &Mat) {
    let m = mul(sel_mat, view);
    vs_upload(sc, 0x14, &m);
}

/// Original: 0x00A114D0 (upload the selected world matrix by `bits`: 4 = world
/// to VS c16, 2 = [`upload_view`], 1 = [`upload_view_proj`]). `sel_mat` is
/// the matrix at `this + byte(this+0x8E) * 0x40`.
pub fn upload_matrices(sc: &mut impl ShaderConsts, sel_mat: &Mat, bits: u8, view: &Mat, view_proj: &Mat) {
    if bits & 4 != 0 {
        vs_upload(sc, 0x10, sel_mat);
    }
    if bits & 2 != 0 {
        upload_view(sc, sel_mat, view);
    }
    if bits & 1 != 0 {
        upload_view_proj(sc, sel_mat, view_proj);
    }
}

/// Light tables read by `0x00A11540`: direction `DAT_01B85D00` and colour
/// `DAT_01B85D80`, 0x10 bytes per light id.
pub struct LightTables<'a> {
    pub dir: &'a [[f32; 4]],
    pub color: &'a [[f32; 4]],
}

/// Original: 0x00A11540 (upload the model's light id constants, then reset
/// the draw state). `id` = `rec[0]->+0xB0->+200`, `cache` is
/// `DAT_01BDFCE8`, `ps_path` is `DAT_01BE5550 != 0`. `tail` runs the common
/// end: `FUN_00F9D8F0(0)`, `FUN_00F9D720(0)`, `FUN_00A07EB0(rec[5])` and
/// `DAT_01EE5424 = 0`.
pub fn upload_light(
    sc: &mut impl ShaderConsts,
    id: i32,
    cache: &mut i32,
    ps_path: bool,
    lights: &LightTables,
    tail: impl FnOnce(),
) {
    if *cache == id {
        if id < 0 {
            let z = [0.0f32; 4];
            vs_upload(sc, 0xBD, &z);
            ps_upload(sc, 0xBD, &z);
            ps_upload(sc, 0xBE, &z);
        }
    } else {
        let mut a = [0.0f32; 4];
        let mut b = [0.0f32; 4];
        if id >= 0 {
            let d = lights.dir[id as usize];
            a = [d[0], d[1], d[2], 1.0];
            b = lights.color[id as usize];
        }
        *cache = id;
        if !ps_path {
            vs_upload(sc, 0xC3, &a);
            vs_upload(sc, 199, &b);
        } else {
            vs_upload(sc, 0xBD, &a);
            ps_upload(sc, 0xBD, &a);
            ps_upload(sc, 0xBE, &b);
        }
    }
    tail();
}

// ---------------------------------------------------------------------------
// Batch (0x560 bytes) setup / teardown
// ---------------------------------------------------------------------------

/// Batch fields touched by `0x00A118E0` / `0x00A11970`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Batch {
    /// +0x4FC texture slot array (handles at +4 of each 8-byte entry), count +0x500.
    pub tex_slots: Option<Vec<u32>>,
    pub b44c: u32,
    pub w4f8: u32,
    /// +0x4F4 owned buffer.
    pub buf4f4: Option<Vec<u8>>,
    /// +0x490 source record handle.
    pub src: u32,
    /// +0x520 batch index.
    pub index: i32,
    pub w440: u32,
    pub w444: u32,
    /// +0x51C flag word.
    pub flags: u32,
    /// +0x518.
    pub w518: u32,
    /// +0x470 shader handle.
    pub shader: u32,
}

/// Original: 0x00A118E0 (batch release). `fa3700` releases one texture slot
/// handle; `a07fa0` is the base reset `FUN_00A07FA0`.
pub fn batch_release(b: &mut Batch, mut fa3700: impl FnMut(u32), a07fa0: impl FnOnce(&mut Batch)) {
    if let Some(slots) = b.tex_slots.take() {
        for h in slots {
            fa3700(h);
        }
    }
    b.b44c = 0;
    b.w4f8 = 0;
    b.buf4f4 = None;
    a07fa0(b);
}

/// Batch table entry (0x24 bytes, built by `0x00A14B80`, reset by `0x00A14990`).
/// `w0..wc` are resolved pointers (0 = null), `w10..w18` sign-extended shorts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BatchSrc {
    /// Arena handle of this entry (what +0x490 of the batch points to).
    pub handle: u32,
    pub w0: u32,
    pub w4: u32,
    pub w8: u32,
    pub wc: u32,
    pub w10: i32,
    pub w14: i32,
    pub w18: i32,
    /// u16 +0x1C shader / vertex-format id.
    pub kind: u16,
    /// u16 +0x1E (the low byte holds the batch flags read by `0x00A11970`).
    pub w1e: u16,
}

impl Default for BatchSrc {
    fn default() -> Self {
        let mut b = BatchSrc { handle: 0, w0: 0, w4: 0, w8: 0, wc: 0, w10: 0, w14: 0, w18: 0, kind: 0, w1e: 0 };
        batch_src_reset(&mut b);
        b
    }
}

/// Original: 0x00A14990 (batch table entry destructor, scalar and vector
/// forms; both leave the same field values). See [`batch_src_delete`] for
/// the free bits.
pub fn batch_src_reset(b: &mut BatchSrc) {
    b.w0 = 0;
    b.w4 = 0;
    b.w8 = 0;
    b.wc = 0;
    b.w10 = 0;
    b.w14 = 0;
    b.w18 = 0;
    b.kind = 0xffff;
    b.w1e = 0;
}

/// Vector form of [`batch_src_reset`] (`0x00A14990` with bit 2): resets every
/// entry, last first.
pub fn batch_src_delete(arr: &mut [BatchSrc], bits: u8) -> bool {
    if bits & 2 != 0 {
        for b in arr.iter_mut().rev() {
            batch_src_reset(b);
        }
    } else if let Some(b) = arr.first_mut() {
        batch_src_reset(b);
    }
    bits & 1 != 0
}

/// Engine callees of `0x00A11970`.
pub trait BatchEngine {
    /// `FUN_00FAB380(kind)`: shader lookup, 0 = none.
    fn fab380(&mut self, kind: u16) -> u32;
    /// `FUN_00A08100(wmb, src, alloc)`.
    fn a08100(&mut self, b: &mut Batch, src: &BatchSrc) -> bool;
    /// `FUN_00A082C0(shader, alloc)`.
    fn a082c0(&mut self, b: &mut Batch, shader: u32) -> bool;
    fn a084c0(&mut self, b: &mut Batch, shader: u32);
    fn a085e0(&mut self, b: &mut Batch);
    fn a08ae0(&mut self, b: &mut Batch, v: u32);
    fn fa3700(&mut self, h: u32);
    fn a07fa0(&mut self, b: &mut Batch);
}

/// Original: 0x00A11970 (batch init from a WMB batch record). `wmb_flags_1c`
/// = byte `(wmb+0xF8)->+0x1C`, `wmb_cc` = int `wmb+0xCC`.
pub fn batch_init(b: &mut Batch, e: &mut impl BatchEngine, src: &BatchSrc, index: i32, wmb_flags_1c: u8, wmb_cc: i32) -> bool {
    release_with(b, e);
    let r = e.fab380(src.kind);
    if r != 0 && e.a08100(b, src) && e.a082c0(b, r) {
        b.src = src.handle;
        b.index = index;
        b.w440 = src.w8;
        b.w444 = src.wc;
        if src.kind > 2 {
            b.flags |= 0x10;
        }
        if wmb_flags_1c & 0x30 != 0 {
            b.flags |= 1;
        }
        if src.w1e & 2 != 0 {
            b.flags |= 0x2000;
        }
        if src.w1e & 1 != 0 {
            b.flags |= 0x1000;
        }
        if wmb_cc > 0 && b.flags & 0x4000 != 0 {
            b.flags |= 0x1000;
        }
        b.flags |= 0x8000;
        b.w518 = (!(b.flags >> 11) & 2) | 1;
        b.shader = r;
        e.a084c0(b, r);
        e.a085e0(b);
        e.a08ae0(b, 1);
        b.flags |= 0x20;
        return true;
    }
    release_with(b, e);
    false
}

fn release_with(b: &mut Batch, e: &mut impl BatchEngine) {
    if let Some(slots) = b.tex_slots.take() {
        for h in slots {
            e.fa3700(h);
        }
    }
    b.b44c = 0;
    b.w4f8 = 0;
    b.buf4f4 = None;
    e.a07fa0(b);
}

/// Original: 0x00A11D20 (allocate the model's batch array, 0x560 bytes each,
/// from `wmb+0x50` records at `wmb+0x4C` stride 0x24). `alloc(n)` is the
/// `FUN_00DD3580` success test; `init(i)` is [`batch_init`] for record `i`.
/// Returns the array (each element reset by `FUN_00A07FA0` in the exe, here
/// `Batch::default()`) and the success flag.
pub fn batches_alloc(n: i32, alloc: impl FnOnce(usize) -> bool, mut init: impl FnMut(&mut Batch, usize) -> bool) -> (Option<Vec<Batch>>, bool) {
    if n < 1 {
        return (None, true);
    }
    if !alloc(n as usize * 0x560 + 0x10) {
        return (None, false);
    }
    let mut v = vec![Batch::default(); n as usize];
    let count = n as i16;
    for i in 0..count.max(0) as usize {
        if !init(&mut v[i], i) {
            return (Some(v), false);
        }
    }
    (Some(v), true)
}

// ---------------------------------------------------------------------------
// Mesh (0x70 bytes)
// ---------------------------------------------------------------------------

/// cMesh fields reset by `0x00A11B90` / built by `0x00A11E20`.
#[derive(Debug, Clone, PartialEq)]
pub struct Mesh {
    /// dw 4..=0xB: tint (two RGBA colours), 1.0 when reset.
    pub tint: [f32; 8],
    /// dw 0xC owned batch index list, dw 0xD its count.
    pub batches: Option<Vec<u32>>,
    pub n_batches: u32,
    /// dw 0xE (+0x38) flag word.
    pub flags: u32,
    /// dw 0x18 (+0x60) header handle.
    pub header: u32,
    /// dw 0x19 (+0x64) bone.
    pub bone: u32,
    pub w68: u32,
    pub w6c: u32,
}

impl Default for Mesh {
    fn default() -> Self {
        Mesh { tint: [1.0; 8], batches: None, n_batches: 0, flags: 0, header: 0, bone: 0, w68: 0, w6c: 0 }
    }
}

/// Original: 0x00A11B90 (cMeshBase reset: free the batch list, tint = 1, clear links).
pub fn mesh_reset(m: &mut Mesh) {
    m.batches = None;
    m.tint = [1.0; 8];
    m.header = 0;
    m.flags = 0;
    m.n_batches = 0;
    m.w68 = 0;
    m.w6c = 0;
    m.bone = 0;
}

/// Original: 0x00A158B0 (cMeshBase scalar deleting destructor). Returns true
/// when bit 1 asks for the object itself to be freed.
pub fn mesh_delete(m: &mut Mesh, bits: u8) -> bool {
    mesh_reset(m);
    bits & 1 != 0
}

/// Original: 0x00A11F50 (cMesh vector deleting destructor). Bit 2 resets
/// every element of the array; otherwise only `arr[0]`. Returns true when
/// bit 1 asks for the block to be freed.
pub fn mesh_array_delete(arr: &mut [Mesh], bits: u8) -> bool {
    if bits & 2 == 0 {
        if let Some(m) = arr.first_mut() {
            mesh_reset(m);
        }
        return bits & 1 != 0;
    }
    for m in arr.iter_mut().rev() {
        mesh_reset(m);
    }
    bits & 1 != 0
}

/// Original: 0x00A11E20 (allocate the model's mesh array from `wmb+0x68`
/// records at `wmb+100`, stride 0x50). `init(i)` is `FUN_00A08F70(record,
/// batches, alloc)`. On success the caller stores `wmb+100` at +0x36C.
pub fn meshes_alloc(n: i32, alloc: impl FnOnce(usize) -> bool, mut init: impl FnMut(&mut Mesh, usize) -> bool) -> (Option<Vec<Mesh>>, bool) {
    if n < 1 {
        return (None, true);
    }
    if !alloc(n as usize * 0x70 + 0x10) {
        return (None, false);
    }
    let mut v = vec![Mesh::default(); n as usize];
    for i in 0..n as usize {
        if !init(&mut v[i], i) {
            return (Some(v), false);
        }
    }
    (Some(v), true)
}

// ---------------------------------------------------------------------------
// Model links (parent +0x360, attach +0x334, attach id +0x368)
// ---------------------------------------------------------------------------

/// Where `0x00A11C60` attached the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attach {
    /// The owner model (parent or self).
    Owner,
    /// Bone index in the owner's (or its parent's) table.
    Bone(usize),
}

/// Original: 0x00A11C60 (attach to bone id). `owner_has_wmb` = owner +0x330
/// set, `owner_bones` = bone count of the owner's parent-or-self, `map` =
/// `FUN_00A06DE0`, `warn(id)` = `FUN_00DD5650(&DAT_0165C8A8, id)`, `a07ac0`
/// gets the attach target and resolved index. Returns `(attach, ok)`; the
/// caller stores `id` at +0x368.
pub fn attach_to_bone(
    id: i32,
    owner_has_wmb: bool,
    owner_bones: i16,
    map: impl Fn(i32) -> i32,
    warn: impl FnOnce(i32),
    a07ac0: impl FnOnce(Attach, i32),
) -> (Attach, bool) {
    let idx = if owner_has_wmb { map(id) } else { 0xfff };
    let mut ok = true;
    let at = if idx >= 0 && idx < owner_bones as i32 {
        Attach::Bone(idx as usize)
    } else {
        if id != -1 {
            warn(id);
            ok = false;
        }
        Attach::Owner
    };
    a07ac0(at, idx);
    (at, ok)
}

/// Original: 0x00A12010 (copy the root matrices from another model).
/// `self_root` / `other_root` are the parent-or-self models; the call fails
/// when their bone counts differ. On success the caller copies 0x40 bytes at
/// +0xB0 and +0xF0, `a074d0(None, true)` for the other model, then
/// `a074d0(Some(i), false)` for each of this model's bones (`None` past the
/// other's count) and sets flag 0x10000.
pub fn copy_root_plan(self_bones: i16, other_bones: i16, this_count: i16, other_count: i16, mut a074d0: impl FnMut(Option<usize>, bool)) -> bool {
    if self_bones != other_bones {
        return false;
    }
    a074d0(None, true);
    for i in 0..this_count.max(0) as i32 {
        let b = if i < other_count as i32 { Some(i as usize) } else { None };
        a074d0(b, false);
    }
    true
}

/// Original: 0x00A12110 (set the parent model). Fails when the bone counts
/// of the two parent-or-self models differ. Returns the new +0x360 value
/// (the other model's parent when it has one, else the other model); the
/// caller then re-runs [`attach_to_bone`] with +0x368.
pub fn set_parent<H: Copy>(self_bones: i16, other_bones: i16, other: H, other_parent: Option<H>) -> Option<H> {
    if self_bones != other_bones {
        return None;
    }
    Some(other_parent.unwrap_or(other))
}

/// Original: 0x00A12210 (bone by id, owner = parent-or-self). Unlike
/// `0x00A12290` this keeps the `+0x330` test on `this`, not the owner.
pub fn bone_by_id_self_map(id: i32, owner_bones: i16, self_has_map: bool, map: impl Fn(i32) -> i32) -> super::BoneRef {
    use super::BoneRef;
    if id < 0 || (owner_bones == 0 && id == 0) {
        return BoneRef::Owner;
    }
    let idx = if self_has_map { map(id) } else { 0xfff };
    if idx >= 0 && idx < owner_bones as i32 {
        BoneRef::Bone(idx as usize)
    } else {
        BoneRef::None
    }
}

/// Original: 0x00A12310 (thunk to `FUN_00A07870`).
pub fn thunk_a07870<R>(a07870: impl FnOnce() -> R) -> R {
    a07870()
}

// ---------------------------------------------------------------------------
// Model state copy / XML parameters
// ---------------------------------------------------------------------------

/// Model fields read and written by `0x00A12890`, `0x00A12B20`, `0x00A13040`
/// and `0x00A135C0`.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelParams {
    /// +0x364 flag word.
    pub flags: u32,
    /// +0x45C camera alpha.
    pub cam_alpha: f32,
    /// +0x460 camera alpha rate.
    pub cam_alpha_rate: f32,
    /// +0x340 anisotropic level.
    pub aniso: u32,
    /// +0x180..+0x18C DistRate0..2, LostDistRate.
    pub dist_rate: [f32; 4],
    /// byte +0x473 ShadowLOD.
    pub shadow_lod: u8,
    /// +0x43C HemisphereNo.
    pub hemisphere: i32,
    /// +0x374, 0x36 dwords.
    pub block374: [u32; 0x36],
    pub b44c: u8,
    pub b44d: u8,
    pub w338: u32,
    /// +0x450 timers (count +0x454).
    pub timers: Option<Vec<f32>>,
}

impl Default for ModelParams {
    fn default() -> Self {
        ModelParams {
            flags: 0,
            cam_alpha: 1.0,
            cam_alpha_rate: 0.0,
            aniso: 0,
            dist_rate: [0.0; 4],
            shadow_lod: 0,
            hemisphere: 0,
            block374: [0; 0x36],
            b44c: 0,
            b44d: 0,
            w338: 0,
            timers: None,
        }
    }
}

/// Mesh tint fields copied by name in `0x00A12890` (+0x38, +0x20..+0x28, +0x10..+0x18).
#[derive(Debug, Clone, PartialEq)]
pub struct MeshTint<'a> {
    pub name: &'a [u8],
    pub w38: u32,
    pub a: [u32; 3],
    pub b: [u32; 3],
}

/// Original: 0x00A12890 (copy draw state from another model). `pre` runs
/// `FUN_00A12010` then `FUN_00A0A770`; when either fails nothing is copied.
pub fn copy_draw_state(dst: &mut ModelParams, src: &ModelParams, dst_meshes: &mut [MeshTint], src_meshes: &[MeshTint], pre: impl FnOnce() -> bool) -> bool {
    if !pre() {
        return false;
    }
    if dst.flags & 0x100000 != 0 || dst.cam_alpha < 1.0 {
        dst.flags |= 0x100000;
    }
    dst.cam_alpha = src.cam_alpha;
    dst.cam_alpha_rate = src.cam_alpha_rate;
    dst.aniso = src.aniso;
    for d in dst_meshes.iter_mut() {
        if let Some(s) = src_meshes.iter().find(|s| s.name == d.name) {
            d.w38 = s.w38;
            d.a = s.a;
            d.b = s.b;
        }
    }
    dst.block374 = src.block374;
    dst.b44c = src.b44c;
    dst.b44d = src.b44d;
    dst.w338 = src.w338;
    // The exe's 0x1000000 test sets or clears the bit to its own value (a no-op).
    if src.flags & 0x400000 != 0 {
        dst.flags |= 0x400000;
    }
    if let (Some(d), Some(s)) = (dst.timers.as_mut(), src.timers.as_ref()) {
        let n = d.len().min(s.len());
        d[..n].copy_from_slice(&s[..n]);
    }
    true
}

/// One `<key>value</key>` entry of the model XML (`FUN_00E05410` node,
/// `FUN_00E065F0` name). `float` / `int` are the `FUN_00E06970` /
/// `FUN_00E06930` reads (`None` when the read fails).
pub struct XmlParam<'a> {
    pub key: &'a [u8],
    pub float: Option<f32>,
    pub int: Option<i32>,
}

/// Original: 0x00A12B20 (apply model XML parameters). Skipped when the model
/// has no meshes or `xml` is null (`has_xml`). `shadow_cast(v)` is
/// `FUN_00A0BA60`, `event_light()` is `FUN_00E06830(node, this+0x444)`.
pub fn apply_xml_params(
    p: &mut ModelParams,
    mesh_count: i16,
    has_xml: bool,
    entries: &[XmlParam],
    mut shadow_cast: impl FnMut(i32),
    mut event_light: impl FnMut(usize),
) {
    if mesh_count <= 0 || !has_xml {
        return;
    }
    for (n, e) in entries.iter().enumerate() {
        match e.key {
            b"DistRate0" | b"DistRate1" | b"DistRate2" => {
                let k = (e.key[8] - b'0') as usize;
                // DEVIATION: a failed read leaves the field unchanged; the exe reuses a stale local.
                if let Some(v) = e.float {
                    if v != 0.0 {
                        p.dist_rate[k] = v;
                    }
                }
            }
            b"LostDistRate" => {
                if let Some(v) = e.float {
                    p.dist_rate[3] = v;
                }
            }
            b"ShadowLOD" => {
                if let Some(v) = e.int {
                    p.shadow_lod = v as u8;
                }
            }
            b"HemisphereNo" => {
                if let Some(v) = e.int {
                    p.hemisphere = v;
                }
            }
            b"ShadowCast" => {
                if let Some(v) = e.int {
                    shadow_cast(v);
                }
            }
            b"CamAlpha" => p.flags |= 0x100000,
            b"CamAlphaRate" => p.cam_alpha_rate = e.float.unwrap_or(0.3),
            b"InstallationFixed" => {
                if let Some(v) = e.int {
                    if v == 0 { p.flags &= !0x2000000 } else { p.flags |= 0x2000000 }
                }
            }
            b"UseCullAABB" => {
                if let Some(v) = e.int {
                    if v == 0 { p.flags &= !4 } else { p.flags |= 4 }
                }
            }
            b"EventLight" => event_light(n),
            b"AnisotropicType" => match e.int {
                Some(0) => p.aniso = 1,
                Some(1) => p.aniso = 2,
                Some(2) => p.aniso = 4,
                _ => {}
            },
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// Per-frame model update / draw prep
// ---------------------------------------------------------------------------

/// Engine callees of `0x00A13040`.
pub trait ModelFrame {
    /// `FUN_00A0ABF0`.
    fn a0abf0(&mut self) -> bool;
    /// `FUN_00A2DEE0(this, opt >> 31)`.
    fn a2dee0(&mut self, hi: bool);
    /// `FUN_00A2DC20(this)`.
    fn a2dc20(&mut self);
    /// `FUN_00A07BE0(this, (char)+0x470)`.
    fn a07be0(&mut self, b470: i8);
    /// `FUN_00A381F0(this)`.
    fn a381f0(&mut self);
    /// `FUN_00FAB500()`.
    fn fab500(&mut self) -> bool;
    /// `FUN_00FAC700` (true) / `FUN_00FAC7D0` (false) on (+0x250, +0x374).
    fn fac7(&mut self, alt: bool);
    /// `FUN_00E03A90(0)`: frame delta.
    fn e03a90(&mut self) -> f32;
    /// `FUN_00A08810(dt)` on batch `i`.
    fn a08810(&mut self, i: usize, dt: f32);
    /// Batch texture slot 0xC: `FUN_00A08D50(0xC, 0x132ED5C3)` when
    /// `flags2 & 8`, else `FUN_00A08DE0(0xC, table, idx)` when the batch's
    /// +0x550 index is valid in the +0x46C table, else clear the slot.
    fn tex_slot_c(&mut self, i: usize, flags2: u32);
    /// `FUN_00A08C10(+0x250, flags & 0x200, flags_at_entry & 0x10, _DAT_01BE8614)` on batch `i`.
    fn a08c10(&mut self, i: usize, f200: u32, f10: u32);
}

/// Copies and globals read by `0x00A13040`.
pub struct FrameIn {
    /// `DAT_01B7B39C`.
    pub opt: u32,
    /// byte +0x470.
    pub b470: i8,
    /// byte +0x44E.
    pub b44e: u8,
    /// +0x464.
    pub flags2: u32,
    /// i16 +0x32C batch count.
    pub n_batches: i16,
    /// `(DAT_01BEA064 & 0x4000) && (DAT_01BEA060 & 0x40000000)`: double dt.
    pub double_dt: bool,
    /// `DAT_01BE1F48 != 0`: timers step 0.01 instead of 0.1.
    pub slow_timers: bool,
}

/// Draw-record fields written by `0x00A13040` (+0x2F0..+0x314, +0x3D4..+0x3E4).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DrawRec {
    pub w30c: u32,
    pub w2f0: u32,
    pub w308: u32,
    pub b2f4: u8,
    pub w304: u32,
    pub lost_dist: f32,
    pub shadow: Option<(u32, [f32; 3], f32)>,
}

/// Original: 0x00A13040 (per-frame model update). `w480` / `w458` are the
/// model words copied into the record.
pub fn model_frame(p: &mut ModelParams, e: &mut impl ModelFrame, i: &FrameIn, rec: &mut DrawRec, w480: u32, w458: u32) {
    if i.b470 == 0 && p.flags & 8 == 0 {
        if i.opt & 0x40000000 == 0 || !e.a0abf0() {
            e.a2dee0(i.opt >> 31 != 0);
        } else {
            e.a2dc20();
        }
    }
    e.a07be0(i.b470);
    rec.w30c = w480;
    rec.w2f0 = p.w338;
    rec.w308 = p.flags & 0x400000;
    rec.b2f4 = p.aniso as u8;
    rec.w304 = w458;
    rec.lost_dist = p.dist_rate[3];
    if p.dist_rate[3] < 0.0 {
        rec.lost_dist = 1000.0;
    }
    if i.b470 == 0 {
        if p.flags & 0x10000 != 0 {
            e.a381f0();
        }
        if i.b44e != 0xff {
            rec.shadow = Some((i.b44e as u32 + 0x3fe, [1.0, 1.0, 1.0], 0.0));
        }
        let alt = e.fab500();
        e.fac7(alt);
    }
    let mut dt = e.e03a90();
    let f_entry = p.flags;
    if i.double_dt {
        dt += dt;
    }
    for b in 0..i.n_batches.max(0) as usize {
        e.a08810(b, dt);
        if i.flags2 & 4 != 0 {
            e.tex_slot_c(b, i.flags2);
        }
        e.a08c10(b, p.flags & 0x200, f_entry & 0x10);
    }
    let step = if i.slow_timers { 0.01 } else { 0.1 };
    if let Some(t) = p.timers.as_mut() {
        for v in t.iter_mut() {
            *v += step;
        }
    }
    p.flags &= !0x200;
}

/// Engine callees of `0x00A134E0`.
pub trait ModelCull {
    /// `FUN_00A10CF0(p[0], flags & 4)`: bounding update.
    fn a10cf0(&mut self, use_aabb: bool);
    /// [`lod_update`] on +0x130 (`FUN_00A10920`).
    fn a10920(&mut self);
    /// Current LOD +0x198.
    fn lod(&self) -> i32;
    /// `FUN_00A10A00(p[2], cam+0x1B0, this)`.
    fn a10a00(&mut self);
    /// `FUN_00A10AE0(p[4], p[5], cam+0x1B0, this)`.
    fn a10ae0(&mut self);
}

/// Original: 0x00A134E0 (cull / LOD pass). `b470..b472` are the model bytes.
pub fn model_cull(flags: &mut u32, e: &mut impl ModelCull, b44e: u8, b470: u8, b471: u8, b472: u8) {
    if *flags & 0x10000 != 0 {
        e.a10cf0(*flags & 4 != 0);
    }
    if *flags & 0x20000 != 0 {
        e.a10920();
        if e.lod() >= 0 {
            e.a10a00();
            if *flags & 0x8000000 == 0 && b44e == 0xff && *flags & 8 == 0 {
                e.a10ae0();
            }
            if b470 != 0 && b472 & 0x80 != 0 && b471 != 0 {
                *flags |= 0x40000;
                return;
            }
            *flags &= !0x40000;
        }
    }
}

/// Camera-fade request built by `0x00A135C0` for `FUN_00A11250`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FadeReq {
    pub p1: u32,
    pub p3: u32,
    pub mesh_count: i32,
    pub rate: f32,
    pub mode: u32,
    /// Third argument of `FUN_00A11250` (`p[5]`, or 0 in mode 1).
    pub arg: u32,
}

/// Original: 0x00A135C0 (camera alpha). `src_alpha` = `p[2]->+0x45C` when
/// `p[2]` is set; `p4_rate` = `p[4]->+0x74`; `p5` = `p[5]`. Returns the
/// request passed to `FUN_00A11250(+0x130, p[0], p[6]+0x1B0, arg, &req)`,
/// or `None` when alpha was set directly.
pub fn cam_alpha(p: &mut ModelParams, src_alpha: Option<f32>, opt: u32, p1: u32, p3: u32, mesh_count: i16, p4_rate: f32, p5: u32) -> Option<FadeReq> {
    if let Some(a) = src_alpha {
        p.cam_alpha = a;
        return None;
    }
    let f = p.flags;
    if (f & 0x100000 != 0 || p.cam_alpha < 1.0) && opt & 0x10000000 == 0 {
        let (mode, rate, arg) = if f & 0x200000 == 0 {
            ((f >> 11) & 2, if p5 == 0 { p4_rate } else { 2.0 }, p5)
        } else {
            (1, p4_rate, 0)
        };
        return Some(FadeReq { p1, p3, mesh_count: mesh_count as i32, rate, mode, arg });
    }
    p.cam_alpha = 1.0;
    None
}

/// Draw job node popped by `0x00A14100` (`FUN_00A0C8A0`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DrawJob {
    /// `piVar4[1]` owner (None = null), and its byte +0x4C8.
    pub owner_4c8: Option<u8>,
    /// `piVar4[4]` queued flag.
    pub queued: bool,
}

/// Original: 0x00A14100 (drain draw jobs). For each job from `pop`: when it
/// has no owner or the owner has bit 2 at +0x4C8 and it is not yet queued,
/// mark it queued and `push` it (the exe's lock-free push to +0x28, count
/// +0x30, flag +0x44 = 1); otherwise call `FUN_009FD6A0` (`other`).
pub fn drain_jobs(mut pop: impl FnMut() -> Option<DrawJob>, mut push: impl FnMut(DrawJob), mut other: impl FnMut(DrawJob)) {
    while let Some(mut j) = pop() {
        if j.owner_4c8.map_or(true, |b| b & 2 != 0) {
            if !j.queued {
                j.queued = true;
                push(j);
            }
        } else {
            other(j);
        }
    }
}

/// Raw WMB batch record (0x18 bytes at `hdr+0x54`): four offsets from the
/// header (0 = none for the last two), then shorts at +0x10..+0x16.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RawBatchRec {
    pub off: [u32; 4],
    pub s10: i16,
    pub s12: i16,
    pub s14: i16,
    pub s16: i16,
}

/// Original: 0x00A14B80 (build the 0x24-byte batch table from the WMB
/// header at `base`). `alloc` is the `FUN_00DD3580(n*0x24+4)` success test,
/// `fab3f0(ptr)` the vertex-format lookup. The caller stores the table at
/// +0x28 and the count at +0x2C.
pub fn batch_table_build(
    base: u32,
    raw: &[RawBatchRec],
    alloc: impl FnOnce(usize) -> bool,
    mut fab3f0: impl FnMut(u32) -> u16,
) -> (Option<Vec<BatchSrc>>, bool) {
    let n = raw.len();
    if n < 1 {
        return (None, true);
    }
    if !alloc(n * 0x24 + 4) {
        return (None, false);
    }
    let rel = |o: u32| if o == 0 { 0 } else { o.wrapping_add(base) };
    let v = raw
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let w0 = r.off[0].wrapping_add(base);
            BatchSrc {
                handle: i as u32,
                w0,
                w4: r.off[1].wrapping_add(base),
                w8: rel(r.off[2]),
                wc: rel(r.off[3]),
                w10: r.s12 as i32,
                w14: r.s14 as i32,
                w18: r.s16 as i32,
                w1e: r.s10 as u16,
                kind: fab3f0(w0),
            }
        })
        .collect();
    (Some(v), true)
}

/// Original: 0x00A14D00 (create the 0x14-byte helper at +0xB0). `p3_set`
/// is `param_3 != 0`; `alloc` is `FUN_00DD3500(0x14)`, `a105c0` is
/// `FUN_00A105C0(param_3, +0x84, alloc)` and `a0fd00` is
/// `FUN_00A0FD00(param_2 + 0xE0)`. Returns (helper allocated, ok).
pub fn helper_b0_create(
    p3_set: bool,
    alloc: impl FnOnce() -> bool,
    a105c0: impl FnOnce() -> bool,
    a0fd00: impl FnOnce(),
) -> (bool, bool) {
    if !p3_set {
        return (false, true);
    }
    if !alloc() {
        return (false, false);
    }
    if a105c0() {
        a0fd00();
        return (true, true);
    }
    (true, false)
}

// ---------------------------------------------------------------------------
// Draw-record red-black tree (node = [colour, parent, left, right])
// ---------------------------------------------------------------------------

/// Red-black tree node; colour 1 = red.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RbNode {
    pub red: bool,
    pub parent: Option<usize>,
    pub left: Option<usize>,
    pub right: Option<usize>,
}

/// Node arena plus the root word the exe passes by pointer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rb {
    pub nodes: Vec<RbNode>,
    pub root: Option<usize>,
}

impl Rb {
    fn replace_child(&mut self, parent: Option<usize>, old: usize, new: Option<usize>) {
        match parent {
            None => self.root = new,
            Some(p) => {
                if self.nodes[p].left == Some(old) {
                    self.nodes[p].left = new;
                } else {
                    self.nodes[p].right = new;
                }
            }
        }
    }

    fn rotate_left(&mut self, p: usize) {
        let x = self.nodes[p].right.expect("rotate_left needs a right child");
        let g = self.nodes[p].parent;
        let xl = self.nodes[x].left;
        self.nodes[p].parent = Some(x);
        self.nodes[p].right = xl;
        if let Some(c) = xl {
            self.nodes[c].parent = Some(p);
        }
        self.nodes[x].parent = g;
        self.nodes[x].left = Some(p);
        self.replace_child(g, p, Some(x));
    }

    fn rotate_right(&mut self, p: usize) {
        let x = self.nodes[p].left.expect("rotate_right needs a left child");
        let g = self.nodes[p].parent;
        let xr = self.nodes[x].right;
        self.nodes[p].parent = Some(x);
        self.nodes[p].left = xr;
        if let Some(c) = xr {
            self.nodes[c].parent = Some(p);
        }
        self.nodes[x].parent = g;
        self.nodes[x].right = Some(p);
        self.replace_child(g, p, Some(x));
    }
}

/// Original: 0x00A14200 (red-black insert). `cmp(p, x)` true sends `x` to
/// the left of `p`; a missing comparator fails. The root is not recoloured
/// at the end (as in the exe).
pub fn rb_insert(t: &mut Rb, x: usize, cmp: Option<&dyn Fn(usize, usize) -> bool>) -> bool {
    let Some(cmp) = cmp else { return false };
    let Some(mut p) = t.root else {
        t.root = Some(x);
        t.nodes[x] = RbNode::default();
        return true;
    };
    loop {
        let next = if cmp(p, x) { t.nodes[p].left } else { t.nodes[p].right };
        match next {
            Some(n) => p = n,
            None => break,
        }
    }
    if cmp(p, x) {
        t.nodes[p].left = Some(x);
    } else {
        t.nodes[p].right = Some(x);
    }
    t.nodes[x] = RbNode { red: true, parent: Some(p), left: None, right: None };
    let mut x = x;
    loop {
        let Some(p) = t.nodes[x].parent else { break };
        if !t.nodes[p].red {
            break;
        }
        let Some(g) = t.nodes[p].parent else { break };
        let uncle = if t.nodes[g].left == Some(p) { t.nodes[g].right } else { t.nodes[g].left };
        if let Some(u) = uncle.filter(|&u| t.nodes[u].red) {
            t.nodes[g].red = true;
            t.nodes[p].red = false;
            t.nodes[u].red = false;
            x = g;
            continue;
        }
        let (child, mid) = if t.nodes[g].left == Some(p) && t.nodes[p].right == Some(x) {
            t.rotate_left(p);
            (p, x)
        } else if t.nodes[g].right == Some(p) && t.nodes[p].left == Some(x) {
            t.rotate_right(p);
            (p, x)
        } else {
            (x, p)
        };
        if t.nodes[g].left == Some(mid) && t.nodes[mid].left == Some(child) {
            t.nodes[g].red = true;
            t.nodes[mid].red = false;
            t.rotate_right(g);
        } else if t.nodes[g].right == Some(mid) && t.nodes[mid].right == Some(child) {
            t.nodes[g].red = true;
            t.nodes[mid].red = false;
            t.rotate_left(g);
        } else {
            return true;
        }
        x = child;
    }
    true
}

/// Original: 0x00A14400 (red-black remove). `transplant(t, u, v)` is
/// `FUN_00A0D040` and `fixup(t, x, red)` is `FUN_00A0D120`; both are
/// injected. The removed node's four words are zeroed.
pub fn rb_remove(
    t: &mut Rb,
    n: usize,
    mut transplant: impl FnMut(&mut Rb, usize, Option<usize>),
    mut fixup: impl FnMut(&mut Rb, Option<usize>, bool),
) {
    let node = t.nodes[n];
    let x = match (node.left, node.right) {
        (None, None) => {
            t.replace_child(node.parent, n, None);
            Some(n)
        }
        (None, Some(r)) => {
            t.replace_child(node.parent, n, Some(r));
            t.nodes[r].parent = node.parent;
            Some(r)
        }
        (Some(l), None) => {
            transplant(t, n, Some(l));
            t.nodes[n].left
        }
        (Some(l), Some(_)) => {
            let mut s = l;
            while let Some(r) = t.nodes[s].right {
                s = r;
            }
            let sl = t.nodes[s].left;
            transplant(t, s, sl);
            t.nodes[s].parent = None;
            let nl = t.nodes[n].left;
            let nr = t.nodes[n].right;
            t.nodes[s].left = if nl != Some(s) { nl } else { None };
            t.nodes[s].right = if nr == Some(s) { None } else { nr };
            transplant(t, n, Some(s));
            if let Some(c) = t.nodes[s].left {
                t.nodes[c].parent = Some(s);
            }
            if let Some(c) = t.nodes[s].right {
                t.nodes[c].parent = Some(s);
            }
            Some(s)
        }
    };
    fixup(t, x, node.red);
    t.nodes[n] = RbNode::default();
}

// ---------------------------------------------------------------------------
// Skin / constraint set (this+8 of the 0x00A14A50 owner)
// ---------------------------------------------------------------------------

/// Object built by `0x00A14870`: [0] 0xB0-byte element array, [1] its count,
/// [2] 0x14-byte record buffer, [3] its count, [4] sub-object, [5] / [6] params.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SkinSet {
    /// Allocated element count of [0] (`None` = null).
    pub elems: Option<usize>,
    pub n: i32,
    pub recs: Option<Vec<[u32; 5]>>,
    pub m: i32,
    pub p4: u32,
    pub p5: u32,
}

/// Callees of `0x00A147A0` / `0x00A14870` / `0x00A14A50`.
pub trait SkinEngine {
    /// `FUN_00FA45A0` x3 then `FUN_00FA44A0` for slot `i` (`i < [1]`).
    fn release_slot(&mut self, i: usize);
    /// `FUN_00FA5BE0` then `FUN_00FA45A0` x3 on element `i` (walked in reverse).
    fn release_elem(&mut self, i: usize);
    /// `FUN_00DD3580` success test for `bytes`.
    fn alloc(&mut self, bytes: usize) -> bool;
    /// `FUN_00A0D7F0([4], p4)`.
    fn a0d7f0(&mut self, p4: u32);
    /// `FUN_00A0E3F0(local, rec)` + `FUN_00A0D5A0(local, i)` for 0x1C-byte record `i`.
    fn a0d5a0(&mut self, i: usize) -> bool;
}

/// Original: 0x00A147A0 (release the set; [4] is left alone).
pub fn skin_release(s: &mut SkinSet, e: &mut impl SkinEngine) {
    if let Some(cnt) = s.elems.take() {
        for i in 0..s.n.max(0) as usize {
            e.release_slot(i);
        }
        for i in (0..cnt).rev() {
            e.release_elem(i);
        }
    }
    s.recs = None;
    s.n = 0;
    s.m = 0;
    s.p4 = 0;
    s.p5 = 0;
}

/// Original: 0x00A14870 (allocate the set: `n` 0xB0-byte elements built by
/// `FUN_00A047A0`, `m` 0x14-byte records).
pub fn skin_alloc(s: &mut SkinSet, e: &mut impl SkinEngine, n: i32, m: i32, p4: u32, p5: u32) -> bool {
    if n <= 0 || m <= 0 {
        return false;
    }
    skin_release(s, e);
    if !e.alloc(n as usize * 0xb0 + 4) {
        s.elems = None;
        return false;
    }
    s.elems = Some(n as usize);
    if !e.alloc(m as usize * 0x14) {
        return false;
    }
    s.recs = Some(vec![[0; 5]; m as usize]);
    s.n = n;
    s.m = m;
    s.p4 = p4;
    s.p5 = p5;
    e.a0d7f0(p4);
    true
}

/// WMB header fields read by `0x00A14A50`.
pub struct SkinHdr<'a> {
    /// `hdr+0x28` / `hdr+0x30` offsets set.
    pub has_28: bool,
    pub has_30: bool,
    /// `hdr+0x2C` element count, `hdr+0x34` record count.
    pub n: i32,
    pub m: i32,
    pub w8: u32,
    /// `hdr+0xC & 1`.
    pub flag_c: bool,
    /// 0x14-byte records at `hdr+0x30`.
    pub recs: &'a [[u32; 5]],
}

/// Original: 0x00A14A50 (load the set from the WMB header).
pub fn skin_load(s: &mut SkinSet, e: &mut impl SkinEngine, h: &SkinHdr) -> bool {
    if !h.has_28 || !h.has_30 {
        return true;
    }
    if h.n <= 0 || h.m <= 0 {
        return true;
    }
    if !skin_alloc(s, e, h.n, h.m, h.w8, h.flag_c as u32) {
        return false;
    }
    for i in 0..h.n as usize {
        if !e.a0d5a0(i) {
            return false;
        }
    }
    for j in 0..h.m as usize {
        if j as i32 >= s.m {
            return false;
        }
        if let Some(r) = s.recs.as_mut() {
            r[j] = h.recs[j];
        }
    }
    true
}

// ---------------------------------------------------------------------------
// Bone world matrices (0xB0-byte bones at model +0x350)
// ---------------------------------------------------------------------------

/// One 0xB0-byte bone: world matrix +0x10, position +0x50, quaternion +0x60,
/// local scale +0x70, world scale +0x80, Euler angles +0x90, id +0xA0,
/// flags +0xA2, optional extra matrix +0xA4 and parent +0xA8 (arena index).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bone {
    pub world: Mat,
    pub pos: Vec3,
    pub quat: [f32; 4],
    pub scale: [f32; 4],
    pub world_scale: [f32; 4],
    pub euler: Vec3,
    pub id: i16,
    pub flags: u16,
    pub extra: Option<Mat>,
    pub parent: Option<usize>,
}

impl Default for Bone {
    fn default() -> Self {
        Self {
            world: IDENTITY,
            pos: Vec3::ZERO,
            quat: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 4],
            world_scale: [1.0; 4],
            euler: Vec3::ZERO,
            id: 0,
            flags: 0,
            extra: None,
            parent: None,
        }
    }
}

/// Scale x rotation with the translation row set to `pos`.
fn bone_local(b: &Bone) -> Mat {
    let mut m = mul(&scale_matrix(Vec3::new(b.scale[0], b.scale[1], b.scale[2])), &rotation_quaternion(b.quat));
    m[12] = b.pos.x;
    m[13] = b.pos.y;
    m[14] = b.pos.z;
    m
}

/// Original: 0x00A15310 (rebuild one bone's world matrix). Without a parent
/// the world matrix is scale x rotation with the position as translation and
/// the world scale is the local scale. With a parent the world scale is the
/// per-component product with the parent's world scale and, unless the flags
/// carry bit 0x1 or 0x2000, the local matrix is multiplied by the parent's
/// world matrix. Bit 0x1 / 0x2000 bones go to `special` (the exe's parent-
/// relative Euler path, which did not decompile cleanly). An extra matrix is
/// applied on the left with flag 0x40, otherwise on the right.
pub fn bone_world_update(bones: &mut [Bone], i: usize, special: impl FnOnce(&mut [Bone], usize)) {
    let b = bones[i];
    match b.parent {
        None => {
            bones[i].world = bone_local(&b);
            bones[i].world_scale = b.scale;
        }
        Some(p) => {
            let ps = bones[p].world_scale;
            for k in 0..4 {
                bones[i].world_scale[k] = b.scale[k] * ps[k];
            }
            if b.flags & 0x2001 == 0 {
                bones[i].world = mul(&bone_local(&b), &bones[p].world);
            } else {
                special(bones, i);
            }
        }
    }
    if let Some(x) = b.extra {
        let w = bones[i].world;
        // The exe then rewrites the translation row; that tail did not
        // decompile cleanly and is left out (see the TSV row).
        bones[i].world = if b.flags & 0x40 != 0 { mul(&x, &w) } else { mul(&w, &x) };
    }
}

/// Original: 0x00A16680 (update a model's bone hierarchy). `root` is the
/// model's own bone (+0xB0); `parent_mat` the matrix it hangs from. Bones
/// without flags 0x4002 get their quaternion from the Euler angles
/// (`0x00DDB590`); bones without 0x8004 are rebuilt by [`bone_world_update`].
/// A parentless root without flag 4 is scale x rotation x `parent_mat` with
/// the position kept as translation.
pub fn bones_update(root: &mut Bone, bones: &mut [Bone], parent_mat: &Mat, mut special: impl FnMut(&mut [Bone], usize)) {
    if root.flags & 0x4002 == 0 {
        root.quat = euler_to_quat(root.euler);
    }
    if root.parent.is_none() {
        if root.flags & 4 == 0 {
            let mut m = mul(&bone_local(root), parent_mat);
            m[12] = root.pos.x;
            m[13] = root.pos.y;
            m[14] = root.pos.z;
            root.world = m;
        }
    } else if root.flags & 0x8004 == 0 {
        // The root's parent lives in the model's own array.
        let mut tmp: Vec<Bone> = bones.to_vec();
        tmp.push(*root);
        let n = tmp.len() - 1;
        bone_world_update(&mut tmp, n, &mut special);
        *root = tmp[n];
    }
    for i in 0..bones.len() {
        if bones[i].flags & 0x4002 == 0 {
            bones[i].quat = euler_to_quat(bones[i].euler);
        }
        if bones[i].flags & 0x8004 == 0 {
            bone_world_update(bones, i, &mut special);
        }
    }
}

/// Original: 0x00A15760 (skinning palette). For each bone the offset is
/// transformed by the bone's rotation and added to its translation; the
/// output is the transposed 3x4 (0x30 bytes): rows are matrix columns 0..2
/// with the new translation x / y / z as the fourth element.
pub fn skin_palette(bones: &[Bone], offsets: &[Vec3]) -> Vec<[f32; 12]> {
    bones
        .iter()
        .zip(offsets)
        .map(|(b, o)| {
            let m = &b.world;
            let t = transform_normal(*o, m) + Vec3::new(m[12], m[13], m[14]);
            let t = [t.x, t.y, t.z];
            let mut r = [0.0; 12];
            for c in 0..3 {
                r[c * 4] = m[c];
                r[c * 4 + 1] = m[4 + c];
                r[c * 4 + 2] = m[8 + c];
                r[c * 4 + 3] = t[c];
            }
            r
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Palette slot arrays (+0x80..+0x90)
// ---------------------------------------------------------------------------

/// The palette block at +0x80: matrix buffer +0x80 (`n_mats` 0x30-byte
/// matrices, +0x8A), 0xA8-byte entries +0x84 (count +0x88), +0x8C, the
/// u16 at +0x8E and +0x90.
#[derive(Debug, Clone, PartialEq)]
pub struct PaletteSlots {
    pub mats: Option<Vec<[f32; 12]>>,
    pub entries: Option<Vec<[u32; 2]>>,
    pub n_entries: u16,
    pub n_mats: u16,
    pub w8c: u16,
    pub w8e: u16,
    pub w90: u32,
}

impl Default for PaletteSlots {
    fn default() -> Self {
        Self { mats: None, entries: None, n_entries: 0, n_mats: 0, w8c: 0, w8e: 1, w90: 0 }
    }
}

/// Original: 0x00A159C0 (release the palette block). Frees the matrices; for
/// each entry frees words 0 and 4 (`free`) and calls `0x00FA26B0` twice
/// (`fa26b0`), then destroys the entries in reverse (`destroy`, the exe's
/// two `0x00F9F4E0` calls) and resets the counts (+0x8E back to 1).
pub fn palette_release(p: &mut PaletteSlots, mut free: impl FnMut(u32), mut fa26b0: impl FnMut(usize), mut destroy: impl FnMut(usize)) {
    p.mats = None;
    if let Some(es) = p.entries.take() {
        for (i, e) in es.iter().enumerate().take(p.n_entries as usize) {
            free(e[0]);
            free(e[1]);
            fa26b0(i);
            fa26b0(i);
        }
        for i in (0..es.len()).rev() {
            destroy(i);
        }
    }
    p.n_mats = 0;
    p.n_entries = 0;
    p.w8e = 1;
    p.w90 = 0;
}

/// Original: 0x00A15AC0 (allocate the palette block). Releases first, stores
/// `w8c`; zero counts succeed with nothing allocated. `alloc(bytes)` is the
/// heap's success test for each buffer.
pub fn palette_alloc(p: &mut PaletteSlots, n_mats: u16, n_entries: u16, w8c: u16, mut alloc: impl FnMut(usize) -> bool) -> bool {
    palette_release(p, |_| {}, |_| {}, |_| {});
    p.w8c = w8c;
    if n_mats == 0 || n_entries == 0 {
        return true;
    }
    if !alloc(n_mats as usize * 0x30) {
        return false;
    }
    p.mats = Some(vec![[0.0; 12]; n_mats as usize]);
    if !alloc(n_entries as usize * 0xA8) {
        return false;
    }
    p.entries = Some(vec![[0; 2]; n_entries as usize]);
    p.n_entries = n_entries;
    p.n_mats = n_mats;
    true
}

// ---------------------------------------------------------------------------
// Job scheduling
// ---------------------------------------------------------------------------

/// Owner state a worker job looks at (`+0x4C0`, `+0x324`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct JobOwner {
    pub w4c0: u32,
    pub w4c8: u32,
    pub mesh_count: i16,
}

/// Original: 0x00A15CF0 (draw-job worker). Like [`drain_jobs`], except jobs
/// that are not queued run `FUN_009FD6A0` (`run`), then `FUN_00A0AB30` with
/// the flag "bit 0 at +0x4C0 and a positive mesh count" (`a0ab30`), and
/// `FUN_009F8A60` when `0x009FDE20` and `0x00A13F90` both pass (`finish`).
pub fn job_worker(
    mut pop: impl FnMut() -> Option<(DrawJob, JobOwner)>,
    mut push: impl FnMut(DrawJob),
    mut run: impl FnMut(&DrawJob),
    mut a0ab30: impl FnMut(&DrawJob, bool),
    mut finish_ok: impl FnMut(&DrawJob) -> bool,
    mut finish: impl FnMut(&DrawJob),
) {
    while let Some((mut j, o)) = pop() {
        if j.owner_4c8.map_or(true, |b| b & 2 != 0) {
            if !j.queued {
                j.queued = true;
                push(j);
            }
        } else {
            run(&j);
            a0ab30(&j, o.w4c0 & 1 != 0 && o.mesh_count > 0);
            if finish_ok(&j) {
                finish(&j);
            }
        }
    }
}

/// Which callback [`schedule_jobs`] hands to the thread pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobFn {
    /// `0x00A15CF0`
    Worker,
    /// `0x00A0C900`
    A0C900,
    /// `0x00A14100`
    Drain,
}

/// Original: 0x00A15E10 (schedule the draw jobs). Copies +0x38 to +0x40;
/// with jobs pending the thread count is at least 1. With `two_pass` the
/// worker runs first (`schedule(Worker, -1)` then `wait(threads)`), +0x40 is
/// refreshed and `A0C900` follows; otherwise `Drain`. Each pass waits.
pub fn schedule_jobs(w38: &u32, w40: &mut u32, threads: i32, two_pass: bool, mut schedule: impl FnMut(JobFn), mut wait: impl FnMut(i32)) {
    *w40 = *w38;
    if *w38 == 0 {
        return;
    }
    let t = threads.max(1);
    let f = if two_pass {
        schedule(JobFn::Worker);
        wait(t);
        *w40 = *w38;
        JobFn::A0C900
    } else {
        JobFn::Drain
    };
    schedule(f);
    wait(t);
}

/// Original: 0x00A15E90 (pick the scheduling mode). Two-pass scheduling is
/// used only when `0x00C1D6D0` and `0x00EB4300(-3)` are clear and the global
/// at `0x01BE8E50` is below 2.
pub fn two_pass_allowed(c1d6d0: bool, eb4300: bool, g_1be8e50: i32, requested: bool) -> bool {
    !c1d6d0 && !eb4300 && g_1be8e50 < 2 && requested
}

/// Original: 0x00A15F50 (allocate the 0x1F0-byte job pool). Frees any old
/// owned pool (`0x00DD3D90`), clears the counters and allocates `n` entries
/// with alignment 0x20 (`alloc`); then `0x00A14650` (`init`).
pub fn job_pool_alloc(pool: &mut Option<Vec<[u8; 0x1F0]>>, owned: &mut bool, n: u32, own: bool, mut alloc: impl FnMut(usize, usize) -> bool, init: impl FnOnce()) -> bool {
    *pool = None;
    *owned = false;
    if !alloc(n as usize * 0x1F0, 0x20) {
        return false;
    }
    *pool = Some(vec![[0; 0x1F0]; n as usize]);
    *owned = own;
    init();
    true
}

// ---------------------------------------------------------------------------
// Model data load / release
// ---------------------------------------------------------------------------

/// Release steps of [`model_data_release`], in exe order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseStep {
    /// `0x00DD5650(&0x0165C9D8)` when the use count is positive.
    Unregister,
    /// `0x00A147A0` (skin set).
    Skin,
    /// `0x00A14990(3)` on the batch sources.
    Batches,
    /// A buffer free by word index.
    Free(u8),
    /// `0x00A071E0` + `0x00DD4920` on word 0x2C.
    Sub2c,
    /// Free +0x30 of entry `n` of the 0x50-byte array (word 0x20).
    Owned50(usize),
    /// Free word +0xC of entry `n` of the 0x14-byte array (word 0x22).
    Free14(usize),
    /// `0x00A06470`
    Tail,
}

/// Original: 0x00A16210 (release model data). Returns the steps in order;
/// `owned50` holds byte +0x44 of each 0x50-byte entry, `n14` the count of
/// the 0x14-byte array.
pub fn model_data_release(use_count: i32, has: impl Fn(u8) -> bool, owned50: &[bool], n14: usize) -> Vec<ReleaseStep> {
    use ReleaseStep::*;
    let mut v = Vec::new();
    if use_count > 0 {
        v.push(Unregister);
    }
    v.push(Skin);
    if has(10) {
        v.push(Batches);
    }
    for w in [0x0C, 0x18, 0x0E] {
        if has(w) {
            v.push(Free(w));
        }
    }
    if has(0x2C) {
        v.push(Sub2c);
    }
    for w in [0x1A, 0x1C, 0x1E, 0x28, 0x24, 0x26] {
        if has(w) {
            v.push(Free(w));
        }
    }
    v.extend(owned50.iter().enumerate().filter(|(_, o)| **o).map(|(i, _)| Owned50(i)));
    v.extend((0..n14).map(Free14));
    v.push(Tail);
    v
}

/// The part of the WMB header [`model_data_load`] copies into the draw
/// parameters.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WmbBounds {
    pub flags_c: u32,
    pub w_e: u16,
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// (offset, count) at +0x3C / +0x40.
    pub a: (u32, u32),
    /// Offset at +0x44.
    pub b: u32,
    /// (offset, count) at +0x5C / +0x60.
    pub c: (u32, u32),
}

/// Header-derived draw parameters filled by [`model_data_load`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LoadedParams {
    pub min: [f32; 4],
    pub max: [f32; 4],
    pub a: (u32, u32),
    pub b: u32,
    pub c: (u32, u32),
    pub w38: u16,
    pub dc: u32,
}

/// Original: 0x00A163B0 (load model data from a WMB header). After the
/// release (done by the caller), headers with bit 1 at +0xC fail; otherwise
/// the loader chain (`0x00A14A50`, `0x00A14B80`, `0x00A0E470`, `0x00A0E4F0`,
/// `0x00A0E690`, `0x00A0E710`, then `0x00A0F9D0` and `0x00A14D00`) runs in
/// `chain`, which stops at the first failure. Offsets become header-relative
/// (`base` + offset) when the count is positive and the offset set.
pub fn model_data_load(base: u32, h: &WmbBounds, p5: u32, chain: impl FnOnce() -> bool) -> Option<LoadedParams> {
    if h.flags_c & 2 != 0 {
        return None;
    }
    let rel = |(o, n): (u32, u32)| if n >= 1 && o != 0 { (base.wrapping_add(o), n) } else { (0, 0) };
    let p = LoadedParams {
        min: [h.min[0], h.min[1], h.min[2], 1.0],
        max: [h.max[0], h.max[1], h.max[2], 1.0],
        a: rel(h.a),
        b: if h.b != 0 { base.wrapping_add(h.b) } else { 0 },
        c: rel(h.c),
        w38: h.w_e,
        dc: p5,
    };
    chain().then_some(p)
}

// ---------------------------------------------------------------------------
// Draw records
// ---------------------------------------------------------------------------

/// Calls made by [`draw_record_submit`].
pub trait RecordSubmit {
    /// `0x00A11350(handle, index, p2)`
    fn a11350(&mut self, handle: u32, index: i16, p2: u32);
    /// `0x00A0C2E0(index)`: the material, if any; returns its (+8, +0xC).
    fn a0c2e0(&mut self, index: i16) -> Option<(u32, u32)>;
    /// `0x00FA01F0(0x101, &0x01111000, tex)`
    fn fa01f0(&mut self, tex: u32);
    /// `0x00A0C240` check then `0x00F91FC0`.
    fn a0c240_f91fc0(&mut self, index: u16);
    /// `0x00A0D720(r6, r7, handle, index, p2, rd)`
    fn a0d720(&mut self, r6: u32, r7: u32, handle: u32, index: u16, p2: u8, rd: u32);
}

/// Original: 0x00A16800 (submit a draw record). `handle` is `rec[0]+0xAC`,
/// `opt_36c` the word at `rec[2]+0x36C`.
pub fn draw_record_submit(e: &mut impl RecordSubmit, handle: u32, opt_36c: u32, index: u16, r6: u32, r7: u32, rd: u32, p2: u32, p3: bool) {
    if opt_36c & 1 != 0 {
        if !p3 {
            e.a11350(handle, index as i16, p2);
        } else {
            let Some((w8, wc)) = e.a0c2e0(index as i16) else { return };
            e.fa01f0(if wc != 0 { w8 } else { 0 });
            if index != 0xFFFF {
                e.a0c240_f91fc0(index);
            }
        }
    }
    e.a0d720(r6, r7, handle, index, p2 as u8, rd);
}

/// Original: 0x00A168F0 (pick a record's distance value). Sets 100.0, or the
/// table entry `rec[9]` when a table exists and the index is in range. The
/// exe then calls the owner's vtable +0x24 and [`draw_record_submit`].
pub fn record_distance(table: Option<&[f32]>, idx: i32) -> f32 {
    match table {
        Some(t) if idx >= 0 && (idx as usize) < t.len() => t[idx as usize],
        _ => 100.0,
    }
}

/// Original: 0x00A16F10: `0x00A11540(p2)` (`upload`) then `0x00A16950(p2)`
/// (`draw`).
pub fn upload_then_draw(upload: impl FnOnce(), draw: impl FnOnce()) {
    upload();
    draw();
}

// ---------------------------------------------------------------------------
// cModel set-up / teardown (0x00A176F0 .. 0x00A17C30)
// ---------------------------------------------------------------------------

/// One step of the `0x00A176F0` model teardown, in exe order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeardownStep {
    /// `FUN_00A07600` (bone set release).
    A07600,
    /// `0x00A159C0` (palette slots release).
    PaletteRelease,
    /// +0x320 part array freed raw (`FUN_00DD4940(ptr - 0x10)`): header word [-4] was 0.
    PartsFreeRaw,
    /// +0x320 part array destroyed through its vtable (`dtor(3)`).
    PartsDestroy,
    /// `0x00A118E0` on mesh-batch element `i` of +0x328 (reverse order).
    BatchRelease(usize),
    /// +0x328 storage freed (`FUN_00DD4940`).
    BatchesFree,
    /// +0x34C object released through vtable slot 1.
    Obj34cRelease,
    /// `FUN_00A06520` on the source model data (+0x330, its +0xF8 use count set).
    SrcRelease,
}

/// Original: 0x00A176F0 (cModel teardown). Returns the steps the exe runs for
/// the given fields; after each pointer step the field is zeroed (+0x330 is
/// left as is). `n328` is the element count stored at `ptr[-0x10]`.
pub fn model_teardown(parts320: Option<bool>, n328: Option<usize>, has34c: bool, src_in_use: bool) -> Vec<TeardownStep> {
    let mut v = vec![TeardownStep::A07600, TeardownStep::PaletteRelease];
    if let Some(hdr_zero) = parts320 {
        v.push(if hdr_zero { TeardownStep::PartsFreeRaw } else { TeardownStep::PartsDestroy });
    }
    if let Some(n) = n328 {
        v.extend((0..n).rev().map(TeardownStep::BatchRelease));
        v.push(TeardownStep::BatchesFree);
    }
    if has34c {
        v.push(TeardownStep::Obj34cRelease);
    }
    if src_in_use {
        v.push(TeardownStep::SrcRelease);
    }
    v
}

/// Original: 0x00A177C0. `a15ac0` is the palette alloc (`0x00A15AC0`, called
/// with short +0x44, u16 +0x60, +0x38 of the source); `entries` are the 8-byte
/// records at +0x5C (word, byte +4) fed to `FUN_00A0C110(i, word, byte)`.
/// The index range checks inside `FUN_00A0C110` are its own.
pub fn palette_bind(n44: i16, entries: &[(u32, u8)], a15ac0: impl FnOnce() -> bool, mut a0c110: impl FnMut(usize, u32, u8) -> bool) -> bool {
    if !a15ac0() {
        return false;
    }
    if n44 > 0 {
        for (i, &(w, b)) in entries.iter().enumerate() {
            if !a0c110(i, w, b) {
                return false;
            }
        }
    }
    true
}

/// Engine callees of `0x00A17860`.
pub trait BindEngine {
    /// `FUN_00A0A680(src, alloc)`.
    fn a0a680(&mut self) -> bool;
    /// `alloc(0x1C)` + `FUN_00F972C0` into +0x34C.
    fn alloc_34c(&mut self) -> bool;
    /// `FUN_00FA25D0(p3)` when `p4 == 0`, else `FUN_00FA4D00(p4, p3)`.
    fn texture_bind(&mut self, p3: u32, p4: u32) -> bool;
    /// `0x00A11D20`, `0x00A11E20`, `0x00A177C0` in that order (all must pass).
    fn alloc_batches(&mut self) -> bool;
    fn alloc_meshes(&mut self) -> bool;
    fn palette_bind(&mut self) -> bool;
    /// `FUN_00A07960(src, p5 + 1)`.
    fn a07960(&mut self, p5: u32);
    /// `InterlockedIncrement(src + 0xF8)`.
    fn src_add_ref(&mut self);
    /// `FUN_00A06DE0(0)`.
    fn a06de0(&mut self) -> u32;
    /// `0x00A11C60(bone)` then `FUN_00A10CF0(+0x334 + 0x10, 0)`.
    fn attach(&mut self, bone: i16);
}

/// Fields `0x00A17860` writes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BindState {
    /// +0x150..+0x16C copied from src +0x10..+0x2C.
    pub box150: [u32; 8],
    /// +0x170..+0x17C zeroed.
    pub w170: [u32; 4],
    pub has_src: bool,
    pub w344: u32,
    pub w348: u32,
    pub flags: u32,
}

/// Original: 0x00A17860 (cModel bind source data). `owner_bones` is short
/// +0x358 of the owner (+0x360 or self) and `bone0_id` the short id (+0xA0) of
/// its first bone when the array is set.
pub fn model_bind(
    s: &mut BindState,
    e: &mut impl BindEngine,
    src_box: [u32; 8],
    src_refcounted: bool,
    p3: u32,
    p4: u32,
    p5: u32,
    owner_bones: i16,
    bone0_id: Option<i16>,
) -> bool {
    if !e.a0a680() {
        return false;
    }
    if p5 != 1 {
        if !e.alloc_34c() || !e.texture_bind(p3, p4) {
            return false;
        }
        s.w348 = p3;
        s.w344 = p4;
        if !e.alloc_batches() || !e.alloc_meshes() || !e.palette_bind() {
            return false;
        }
        e.a07960(p5 + 1);
    }
    s.box150 = src_box;
    s.w170 = [0; 4];
    s.has_src = true;
    if src_refcounted {
        e.src_add_ref();
    }
    if owner_bones > 0 {
        let mut bone = 0;
        if e.a06de0() == 0xFFF {
            bone = bone0_id.unwrap_or(0);
        }
        e.attach(bone);
    }
    if p5 != 1 {
        s.flags |= 0x10000;
    }
    s.flags |= 2;
    true
}

/// Original: 0x00A17A40 / 0x00A17AA0 (identical bodies). `bones_update` is
/// `0x00A16680(self, self + 0xB0)`; it runs only on an unparented model whose
/// owner has bones or whose first bone lacks flag 4 or 2.
pub fn bones_refresh(has_parent: bool, owner_bones: i16, bone_flags: u16, flags: &mut u32, bones_update: impl FnOnce()) {
    if (owner_bones != 0 || bone_flags & 4 == 0 || bone_flags & 2 == 0) && !has_parent {
        bones_update();
    }
    *flags |= 0x10000;
}

/// Original: 0x00A17B00: `0x00A165B0(self)` on an unparented model.
pub fn root_update(has_parent: bool, a165b0: impl FnOnce()) {
    if !has_parent {
        a165b0();
    }
}

/// Fields `0x00A17B70` releases.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModelOwned {
    /// +0x474 draw entries (0x44 stride): word +0x34 of each, -1 = none.
    pub entries474: Option<Vec<i32>>,
    /// +0x370 sub-object.
    pub has370: bool,
    /// +0x450 word buffer (+0x454 count).
    pub buf450: Option<Vec<u32>>,
}

/// Original: 0x00A17B70 (cModel release). `f9a1d0(handle)` frees one entry
/// handle, `a1bdd0` destroys +0x370 (then `FUN_00DD4920`), `d8bc00` clears
/// +0x48C and `a176f0` runs the teardown.
pub fn model_release(
    m: &mut ModelOwned,
    mut f9a1d0: impl FnMut(i32),
    a1bdd0: impl FnOnce(),
    d8bc00: impl FnOnce(),
    a176f0: impl FnOnce(),
) {
    if let Some(v) = m.entries474.take() {
        for h in v.into_iter().filter(|&h| h != -1) {
            f9a1d0(h);
        }
    }
    if m.has370 {
        a1bdd0();
        m.has370 = false;
    }
    m.buf450 = None;
    d8bc00();
    a176f0();
}

/// Load options read by `0x00A17C30` (`param_6`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InitOpts {
    pub o14: bool,
    pub o18: bool,
    pub o1c: bool,
    pub o20: bool,
    pub o24: bool,
}

/// Original: 0x00A17C30 (flag part): option bits into +0x364.
pub fn init_flags(flags: u32, o: &InitOpts) -> u32 {
    let mut f = flags;
    let mut set = |on: bool, bit: u32| if on { f |= bit } else { f &= !bit };
    set(o.o1c, 0x10);
    set(o.o24, 0x2000000);
    set(o.o18, 0x1000000);
    set(o.o20, 0x80);
    f & !0x100
}

/// Original: 0x00A17C30 (sub-mesh part): value for sub +0x518 from its +0x51C
/// flags and the three words +0x70/+0x74/+0x78.
pub fn sub_cull_mode(w51c: u32, d: [f32; 3]) -> u32 {
    if w51c & 0x1000 != 0 {
        return 1;
    }
    let neg = d.iter().filter(|&&x| x < 0.0).count() as u32;
    (!neg & 1) | 2
}

/// Original: 0x00A17C30 (mode part): the value stored at +0x460 of every
/// mesh from the object id at +0x4B4. `in_t564` / `in_t57c` test the
/// `DAT_0165C564` (6) / `DAT_0165C57C` (15) id tables; `c139_all_zero` is
/// "all of `FUN_00C13980`, `C139A0`, `C139F0`, `C13A30`, `C13A70`, `C13A90`,
/// `C13AB0` return 0".
pub fn mesh_mode(u: u32, in_t564: impl Fn(u32) -> bool, in_t57c: impl Fn(u32) -> bool, c139_all_zero: impl FnOnce() -> bool) -> u32 {
    let k = u & 0xF0000;
    if k == 0x20000 {
        // The second range test in the exe is 0x20180..0x2009F, which is
        // empty, so every id outside 0x20090..0x2009F gets 2.
        let mut v = if (0x20090..=0x2009F).contains(&u) { 0 } else { 2 };
        if in_t564(u) {
            v = 0;
        }
        v
    } else if !(0x10800..=0x108FF).contains(&u) && u.wrapping_sub(0x10A00) > 0xF {
        if k == 0x30000 {
            let mut v = if c139_all_zero() { 2 } else { 0 };
            if in_t57c(u) {
                v = 0;
            }
            v
        } else {
            0
        }
    } else {
        4
    }
}

/// Original: 0x00A17C30 (kind part): object kinds that set flag 0x20.
pub fn kind_sets_0x20(u: u32) -> bool {
    matches!(u & 0xF0000, 0x10000 | 0x20000 | 0x30000 | 0x60000)
}

/// One +0x320 part entry (0x70 stride) as `0x00A17C30` walks it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InitPart {
    /// Sub-meshes (+0x30, count +0x34): `(w51c, [w70, w74, w78], w518)`.
    pub subs: Vec<Option<(u32, [f32; 3], u32)>>,
    pub w64: u32,
}

/// Engine callees of `0x00A17C30`.
pub trait InitEngine {
    fn a17b70(&mut self);
    /// `0x00A17860(src, p3, p4, p5, alloc)`.
    fn a17860(&mut self) -> bool;
    /// `FUN_00A12750(src, alloc)`.
    fn a12750(&mut self) -> bool;
    /// `0x00A12B20(p5)`.
    fn a12b20(&mut self);
    /// `alloc(n * 4)` for +0x450.
    fn alloc(&mut self, bytes: usize) -> bool;
    /// `0x00A12210(id)`.
    fn a12210(&mut self, id: i32) -> u32;
    /// +0x2F8 = src +0x3C, +0x2FC = self + 0x1B0 (pointer wiring).
    fn wire(&mut self);
}

/// State `0x00A17C30` fills.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InitModel {
    pub flags: u32,
    pub w340: u32,
    pub w464: u32,
    pub w454: u32,
    pub buf450: Option<Vec<u32>>,
    pub w310: u32,
    pub parts: Vec<InitPart>,
    /// Per 0x560 mesh: `(w460, (+0x470)+0x64 != 0)`.
    pub meshes: Vec<(u32, bool)>,
}

/// Original: 0x00A17C30 (cModel init). `src_ncc` is src +0xCC; `mode` is
/// `mesh_mode` of +0x4B4 and `kind20` is `kind_sets_0x20` of it.
pub fn model_init(m: &mut InitModel, e: &mut impl InitEngine, o: &InitOpts, src_ncc: i32, mode: u32, kind20: bool) -> bool {
    e.a17b70();
    if !e.a17860() {
        return false;
    }
    if !m.parts.is_empty() && !e.a12750() {
        return false;
    }
    m.flags = init_flags(m.flags, o);
    m.w340 = 4;
    e.a12b20();
    if o.o14 {
        m.w464 |= 2;
    } else {
        m.w464 &= !2;
    }
    if src_ncc > 0 {
        m.w454 = src_ncc as u32;
        if !e.alloc(src_ncc as usize * 4) {
            return false;
        }
        m.buf450 = Some(vec![0; src_ncc as usize]);
    }
    e.wire();
    let mut id = 0x4A0;
    for part in &mut m.parts {
        let mut first = true;
        for sub in part.subs.iter_mut().flatten() {
            sub.2 = sub_cull_mode(sub.0, sub.1);
            if first && sub.0 & 2 != 0 {
                first = false;
                part.w64 = e.a12210(id);
                id += 1;
            }
        }
    }
    for &(_, has) in &m.meshes {
        if has {
            m.flags |= 0x800000;
        }
    }
    for mesh in &mut m.meshes {
        mesh.0 = mode;
    }
    m.w310 = 0;
    if kind20 {
        m.flags |= 0x20;
    }
    true
}

// ---------------------------------------------------------------------------
// Pass submission (0x00A18040 .. 0x00A18770)
// ---------------------------------------------------------------------------

/// Draw callback handed to `FUN_00A212C0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassCb {
    /// `0x00A16F10` (upload then draw).
    A16F10,
    /// `LAB_00A170D0`.
    L170d0,
    /// `LAB_00A17200`.
    L17200,
    /// `LAB_00A17540`.
    L17540,
}

/// One `FUN_00A212C0(pass, key, cb, rec + 0xC, flag)` call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Submit {
    pub pass: u32,
    pub key: u32,
    pub cb: PassCb,
    pub flag: u32,
}

const fn sub(pass: u32, key: u32, cb: PassCb, flag: u32) -> Submit {
    Submit { pass, key, cb, flag }
}

/// Mesh (0x560 record) fields read by `0x00A18040`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PassMesh {
    pub w460: u32,
    pub has474: bool,
    pub has478: bool,
    /// `(+0x470)+0x60`.
    pub w470_60: u32,
    pub w508: u32,
    pub w50c: u32,
    pub w510: f32,
    pub w51c: u32,
}

/// Model fields read by `0x00A18040`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PassModel {
    pub flags: u32,
    pub w310: u32,
    pub w45c: f32,
    pub w4b4: u32,
    /// `(+0x330)+0xDC`.
    pub src_dc: u32,
}

/// Globals read by `0x00A18040`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PassGlobals {
    pub g84: u32,
    pub g88: u32,
    pub g1f4c: u32,
    pub g1fe4: u32,
    pub g1fe8: u32,
    /// `FUN_009CD310(0x2C)`.
    pub cap2c: bool,
}

/// Original: 0x00A18040 (mesh pass selection). `rec` is the draw entry's
/// first two words, `a30560(dist, base)` builds the depth key and `a0c560`
/// runs when the +0x478 pass is taken with `G88 & 0x40000000`.
pub fn mesh_passes(
    m: &PassModel,
    me: &PassMesh,
    g: &PassGlobals,
    rec: [u32; 2],
    mut dist: f32,
    p5: u32,
    a30560: impl Fn(f32, u32) -> u32,
    a0c560: impl FnOnce(),
) -> Vec<Submit> {
    let mut out = Vec::new();
    match me.w508 {
        0 => {
            let (mut pass, key, mut u5);
            if me.w51c & 0x400000 != 0 {
                if me.w460 != 0 && g.g84 & 0x80000 != 0 {
                    return out;
                }
                pass = 0x42;
                key = 0;
                u5 = 0;
            } else if m.w310 != 0 {
                dist += me.w510;
                pass = 0x51;
                key = a30560(dist, me.w50c);
                u5 = 0;
            } else if rec[1] == 2 {
                pass = 0x51;
                u5 = if me.has474 { m.flags & 0x200000 } else { 0 };
                dist += me.w510;
                if m.w45c < 1.0 {
                    key = a30560(dist, me.w50c.wrapping_add(0x400));
                    u5 = 0;
                } else {
                    key = a30560(dist, me.w50c);
                    if g.cap2c {
                        if me.w460 != 0 {
                            pass = 0x1B;
                        }
                        if m.flags & 0x400000 != 0 && me.w51c & 0x80000 == 0 {
                            pass = if me.w460 != 0 { 0x1B } else { 0x40 };
                            u5 = 0;
                        }
                    }
                }
            } else {
                let u2 = me.w460;
                if u2 & 0x0FFF_FFFF == 0 || !g.cap2c || g.g1f4c != 0 || u2 & 0xF000_0000 != 0 {
                    key = (m.src_dc & 0x2FF) | ((rec[0] & 0x2FF) << 10);
                    pass = 0x40;
                    u5 = if me.has474 { m.flags & 0x100000 } else { 0 };
                } else {
                    u5 = 0;
                    pass = 0x1B;
                    key = p5;
                    if u2 == 8 {
                        out.push(sub(0x1C, 0x400, PassCb::L170d0, 1));
                    }
                }
            }
            if g.g84 & 0x40000 != 0
                && (m.flags & 0x20 != 0 || g.g1fe4 != 0)
                && (g.g1fe8 != 0 || pass != 0x51 || me.w470_60 != 0)
            {
                out.push(sub(pass, key, PassCb::A16F10, 0));
            }
            out.push(sub(pass, key, PassCb::A16F10, 1));
            if u5 != 0 {
                let p = if m.w4b4 & 0xF0000 == 0x10000 { 0x1A } else { 0x1C };
                out.push(sub(p, p5, PassCb::L170d0, 1));
                out.push(sub(0x15, p5, PassCb::L170d0, 1));
            }
        }
        1 => out.push(sub(0x4B, me.w50c, PassCb::A16F10, 1)),
        2 => out.push(sub(0x4C, me.w50c, PassCb::A16F10, 1)),
        _ => {}
    }
    if g.g84 & 0x4000_0000 != 0 && me.has478 {
        if g.g88 & 0x4000_0000 != 0 {
            a0c560();
        }
        out.push(sub(0x49, p5, PassCb::L17540, 1));
    }
    out
}

/// Original: 0x00A183C0 (shadow passes). Bits 8 / 4 / 2 / 1 of byte +0x472
/// mask cascades 3 / 2 / 1 / 0; `a21250(idx)` is `FUN_00A21250(&pass, idx, 0)`.
pub fn shadow_passes(b472: u8, key: u32, mut a21250: impl FnMut(u32) -> Option<u32>) -> Vec<Submit> {
    let mut out = Vec::new();
    for (bit, idx) in [(8u8, 3u32), (4, 2), (2, 1), (1, 0)] {
        if b472 & bit == 0 {
            if let Some(pass) = a21250(idx) {
                out.push(sub(pass, key, PassCb::L17200, 1));
            }
        }
    }
    out
}

/// Original: 0x00A184C0 (lod / shadow key part). `side` is the camera plane
/// test; `fdbc60` is the exe's `FUN_00FDBC60` result (its operands are not
/// recoverable from the listing, so the caller supplies it); `max` is 0xFFF
/// for the lod key and 0x7F for the shadow key.
pub fn depth_key(side: f32, threshold: f32, fdbc60: impl FnOnce() -> i32, max: i32) -> u32 {
    if side > threshold {
        fdbc60().clamp(0, max) as u32
    } else {
        0
    }
}

/// One 0x44-stride draw entry at +0x474.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DrawEntry {
    pub mesh: usize,
    pub main: bool,
    pub shadow: bool,
}

/// Original: 0x00A184C0 (mesh loop). `lod` / `shadow` come from
/// `depth_key`; bit 0x10000 is added to `lod` without flag 0x400. Entry 0
/// sets flag 0x800 from its mesh; `vis(mesh)` is `FUN_00BC3C20` (only asked
/// when +0x460 != 0 and `DAT_01BE8E54`), whose answer sets or clears the top
/// nibble of +0x460; `main` / `shadow` run `0x00A18040` / `0x00A183C0`.
pub fn model_draw_meshes(
    flags: &mut u32,
    entries: &[DrawEntry],
    w460: &mut [u32],
    g84: u32,
    g8e54: bool,
    mut lod: u32,
    shadow: u32,
    mut vis: impl FnMut(usize) -> bool,
    mut main: impl FnMut(usize, &DrawEntry, u32),
    mut shadow_fn: impl FnMut(usize, &DrawEntry, u32),
) {
    if *flags & 0x400 == 0 {
        lod |= 0x10000;
    }
    for (i, en) in entries.iter().enumerate() {
        if i == 0 {
            if w460[en.mesh] != 0 && g84 & 0x80000 != 0 {
                *flags |= 0x800;
            } else {
                *flags &= !0x800;
            }
        }
        if en.main {
            if w460[en.mesh] != 0 && g8e54 {
                if vis(en.mesh) {
                    w460[en.mesh] |= 0xF000_0000;
                } else {
                    w460[en.mesh] &= 0x0FFF_FFFF;
                }
            }
            main(i, en, lod);
        }
        if en.shadow {
            shadow_fn(i, en, shadow);
        }
    }
}

/// What `0x00A18770` draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawPath {
    /// Flag 0x40000: only `FUN_00A0AAD0`.
    A0aad0,
    /// Flag 8: frame set-up only.
    None,
    /// `0x00A184C0` (byte +0x44E == -1).
    Meshes,
    /// `FUN_00A0B420(a, b, 0, 0x00A16F10)`.
    Passes(u32, u32),
}

/// Original: 0x00A18770 (cModel draw). Except for `A0aad0`, the caller first
/// runs `0x00A13040` and `FUN_00A0B370(flags & 0x80)`.
pub fn draw_path(flags: u32, b44e: i8) -> DrawPath {
    if flags & 0x40000 != 0 {
        return DrawPath::A0aad0;
    }
    if flags & 8 != 0 {
        return DrawPath::None;
    }
    if flags & 0x0800_0000 != 0 {
        return DrawPath::Passes(0x66, 0x66);
    }
    match b44e {
        -1 => DrawPath::Meshes,
        0 => DrawPath::Passes(2, 3),
        1 => DrawPath::Passes(4, 5),
        _ => DrawPath::None,
    }
}

/// Original: 0x00A19070 (cModel submit). `a134e0` / `a135c0` are the cull and
/// fade steps; the second block (fade, pending bone upload, `FUN_00A0BFF0`)
/// is skipped only when bytes +0x470 and +0x471 are set and +0x472 has 0x80.
pub fn model_submit(
    flags: &mut u32,
    b470: u8,
    b471: u8,
    b472: u8,
    a134e0: impl FnOnce(),
    a135c0: impl FnOnce(),
    upload: impl FnOnce(),
    a0bff0: impl FnOnce(),
) {
    a134e0();
    if b470 == 0 || b472 & 0x80 == 0 || b471 == 0 {
        a135c0();
        if *flags & 0x10000 != 0 {
            // FUN_00A0C350 then 0x00A15BC0(owner, owner + 0x350).
            upload();
            *flags &= !0x10000;
        }
        a0bff0();
    }
}

/// Original: 0x00A19180. `d467a0` is `FUN_00D467A0`; on its success the exe
/// sets 0x1000 and submits once more before the common submit.
pub fn ctx_submit(ctx_on: bool, ctx_is_model: bool, flags: &mut u32, d467a0: impl FnOnce() -> bool, mut submit: impl FnMut(&mut u32)) {
    if !ctx_on {
        return;
    }
    if ctx_is_model && *flags & 0x100000 != 0 {
        if d467a0() {
            *flags |= 0x1000;
            submit(flags);
        } else {
            *flags |= 0x200000;
        }
    }
    submit(flags);
}

// ---------------------------------------------------------------------------
// cParts / cModel resets and dtors (0x00A193C0 .. 0x00A19870)
// ---------------------------------------------------------------------------

/// cParts words 0x54..0x68 reset by `0x00A193C0`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartsBase {
    pub w54: [u32; 12],
    pub w60: [f32; 4],
    pub w64: u32,
    pub w65: f32,
    pub w66: u32,
    pub w67: u32,
    pub w68: u32,
}

impl Default for PartsBase {
    fn default() -> Self {
        Self { w54: [0; 12], w60: [-1.0; 4], w64: 0, w65: 0.85, w66: 0, w67: 0, w68: 1 }
    }
}

/// Original: 0x00A193C0 (cParts base reset): `FUN_00A07600`, `0x00A159C0`,
/// then the default words (the cModelBase / cParts vtable stores are the
/// type itself here).
pub fn parts_reset(p: &mut PartsBase, a07600: impl FnOnce(), a159c0: impl FnOnce()) {
    a07600();
    a159c0();
    *p = PartsBase::default();
}

/// cModel words 0x117..0x11C and bytes 0x472 / 0x473 reset by `0x00A19540`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelTail {
    pub w117: f32,
    pub w118: f32,
    pub w119: u32,
    pub w11a: i32,
    pub w11b: u32,
    pub w11c: u16,
    pub b472: u8,
    pub b473: u8,
}

impl Default for ModelTail {
    fn default() -> Self {
        Self { w117: 1.0, w118: 0.3, w119: 1, w11a: -1, w11b: 0, w11c: 0, b472: 0, b473: 0xFF }
    }
}

/// Original: 0x00A19540 (cModel dtor body): `0x00A17B70`, the tail defaults,
/// then `0x00A193C0`.
pub fn model_dtor(t: &mut ModelTail, a17b70: impl FnOnce(), a193c0: impl FnOnce()) {
    a17b70();
    *t = ModelTail::default();
    a193c0();
}

/// Original: 0x00A19620 (cache entry init) over the entry's words:
/// 0..3, 0x3C..0x40, 0x46..0x49, 0x4B and 0x4C are zeroed around
/// `FUN_00A06CD0` and `FUN_00A06470`.
pub fn cache_entry_init(w: &mut [u32; 0x7C], a06cd0: impl FnOnce(), a06470: impl FnOnce()) {
    w[0..4].fill(0);
    w[0x3C..=0x40].fill(0);
    a06cd0();
    w[0x46..=0x49].fill(0);
    w[0x4B] = 0;
    w[0x4C] = 0;
    a06470();
}

/// Original: 0x00A196D0 / 0x00A196F0 (deleting dtors of cParts / cModel):
/// `body` (`0x00A193C0` / `0x00A19540`), then `FUN_00DD4920` when bit 0 of
/// `p2` is set.
pub fn deleting_dtor(p2: u8, body: impl FnOnce(), free: impl FnOnce()) {
    body();
    if p2 & 1 != 0 {
        free();
    }
}

/// Original: 0x00A19870 (cache entry dtor): `0x00A16210`, `0x00A147A0`,
/// `FUN_00A06CD0`, bytes +0xE0..+0xF3 zeroed (words 0x38..0x3C), then the
/// optional free.
pub fn cache_entry_dtor(w: &mut [u32; 0x7C], p2: u8, a16210: impl FnOnce(), a147a0: impl FnOnce(), a06cd0: impl FnOnce(), free: impl FnOnce()) {
    a16210();
    a147a0();
    a06cd0();
    w[0x38..=0x3C].fill(0);
    if p2 & 1 != 0 {
        free();
    }
}

// ---------------------------------------------------------------------------
// Model-data cache (pool 0x0189EF28, list 0x01B7B390.., tree 0x01B7B398)
// ---------------------------------------------------------------------------

/// Original: 0x00A18940 (cache start-up): `FUN_00A04F60`, `0x00A15F50`
/// (pool alloc), `FUN_00DD7240`, then the list / tree words are cleared.
pub fn cache_start(c: &mut ModelCache, a04f60: impl FnOnce(), a15f50: impl FnOnce() -> bool, dd7240: impl FnOnce()) -> bool {
    a04f60();
    if !a15f50() {
        return false;
    }
    dd7240();
    c.count = 0;
    c.head = None;
    c.tree.root = None;
    true
}

/// Original: 0x00A18980 (cache shut-down): `FUN_00DD3D90(pool, 0)` when the
/// pool is set and owned, the six pool words cleared, then `FUN_00DD7270`.
pub fn cache_stop(pool: &mut Option<Vec<[u8; 0x1F0]>>, owned: &mut bool, dd3d90: impl FnOnce(), dd7270: impl FnOnce()) {
    if pool.is_some() && *owned {
        dd3d90();
    }
    *pool = None;
    *owned = false;
    dd7270();
}

/// Original: 0x00A198D0 (pool free): only slots inside the pool are
/// destroyed (`0x00A19870(0)`) and returned (`FUN_00A0CF50`).
pub fn pool_free(pool_len: Option<usize>, slot: usize, dtor: impl FnOnce(), a0cf50: impl FnOnce()) -> bool {
    match pool_len {
        Some(n) if slot < n => {
            dtor();
            a0cf50();
            true
        }
        _ => false,
    }
}

/// One cache slot's list words (+0x1C8 key, +0x1CC prev, +0x1D0 next).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CacheSlot {
    pub key: u32,
    pub prev: Option<usize>,
    pub next: Option<usize>,
}

/// The model-data cache: slots in the pool, the use list and the tree.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModelCache {
    pub slots: Vec<CacheSlot>,
    pub tree: Rb,
    pub head: Option<usize>,
    pub count: i32,
}

impl ModelCache {
    pub fn new(n: usize) -> Self {
        Self { slots: vec![CacheSlot::default(); n], tree: Rb { nodes: vec![RbNode::default(); n], root: None }, head: None, count: 0 }
    }
}

/// Engine callees of `0x00A19920` / `0x00A19A90`.
pub trait CacheEngine {
    /// `FUN_00A0CFA0` (+ `0x00A19620`): a free slot.
    fn take_slot(&mut self) -> Option<usize>;
    /// `0x00A163B0(slot + 0x10, key, p2, slot, &DAT_01B7C1C0)`.
    fn load(&mut self, slot: usize, key: u32, p2: u32) -> bool;
    /// `FUN_00DD5650(msg)`: `0x0165CA88` load failed, `0x0165CAD0` no slot.
    fn log(&mut self, msg: u32);
    /// `0x00A198D0(slot)`.
    fn free(&mut self, slot: usize);
    /// `LAB_00A0C790(a, b)` over slot keys: true sends `b` left of `a`.
    fn cmp(&self, a: u32, b: u32) -> bool;
    /// Evict: +0xF0..+0x100 zeroed, `FUN_00A06CD0`, `0x00A16210`.
    fn unload(&mut self, slot: usize);
    /// `FUN_00A0D040` / `FUN_00A0D120` for `0x00A14400`.
    fn transplant(&mut self, t: &mut Rb, u: usize, v: Option<usize>);
    fn fixup(&mut self, t: &mut Rb, x: Option<usize>, red: bool);
}

/// Original: 0x00A19920 (cache lookup / load). Returns the slot (the exe
/// returns slot + 0x10). The tree is walked by +0x1C8: a node whose key is
/// below `key` goes to +8 (left), otherwise +0xC.
// DEVIATION: the exe wraps this in critical section 0x01B7B4D0 when
// DAT_01B7B4E8 is set; the port relies on `&mut` exclusivity instead.
pub fn cache_get(c: &mut ModelCache, e: &mut impl CacheEngine, key: u32, p2: u32) -> Option<usize> {
    let mut n = c.tree.root;
    while let Some(i) = n {
        let k = c.slots[i].key;
        if k == key {
            return Some(i);
        }
        n = if k < key { c.tree.nodes[i].left } else { c.tree.nodes[i].right };
    }
    let Some(s) = (if c.slots.is_empty() { None } else { e.take_slot() }) else {
        e.log(0x0165_CAD0);
        return None;
    };
    if !e.load(s, key, p2) {
        e.log(0x0165_CA88);
        e.free(s);
        return None;
    }
    c.slots[s].key = key;
    if let Some(h) = c.head {
        c.slots[h].prev = Some(s);
    }
    c.slots[s].prev = None;
    c.slots[s].next = c.head;
    c.count += 1;
    c.head = Some(s);
    let keys: Vec<u32> = c.slots.iter().map(|x| x.key).collect();
    let cmp = |a: usize, b: usize| e.cmp(keys[a], keys[b]);
    rb_insert(&mut c.tree, s, Some(&cmp));
    Some(s)
}

/// Original: 0x00A19A90 (evict key range): walks the list from the head for
/// the starting count and drops every slot with `base <= key < base + len`.
// DEVIATION: same critical-section note as `cache_get`.
pub fn cache_evict(c: &mut ModelCache, e: &mut impl CacheEngine, base: u32, len: u32) {
    let n = c.count;
    let mut cur = c.head;
    for _ in 0..n.max(0) {
        let Some(s) = cur else { break };
        let next = c.slots[s].next;
        let k = c.slots[s].key;
        if base <= k && k < base.wrapping_add(len) {
            match c.slots[s].prev {
                Some(p) => c.slots[p].next = next,
                None => c.head = next,
            }
            if let Some(nx) = next {
                c.slots[nx].prev = c.slots[s].prev;
            }
            c.slots[s] = CacheSlot::default();
            c.count -= 1;
            e.unload(s);
            {
                let cell = std::cell::RefCell::new(&mut *e);
                rb_remove(&mut c.tree, s, |t, u, v| cell.borrow_mut().transplant(t, u, v), |t, x, red| cell.borrow_mut().fixup(t, x, red));
            }
            // A19870(0) + FUN_00A0CF50 for in-pool slots, i.e. 0x00A198D0.
            e.free(s);
        }
        cur = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_quaternion_identity_and_z90() {
        assert_eq!(rotation_quaternion([0.0, 0.0, 0.0, 1.0]), IDENTITY);
        let s = std::f32::consts::FRAC_1_SQRT_2;
        let m = rotation_quaternion([0.0, 0.0, s, s]);
        assert!((m[1] - 1.0).abs() < 1e-6 && (m[4] + 1.0).abs() < 1e-6);
    }

    #[test]
    fn palette_alloc_sizes_and_release() {
        let mut p = PaletteSlots::default();
        let mut asked = Vec::new();
        assert!(palette_alloc(&mut p, 3, 2, 7, |b| {
            asked.push(b);
            true
        }));
        assert_eq!(asked, vec![3 * 0x30, 2 * 0xA8]);
        assert_eq!((p.n_mats, p.n_entries, p.w8c), (3, 2, 7));
        let mut frees = 0;
        let mut destroyed = Vec::new();
        palette_release(&mut p, |_| frees += 1, |_| {}, |i| destroyed.push(i));
        assert_eq!(frees, 4);
        assert_eq!(destroyed, vec![1, 0]);
        assert_eq!(p, PaletteSlots { w8c: 7, ..PaletteSlots::default() });
        assert!(palette_alloc(&mut p, 0, 5, 0, |_| panic!("no alloc for zero counts")));
    }

    #[test]
    fn schedule_jobs_modes() {
        let mut calls = Vec::new();
        let mut w40 = 0;
        schedule_jobs(&3, &mut w40, 0, true, |f| calls.push(f), |t| assert_eq!(t, 1));
        assert_eq!(calls, vec![JobFn::Worker, JobFn::A0C900]);
        assert_eq!(w40, 3);
        calls.clear();
        schedule_jobs(&1, &mut w40, 4, false, |f| calls.push(f), |_| {});
        assert_eq!(calls, vec![JobFn::Drain]);
        calls.clear();
        schedule_jobs(&0, &mut w40, 4, false, |f| calls.push(f), |_| {});
        assert!(calls.is_empty() && w40 == 0);
    }

    #[test]
    fn model_data_load_offsets() {
        let h = WmbBounds { a: (0x10, 2), b: 0x20, c: (0x30, 0), w_e: 9, ..Default::default() };
        let p = model_data_load(0x1000, &h, 5, || true).unwrap();
        assert_eq!((p.a, p.b, p.c, p.w38, p.dc), ((0x1010, 2), 0x1020, (0, 0), 9, 5));
        assert!(model_data_load(0, &WmbBounds { flags_c: 2, ..Default::default() }, 0, || true).is_none());
        assert!(model_data_load(0, &h, 0, || false).is_none());
    }

    #[test]
    fn teardown_order() {
        use TeardownStep::*;
        assert_eq!(
            model_teardown(Some(true), Some(2), true, true),
            vec![A07600, PaletteRelease, PartsFreeRaw, BatchRelease(1), BatchRelease(0), BatchesFree, Obj34cRelease, SrcRelease]
        );
        assert_eq!(model_teardown(Some(false), None, false, false), vec![A07600, PaletteRelease, PartsDestroy]);
    }

    #[test]
    fn palette_bind_stops_on_failure() {
        assert!(!palette_bind(2, &[(1, 0)], || false, |_, _, _| true));
        let mut seen = Vec::new();
        assert!(!palette_bind(2, &[(1, 2), (3, 4), (5, 6)], || true, |i, w, b| {
            seen.push((i, w, b));
            i != 1
        }));
        assert_eq!(seen, vec![(0, 1, 2), (1, 3, 4)]);
        assert!(palette_bind(0, &[], || true, |_, _, _| false));
    }

    #[derive(Default)]
    struct Bind {
        calls: Vec<&'static str>,
        a06de0: u32,
        bone: Option<i16>,
    }
    impl BindEngine for Bind {
        fn a0a680(&mut self) -> bool {
            self.calls.push("a0a680");
            true
        }
        fn alloc_34c(&mut self) -> bool {
            self.calls.push("34c");
            true
        }
        fn texture_bind(&mut self, _: u32, _: u32) -> bool {
            self.calls.push("tex");
            true
        }
        fn alloc_batches(&mut self) -> bool {
            true
        }
        fn alloc_meshes(&mut self) -> bool {
            true
        }
        fn palette_bind(&mut self) -> bool {
            true
        }
        fn a07960(&mut self, p5: u32) {
            assert_eq!(p5, 3);
            self.calls.push("a07960");
        }
        fn src_add_ref(&mut self) {
            self.calls.push("ref");
        }
        fn a06de0(&mut self) -> u32 {
            self.a06de0
        }
        fn attach(&mut self, bone: i16) {
            self.bone = Some(bone);
        }
    }

    #[test]
    fn model_bind_paths() {
        let mut s = BindState::default();
        let mut e = Bind { a06de0: 0xFFF, ..Default::default() };
        assert!(model_bind(&mut s, &mut e, [1; 8], true, 7, 8, 2, 3, Some(5)));
        assert_eq!(e.calls, vec!["a0a680", "34c", "tex", "a07960", "ref"]);
        assert_eq!((s.w348, s.w344, s.flags, e.bone), (7, 8, 0x10002, Some(5)));
        let mut s = BindState::default();
        let mut e = Bind::default();
        assert!(model_bind(&mut s, &mut e, [0; 8], false, 0, 0, 1, 1, Some(5)));
        assert_eq!(e.calls, vec!["a0a680"]);
        assert_eq!((s.flags, e.bone), (2, Some(0)));
    }

    #[test]
    fn bones_refresh_and_root_update() {
        let mut f = 0;
        let mut ran = false;
        bones_refresh(false, 0, 6, &mut f, || ran = true);
        assert!(!ran && f == 0x10000);
        bones_refresh(false, 0, 4, &mut f, || ran = true);
        assert!(ran);
        let mut ran = false;
        bones_refresh(true, 1, 0, &mut f, || ran = true);
        assert!(!ran);
        root_update(true, || panic!("parented models skip 0x00A165B0"));
    }

    #[test]
    fn model_release_skips_empty_handles() {
        let mut m = ModelOwned { entries474: Some(vec![4, -1, 9]), has370: true, buf450: Some(vec![1]) };
        let mut freed = Vec::new();
        let order = std::cell::RefCell::new(Vec::new());
        model_release(
            &mut m,
            |h| freed.push(h),
            || order.borrow_mut().push(1),
            || order.borrow_mut().push(2),
            || order.borrow_mut().push(3),
        );
        assert_eq!(freed, vec![4, 9]);
        assert_eq!(order.into_inner(), vec![1, 2, 3]);
        assert_eq!(m, ModelOwned::default());
    }

    #[test]
    fn init_pieces() {
        let o = InitOpts { o1c: true, o18: true, ..Default::default() };
        assert_eq!(init_flags(0x2000180, &o), 0x1000010 | 0x80 & 0 | 0x1000010);
        assert_eq!(sub_cull_mode(0x1000, [0.0; 3]), 1);
        assert_eq!(sub_cull_mode(0, [1.0, 1.0, 1.0]), 3);
        assert_eq!(sub_cull_mode(0, [-1.0, 1.0, 1.0]), 2);
        assert_eq!(sub_cull_mode(0, [-1.0, -1.0, 1.0]), 3);
        let no = |_| false;
        assert_eq!(mesh_mode(0x20095, no, no, || true), 0);
        assert_eq!(mesh_mode(0x20200, no, no, || true), 2);
        assert_eq!(mesh_mode(0x20200, |_| true, no, || true), 0);
        assert_eq!(mesh_mode(0x10850, no, no, || true), 4);
        assert_eq!(mesh_mode(0x10A0F, no, no, || true), 4);
        assert_eq!(mesh_mode(0x30001, no, no, || true), 2);
        assert_eq!(mesh_mode(0x30001, no, no, || false), 0);
        assert_eq!(mesh_mode(0x30001, no, |_| true, || true), 0);
        assert_eq!(mesh_mode(0x50001, no, no, || true), 0);
        assert!(kind_sets_0x20(0x60010) && !kind_sets_0x20(0x40010));
    }

    #[derive(Default)]
    struct Init {
        ids: Vec<i32>,
    }
    impl InitEngine for Init {
        fn a17b70(&mut self) {}
        fn a17860(&mut self) -> bool {
            true
        }
        fn a12750(&mut self) -> bool {
            true
        }
        fn a12b20(&mut self) {}
        fn alloc(&mut self, bytes: usize) -> bool {
            bytes == 8
        }
        fn a12210(&mut self, id: i32) -> u32 {
            self.ids.push(id);
            id as u32
        }
        fn wire(&mut self) {}
    }

    #[test]
    fn model_init_parts_and_meshes() {
        let part = |w| InitPart { subs: vec![None, Some((0, [1.0; 3], 0)), Some((w, [1.0; 3], 0))], w64: 0 };
        let mut m = InitModel { parts: vec![part(2), part(0)], meshes: vec![(0, false), (0, true)], ..Default::default() };
        let mut e = Init::default();
        assert!(model_init(&mut m, &mut e, &InitOpts { o14: true, ..Default::default() }, 2, 4, true));
        assert_eq!(e.ids, vec![0x4A0]);
        assert_eq!((m.parts[0].w64, m.parts[1].w64), (0x4A0, 0));
        assert_eq!(m.parts[0].subs[2].unwrap().2, 3);
        assert_eq!(m.meshes, vec![(4, false), (4, true)]);
        assert_eq!((m.w340, m.w464, m.w454, m.flags), (4, 2, 2, 0x800020));
        let mut m = InitModel::default();
        assert!(!model_init(&mut m, &mut e, &InitOpts::default(), 3, 0, false));
    }

    #[test]
    fn mesh_pass_selection() {
        let k = |d: f32, b: u32| d as u32 + b;
        let g = PassGlobals { cap2c: true, ..Default::default() };
        let m = PassModel { src_dc: 0x301, ..Default::default() };
        let me = PassMesh::default();
        let v = mesh_passes(&m, &me, &g, [0x402, 0], 0.0, 9, k, || {});
        assert_eq!(v, vec![Submit { pass: 0x40, key: 0x201 | (0x002 << 10), cb: PassCb::A16F10, flag: 1 }]);
        let me8 = PassMesh { w460: 8, ..Default::default() };
        let v = mesh_passes(&m, &me8, &g, [0, 0], 0.0, 9, k, || {});
        assert_eq!(v[0], Submit { pass: 0x1C, key: 0x400, cb: PassCb::L170d0, flag: 1 });
        assert_eq!(v[1], Submit { pass: 0x1B, key: 9, cb: PassCb::A16F10, flag: 1 });
        let mt = PassModel { w45c: 0.5, ..m };
        let mesh = PassMesh { w510: 2.0, w50c: 1, ..Default::default() };
        let v = mesh_passes(&mt, &mesh, &g, [0, 2], 1.0, 0, k, || {});
        assert_eq!(v, vec![Submit { pass: 0x51, key: 3 + 0x401, cb: PassCb::A16F10, flag: 1 }]);
        let skip = PassMesh { w51c: 0x400000, w460: 1, ..Default::default() };
        let g2 = PassGlobals { g84: 0x80000, ..g };
        assert!(mesh_passes(&m, &skip, &g2, [0, 0], 0.0, 0, k, || {}).is_empty());
        let mut hit = false;
        let me478 = PassMesh { w508: 1, w50c: 6, has478: true, ..Default::default() };
        let g3 = PassGlobals { g84: 0x4000_0000, g88: 0x4000_0000, ..g };
        let v = mesh_passes(&m, &me478, &g3, [0, 0], 0.0, 5, k, || hit = true);
        assert!(hit);
        assert_eq!(v, vec![Submit { pass: 0x4B, key: 6, cb: PassCb::A16F10, flag: 1 }, Submit { pass: 0x49, key: 5, cb: PassCb::L17540, flag: 1 }]);
    }

    #[test]
    fn shadow_and_depth_keys() {
        let v = shadow_passes(0b0101, 7, |i| (i != 1).then_some(0x30 + i));
        assert_eq!(v.iter().map(|s| s.pass).collect::<Vec<_>>(), vec![0x33]);
        assert_eq!(depth_key(2.0, 1.0, || 5000, 0xFFF), 0xFFF);
        assert_eq!(depth_key(2.0, 1.0, || -3, 0x7F), 0);
        assert_eq!(depth_key(0.0, 1.0, || panic!("not called"), 0x7F), 0);
    }

    #[test]
    fn draw_meshes_flags_and_visibility() {
        let mut flags = 0;
        let mut w460 = vec![1, 0];
        let entries = [DrawEntry { mesh: 0, main: true, shadow: true }, DrawEntry { mesh: 1, main: true, shadow: false }];
        let mut keys = Vec::new();
        let mut sh = 0;
        model_draw_meshes(&mut flags, &entries, &mut w460, 0x80000, true, 3, 4, |_| true, |_, _, l| keys.push(l), |_, _, s| sh = s);
        assert_eq!(flags, 0x800);
        assert_eq!(w460[0], 0xF000_0001);
        assert_eq!(keys, vec![0x10003, 0x10003]);
        assert_eq!(sh, 4);
    }

    #[test]
    fn draw_path_and_submit() {
        assert_eq!(draw_path(0x40008, 0), DrawPath::A0aad0);
        assert_eq!(draw_path(8, 0), DrawPath::None);
        assert_eq!(draw_path(0x0800_0000, -1), DrawPath::Passes(0x66, 0x66));
        assert_eq!(draw_path(0, -1), DrawPath::Meshes);
        assert_eq!(draw_path(0, 1), DrawPath::Passes(4, 5));
        assert_eq!(draw_path(0, 2), DrawPath::None);
        let mut f = 0x10000;
        let mut up = false;
        model_submit(&mut f, 0, 0, 0, || {}, || {}, || up = true, || {});
        assert!(up && f == 0);
        model_submit(&mut f, 1, 1, 0x80, || {}, || panic!("skipped"), || {}, || panic!("skipped"));
        let mut f = 0x100000;
        let mut n = 0;
        ctx_submit(true, true, &mut f, || true, |_| n += 1);
        assert_eq!((n, f), (2, 0x101000));
        let mut f = 0x100000;
        ctx_submit(true, true, &mut f, || false, |_| n += 1);
        assert_eq!((n, f), (3, 0x300000));
    }

    #[test]
    fn resets_and_entry_words() {
        let mut p = PartsBase { w68: 0, ..Default::default() };
        parts_reset(&mut p, || {}, || {});
        assert_eq!((p.w65, p.w68, p.w60), (0.85, 1, [-1.0; 4]));
        let mut t = ModelTail { b473: 0, ..Default::default() };
        model_dtor(&mut t, || {}, || {});
        assert_eq!((t.w118, t.w11a, t.b473), (0.3, -1, 0xFF));
        let mut w = [1u32; 0x7C];
        cache_entry_init(&mut w, || {}, || {});
        assert_eq!((w[3], w[4], w[0x40], w[0x41], w[0x4A], w[0x4C]), (0, 1, 0, 1, 1, 0));
        let mut w = [1u32; 0x7C];
        let mut freed = false;
        cache_entry_dtor(&mut w, 1, || {}, || {}, || {}, || freed = true);
        assert!(freed && w[0x37] == 1 && w[0x3C] == 0 && w[0x3D] == 1);
        assert!(!pool_free(Some(2), 2, || {}, || {}));
        assert!(!pool_free(None, 0, || {}, || {}));
        assert!(pool_free(Some(2), 1, || {}, || {}));
    }

    #[derive(Default)]
    struct Cache {
        free: Vec<usize>,
        fail_load: bool,
        logs: Vec<u32>,
        unloaded: Vec<usize>,
    }
    impl CacheEngine for Cache {
        fn take_slot(&mut self) -> Option<usize> {
            self.free.pop()
        }
        fn load(&mut self, _: usize, _: u32, _: u32) -> bool {
            !self.fail_load
        }
        fn log(&mut self, msg: u32) {
            self.logs.push(msg);
        }
        fn free(&mut self, slot: usize) {
            self.free.push(slot);
        }
        fn cmp(&self, a: u32, b: u32) -> bool {
            a < b
        }
        fn unload(&mut self, slot: usize) {
            self.unloaded.push(slot);
        }
        fn transplant(&mut self, t: &mut Rb, u: usize, v: Option<usize>) {
            let p = t.nodes[u].parent;
            match p {
                None => t.root = v,
                Some(p) if t.nodes[p].left == Some(u) => t.nodes[p].left = v,
                Some(p) => t.nodes[p].right = v,
            }
            if let Some(v) = v {
                t.nodes[v].parent = p;
            }
        }
        fn fixup(&mut self, _: &mut Rb, _: Option<usize>, _: bool) {}
    }

    #[test]
    fn cache_insert_lookup_evict() {
        let mut c = ModelCache::new(4);
        let mut e = Cache { free: vec![3, 2, 1, 0], ..Default::default() };
        let keys = [50, 20, 80, 30];
        let slots: Vec<_> = keys.iter().map(|&k| cache_get(&mut c, &mut e, k, 0).unwrap()).collect();
        assert_eq!(slots, vec![0, 1, 2, 3]);
        assert_eq!((c.count, c.head), (4, Some(3)));
        for (&k, &s) in keys.iter().zip(&slots) {
            assert_eq!(cache_get(&mut c, &mut e, k, 0), Some(s));
        }
        assert_eq!(cache_get(&mut c, &mut e, 99, 0), None);
        assert_eq!(e.logs, vec![0x0165_CAD0]);
        cache_evict(&mut c, &mut e, 20, 11);
        assert_eq!(c.count, 2);
        assert_eq!(e.unloaded, vec![3, 1]);
        assert_eq!(c.head, Some(2));
        assert_eq!(c.slots[2].next, Some(0));
        assert_eq!(c.slots[0].prev, Some(2));
        assert_eq!(cache_get(&mut c, &mut e, 80, 0), Some(2));
        assert_eq!(cache_get(&mut c, &mut e, 50, 0), Some(0));
        e.fail_load = true;
        assert_eq!(cache_get(&mut c, &mut e, 7, 0), None);
        assert_eq!(e.logs.last(), Some(&0x0165_CA88));
        assert_eq!(c.count, 2);
    }

    #[test]
    fn cache_start_stop() {
        let mut c = ModelCache::new(1);
        c.count = 3;
        c.head = Some(0);
        assert!(cache_start(&mut c, || {}, || true, || {}));
        assert_eq!((c.count, c.head, c.tree.root), (0, None, None));
        let mut pool = Some(vec![[0u8; 0x1F0]; 1]);
        let mut owned = true;
        let mut freed = false;
        cache_stop(&mut pool, &mut owned, || freed = true, || {});
        assert!(freed && pool.is_none() && !owned);
    }
}
