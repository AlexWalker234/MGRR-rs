//! UI primitive work (`cUIPrimWorkBase`) and UI part gating: quad batching
//! into a 4-vertex / 6-index buffer, the per-part visibility test and the
//! part colour (global fade x global tint).
//!
//! The D3D9 vertex/index buffers become plain `Vec`s here; the engine globals
//! the original reads are passed in as [`PartGlobals`].
#![allow(dead_code)]

/// UI part flag bits (`part+0x28`).
pub mod part_flags {
    pub const SHOW_IN_PAUSE: u32 = 0x8000;
    pub const IGNORE_FADE_CHECK: u32 = 0x20000;
    pub const FADE_LATCH_SOURCE: u32 = 0x40000;
    pub const IGNORE_DC2D7C: u32 = 0x80000;
    pub const HIDDEN_BY_DC2D64: u32 = 0x100000;
    pub const COUNTDOWN_GATE: u32 = 0x200000;
    pub const KEEP_ON_070_MASK: u32 = 0x400000;
    /// Byte `+0x2b` bit 0.
    pub const BYTE2B_BIT0: u32 = 0x0100_0000;
    pub const NO_TINT: u32 = 0x0200_0000;
    pub const USE_FADE_COLOUR: u32 = 0x0400_0000;
    pub const NO_FADE: u32 = 0x0800_0000;
    pub const ALWAYS_VISIBLE: u32 = 0x4000_0000;
}

/// Engine state read by the UI part tests (`DAT_01bea060/070/094`,
/// `DAT_01dc2d58/64/7c`, the screen colours at `DAT_01dc2020..4c`).
#[derive(Clone, Copy, Debug)]
pub struct PartGlobals {
    pub flags_060: u32,
    pub flags_070: u32,
    pub flags_094: u32,
    /// `FUN_00c1d710() != 0`.
    pub overlay_active: bool,
    pub hide_2d58: bool,
    pub hide_2d64: bool,
    pub hide_2d7c: bool,
    /// `FUN_00416910(0x13) || FUN_00416910(0x18)`.
    pub pause_screen: bool,
    /// `FUN_00416d50(0x2d) != 0`.
    pub flag_2d: bool,
    /// `DAT_01dc2020..2c`: screen fade colour; `[3]` is the global alpha.
    pub fade: [f32; 4],
    /// `DAT_01dc2030..3c`: override colour.
    pub fade_colour: [f32; 4],
    /// `DAT_01dc2040..4c`: global UI tint.
    pub tint: [f32; 4],
}

impl Default for PartGlobals {
    fn default() -> Self {
        Self {
            flags_060: 0,
            flags_070: 0,
            flags_094: 0,
            overlay_active: false,
            hide_2d58: false,
            hide_2d64: false,
            hide_2d7c: false,
            pause_screen: false,
            flag_2d: false,
            fade: [1.0; 4],
            fade_colour: [1.0; 4],
            tint: [1.0; 4],
        }
    }
}

/// The fields of a UI part the gating reads.
#[derive(Clone, Copy, Debug, Default)]
pub struct UiPart {
    /// `+0x24`; bit 1 = disabled.
    pub state: u32,
    /// `+0x28`.
    pub flags: u32,
    /// `+0x20`: set while a pause-layer part waits for the fade to finish.
    pub fade_latch: bool,
}

impl UiPart {
    /// Original: 0x00CAE180 (may this part be shown/updated this frame).
    pub fn may_show(&self, g: &PartGlobals, skip_fade_check: bool) -> bool {
        use part_flags::*;
        let f = self.flags;
        if self.state & 2 != 0 {
            return false;
        }
        if g.flags_070 & 0x0200_0000 != 0 && f & KEEP_ON_070_MASK == 0 {
            return false;
        }
        if f & ALWAYS_VISIBLE == 0 && (g.flags_060 & 0x4000_0000 != 0 || g.overlay_active) {
            return false;
        }
        if g.flags_060 & 0x0800_0000 != 0 && g.flags_070 & 0x20_0000 != 0 && f & BYTE2B_BIT0 == 0
        {
            return false;
        }
        if g.hide_2d58 && f & ALWAYS_VISIBLE == 0 {
            return false;
        }
        if g.hide_2d64 && f & HIDDEN_BY_DC2D64 != 0 {
            return false;
        }
        if g.flags_094 & 0x0800_0000 != 0 && f & IGNORE_FADE_CHECK == 0 {
            return false;
        }
        if skip_fade_check {
            return true;
        }
        if f & NO_FADE == 0
            && g.pause_screen
            && (!g.flag_2d || f & SHOW_IN_PAUSE == 0)
            && g.fade[3] == 0.0
        {
            return false;
        }
        !(g.hide_2d7c && f & IGNORE_DC2D7C == 0)
    }

    /// Original: 0x00CCA790 (part colour: override, fade, tint).
    pub fn colour(&mut self, g: &PartGlobals) -> [f32; 4] {
        use part_flags::*;
        let mut c = if self.flags & USE_FADE_COLOUR != 0 { g.fade_colour } else { [1.0; 4] };
        if self.flags & NO_FADE == 0 {
            if g.flags_094 & 0x4_0000 != 0 && self.flags & SHOW_IN_PAUSE != 0 {
                self.fade_latch = true;
            } else if !self.fade_latch {
                mul4(&mut c, &g.fade);
            } else if g.fade[3] >= 1.0 {
                self.fade_latch = false;
            }
        }
        if self.flags & NO_TINT == 0 {
            mul4(&mut c, &g.tint);
        }
        c
    }
}

fn mul4(c: &mut [f32; 4], m: &[f32; 4]) {
    for (a, b) in c.iter_mut().zip(m) {
        *a *= b;
    }
}

/// Original: 0x00CC6430 (clamp an RGBA colour to [0, 1]).
pub fn clamp_colour(c: &mut [f32; 4]) {
    for v in c.iter_mut() {
        *v = v.clamp(0.0, 1.0);
    }
}

/// One quad request (the float block `FUN_00CAF060` reads).
#[derive(Clone, Copy, Debug, Default)]
pub struct QuadDesc {
    pub pos: [f32; 3],
    pub size: [f32; 2],
    /// u0, v0, u1, v1.
    pub uv: [f32; 4],
    pub c0: [f32; 4],
    pub c1: [f32; 4],
    /// 1 = vertical c0->c1, 2 = vertical c1->c0, 3 = horizontal c0->c1,
    /// 4 = horizontal c1->c0, anything else = flat c0.
    pub gradient: i32,
    /// Rotate the UVs a quarter turn.
    pub rotate_uv: bool,
    /// Stored (as float) in the 4th position component of every vertex.
    pub w: i32,
}

/// Vertex: position xyzw, uv (u, v, 0, 0), colour rgba (stride 0x30).
pub type PrimVertex = [f32; 12];

/// The quad batch of a `cUIPrimWorkBase` (`+4` VB, `+8` IB, `+0x130` count,
/// `+0x134` capacity).
#[derive(Debug, Default)]
pub struct PrimBatch {
    pub verts: Vec<PrimVertex>,
    pub indices: Vec<u16>,
    pub count: u32,
    pub max: u32,
    /// `+0x60`/`+0x64`: per-quad extra block (64 bytes per quad).
    pub extra: Option<Vec<[u8; 64]>>,
    pub extra_tag: u32,
    /// `+0xc`.
    pub user: u32,
    /// `+0xe4`.
    pub buffers_ready: bool,
}

impl PrimBatch {
    /// Original: 0x00CAEF00 (allocate VB/IB; stride 0x30 and u16 indices).
    // DEVIATION: the D3D9 vertex/index buffers become CPU-side Vecs (see 09-deviations.md).
    pub fn alloc_buffers(&mut self, verts: usize, indices: usize) -> bool {
        self.verts = vec![[0.0; 12]; verts];
        self.indices = vec![0; indices];
        self.buffers_ready = true;
        true
    }

    /// Original: 0x00CAEFD0 (size the batch for `quads` quads).
    pub fn init(&mut self, quads: u32, extra_tag: u32, user: u32) -> bool {
        if quads == 0 || !self.alloc_buffers(quads as usize * 4, quads as usize * 6) {
            return false;
        }
        if extra_tag != 0 {
            self.extra = Some(vec![[0; 64]; quads as usize]);
            self.extra_tag = extra_tag;
        }
        self.max = quads;
        self.user = user;
        self.count = 0;
        true
    }

    /// Original: 0x00CAF060 (append one quad).
    pub fn push_quad(&mut self, q: &QuadDesc) -> bool {
        if self.count >= self.max || self.verts.is_empty() || self.indices.is_empty() {
            return false;
        }
        let [x, y, z] = q.pos;
        let [w, h] = q.size;
        let wc = q.w as f32;
        let pos = [[x, y], [x + w, y], [x, y + h], [x + w, y + h]];
        let [u0, v0, u1, v1] = q.uv;
        let uv = if q.rotate_uv {
            [[u0, v1], [u0, v0], [u1, v1], [u1, v0]]
        } else {
            [[u0, v0], [u1, v0], [u0, v1], [u1, v1]]
        };
        let (a, b) = (q.c0, q.c1);
        let col = match q.gradient {
            1 => [a, a, b, b],
            2 => [b, b, a, a],
            3 => [a, b, a, b],
            4 => [b, a, b, a],
            _ => [a; 4],
        };
        let base = self.count as usize * 4;
        for i in 0..4 {
            let v = &mut self.verts[base + i];
            v[..4].copy_from_slice(&[pos[i][0], pos[i][1], z, wc]);
            v[4..8].copy_from_slice(&[uv[i][0], uv[i][1], 0.0, 0.0]);
            v[8..].copy_from_slice(&col[i]);
        }
        let b = (self.count as u16).wrapping_mul(4);
        let ib = self.count as usize * 6;
        self.indices[ib..ib + 6].copy_from_slice(&[b, b + 1, b + 2, b + 1, b + 3, b + 2]);
        self.count += 1;
        true
    }
}

/// The `cUIPrimWorkBase` fields its constructor and setters touch.
#[derive(Clone, Debug)]
pub struct PrimWorkBase {
    /// `+0x7c..`: draw colour.
    pub colour: [f32; 4],
    /// `+0xd8`/`+0xdc`: D3D9 half-texel offset.
    pub half_texel: [f32; 2],
    /// `+0x120`.
    pub slot: i32,
    /// `+0x74` (flag set by the constructor).
    pub enabled: bool,
    /// `+0x20`: placement matrix.
    pub matrix: [f32; 16],
    /// `+0x70`: draw mode (2 = no screen fade).
    pub mode: u32,
    pub param_78: u32,
    pub param_e0: u32,
    /// `+0x68`/`+0x74`/`+0x6c` (`FUN_00CAEEC0`).
    pub params: [u32; 3],
}

impl PrimWorkBase {
    /// Original: 0x00CCAA70 (constructor; the zeroed fields are `Default`).
    pub fn new(screen_w: f32, screen_h: f32) -> Self {
        Self {
            colour: [1.0; 4],
            half_texel: [-0.5 / screen_w, -0.5 / screen_h],
            slot: -1,
            enabled: true,
            matrix: [0.0; 16],
            mode: 0,
            param_78: 0,
            param_e0: 0,
            params: [0; 3],
        }
    }

    /// Original: 0x00CAEEC0.
    pub fn set_params(&mut self, a: u32, b: u32, c: u32) {
        self.params = [a, b, c];
    }

    /// Original: 0x00CCABB0 (set placement; the matrix's translation y is
    /// lowered by 1.0). The original's "already drawing" debug log is dropped.
    pub fn set_placement(&mut self, m: &[f32; 16], mode: u32, p4: u32, p5: u32) {
        self.param_78 = p4;
        self.mode = mode;
        self.param_e0 = p5;
        self.matrix = *m;
        self.matrix[13] -= 1.0;
    }
}

/// Mode passed to the draw call by `FUN_00CCE830` from the part type (`+8`).
pub fn draw_mode_for_type(part_type: u32) -> u32 {
    match part_type {
        0x1a => 1,
        0 => 2,
        _ => 0,
    }
}

/// The fields of a drawable UI part `FUN_00CCE830` uses.
#[derive(Clone, Copy, Debug, Default)]
pub struct DrawPart {
    pub part: UiPart,
    /// `+8`.
    pub part_type: u32,
    /// `+0x1c`: suppressed.
    pub suppressed: bool,
    /// `+4` / `+0x1f8`: has content.
    pub has_content: bool,
    /// `+0x200`: hold-off frames.
    pub hold: i32,
}

impl DrawPart {
    /// Original: 0x00CCE830 (draw a part: gating, hold-off countdown, colour,
    /// then `draw(mode, colour)` in place of the vtable `+0x14` call).
    /// `quality` is `DAT_01be8e44`, `phase` is `DAT_018b9174`.
    pub fn draw(&mut self, g: &PartGlobals, quality: i32, phase: u32, mut draw: impl FnMut(u32, [f32; 4])) {
        use part_flags::*;
        let f = self.part.flags;
        if self.suppressed || !(quality > 1 || f & FADE_LATCH_SOURCE != 0) || !self.has_content {
            return;
        }
        if g.flags_060 & 0x0200_0000 == 0 || f & COUNTDOWN_GATE == 0 {
            if self.hold != 0 {
                self.hold -= 1;
                if self.hold < 0 {
                    self.hold = 0;
                }
                return;
            }
        } else if phase == 0xa15 {
            self.hold = 5;
            return;
        }
        let c = self.part.colour(g);
        draw(draw_mode_for_type(self.part_type), c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quad_layout_and_indices() {
        let mut b = PrimBatch::default();
        assert!(b.init(2, 0, 0));
        let q = QuadDesc {
            pos: [10.0, 20.0, 0.5],
            size: [4.0, 8.0],
            uv: [0.0, 0.0, 1.0, 1.0],
            c0: [1.0, 0.0, 0.0, 1.0],
            c1: [0.0, 1.0, 0.0, 1.0],
            gradient: 3,
            rotate_uv: false,
            w: 2,
        };
        assert!(b.push_quad(&q));
        assert!(b.push_quad(&q));
        assert!(!b.push_quad(&q));
        assert_eq!(b.indices[6..], [4, 5, 6, 5, 7, 6]);
        assert_eq!(b.verts[3][..4], [14.0, 28.0, 0.5, 2.0]);
        assert_eq!(b.verts[1][8..], q.c1);
        assert_eq!(b.verts[2][8..], q.c0);
    }

    #[test]
    fn visibility_gates() {
        let g = PartGlobals { hide_2d58: true, ..Default::default() };
        let p = UiPart::default();
        assert!(!p.may_show(&g, true));
        let p = UiPart { flags: part_flags::ALWAYS_VISIBLE, ..Default::default() };
        assert!(p.may_show(&g, false));
        let g = PartGlobals { pause_screen: true, fade: [1.0, 1.0, 1.0, 0.0], ..Default::default() };
        assert!(!UiPart::default().may_show(&g, false));
        assert!(UiPart::default().may_show(&g, true));
    }

    #[test]
    fn colour_latch() {
        let mut g = PartGlobals { fade: [0.5; 4], flags_094: 0x4_0000, ..Default::default() };
        let mut p = UiPart { flags: part_flags::SHOW_IN_PAUSE, ..Default::default() };
        assert_eq!(p.colour(&g), [1.0; 4]);
        assert!(p.fade_latch);
        g.flags_094 = 0;
        g.fade = [1.0; 4];
        p.colour(&g);
        assert!(!p.fade_latch);
        let mut c = [-1.0, 0.5, 2.0, 1.0];
        clamp_colour(&mut c);
        assert_eq!(c, [0.0, 0.5, 1.0, 1.0]);
    }
}
