//! Model materials, mesh-group material lists, the blend table and the
//! model-level material flags (`0x00A07960`..`0x00A0ABF0`, functions.md a0
//! pass).
//!
//! A material is the 0x560-byte record at model `+0x328`; only the fields
//! these functions touch are modelled ([`Material`], named by exe offset).
//! The shader constant block `+0xF0..+0x46F` is the shader's business; the
//! words this code writes into it (`+0x430..+0x45C`) are fields here.
//! Texture objects are handles; heap / engine calls come in as closures.

#![allow(dead_code)]

use super::batches::{GroupView, ModelBatches, MF_QUERIES};
use bevy::render::render_resource::{BlendComponent, BlendFactor, BlendOperation};

/// `+0x51C`: the material takes the lit parameter path (keep parameters).
pub const MAT_KEEP_PARAMS: u32 = 0x1;
/// `+0x51C`: shader setting `+0x50` (two-sided).
pub const MAT_2: u32 = 0x2;
/// `+0x51C`: shader setting `+0x10` (normal map).
pub const MAT_4: u32 = 0x4;
/// `+0x51C`: UV scroll on.
pub const MAT_SCROLL: u32 = 0x8;
/// `+0x51C`: material active (per-frame parameter upload).
pub const MAT_ACTIVE: u32 = 0x10;
/// `+0x51C`: the texture slots need resolving.
pub const MAT_DIRTY: u32 = 0x20;
/// `+0x51C`: lit flag toggled per mesh group (`0x00A09750`).
pub const MAT_LIT: u32 = 0x80_0000;

/// A texture holder: the texture is the first of its two pointers that is
/// set (`*p[0]`, else `*p[1]`, else none).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TexHolder {
    pub a: Option<u32>,
    pub b: Option<u32>,
}

impl TexHolder {
    pub fn texture(&self) -> u32 {
        self.a.or(self.b).unwrap_or(0)
    }
}

/// One 0xC-byte texture override (`+0x494`, 8 of them).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TexOverride {
    /// +0 override kind (1..12; 0 ends the list).
    pub id: i32,
    /// +4 texture set holding the texture (0 = look the hash up).
    pub holder: u32,
    /// +8 texture index in the set, or the hash.
    pub tex: i32,
}

/// The UV scroll block at the start of the material (`+0x00..+0x18`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct UvScroll {
    /// +0x00 / +0x10 phase ratio (0..1).
    pub ratio: [f32; 2],
    /// +0x04 / +0x14 period in units of 30 frames (0 = no scroll).
    pub speed: [f32; 2],
    /// +0x08 / +0x18 phase time.
    pub phase: [f32; 2],
}

/// The 0x560-byte material record.
#[derive(Debug, Clone, PartialEq)]
pub struct Material {
    /// +0x00..+0x18.
    pub scroll: UvScroll,
    /// +0xE8 scroll time.
    pub scroll_time: f32,
    /// +0x430..+0x43C parameters uploaded this frame.
    pub params_out: [f32; 4],
    /// +0x448 the base (kind 0) texture.
    pub base_tex: u32,
    /// +0x450 / +0x454 / +0x45C copies of +0x518 / +0x504 / +0x51C.
    pub w450: u32,
    pub w454: f32,
    pub w45c: u32,
    /// +0x470 shader object (None = 0).
    pub shader: Option<u32>,
    /// +0x480..+0x48C material parameters.
    pub params: [f32; 4],
    /// +0x490 shader setting byte +0x1E (None = no setting).
    pub setting_b1e: Option<u8>,
    /// +0x494 texture overrides.
    pub overrides: [TexOverride; 8],
    /// +0x4F4 texture slot table (count +0x4F8; also +0x44C).
    pub slots: Vec<u32>,
    /// +0x4FC texture list (kind, texture); count +0x500.
    pub textures: Vec<(u32, Option<TexHolder>)>,
    /// +0x504.
    pub w504: f32,
    /// +0x508 translucent.
    pub translucent: u32,
    /// +0x50C / +0x510 / +0x514.
    pub w50c: u32,
    pub w510: u32,
    pub w514: u32,
    /// +0x518.
    pub w518: u32,
    /// +0x51C flags.
    pub flags: u32,
    /// +0x520.
    pub w520: i32,
    /// +0x524..+0x54C slot index of each texture kind (-1 = none).
    pub kind_slot: [i32; 11],
    /// +0x550 cube-map kind.
    pub cube: i32,
    /// +0x554 global texture override (`DAT_01BE15B8` entry, -1 = none).
    pub global_override: i32,
}

impl Default for Material {
    /// Original: 0x00A07FA0 (material reset).
    fn default() -> Self {
        Self {
            scroll: UvScroll::default(),
            scroll_time: 0.0,
            params_out: [0.0; 4],
            base_tex: 0,
            w450: 0,
            w454: 0.0,
            w45c: 0,
            shader: None,
            params: [0.8, 1.0, 0.0, 0.0],
            setting_b1e: None,
            overrides: [TexOverride::default(); 8],
            slots: Vec::new(),
            textures: Vec::new(),
            w504: 1.0,
            translucent: 0,
            w50c: 0,
            w510: 0,
            w514: 0,
            w518: 3,
            flags: 0,
            w520: -1,
            kind_slot: [-1; 11],
            cube: -1,
            global_override: -1,
        }
    }
}

/// The cube-map hashes of texture kind 4 (`+0x550` = their index).
pub const CUBE_HASHES: [u32; 4] = [0x3619_F83E, 0x1D41_8CE6, 0x750D_0069, 0x5E55_74B1];

impl Material {
    /// Write `v` into the slot of texture kind `kind` when the kind has a
    /// slot inside the table.
    fn put_kind(&mut self, kind: u32, v: u32) {
        if kind < 11 {
            let s = self.kind_slot[kind as usize];
            if s >= 0 && (s as usize) < self.slots.len() {
                self.slots[s as usize] = v;
            }
        }
    }

    /// Original: 0x00A08100 (textures from the WMB material). `pairs` are
    /// the WMB material's (kind, texture index) pairs, `hash_of(index)` the
    /// texture hash from the model's texture table (`+0x54`, word +4) and
    /// `lookup(hash)` the texture holder (`0x00FA1A10`). A kind above 10
    /// stops with a warning (`0x00DD5650`) and returns false, leaving the
    /// list count unset (the exe keeps the list it allocated).
    pub fn load_textures(
        &mut self,
        pairs: &[(u32, u32)],
        hash_of: impl Fn(u32) -> u32,
        mut lookup: impl FnMut(u32) -> Option<TexHolder>,
        mut warn: impl FnMut(u32),
    ) -> bool {
        self.textures.clear();
        for &(kind, idx) in pairs {
            let hash = hash_of(idx);
            let holder = lookup(hash);
            if kind > 10 {
                self.textures.push((u32::MAX, holder));
                warn(kind);
                return false;
            }
            self.textures.push((kind, holder));
            if kind == 4 {
                if let Some(i) = CUBE_HASHES.iter().position(|&h| h == hash) {
                    self.cube = i as i32;
                }
            }
        }
        true
    }

    /// Original: 0x00A082C0 (bind the shader). `slot_count` is the shader's
    /// slot count (vtable +0x18) and `kind_bytes` its 11 kind slot bytes at
    /// `+0x78..+0xA0` (one per word, sign-extended), in the shader's order:
    /// +0x78 kind 0, +0x7C 1, +0x80 7, +0x84 4, +0x88 5, +0x8C 2, +0x90 3,
    /// +0x94 8, +0x98 10, +0x9C 6, +0xA0 9. Sets the dirty flag.
    pub fn bind_shader(&mut self, slot_count: usize, kind_bytes: [i8; 11]) {
        const ORDER: [usize; 11] = [0, 1, 7, 4, 5, 2, 3, 8, 10, 6, 9];
        self.slots = vec![0; slot_count];
        for (i, &k) in ORDER.iter().enumerate() {
            self.kind_slot[k] = kind_bytes[i] as i32;
        }
        self.flags |= MAT_DIRTY;
    }

    /// Original: 0x00A084C0 (flags from the shader setting). `s` holds the
    /// setting words +0x10, +0x28, +0x44, +0x48, +0x50, +0x54.
    pub fn flags_from_setting(&mut self, s: &SettingWords) {
        if self.translucent == 0 && s.w48 != 0 {
            self.translucent = 1;
        }
        let b1e = self.setting_b1e.unwrap_or(0);
        let mut f = self.flags;
        if b1e & 4 != 0 || s.w54 != 0 {
            f |= 0x40_0000;
        } else {
            f &= !0x40_0000;
        }
        if s.w54 == 0 {
            f |= 0x1_0000;
        } else {
            f &= !0x1_0000;
        }
        if s.w50 != 0 {
            f |= MAT_2;
        } else {
            f &= !MAT_2;
        }
        if s.w10 == 0 {
            f = (f & !(0x20_0000 | MAT_4)) | MAT_LIT;
        } else {
            f |= MAT_4;
            if s.w28 != 0 {
                f |= MAT_LIT | 0x20_0000;
            } else {
                f &= !(MAT_LIT | 0x20_0000);
            }
        }
        if b1e & 8 == 0 {
            f &= !MAT_LIT;
        }
        if s.w44 != 0 {
            f |= MAT_SCROLL;
        } else {
            f &= !MAT_SCROLL;
        }
        self.flags = f;
    }

    /// Original: 0x00A08810 (UV scroll). With flag 8 the scroll time and the
    /// two phases advance by `dt`; a phase wraps by one period (speed × 30)
    /// once it reaches it, the ratio is |phase| / period (taken before the
    /// wrap).
    pub fn scroll_update(&mut self, dt: f32) {
        if self.flags & MAT_SCROLL == 0 {
            return;
        }
        self.scroll_time += dt;
        for i in 0..2 {
            let speed = self.scroll.speed[i];
            if speed == 0.0 {
                if i == 0 {
                    continue;
                }
                return;
            }
            let period = speed * 30.0;
            let ph = self.scroll.phase[i] + dt;
            self.scroll.phase[i] = ph;
            self.scroll.ratio[i] = ph.abs() / period;
            if period.abs() <= ph {
                self.scroll.phase[i] = ph - period.abs();
            }
        }
    }

    /// Original: 0x00A088F0 (apply the texture overrides). Override kinds
    /// map to texture kinds 1→0, 2→1, 5→2, 6→3, 7/12→4, 8→5, 11→6, 9→7,
    /// 10→8; other kinds are skipped, kind 0 ends the list. A set holder
    /// gives its entry `tex` (`entry(holder, tex)`, None out of range → 0);
    /// without one the hash is looked up (`0x00F9E370`): not found skips,
    /// found gives its texture.
    pub fn apply_overrides(
        &mut self,
        mut entry: impl FnMut(u32, i32) -> Option<u32>,
        mut by_hash: impl FnMut(i32) -> Option<TexHolder>,
    ) {
        for o in self.overrides {
            let kind = match o.id {
                0 => return,
                1 => 0,
                2 => 1,
                5 => 2,
                6 => 3,
                7 | 12 => 4,
                8 => 5,
                9 => 7,
                10 => 8,
                11 => 6,
                _ => continue,
            };
            let tex = if o.holder == 0 {
                match by_hash(o.tex) {
                    Some(h) => h.texture(),
                    None => continue,
                }
            } else {
                entry(o.holder, o.tex).unwrap_or(0)
            };
            self.put_kind(kind, tex);
        }
    }

    /// Original: 0x00A08AE0 (resolve the texture slots) when dirty or
    /// `force`: clear the table, fill it from the list, apply the overrides,
    /// then the global override `DAT_01BE15B8[+0x554]` (`global(i)`), and
    /// keep the kind 0 texture at `+0x448`; clears the dirty flag.
    pub fn resolve_textures(
        &mut self,
        force: bool,
        entry: impl FnMut(u32, i32) -> Option<u32>,
        by_hash: impl FnMut(i32) -> Option<TexHolder>,
        global: impl Fn(i32) -> u32,
    ) {
        if self.flags & MAT_DIRTY == 0 && !force {
            return;
        }
        self.slots.iter_mut().for_each(|s| *s = 0);
        for i in 0..self.textures.len() {
            let (kind, h) = self.textures[i];
            self.put_kind(kind, h.map_or(0, |h| h.texture()));
        }
        self.apply_overrides(entry, by_hash);
        let s0 = self.kind_slot[0];
        if self.global_override != -1 {
            // DEVIATION: the exe stores into slot `kind_slot[0]` unchecked
            // (slot -1 is the word before the table); only valid slots here.
            let v = global(self.global_override);
            if s0 >= 0 && (s0 as usize) < self.slots.len() {
                self.slots[s0 as usize] = v;
            }
        }
        self.flags &= !MAT_DIRTY;
        self.base_tex = if s0 >= 0 { self.slots.get(s0 as usize).copied().unwrap_or(0) } else { 0 };
    }

    /// Original: 0x00A08D50 / 0x00A08DE0 (set a texture override): an entry
    /// with the same id is updated (dirty only when it changes), else the
    /// first free entry is taken. False when all 8 are used.
    pub fn set_override(&mut self, id: i32, holder: u32, tex: i32) -> bool {
        let mut free = None;
        for (i, o) in self.overrides.iter_mut().enumerate() {
            if o.id == id {
                if o.holder != holder || o.tex != tex {
                    o.holder = holder;
                    o.tex = tex;
                    self.flags |= MAT_DIRTY;
                }
                return true;
            }
            if o.id == 0 && free.is_none() {
                free = Some(i);
            }
        }
        match free {
            Some(i) => {
                self.overrides[i] = TexOverride { id, holder, tex };
                self.flags |= MAT_DIRTY;
                true
            }
            None => false,
        }
    }

    /// Original: 0x00A08C10 (material per frame). Copies `+0x504` / `+0x518`
    /// / `+0x51C` into the constant block, resolves the textures; an active
    /// material refreshes its stage-remap flags 0x100 / 0x200 (`0x00A4A2D0`,
    /// always off on PC) and its parameters: unlit takes parameter 2 as 1;
    /// lit without flag 1 replaces parameters 0 and 1 by `light`, doubles
    /// parameter 0 and swaps 1 and 2. Then the shader's slot 8 runs
    /// (`shader_call`, vtable +0x20).
    #[allow(clippy::too_many_arguments)]
    pub fn frame(
        &mut self,
        force: bool,
        lit: bool,
        light: f32,
        entry: impl FnMut(u32, i32) -> Option<u32>,
        by_hash: impl FnMut(i32) -> Option<TexHolder>,
        global: impl Fn(i32) -> u32,
        shader_call: impl FnOnce(&mut Material),
    ) {
        self.w454 = self.w504;
        self.w450 = self.w518;
        self.w45c = self.flags;
        self.resolve_textures(force, entry, by_hash, global);
        if self.flags & MAT_ACTIVE == 0 {
            return;
        }
        let remap = crate::fx::attr_request::stage_remap_on();
        if self.flags & 0x40 != 0 {
            self.flags = if remap { self.flags | 0x100 } else { self.flags & !0x100 };
        }
        if self.flags & 0x80 != 0 {
            self.flags = if remap { self.flags | 0x200 } else { self.flags & !0x200 };
        }
        let mut p = self.params;
        if !lit {
            p[1] = p[2];
        } else {
            if self.flags & MAT_KEEP_PARAMS == 0 {
                p[0] = light;
                p[1] = light;
            }
            p[0] += p[0];
            p.swap(1, 2);
        }
        self.params_out = p;
        shader_call(self);
    }

    /// The part of `0x00A0A770` that copies one material: flags, words
    /// +0x480..+0x48C, +0x504..+0x518, the scroll block +0x00..+0xEF and the
    /// overrides.
    fn copy_from(&mut self, o: &Material) {
        self.flags = o.flags;
        self.params = o.params;
        self.w504 = o.w504;
        self.translucent = o.translucent;
        self.w50c = o.w50c;
        self.w510 = o.w510;
        self.w514 = o.w514;
        self.w518 = o.w518;
        self.scroll = o.scroll;
        self.overrides = o.overrides;
    }
}

/// The shader-setting words `0x00A084C0` reads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SettingWords {
    pub w10: u32,
    pub w28: u32,
    pub w44: u32,
    pub w48: u32,
    pub w50: u32,
    pub w54: u32,
}

/// Original: 0x00A0A770 (copy all materials from a model with the same
/// count). False when the counts differ.
pub fn copy_materials(dst: &mut [Material], src: &[Material]) -> bool {
    if dst.len() != src.len() {
        return false;
    }
    for (d, s) in dst.iter_mut().zip(src) {
        d.copy_from(s);
    }
    true
}

/// D3D9 blend triple `0x00F9D970(src, dst, op)` (D3DBLEND / D3DBLENDOP codes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlendTriple {
    pub src: u32,
    pub dst: u32,
    pub op: u32,
}

/// Original: 0x00A07EB0 (blend mode → render states). -1 leaves the states
/// alone (None); any other mode enables blending (`0x00F9D8F0(1)`): 0 alpha,
/// 1 additive, 2 reverse subtract, 3 DESTCOLOR / INVSRCALPHA, 4 max, 5
/// INVDESTCOLOR / INVSRCALPHA; others warn and use alpha.
pub fn blend_mode(mode: i32, mut warn: impl FnMut(i32)) -> Option<BlendTriple> {
    let (src, dst, op) = match mode {
        -1 => return None,
        0 => (5, 6, 1),
        1 => (5, 2, 1),
        2 => (5, 2, 3),
        3 => (9, 6, 1),
        4 => (5, 2, 5),
        5 => (10, 6, 1),
        _ => {
            warn(mode);
            (5, 6, 1)
        }
    };
    Some(BlendTriple { src, dst, op })
}

fn d3d_factor(v: u32) -> BlendFactor {
    match v {
        1 => BlendFactor::Zero,
        2 => BlendFactor::One,
        3 => BlendFactor::Src,
        4 => BlendFactor::OneMinusSrc,
        5 => BlendFactor::SrcAlpha,
        6 => BlendFactor::OneMinusSrcAlpha,
        7 => BlendFactor::DstAlpha,
        8 => BlendFactor::OneMinusDstAlpha,
        9 => BlendFactor::Dst,
        10 => BlendFactor::OneMinusDst,
        _ => BlendFactor::One,
    }
}

impl BlendTriple {
    /// DEVIATION: D3D9 render states become a wgpu blend component (the same
    /// factors / op; D3D9 applies them to colour and alpha alike here).
    pub fn to_wgpu(self) -> BlendComponent {
        let operation = match self.op {
            2 => BlendOperation::Subtract,
            3 => BlendOperation::ReverseSubtract,
            4 => BlendOperation::Min,
            5 => BlendOperation::Max,
            _ => BlendOperation::Add,
        };
        // wgpu requires One / One factors for min / max.
        if matches!(operation, BlendOperation::Min | BlendOperation::Max) {
            return BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation };
        }
        BlendComponent { src_factor: d3d_factor(self.src), dst_factor: d3d_factor(self.dst), operation }
    }
}

/// Original: 0x00A07960 (9-word record): four -1 values (or `src`), 0, 0.85,
/// 0, `w34` (the source object's +0x34), 1.
pub fn record9(w34: u32, src: Option<[f32; 4]>) -> ([f32; 4], [u32; 5]) {
    (src.unwrap_or([-1.0; 4]), [0, 0.85f32.to_bits(), 0, w34, 1])
}

/// Original: 0x00A07AC0 (bone matrix row with the inverse bind offset).
/// `row` is the source translation row (`+0x10..+0x1C`), `bind` the bind
/// position of the bone (`+0x40` table, 0x20 stride, +0x14..+0x1C) when the
/// index is in range. Returns (translation `+0x20..+0x2C`, offset
/// `+0x40..+0x4C`); both w = 1.
pub fn bind_offset_row(row: [f32; 4], bind: Option<[f32; 3]>) -> ([f32; 4], [f32; 4]) {
    match bind {
        Some(b) => {
            let off = [-b[0], -b[1], -b[2], 1.0];
            ([row[0] + off[0], row[1] + off[1], row[2] + off[2], 1.0], off)
        }
        None => ([row[0], row[1], row[2], 1.0], [0.0, 0.0, 0.0, 1.0]),
    }
}

/// The 3-word GAD light-set state `0x00A07BE0` refreshes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GadState {
    /// +0 flags: 1 refresh requested, 2 one-shot (and pick variant), 4
    /// changed this frame, 8 force the record.
    pub flags: u32,
    /// +4 the light set picked (`0x00A33360`).
    pub set: u32,
    /// +8 its record (`0x00EBA270`).
    pub record: u32,
}

/// Original: 0x00A07BE0 (GAD set refresh). Clears "changed"; unless
/// `skip`, clears flag 8 and, when requested or forced (`DAT_01BEA084` bit
/// 28), re-picks the set (`pick(flag 2)`); a new set, flag 8 or the force
/// fetches its record and sets "changed". A one-shot request is cleared.
pub fn gad_refresh(
    s: &mut GadState,
    skip: bool,
    dat_01bea084: u32,
    pick: impl FnOnce(u32) -> u32,
    record: impl FnOnce(u32) -> u32,
) {
    s.flags &= !4;
    let f = s.flags;
    if skip {
        return;
    }
    let forced = (dat_01bea084 >> 28) & 1 != 0;
    s.flags = f & !8;
    if f & 1 != 0 || forced {
        let set = pick(f & 2);
        if set != s.set || f & 8 != 0 || forced {
            s.record = record(set);
            s.flags |= 4;
            s.set = set;
        }
        if f & 2 != 0 {
            s.flags &= !1;
        }
    }
}

/// Original: 0x00A07CF0 (ray against the model's collision parts). Each
/// part whose group has flag 1 is tested as the segment from its two
/// points offset by the model's `+0x40` row; `test` is `0x00D8D720` with the
/// ray already in the model's frame (the inverse world matrix and
/// `D3DXVec3TransformNormal` set-up stay with the caller). True on the
/// first hit.
pub fn ray_parts(
    offset: [f32; 4],
    parts: &[([f32; 4], [f32; 4])],
    group_flag: impl Fn(usize) -> u8,
    mut test: impl FnMut([f32; 4], [f32; 4]) -> bool,
) -> bool {
    let add = |p: [f32; 4]| [p[0] + offset[0], p[1] + offset[1], p[2] + offset[2], p[3] + offset[3]];
    parts
        .iter()
        .enumerate()
        .any(|(i, &(a, b))| group_flag(i) & 1 != 0 && test(add(a), add(b)))
}

/// The mesh-group material list (`0x70`-byte group, `+0x30` list, `+0x34`
/// count, `+0x60` source).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GroupMaterials {
    /// +0x10..+0x2C colour factors.
    pub color: [f32; 8],
    /// +0x30 material indices.
    pub materials: Vec<usize>,
    /// +0x38 flags.
    pub flags: u32,
    /// +0x60 source mesh group (set when built).
    pub source: Option<u32>,
    pub w64: i32,
    pub w68: i32,
    pub w6c: i32,
}

impl GroupMaterials {
    /// Original: 0x00A08F20 (reset: free the list, 8 colour factors 1).
    pub fn reset(&mut self) {
        *self = Self { color: [1.0; 8], ..Self::default() };
    }

    /// Original: 0x00A08F70 (build from the WMB mesh group's material
    /// indices, `+0x44` / count `+0x48`). Flag 1 = has materials.
    pub fn build(&mut self, source: u32, indices: &[u16]) {
        self.reset();
        self.materials = indices.iter().map(|&i| i as usize).collect();
        self.source = Some(source);
        if indices.is_empty() {
            self.flags &= !1;
        } else {
            self.flags |= 1;
        }
    }

    /// Original: 0x00A09750 (toggle the lit flag on the group's materials
    /// whose setting has bit 8).
    pub fn set_lit(&self, mats: &mut [Material], on: bool) {
        for &i in &self.materials {
            if let Some(m) = mats.get_mut(i) {
                if m.setting_b1e.is_some_and(|b| b & 8 != 0) {
                    if on {
                        m.flags |= MAT_LIT;
                    } else {
                        m.flags &= !MAT_LIT;
                    }
                }
            }
        }
    }
}

/// Original: 0x00A09C00 (read `meshPattern.bxm` of the object:
/// `0x00DE3D80(0, name)` then `0x00E062B0(file, 0)`).
pub fn read_mesh_pattern<F>(find: impl FnOnce(&str) -> F, parse: impl FnOnce(F)) {
    parse(find("meshPattern.bxm"));
}

/// One 0x20-byte WMB bone record as `0x00A0A680` reads it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WmbBone {
    /// +0 bone id.
    pub id: i16,
    /// +2 slot in the id table.
    pub slot: i16,
    /// +4 parent index (-1 = the model).
    pub parent: i16,
    /// +8..+0x10 bind local position.
    pub pos: [f32; 3],
}

/// Original: 0x00A0A680 (build the bones from the WMB bone records; the
/// array comes from `0x00A07660`). Each bone gets its parent (None = the
/// model), local position, unit scale (`+0x70..+0x78` and `+0x5C`), zero
/// Euler angles and id; the id table slot points at it. False when the
/// allocation fails.
pub fn build_bones(
    recs: &[WmbBone],
    alloc: impl FnOnce(usize) -> bool,
    bones: &mut Vec<super::helpers::Bone>,
    id_table: &mut [Option<usize>],
) -> bool {
    if recs.is_empty() {
        return true;
    }
    if !alloc(recs.len()) {
        return false;
    }
    bones.resize(recs.len(), super::helpers::Bone::default());
    for (i, r) in recs.iter().enumerate() {
        let b = &mut bones[i];
        b.parent = (r.parent >= 0).then_some(r.parent as usize);
        b.euler = bevy::prelude::Vec3::ZERO;
        b.scale = [1.0, 1.0, 1.0, b.scale[3]];
        b.pos = bevy::prelude::Vec3::new(r.pos[0], r.pos[1], r.pos[2]);
        b.id = r.id;
        if let Some(s) = id_table.get_mut(r.slot as usize) {
            *s = Some(i);
        }
    }
    true
}

/// Original: 0x00A0AAD0 (release the batches' occlusion queries,
/// `0x00F9A1D0`) when they were issued (model flag 0x100).
pub fn release_queries(m: &mut ModelBatches, mut free: impl FnMut(i32)) {
    if m.flags & MF_QUERIES == 0 {
        return;
    }
    let n = (m.capacity.max(0) as usize).min(m.records.len());
    for r in &mut m.records[..n] {
        let q = r.query_id();
        if q != -1 {
            free(q);
            r.body[(0x34 - 0xC) / 4] = u32::MAX;
        }
    }
    m.flags &= !MF_QUERIES;
}

/// Original: 0x00A0AB30 (model flags at draw start): 0x40000 on, 0x20000 =
/// `shadow`, 0x80000 off, 0x200 while textures load (`DAT_01F126C8`); the
/// cull bytes `+0x470..+0x472` = 1, 1, 0xFF; `+0x484` / `+0x488` cleared;
/// with `shadow`, 0x80000 when any material is translucent or has setting
/// flag 4 (`+0x51C` bit 2).
pub fn draw_start_flags(m: &mut ModelBatches, mats: &[Material], shadow: bool, dat_01f126c8: u32) {
    m.flags |= 0x4_0000;
    if shadow {
        m.flags |= 0x2_0000;
    } else {
        m.flags &= !0x2_0000;
    }
    m.flags &= !0x8_0000;
    if dat_01f126c8 != 0 {
        m.flags |= 0x200;
    }
    m.b470 = 1;
    m.b472 = 0xFF;
    m.w484 = 0;
    m.w488 = 0;
    if shadow && mats.iter().any(|mt| mt.flags & MAT_4 != 0 || mt.translucent != 0) {
        m.flags |= 0x8_0000;
    }
}

/// Original: 0x00A0ABF0 (model fully opaque): model alpha `+0x45C` ≥ 1, no
/// translucent material (flag 0x80000) and every mesh group's two colour
/// alphas (`+0x1C`, `+0x2C`) ≥ 1.
pub fn fully_opaque(m: &ModelBatches) -> bool {
    if m.alpha < 1.0 || m.flags & 0x8_0000 != 0 {
        return false;
    }
    m.groups.iter().all(|g: &GroupView| g.color[3] >= 1.0 && g.color[7] >= 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_defaults() {
        let m = Material::default();
        assert_eq!(m.params, [0.8, 1.0, 0.0, 0.0]);
        assert_eq!(m.w518, 3);
        assert_eq!(m.kind_slot, [-1; 11]);
    }

    #[test]
    fn blend_table() {
        let mut w = vec![];
        assert_eq!(blend_mode(-1, |_| ()), None);
        assert_eq!(blend_mode(1, |_| ()), Some(BlendTriple { src: 5, dst: 2, op: 1 }));
        assert_eq!(blend_mode(5, |_| ()), Some(BlendTriple { src: 10, dst: 6, op: 1 }));
        assert_eq!(blend_mode(9, |m| w.push(m)), Some(BlendTriple { src: 5, dst: 6, op: 1 }));
        assert_eq!(w, vec![9]);
        let c = blend_mode(2, |_| ()).unwrap().to_wgpu();
        assert_eq!(c.operation, BlendOperation::ReverseSubtract);
        assert_eq!(c.dst_factor, BlendFactor::One);
    }

    #[test]
    fn textures_and_overrides_resolve() {
        let mut m = Material::default();
        m.bind_shader(3, [0, 1, -1, -1, -1, 2, -1, -1, -1, -1, -1]);
        // kind 0 → slot 0, kind 1 → slot 1, kind 2 (+0x8C) → slot 2.
        let ok = m.load_textures(&[(0, 0), (4, 1), (2, 2)], |i| [10, CUBE_HASHES[2], 30][i as usize], |h| {
            Some(TexHolder { a: Some(h + 1), b: None })
        }, |_| ());
        assert!(ok);
        assert_eq!(m.cube, 2);
        assert!(m.set_override(2, 7, 4));
        m.resolve_textures(false, |h, t| Some(h * 100 + t as u32), |_| None, |_| 0);
        assert_eq!(m.slots, vec![11, 704, 31]);
        assert_eq!(m.base_tex, 11);
        assert_eq!(m.flags & MAT_DIRTY, 0);
        // Same override again: not dirty.
        assert!(m.set_override(2, 7, 4));
        assert_eq!(m.flags & MAT_DIRTY, 0);
    }

    #[test]
    fn frame_params_lit_and_unlit() {
        let mut m = Material { flags: MAT_ACTIVE, params: [0.5, 1.0, 0.25, 0.0], ..Material::default() };
        m.frame(false, false, 0.0, |_, _| None, |_| None, |_| 0, |_| ());
        assert_eq!(m.params_out, [0.5, 0.25, 0.25, 0.0]);
        m.frame(false, true, 0.75, |_, _| None, |_| None, |_| 0, |_| ());
        assert_eq!(m.params_out, [1.5, 0.25, 0.75, 0.0]);
        m.flags |= MAT_KEEP_PARAMS;
        m.frame(false, true, 0.75, |_, _| None, |_| None, |_| 0, |_| ());
        assert_eq!(m.params_out, [1.0, 0.25, 1.0, 0.0]);
    }

    #[test]
    fn scroll_wraps() {
        let mut m = Material { flags: MAT_SCROLL, ..Material::default() };
        m.scroll.speed = [1.0, 0.0];
        m.scroll.phase[0] = 29.5;
        m.scroll_update(1.0);
        assert!((m.scroll.phase[0] - 0.5).abs() < 1e-5);
        assert!((m.scroll.ratio[0] - 30.5 / 30.0).abs() < 1e-5);
    }

    #[test]
    fn gad_refresh_picks_and_clears_one_shot() {
        let mut s = GadState { flags: 1 | 2, set: 5, record: 0 };
        gad_refresh(&mut s, false, 0, |v| { assert_eq!(v, 2); 6 }, |set| set * 10);
        assert_eq!((s.set, s.record, s.flags), (6, 60, 2 | 4));
    }

    #[test]
    fn bind_offset() {
        let (r, o) = bind_offset_row([1.0, 2.0, 3.0, 9.0], Some([1.0, 1.0, 1.0]));
        assert_eq!(r, [0.0, 1.0, 2.0, 1.0]);
        assert_eq!(o, [-1.0, -1.0, -1.0, 1.0]);
    }
}
