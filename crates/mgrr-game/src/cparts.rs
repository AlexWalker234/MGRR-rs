//! `cParts` (a model's bones) and the small model-data helpers around them
//! (`Engine: chain physics / cParts`, 0x00A04500..0x00A07870).
//!
//! A bone is a 0xB0-byte `cParts`: `+0x10` world matrix (D3D row-major,
//! translation in row 3 = `+0x40`), `+0x50` local position, `+0x60` a second
//! vector, `+0x70` scale, `+0x80` a third vector, `+0x90` rotation (Euler),
//! `+0xA0` id, `+0xA2` flags. A model's bone array keeps the parts, a pointer
//! table, the count (i16) and the owner.

use mgrr_formats::wmb::Bone as WmbBone;

/// One 0xB0-byte bone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Parts {
    /// `+0x10`: world matrix, rows x, y, z, translation.
    pub matrix: [[f32; 4]; 4],
    /// `+0x50`.
    pub pos: [f32; 4],
    /// `+0x60`.
    pub v60: [f32; 4],
    /// `+0x70`.
    pub scale: [f32; 4],
    /// `+0x80`.
    pub v80: [f32; 4],
    /// `+0x90`: rotation.
    pub rot: [f32; 4],
    /// `+0xA0`.
    pub id: u16,
    /// `+0xA2`.
    pub flags: u16,
    /// `+0xA4`.
    pub wa4: u32,
    /// `+0xA8`.
    pub wa8: u32,
}

/// Dirty flags cleared by 0x00A07820.
pub const PARTS_DIRTY: u16 = 0x30;

impl Default for Parts {
    /// Original: 0x00A07410 (`cParts` ctor): identity matrix, positions
    /// (0, 0, 0, 1), scale and `+0x80` (1, 1, 1, 0), id 0xFFFF.
    fn default() -> Self {
        let mut m = [[0.0; 4]; 4];
        for (i, r) in m.iter_mut().enumerate() {
            r[i] = 1.0;
        }
        Self {
            matrix: m,
            pos: [0.0, 0.0, 0.0, 1.0],
            v60: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0, 1.0, 1.0, 0.0],
            v80: [1.0, 1.0, 1.0, 0.0],
            rot: [0.0, 0.0, 0.0, 1.0],
            id: 0xFFFF,
            flags: 0,
            wa4: 0,
            wa8: 0,
        }
    }
}

impl Parts {
    /// Original: 0x00A074D0 (copy a bone): matrix, `+0x50..+0x7C`, rotation
    /// and id; the flags are cleared, or keep the source's bit 4 when
    /// `keep_flag4`. `+0x80` and `+0xA4..` are not copied.
    pub fn copy_from(&mut self, src: &Parts, keep_flag4: bool) {
        self.matrix = src.matrix;
        self.pos = src.pos;
        self.v60 = src.v60;
        self.scale = src.scale;
        self.rot = src.rot;
        self.id = src.id;
        self.flags = if keep_flag4 { src.flags & 4 } else { 0 };
    }
}

/// A model's bone array (`+0` parts, `+4` table, `+8` count, `+0xC` owner).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PartsArray {
    pub parts: Vec<Parts>,
    /// The pointer table (zeroed on allocation).
    pub table: Vec<u32>,
    pub count: i16,
    pub owner: u32,
}

impl PartsArray {
    /// Original: 0x00A07600 (free the parts and the table; count and owner
    /// cleared).
    pub fn free(&mut self) {
        self.parts = Vec::new();
        self.table = Vec::new();
        self.count = 0;
        self.owner = 0;
    }

    /// Original: 0x00A07660 (allocate `count` bones). Frees first; a zero
    /// count succeeds empty, a null owner fails.
    /// DEVIATION: an allocation cannot fail here (the exe returns 0).
    pub fn alloc(&mut self, count: u16, owner: u32) -> bool {
        self.free();
        if count == 0 {
            return true;
        }
        if owner == 0 {
            return false;
        }
        let n = (count as i16).max(0) as usize;
        self.parts = vec![Parts::default(); count as usize];
        self.table = vec![0; n];
        self.count = count as i16;
        self.owner = owner;
        true
    }

    /// Original: 0x00A07750 (`cParts` deleting dtor, array form when bit 2
    /// of `flags` is set). DEVIATION: the vtable resets and the frees are the
    /// Rust drop; only the array form applies to a bone array.
    pub fn delete(self, _flags: u8) {}

    fn live(&mut self) -> impl Iterator<Item = &mut Parts> {
        let n = (self.count.max(0) as usize).min(self.parts.len());
        self.parts.iter_mut().take(n)
    }

    /// Original: 0x00A07820. Clears the dirty flags 0x30 of `root` and of
    /// every bone.
    pub fn clear_dirty(&mut self, root: &mut Parts) {
        root.flags &= !PARTS_DIRTY;
        for p in self.live() {
            p.flags &= !PARTS_DIRTY;
        }
    }

    /// Original: 0x00A07870 (translate the bones and the root by `d`): the
    /// root's matrix translation by xyz and its `+0x50` by all four, every
    /// bone's matrix translation by xyz.
    pub fn translate(&mut self, root: &mut Parts, d: [f32; 4]) {
        for k in 0..3 {
            root.matrix[3][k] += d[k];
        }
        for k in 0..4 {
            root.pos[k] += d[k];
        }
        for p in self.live() {
            for k in 0..3 {
                p.matrix[3][k] += d[k];
            }
        }
    }
}

/// Original: 0x00A07310 (index of the entry whose `+0x20` word is `id` in a
/// list of 0x30-byte entries; −1 when absent).
pub fn index_of_id(ids: &[u32], id: u32) -> i32 {
    ids.iter().position(|&x| x == id).map_or(-1, |i| i as i32)
}

/// Original: 0x00A06DE0 (bone id → index through the three-level table at
/// model data `+0x48`; 0xFFF without a table or for a missing entry). Each
/// level is 4 bits of the id (bits 8..11, 4..7, 0..3); 0xFFFF marks a
/// missing branch. DEVIATION: an index past the table is 0xFFF (the exe
/// reads past it).
pub fn bone_index(table: Option<&[u16]>, id: i16) -> u16 {
    let Some(t) = table else { return 0xFFF };
    let id = id as i32;
    let get = |i: usize| t.get(i).copied().unwrap_or(0xFFFF);
    let l1 = get(((id >> 8) & 0xF) as usize);
    if l1 == 0xFFFF {
        return 0xFFF;
    }
    let l2 = get(((id >> 4) & 0xF) as usize + l1 as usize);
    if l2 == 0xFFFF {
        return 0xFFF;
    }
    t.get((id & 0xF) as usize + l2 as usize).copied().unwrap_or(0xFFF)
}

fn bind_vec(bones: &[WmbBone], n: i32, world: bool) -> (bool, [f32; 4]) {
    if n < 0 {
        return (false, [0.0; 4]);
    }
    match bones.get(n as usize) {
        Some(b) => {
            let v = if world { b.world_position } else { b.local_position };
            (true, [v[0], v[1], v[2], 1.0])
        }
        None => (false, [0.0; 4]),
    }
}

/// Original: 0x00A06E70 (bind local offset of bone `n`, the WMB record's
/// `+8`; w = 1; zeros and false when out of range).
pub fn bind_local(bones: &[WmbBone], n: i32) -> (bool, [f32; 4]) {
    bind_vec(bones, n, false)
}

/// Original: 0x00A06EC0 (bind world position of bone `n`, the WMB record's
/// `+0x14`; w = 1; zeros and false when out of range).
pub fn bind_world(bones: &[WmbBone], n: i32) -> (bool, [f32; 4]) {
    bind_vec(bones, n, true)
}

/// Original: 0x00A06F30 (model data word `+0x5C`).
pub fn data_5c(words: &[u32]) -> u32 {
    words.get(0x17).copied().unwrap_or(0)
}

/// Original: 0x00A06470 (clear a model-part block: words 0, 1, 0xA..0x2C).
pub fn clear_part_block(w: &mut [u32; 0x2D]) {
    w[0] = 0;
    w[1] = 0;
    w[0xA..=0x2C].fill(0);
}

/// Original: 0x00A06CD0 (clear a model header block: words 0..3, 0xD,
/// 0xF..0x33, 0x36, 0x3D, 0x3E zeroed, half-word `+0x38` = 0xFFFF, word
/// 0x37 = −1).
pub fn clear_header_block(w: &mut [u32; 0x3F]) {
    w[0..4].fill(0);
    w[0xD] = 0;
    w[0xF..=0x33].fill(0);
    w[0xE] = (w[0xE] & 0xFFFF_0000) | 0xFFFF;
    w[0x36] = 0;
    w[0x37] = u32::MAX;
    w[0x3D] = 0;
    w[0x3E] = 0;
}

/// A model's mesh arrays freed by 0x00A071E0 (`+0`, `+4`, `+0xC` with
/// `+0x10` entries of 0xC bytes whose first word is an allocation).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MeshArrays {
    pub a: Option<Vec<u8>>,
    pub b: Option<Vec<u8>>,
    pub w8: u32,
    pub lists: Option<Vec<Option<Vec<u8>>>>,
    pub count: i32,
}

impl MeshArrays {
    /// Original: 0x00A071E0 (free a model's mesh arrays and clear the five
    /// words).
    pub fn free(&mut self) {
        *self = Self::default();
    }
}

/// Original: 0x00A04E50 (clear a 7-word block).
pub fn clear7(w: &mut [u32; 7]) {
    *w = [0; 7];
}

/// Original: 0x00A04E70 (empty).
pub fn nop_a04e70() {}

/// Original: 0x00A04F60 (dequantisation table at `DAT_01B7B3A0`): entry k
/// (0..32) is 2^(k − 15); entries 32..64 are the negated copies.
pub fn dequant_table_a04f60() -> [f32; 64] {
    let mut t = [0.0f32; 64];
    for k in 0..32 {
        let v = if k < 15 { 1.0 / (1u32 << (15 - k)) as f32 } else { (1u32 << (k - 15)) as f32 };
        t[k] = v;
        t[k + 32] = -v;
    }
    t
}

/// `cObjReadManager`'s hooked-load watch (`+0` id, −1 = none; `+4` the
/// argument; `+8` frames waited).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HookLoading {
    pub id: i32,
    pub arg: u32,
    pub frames: u32,
}

/// Frames 0x00A04670 waits before it gives up.
pub const HOOK_LOADING_TIMEOUT: u32 = 300;

/// Engine calls of 0x00A04670.
pub trait HookLoadingHost {
    /// 0x00A00CA0(id, arg): the hooked object's data is ready.
    fn ready(&mut self, id: i32, arg: u32) -> bool;
    /// 0x00DD5650 with "cObjReadManager::updateHookLoading ID:%08X DATA IS TIMEOUT".
    fn warn_timeout(&mut self, id: i32);
    /// 0x00E9C110(1): resume the read system.
    fn resume_read(&mut self);
    /// 0x00A4A6D0: resume the loader.
    fn resume_loader(&mut self);
}

impl HookLoading {
    /// Original: 0x00A04670 (`cObjReadManager::updateHookLoading`). Counts a
    /// frame; when the data is ready or more than 300 frames passed (warned),
    /// the watch ends and the read system and the loader resume.
    pub fn update(&mut self, host: &mut impl HookLoadingHost) {
        if self.id == -1 {
            return;
        }
        self.frames += 1;
        if host.ready(self.id, self.arg) || self.frames > HOOK_LOADING_TIMEOUT {
            if self.frames > HOOK_LOADING_TIMEOUT {
                host.warn_timeout(self.id);
            }
            self.id = -1;
            host.resume_read();
            host.resume_loader();
        }
    }
}

/// Engine calls of 0x00A04500.
pub trait EffectBindHost {
    /// Object id `+0x4B0`.
    fn object_id(&self) -> u32;
    /// `+0x490` (the object's parameter block) is set.
    fn has_params(&self) -> bool;
    /// 0x009F9F80(0xC4): parameter 0xC4 (byte).
    fn param_c4(&mut self) -> u8;
    /// 0x009FA070(0xA0): parameter 0xA0, `None` when absent.
    fn param_a0(&mut self) -> Option<u8>;
    /// 0x00E00F00(id, variant) (thunk): the object's effect pack exists.
    fn pack(&mut self, id: u32, variant: u8) -> bool;
    /// `+0x4DC` is set.
    fn has_controller(&self) -> bool;
    /// 0x00DD3500(0xB0) + 0x00EAA060: a new `cEspControler` into `+0x4DC`;
    /// false when out of memory.
    fn new_controller(&mut self) -> bool;
    /// 0x00DD5650 with the object's name (0x009F8EA0) and the message.
    fn warn(&mut self, msg: EffectBindWarn);
    /// 0x00E01CA0, 0x00DFFB20(`+0x4DC`), then 0x00E028C0(`+0x4F0`,
    /// variant): start on the model; its result is returned.
    fn start(&mut self, variant: u8) -> u32;
}

/// Warnings of 0x00A04500.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectBindWarn {
    /// `DAT_0163E20C`: an object id outside the pack ranges.
    BadId(u32),
    /// `DAT_0165C458`: the controller could not be created.
    NoMemory,
    /// `DAT_0165C49C`: the controller already exists.
    Exists,
}

/// Original: 0x00A04500 (start the model's effect pack binding). Object id
/// 0x7C0000 uses pack 0; ids below 0x10000 or in 0xE0000000..0xE00FFFFF are
/// warned. With a parameter block: parameter 0xC4 set → 0; the variant is
/// parameter 0xA0 + 0x31 when present and non-zero. Without the pack → 0; an
/// existing controller warns and returns 0.
pub fn start_effect_binding(host: &mut impl EffectBindHost) -> u32 {
    let mut id = host.object_id();
    if id == 0x7C_0000 {
        id = 0;
    } else if id < 0x10000 || id.wrapping_add(0xE000_0000) < 0x10_0000 {
        host.warn(EffectBindWarn::BadId(id));
    }
    let mut variant = 0u8;
    if host.has_params() {
        if host.param_c4() != 0 {
            return 0;
        }
        if let Some(v) = host.param_a0() {
            if v != 0 {
                variant = v.wrapping_add(b'1');
            }
        }
    }
    if !host.pack(id, variant) {
        return 0;
    }
    if !host.has_controller() {
        if !host.new_controller() {
            host.warn(EffectBindWarn::NoMemory);
        }
        return host.start(variant);
    }
    host.warn(EffectBindWarn::Exists);
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bone_index_levels() {
        // level 1 at 0..16, level 2 for 0x1xx at 16..32, level 3 at 32..48.
        let mut t = vec![0xFFFFu16; 48];
        t[1] = 16;
        t[16 + 2] = 32;
        t[32 + 5] = 7;
        assert_eq!(bone_index(Some(&t), 0x125), 7);
        assert_eq!(bone_index(Some(&t), 0x225), 0xFFF);
        assert_eq!(bone_index(None, 0x125), 0xFFF);
    }

    #[test]
    fn translate_and_dirty() {
        let mut a = PartsArray::default();
        assert!(a.alloc(2, 1));
        a.parts[0].flags = 0x37;
        let mut root = Parts { flags: 0x30, ..Default::default() };
        a.translate(&mut root, [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(root.matrix[3], [1.0, 2.0, 3.0, 1.0]);
        assert_eq!(root.pos, [1.0, 2.0, 3.0, 5.0]);
        assert_eq!(a.parts[1].matrix[3], [1.0, 2.0, 3.0, 1.0]);
        a.clear_dirty(&mut root);
        assert_eq!((root.flags, a.parts[0].flags), (0, 7));
        assert!(!a.alloc(3, 0));
        assert!(a.alloc(0, 0));
    }

    #[test]
    fn copy_keeps_flag4() {
        let src = Parts { flags: 0x36, id: 5, ..Default::default() };
        let mut d = Parts::default();
        d.copy_from(&src, true);
        assert_eq!((d.flags, d.id), (4, 5));
        d.copy_from(&src, false);
        assert_eq!(d.flags, 0);
    }

    #[test]
    fn dequant() {
        let t = dequant_table_a04f60();
        assert_eq!(t[0], 1.0 / 32768.0);
        assert_eq!(t[15], 1.0);
        assert_eq!(t[31], 65536.0);
        assert_eq!(t[32 + 16], -2.0);
    }

    struct H(bool, Vec<&'static str>);
    impl HookLoadingHost for H {
        fn ready(&mut self, _: i32, _: u32) -> bool {
            self.0
        }
        fn warn_timeout(&mut self, _: i32) {
            self.1.push("warn");
        }
        fn resume_read(&mut self) {
            self.1.push("read");
        }
        fn resume_loader(&mut self) {
            self.1.push("loader");
        }
    }

    #[test]
    fn hook_loading_timeout() {
        let mut w = HookLoading { id: 5, arg: 0, frames: 299 };
        let mut h = H(false, vec![]);
        w.update(&mut h);
        assert_eq!(w.id, 5);
        w.update(&mut h);
        assert_eq!((w.id, h.1.as_slice()), (-1, &["warn", "read", "loader"][..]));
    }
}
