//! Small `cUICtrl` / `cUIPrimWork` / UI hit-list pieces (`0x00CB3870..0x00D20CF0`):
//! the works' dirty flags, the content-check frame thunks, pad / mouse
//! detection, the arc setter, the "state finished" node flags, the draw-list
//! ordering, the UI part state machine, the cursor hit records, the layout
//! loads of the HUD parts and the per-mode shader constants of the prim draw.
//!
//! The D3D9 constant uploads of the shader setups become [`ShaderSetup`]
//! values (DEVIATION: the wgpu UI pass in `ui/render.rs` takes them as
//! uniforms; the exe's shader handles / sampler binds are not modelled).

/// Two dirty flags (`+0x30` / `+0x34`).
/// Original: 0x00CB5F10 (UI work `+0x24` update: set both)
pub fn mark_work24(f: &mut [bool; 2]) {
    *f = [true; 2];
}

/// Two dirty flags (`+0x34` / `+0x38`).
/// Original: 0x00CB6470 (UI work `+0x20` update: set both)
pub fn mark_work20(f: &mut [bool; 2]) {
    *f = [true; 2];
}

/// Twenty-one dirty flags (`+0xC0..+0x110`).
/// Original: 0x00CB68B0 (UI work `+0x1C` update: set all)
pub fn mark_work1c(f: &mut [bool; 21]) {
    *f = [true; 21];
}

/// Twenty-one dirty flags (`+0x18..+0x68`).
/// Original: 0x00CB6D30 (UI work `+0x28` update: set all)
pub fn mark_work28(f: &mut [bool; 21]) {
    *f = [true; 21];
}

/// The frame part of `ContentCheckFrameBase` / `ContentCheckWindowBase`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContentCheckFrame {
    /// `+0x1C`.
    pub suppressed: bool,
    /// `+0x1F4`: restored once.
    pub restored: bool,
    /// `+0x04`.
    pub has_content: bool,
    /// `+0x1F8`.
    pub has_content2: bool,
}

impl ContentCheckFrame {
    /// vt+0x10: forwards to the inner ctrl (`+0x40`) vt+0xC.
    /// Original: 0x00CB3870
    pub fn update(&self, inner: impl FnOnce()) {
        inner();
    }

    /// vt+0x8 (lost device): unless suppressed, and when not yet restored
    /// or it has content, call the inner ctrl's vt+0x10 and mark restored.
    /// Original: 0x00CB3890
    pub fn lost_device(&mut self, inner: impl FnOnce()) {
        if !self.suppressed && (!self.restored || self.has_content || self.has_content2) {
            inner();
            self.restored = true;
        }
    }
}

/// Pad / mouse detection and the two button bytes' edges and repeats.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputModeDetect {
    /// `+0x00..+0x01`: this frame's bytes.
    pub cur: [u8; 2],
    /// `+0x02..+0x03`: last frame's bytes.
    pub prev: [u8; 2],
    /// `+0x04..+0x05`: bits that went on.
    pub on: [u8; 2],
    /// `+0x06..+0x07`: bits that went off, plus the held bits on a repeat.
    pub off_or_repeat: [u8; 2],
    /// `+0x08..+0x09`: a copy of `on`.
    pub trig: [u8; 2],
    /// `+0x0C..+0x10`: frames unchanged.
    pub repeat: [u32; 2],
    /// `+0x14`: true = mouse mode.
    pub mouse: bool,
}

impl InputModeDetect {
    /// Mouse activity (`0x00CAC9D0`) selects the mouse; else a key /
    /// button (`DAT_01B7B910`) or any of the four stick axes at 600 or more
    /// selects the pad; no pad (`0x00DDA340(0)` = 0) forces the mouse. Then
    /// per byte: edges, and when unchanged a repeat counter that fires at
    /// 10 and then every third frame (reaching 13 sets it back to 10).
    /// *inferred*: `cur` is the two button bytes the exe reads from a stack
    /// buffer the decompile leaves unnamed.
    /// Original: 0x00CC90D0
    pub fn update(&mut self, mouse_active: bool, key: bool, axes: [f32; 4], pad_present: bool, cur: [u8; 2]) {
        if mouse_active {
            self.mouse = true;
        } else if key || axes.iter().any(|a| 600.0 <= a.abs()) {
            self.mouse = false;
        }
        if !pad_present {
            self.mouse = true;
        }
        for i in 0..2 {
            let c = cur[i];
            let p = self.prev[i];
            self.cur[i] = c;
            let on = (p ^ c) & c;
            self.off_or_repeat[i] = (p ^ c) & p;
            self.on[i] = on;
            self.trig[i] = on;
            if p == c {
                let old = self.repeat[i];
                self.repeat[i] = old + 1;
                let fire = if old + 1 == 10 {
                    true
                } else if old + 1 < 13 {
                    false
                } else {
                    self.repeat[i] = old - 2;
                    true
                };
                if fire {
                    self.off_or_repeat[i] |= c;
                }
            } else {
                self.repeat[i] = 0;
            }
            self.prev[i] = self.cur[i];
        }
    }
}

/// Ext id of the arc piece (`0x1F6` = 502).
pub const ARC_EXT: u32 = 0x1F6;

/// The arc angle a node of ext 502 gets: clamped to 0..2π (negative → 0).
/// Original: 0x00CCE3D0
pub fn arc_angle(v: f32) -> f32 {
    if !(0.0 <= v) {
        0.0
    } else if 6.283_185_5 < v {
        6.283_185_5
    } else {
        v
    }
}

/// The node flags `0x00CDF240` writes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NodeStateFlags {
    /// `+0x3ED`.
    pub finished: bool,
    /// `+0x3EE`.
    pub touched: bool,
}

/// Every node a layout state lists (8 groups of 5 ids at state `+0x10`,
/// 6 bytes apart; 0xFF none) gets `finished` = `value` and `touched`.
/// `node_of` is the id table `+0x86 + 2·id` (ids 1..99).
/// Original: 0x00CDF240
pub fn mark_state_nodes(
    groups: &[[u8; 6]; 8],
    node_of: impl Fn(u8) -> Option<usize>,
    nodes: &mut [NodeStateFlags],
    value: bool,
) {
    for g in groups {
        for &id in &g[..5] {
            if id == 0xFF || !(1..=99).contains(&id) {
                continue;
            }
            if let Some(n) = node_of(id).and_then(|i| nodes.get_mut(i)) {
                n.finished = value;
                n.touched = true;
            }
        }
    }
}

/// A UI work in the draw list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrawWork {
    /// `+0x04`.
    pub active: bool,
    /// `+0x08`: layer 0..27.
    pub layer: u32,
    /// `+0x2C`: order inside the layer.
    pub sub: i32,
    /// `+0x30`: the computed sort key.
    pub key: i32,
}

/// The draw list: per layer a start of 1 + the counts before it (28 counts
/// at `+0x60`); each active work that passes the part gate (`0x00CAE180(1)`)
/// gets key = start + sub (layer 27 relative to its own start), is linked in
/// list order, then the list is sorted (`0x00DD75D0` with `0x00CAEE30`;
/// *inferred* ascending by key, stable). Returns the drawn works in order.
/// Original: 0x00CE4290
pub fn order_draw_list(counts: &[i32; 28], works: &mut [DrawWork], gate: impl Fn(usize) -> bool) -> Vec<usize> {
    let mut start = [0i32; 28];
    let mut acc = 1;
    for (i, c) in counts.iter().enumerate() {
        start[i] = acc;
        acc += c;
    }
    let mut out = Vec::new();
    for (i, w) in works.iter_mut().enumerate() {
        if !w.active || !gate(i) {
            continue;
        }
        let l = (w.layer as usize).min(27);
        w.key = start[l] + w.sub;
        if w.layer > 0x1A {
            w.key -= start[27];
        }
        out.push(i);
    }
    out.sort_by_key(|&i| works[i].key);
    out
}

/// The UI part callbacks the state machine drives.
pub trait UiPartHooks {
    /// `0x00C1CF50` + `0x00C1CFD0` and `DAT_01DC1B74 == 5`: ready to load.
    fn ready(&mut self) -> bool;
    /// `+0x10` set and `0x00CAD390`: hold.
    fn hold(&mut self) -> bool;
    /// `0x00CCDDA0(+0x08)`: play the layout state; false fails the part.
    fn load(&mut self) -> bool;
    /// vt+0x08.
    fn setup(&mut self);
    /// vt+0x0C.
    fn show(&mut self);
    /// vt+0x14.
    fn update(&mut self);
}

/// UI part vt+4: 0 = waiting to load, 1 = loaded (show once), 2 = shown,
/// −1 = failed.
/// Original: 0x00CE4C50
pub fn part_step(state: &mut i32, h: &mut dyn UiPartHooks) {
    match *state {
        0 => {
            if !h.ready() || h.hold() {
                return;
            }
            if !h.load() {
                *state = -1;
                return;
            }
            h.setup();
            h.update();
            *state = 1;
        }
        1 => {
            h.show();
            *state = 2;
            h.update();
        }
        2 => h.update(),
        _ => {}
    }
}

/// Play layout state `n` on the ctrl (`+0x14` vt+0x14 with `0x00CB2250(1,
/// n)`); on success the ctrl's root (`+0x40`, only when `+0xB8` and `+0xBC`
/// are set) is cached at `+0x18`. Returns whether it played.
/// Original: 0x00CCDDA0
pub fn play_layout_state(play: impl FnOnce() -> bool, loaded: bool, root: &mut bool) -> bool {
    if !play() {
        return false;
    }
    *root = loaded;
    true
}

/// A cursor hit record (0x44 bytes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitRecord {
    /// `[0]`: area id, −1 none.
    pub id: i32,
    /// `[3]`.
    pub link: i32,
    /// `[6]`: area kind (`0x00982F00`).
    pub kind: i32,
    /// The anchor the delta is taken from.
    pub anchor: [f32; 2],
    /// The cursor (`+0x9C` / `+0xA0`).
    pub cursor: [f32; 2],
    /// anchor − cursor.
    pub delta: [f32; 2],
    /// Button code of `+0xD0` (pressed).
    pub press: u32,
    /// Button code of `+0xCC` (held).
    pub held: u32,
}

impl Default for HitRecord {
    fn default() -> Self {
        Self { id: -1, link: -1, kind: 0, anchor: [0.0; 2], cursor: [0.0; 2], delta: [0.0; 2], press: 0, held: 0 }
    }
}

/// The record's button code: 1 → 1, 2 → 2, 3 → 4, 4 → 3, else 0.
pub fn button_code(b: u32) -> u32 {
    match b {
        1 => 1,
        2 => 2,
        3 => 4,
        4 => 3,
        _ => 0,
    }
}

/// The cursor state the hit records read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HitCursor {
    /// `+0x9C` / `+0xA0`.
    pub pos: [f32; 2],
    /// `+0xCC`.
    pub held: u32,
    /// `+0xD0`.
    pub press: u32,
    /// `+0x70`: list enabled.
    pub enabled: bool,
}

/// Record the cursor against area `id` (`< 0`: an empty record while the
/// list is enabled). `fill` is `0x00CFD090` (the area's record: its anchor),
/// `kind_of` is `0x00982F00`; kinds 1 / 3 anchor on the cursor itself.
/// Appended while below `cap` (`+0x64`); always "succeeds".
/// DEVIATION: with `id < 0` and the list disabled the exe appends an
/// uninitialised record; here an empty one.
/// Original: 0x00D12710
pub fn record_hit(
    c: &HitCursor,
    id: i32,
    fill: impl FnOnce(i32) -> HitRecord,
    kind_of: impl FnOnce(i32) -> i32,
    list: &mut Vec<HitRecord>,
    cap: usize,
) -> bool {
    let mut r = HitRecord::default();
    if id >= 0 {
        r = fill(id);
        r.kind = kind_of(id);
        if r.kind == 1 || r.kind == 3 {
            r.anchor = c.pos;
        }
        r.cursor = c.pos;
        r.delta = [r.anchor[0] - c.pos[0], r.anchor[1] - c.pos[1]];
        r.press = button_code(c.press);
    }
    r.held = button_code(c.held);
    if list.len() < cap {
        list.push(r);
    }
    true
}

/// Process the hit list: clear it (`0x009832C0`), then record each queued
/// area id; false when the list is disabled.
/// Original: 0x00D20C90
pub fn process_hits(c: &HitCursor, queued: &[i32], mut rec: impl FnMut(i32)) -> bool {
    if !c.enabled {
        return false;
    }
    for &id in queued {
        rec(id);
    }
    true
}

/// The same, only while `DAT_01DC0730` is set.
/// Original: 0x00D20CF0
pub fn process_hits_if(enabled_global: bool, f: impl FnOnce() -> bool) -> bool {
    enabled_global && f()
}

/// A layout node for the hit registration.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HitNode {
    /// vt+8 kind: 9 = hit area, 0 = child ctrl.
    pub kind: u32,
    pub children: Vec<HitNode>,
}

/// Register every kind-9 node (`0x00D120F0(+0x154, +0x158, index)`),
/// recursing into kind-0 children; the result is the AND of the
/// registrations (true when there are none).
/// Original: 0x00D1E000
pub fn register_hit_nodes(nodes: &[HitNode], reg: &mut dyn FnMut(usize) -> bool) -> bool {
    let mut ok = true;
    for (i, n) in nodes.iter().enumerate() {
        match n.kind {
            9 => ok &= reg(i),
            0 => {
                register_hit_nodes(&n.children, reg);
            }
            _ => {}
        }
    }
    ok
}

/// The layout loads of the HUD parts: package (2 = `hud`), layout id,
/// instance count, the `+0x1FC` layer and the `+0x28` flag bits set once
/// the layout is up (`+0xB8` and `+0xBC`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutLoad {
    pub package: u32,
    pub id: u32,
    pub count: u32,
    pub layer: u32,
    pub flags: u32,
}

/// Original: 0x00D23540 (`cEffectDatsuDispBase` load: `hud0060`)
pub const DATSU_DISP: LayoutLoad = LayoutLoad { package: 2, id: 0x60, count: 1, layer: 4, flags: 0x2000_0000 };
/// Original: 0x00D23F20 (`hud0044`, `cEnemyTargetDisp`'s parts)
pub const ENEMY_TARGET_DISP: LayoutLoad = LayoutLoad { package: 2, id: 0x44, count: 1, layer: 1, flags: 0x2002_0000 };
/// Original: 0x00D252E0 (`cLockOnMarkerDisp`: `hud0523`)
pub const LOCK_ON_MARKER: LayoutLoad = LayoutLoad { package: 2, id: 0x523, count: 1, layer: 3, flags: 0x1_0000 };
/// Original: 0x00D25A50 (radar L icons: `hud0517`, 5)
pub const RADAR_ICON_L: LayoutLoad = LayoutLoad { package: 2, id: 0x517, count: 5, layer: 0, flags: 0x2000_0000 };
/// Original: 0x00D25AD0 (radar M icons: `hud0516`, 10)
pub const RADAR_ICON_M: LayoutLoad = LayoutLoad { package: 2, id: 0x516, count: 10, layer: 0, flags: 0x2000_0000 };
/// Original: 0x00D25B50 (radar S icons: `hud0511`, 10)
pub const RADAR_ICON_S: LayoutLoad = LayoutLoad { package: 2, id: 0x511, count: 10, layer: 0, flags: 0x2000_0000 };

/// `cRadarMapBase` load: `hud0512` from package 2, or in the prologue
/// (`DAT_01BEA090` bit 31) layout 1 of package 4; through `0x00D1FB20`,
/// which stores the package as the layer.
/// Original: 0x00D258F0
pub fn radar_base_load(prologue: bool) -> LayoutLoad {
    let (package, id) = if prologue { (4, 1) } else { (2, 0x512) };
    LayoutLoad { package, id, count: 1, layer: package, flags: 0x2000_0000 }
}

/// The generic part load: load the uid (`0x00CC9000`), build the ctrl
/// (`+0x40` vt+8), mark it loaded (`+0x0C`, `+0x18`), layer = package, then
/// register the hit nodes; true when they all registered.
/// Original: 0x00D1FB20
pub fn load_part(l: &LayoutLoad, uid_ok: bool, build: impl FnOnce(&LayoutLoad) -> bool, hits: impl FnOnce() -> bool) -> Option<u32> {
    if !uid_ok || !build(l) {
        return None;
    }
    hits().then_some(l.package)
}

/// The colour a prim shader setup uploads: `base` × the screen colour
/// (`DAT_01DC2050..5C`) unless the blend (`+0x70`) is 2 (subtractive).
pub fn shader_colour(base: [f32; 4], blend: u32, screen: [f32; 4]) -> [f32; 4] {
    if blend == 2 {
        return base;
    }
    [base[0] * screen[0], base[1] * screen[1], base[2] * screen[2], base[3] * screen[3]]
}

/// The UI manager's colour words (object `0x01DC2010`) as its init leaves
/// them: `+0x10` fade (`DAT_01DC2020`), `+0x20` override, `+0x30` tint,
/// `+0x40` the screen colour `DAT_01DC2050` that [`shader_colour`]
/// multiplies by. Searched 2026-10-20 (batch 15): the image stores to
/// `0x01DC2050..5C` by address nowhere, and of the manager methods called
/// with `ECX = 0x01DC2010` only this init writes `+0x40..+0x4C`, so the
/// screen colour stays (1, 1, 1, 1) unless a writer through a held
/// pointer exists (not found).
///
/// Original: 0x00D0D500 (colour words)
pub const MANAGER_COLOURS_INIT: [[f32; 4]; 4] = [[1.0, 1.0, 1.0, 1.0], [1.0, 1.0, 1.0, 0.0], [1.0, 1.0, 1.0, 0.0], [1.0, 1.0, 1.0, 1.0]];

/// The screen colour `DAT_01DC2050..5C` ([`MANAGER_COLOURS_INIT`] `+0x40`).
pub const SCREEN_COLOUR: [f32; 4] = MANAGER_COLOURS_INIT[3];

/// What a draw mode's shader setup uploads (D3D9 constants → uniforms).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShaderSetup {
    /// The colour constant.
    pub colour: [f32; 4],
    /// Texture-space scale `+0xEC / tex w`, `+0xF0 / tex h` (modes 5..9).
    pub uv_scale: Option<[f32; 2]>,
    /// Mode 9: screen size / grid texture size, and the scroll `+0x108`.
    pub grid: Option<([f32; 2], [f32; 2])>,
    /// Modes 5 / 6: the shared render target (`DAT_01DC2D08` while
    /// `DAT_01DC2D0C`) is bound when `+0xE8` is set.
    pub uses_target: bool,
}

/// The prim fields the shader setups read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PrimShaderIn {
    /// `+0x7C..+0x88`.
    pub colour: [f32; 4],
    /// `+0x70`.
    pub blend: u32,
    /// `+0xEC` / `+0xF0`.
    pub uv_size: [f32; 2],
    /// The bound texture's size (`+0x68` `+8` / `+0xC`).
    pub tex_size: [f32; 2],
    /// `+0xE8`.
    pub target: bool,
    /// `+0x108` / `+0x10C`.
    pub scroll: [f32; 2],
}

/// The ten shader setups of the prim draw. Modes 1, 3 and 4 upload white
/// (and bind the `DAT_01B83BD8` target's texture, `0x00EB9070` +
/// `0x00FA0740(0)`), the others the prim colour; every mode takes the
/// screen colour (`shader_colour`, skipped for blend 2); mode 9 (grid,
/// textures `0x484B51B5` / `0x3F4C6123`, default 8 × 8) then also
/// multiplies by the fade colour `DAT_01DC2020..2C` unless `DAT_01BEA060`
/// bit 7 — for every blend, subtractive included (checked 2026-10-20).
/// Original: 0x00CCACA0 (mode 0)
/// Original: 0x00CCADE0 (mode 1)
/// Original: 0x00CCAF10 (mode 3)
/// Original: 0x00CCB030 (mode 4)
/// Original: 0x00CCB150 (mode 2)
/// Original: 0x00CCB270 (mode 5)
/// Original: 0x00CCB410 (mode 6)
/// Original: 0x00CCB5C0 (mode 7)
/// Original: 0x00CCB700 (mode 8)
/// Original: 0x00CCB840 (mode 9)
pub fn shader_setup(mode: u32, p: &PrimShaderIn, screen: [f32; 4], fade: [f32; 4], fade_off: bool, screen_px: [f32; 2], grid_tex: Option<[f32; 2]>) -> ShaderSetup {
    let base = if matches!(mode, 1 | 3 | 4) { [1.0; 4] } else { p.colour };
    let uv = (mode >= 5).then(|| [p.uv_size[0] / p.tex_size[0], p.uv_size[1] / p.tex_size[1]]);
    if mode == 9 {
        let c = shader_colour(base, p.blend, screen);
        let colour = if fade_off { c } else { [c[0] * fade[0], c[1] * fade[1], c[2] * fade[2], c[3] * fade[3]] };
        let g = grid_tex.unwrap_or([8.0, 8.0]);
        return ShaderSetup { colour, uv_scale: uv, grid: Some(([screen_px[0] / g[0], screen_px[1] / g[1]], p.scroll)), uses_target: false };
    }
    ShaderSetup { colour: shader_colour(base, p.blend, screen), uv_scale: uv, grid: None, uses_target: matches!(mode, 5 | 6) && p.target }
}

/// The shader set `0x00CCBA80` picks: the prim's mode (`+0x0C`) unless the
/// blend (`+0x70`) overrides it: 3 → 1, 4 → 2 (not for modes 6 / 8), 5 → 3,
/// 6 → 4.
/// Original: 0x00CCBA80 (cUIPrimWork draw: the shader choice; the render
/// targets, stencil and blend states are the wgpu pass's, DEVIATION)
pub fn draw_shader_mode(mode: u32, blend: i32) -> u32 {
    match blend {
        3 => 1,
        4 if mode != 6 && mode != 8 => 2,
        5 => 3,
        6 => 4,
        _ => mode,
    }
}

/// The shader-set object each draw mode's setup activates (`0x00F990E0`),
/// by mode: `DAT_01DC2060`, `2100`, `22E0`, `21A0`, `2240`, `259C`, `266C`,
/// `273C`, `27E8`, `2894`.
pub const PRIM_SHADER_SETS: [u32; 10] =
    [0x01DC_2060, 0x01DC_2100, 0x01DC_22E0, 0x01DC_21A0, 0x01DC_2240, 0x01DC_259C, 0x01DC_266C, 0x01DC_273C, 0x01DC_27E8, 0x01DC_2894];

/// D3D9 blend factors / ops as `0x00F9D970` / `0x00F9DA00` take them.
pub mod d3d_blend {
    pub const ZERO: u32 = 1;
    pub const ONE: u32 = 2;
    pub const SRC_ALPHA: u32 = 5;
    pub const INV_SRC_ALPHA: u32 = 6;
    pub const OP_ADD: u32 = 1;
    pub const OP_REV_SUBTRACT: u32 = 3;
    pub const OP_MAX: u32 = 5;
}

/// The render target a prim's mask mode (`+0x78`) draws into or samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaskTarget {
    /// Modes 0 and 0xB: the current target.
    None,
    /// Modes 1..5: `DAT_01B83BDC`.
    Scene,
    /// Modes 6..10: the UI mask target `DAT_01BE0BB0`.
    Ui,
}

/// The blend / state decisions of `0x00CCBA80` for one prim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrimStates {
    /// Colour (src, dst, op) through `0x00F9D970`.
    pub colour: (u32, u32, u32),
    /// Alpha (src, dst, op) through `0x00F9DA00`.
    pub alpha: (u32, u32, u32),
    /// The shader set that runs (`None`: mask modes 1/3/6/8 only clear).
    pub shader_mode: Option<u32>,
    /// The target bound before the draw (when not already bound).
    pub target: MaskTarget,
    /// Modes 1/3/6/8 clear that target: colour `0xFFFFFF` (1, 6) or
    /// `0xFFFFFFFF` (3, 8), depth 1.0.
    pub clear: Option<u32>,
    /// Modes 5 / 10: the mask target's texture is passed to the setup
    /// instead of the white texture `0x5864A24F`.
    pub samples_mask: bool,
    /// `0x00F9DA90(0)` for mask modes 1..4 and 6..9 (restored to 1 after).
    pub state_da90_off: bool,
    /// `0x00F9DB30(0)` for blends 1 and 2 (restored to 1 after).
    pub state_db30_off: bool,
    /// Mode 0xB: the scissor rectangle `DAT_01DC2CF0..CFC` (rounded).
    pub scissor: bool,
}

/// Original: 0x00CCBA80 (cUIPrimWork draw: the target, blend and shader
/// choice). `mask` is `+0x78`, `blend` `+0x70`, `mode` `+0x0C`,
/// `target_is_d4`: the chosen mask target equals `+0xD4` (picks the alpha
/// op ADD over MAX). DEVIATION: the port draws into a gamma-space canvas
/// that keeps the destination alpha, so only `colour` reaches wgpu.
pub fn prim_states(mask: u32, blend: i32, mode: u32, target_is_d4: bool) -> PrimStates {
    use d3d_blend::*;
    let target = match mask {
        1..=5 => MaskTarget::Scene,
        6..=10 => MaskTarget::Ui,
        _ => MaskTarget::None,
    };
    let clear = match mask {
        1 | 6 => Some(0x00FF_FFFF),
        3 | 8 => Some(0xFFFF_FFFF),
        _ => None,
    };
    let alpha_blend = (SRC_ALPHA, INV_SRC_ALPHA, OP_ADD);
    let (colour, alpha, shader, db30) = match mask {
        2 | 7 => (alpha_blend, alpha_blend, mode, false),
        4 | 9 => (alpha_blend, (SRC_ALPHA, ONE, OP_REV_SUBTRACT), mode, false),
        _ => {
            let colour = match blend {
                1 => (SRC_ALPHA, ONE, OP_ADD),
                2 => (SRC_ALPHA, ONE, OP_REV_SUBTRACT),
                -1 => (ONE, ZERO, OP_ADD),
                _ => alpha_blend,
            };
            let op = if target_is_d4 { OP_ADD } else { OP_MAX };
            (colour, (ONE, ZERO, op), draw_shader_mode(mode, blend), matches!(blend, 1 | 2))
        }
    };
    PrimStates {
        colour,
        alpha,
        shader_mode: (!matches!(mask, 1 | 3 | 6 | 8)).then_some(shader),
        target,
        clear,
        samples_mask: matches!(mask, 5 | 10),
        state_da90_off: matches!(mask, 1..=4 | 6..=9),
        state_db30_off: db30,
        scissor: mask == 0xB,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_mode_and_repeat() {
        let mut m = InputModeDetect::default();
        m.update(false, false, [0.0, 599.0, 0.0, 0.0], true, [1, 0]);
        assert!(!m.mouse);
        assert_eq!(m.on, [1, 0]);
        m.update(true, false, [0.0; 4], true, [1, 0]);
        assert!(m.mouse);
        m.update(false, false, [0.0, -600.0, 0.0, 0.0], true, [1, 0]);
        assert!(!m.mouse);
        m.update(false, false, [0.0; 4], false, [1, 0]);
        assert!(m.mouse);
        // Held: counter 3 now; fires at 10, then every third frame (13 → 10).
        let mut fired = vec![];
        for f in 0..12 {
            m.update(false, false, [0.0; 4], true, [1, 0]);
            if m.off_or_repeat[0] & 1 != 0 {
                fired.push(f);
            }
        }
        assert_eq!(fired, vec![6, 9]);
    }

    #[test]
    fn arc_and_codes() {
        assert_eq!(arc_angle(-1.0), 0.0);
        assert_eq!(arc_angle(9.0), 6.283_185_5);
        assert_eq!(arc_angle(1.0), 1.0);
        assert_eq!([1, 2, 3, 4, 5].map(button_code), [1, 2, 4, 3, 0]);
        assert_eq!(draw_shader_mode(6, 4), 6);
        assert_eq!(draw_shader_mode(0, 4), 2);
        assert_eq!(draw_shader_mode(7, 0), 7);
    }

    #[test]
    fn draw_order() {
        let mut counts = [0; 28];
        counts[0] = 3;
        counts[1] = 2;
        let mut w = vec![
            DrawWork { active: true, layer: 1, sub: 0, key: 0 },
            DrawWork { active: true, layer: 0, sub: 2, key: 0 },
            DrawWork { active: false, layer: 0, sub: 0, key: 0 },
            DrawWork { active: true, layer: 27, sub: 1, key: 0 },
        ];
        let o = order_draw_list(&counts, &mut w, |_| true);
        assert_eq!(o, vec![3, 1, 0]);
        assert_eq!((w[0].key, w[1].key, w[3].key), (4, 3, 1));
    }

    #[test]
    fn state_nodes_and_hits() {
        let mut g = [[0xFF; 6]; 8];
        g[0][0] = 2;
        g[1][4] = 5;
        g[2][5] = 7; // the sixth byte is not an id
        let mut n = vec![NodeStateFlags::default(); 10];
        mark_state_nodes(&g, |id| Some(id as usize), &mut n, true);
        assert!(n[2].finished && n[5].touched && !n[7].touched);
        let c = HitCursor { pos: [10.0, 20.0], held: 3, press: 4, enabled: true };
        let mut l = vec![];
        record_hit(&c, 1, |_| HitRecord { anchor: [12.0, 25.0], ..Default::default() }, |_| 0, &mut l, 2);
        record_hit(&c, 2, |_| HitRecord::default(), |_| 3, &mut l, 2);
        record_hit(&c, -1, |_| unreachable!(), |_| 0, &mut l, 2);
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].delta, l[0].press, l[0].held), ([2.0, 5.0], 3, 4));
        assert_eq!(l[1].delta, [0.0, 0.0]);
        let tree = vec![HitNode { kind: 9, children: vec![] }, HitNode { kind: 0, children: vec![HitNode { kind: 9, children: vec![] }] }];
        let mut seen = 0;
        assert!(register_hit_nodes(&tree, &mut |_| {
            seen += 1;
            true
        }));
        assert_eq!(seen, 2);
    }

    #[test]
    fn part_machine() {
        struct H(Vec<&'static str>, bool);
        impl UiPartHooks for H {
            fn ready(&mut self) -> bool {
                true
            }
            fn hold(&mut self) -> bool {
                false
            }
            fn load(&mut self) -> bool {
                self.1
            }
            fn setup(&mut self) {
                self.0.push("setup")
            }
            fn show(&mut self) {
                self.0.push("show")
            }
            fn update(&mut self) {
                self.0.push("update")
            }
        }
        let mut h = H(vec![], true);
        let mut s = 0;
        for _ in 0..3 {
            part_step(&mut s, &mut h);
        }
        assert_eq!(h.0, ["setup", "update", "show", "update", "update"]);
        let mut f = H(vec![], false);
        let mut s = 0;
        part_step(&mut s, &mut f);
        assert_eq!(s, -1);
    }

    #[test]
    fn screen_colour_from_manager_init() {
        assert_eq!(SCREEN_COLOUR, [1.0; 4]);
        assert_eq!(shader_colour([0.5, 0.25, 1.0, 0.5], 0, SCREEN_COLOUR), [0.5, 0.25, 1.0, 0.5]);
    }

    #[test]
    fn shader_colours() {
        let p = PrimShaderIn { colour: [0.5; 4], blend: 0, uv_size: [64.0, 32.0], tex_size: [128.0, 128.0], ..Default::default() };
        let s = shader_setup(2, &p, [0.5; 4], [1.0; 4], false, [1280.0, 720.0], None);
        assert_eq!(s.colour, [0.25; 4]);
        assert_eq!(shader_setup(1, &p, [0.5; 4], [1.0; 4], false, [1280.0, 720.0], None).colour, [0.5; 4]);
        let g = shader_setup(9, &p, [0.5; 4], [0.5; 4], false, [1280.0, 720.0], None);
        // Screen colour, then the fade colour: 0.5 × 0.5 × 0.5.
        assert_eq!(g.colour, [0.125; 4]);
        let sub = PrimShaderIn { blend: 2, ..p };
        assert_eq!(shader_setup(9, &sub, [0.5; 4], [0.5; 4], false, [1280.0, 720.0], None).colour, [0.25; 4]);
        assert_eq!(shader_setup(9, &sub, [0.5; 4], [0.5; 4], true, [1280.0, 720.0], None).colour, [0.5; 4]);
        assert_eq!(g.grid.unwrap().0, [160.0, 90.0]);
        assert_eq!(g.uv_scale, Some([0.5, 0.25]));
        assert_eq!(radar_base_load(true).layer, 4);
    }

    #[test]
    fn prim_draw_states() {
        use d3d_blend::*;
        let s = prim_states(0, 1, 0, true);
        assert_eq!((s.colour, s.alpha, s.shader_mode, s.state_db30_off), ((SRC_ALPHA, ONE, OP_ADD), (ONE, ZERO, OP_ADD), Some(0), true));
        assert_eq!(prim_states(0, 2, 0, false).colour, (SRC_ALPHA, ONE, OP_REV_SUBTRACT));
        assert_eq!(prim_states(0, 2, 0, false).alpha.2, OP_MAX);
        assert_eq!(prim_states(0, -1, 0, true).colour, (ONE, ZERO, OP_ADD));
        assert_eq!(prim_states(0, 5, 0, true).shader_mode, Some(3));
        // Mask modes 2/7/4/9 keep the prim's own shader.
        assert_eq!(prim_states(7, 5, 0, true).shader_mode, Some(0));
        assert_eq!(prim_states(9, 0, 0, true).alpha, (SRC_ALPHA, ONE, OP_REV_SUBTRACT));
        let c = prim_states(3, 0, 0, true);
        assert_eq!((c.shader_mode, c.clear, c.target), (None, Some(0xFFFF_FFFF), MaskTarget::Scene));
        assert!(prim_states(10, 0, 0, true).samples_mask && prim_states(0xB, 0, 0, true).scissor);
        assert_eq!(PRIM_SHADER_SETS[9], 0x01DC_2894);
    }
}
