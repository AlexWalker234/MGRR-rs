//! Batch 13: Raiden's per-frame pad update and the small input / damage / sub-weapon
//! helpers next to it (`0x00B93700`..`0x00B954D0`).
//!
//! These functions touch dozens of `Pl0000` words each, so the actor is modelled as a
//! sparse word store ([`Words`], byte offsets as in the exe) and every engine call goes
//! through [`PadEngine`] in the exe's order. Globals are the `DAT_01BEAxxx` words.
//! The live controller (`controller/tick.rs`, `ar_mode.rs`, `targeting.rs`) keeps its own
//! named fields; these ports are the reference those parts are checked against.
#![allow(dead_code)]

use std::collections::BTreeMap;

use crate::player::controller::wrap_angle;

/// Sparse `Pl0000` word store keyed by byte offset. Missing words read as 0.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Words(pub BTreeMap<u32, u32>);

impl Words {
    pub fn u(&self, off: u32) -> u32 {
        self.0.get(&off).copied().unwrap_or(0)
    }
    pub fn i(&self, off: u32) -> i32 {
        self.u(off) as i32
    }
    pub fn f(&self, off: u32) -> f32 {
        f32::from_bits(self.u(off))
    }
    pub fn set(&mut self, off: u32, v: u32) {
        self.0.insert(off, v);
    }
    pub fn seti(&mut self, off: u32, v: i32) {
        self.set(off, v as u32);
    }
    pub fn setf(&mut self, off: u32, v: f32) {
        self.set(off, v.to_bits());
    }
    pub fn and(&mut self, off: u32, m: u32) {
        let v = self.u(off) & m;
        self.set(off, v);
    }
    pub fn or(&mut self, off: u32, m: u32) {
        let v = self.u(off) | m;
        self.set(off, v);
    }
    /// `pressed (+0xCFC) & mask word`.
    pub fn press(&self, mask_off: u32) -> bool {
        self.u(o::PRESSED) & self.u(mask_off) != 0
    }
    /// `held (+0xCF8) & mask word`.
    pub fn hold(&self, mask_off: u32) -> bool {
        self.u(o::HELD) & self.u(mask_off) != 0
    }
}

/// The `DAT_01BEAxxx` flag words these functions read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Globals {
    pub g060: u32,
    pub g064: u32,
    pub g070: u32,
    pub g090: u32,
    pub g094: u32,
}

/// Byte offsets on the Raiden actor.
pub mod o {
    pub const YAW: u32 = 0x94;
    pub const DT: u32 = 0x910;
    pub const PHASE: u32 = 0x61C;
    pub const ACTION_618: u32 = 0x618;
    pub const HP: u32 = 0x870;
    /// The 12-word pad block `+0xCF8..+0xD28`.
    pub const PAD: u32 = 0xCF8;
    pub const HELD: u32 = 0xCF8;
    pub const PRESSED: u32 = 0xCFC;
    pub const RELEASED: u32 = 0xD04;
    pub const LX: u32 = 0xD08;
    pub const LY: u32 = 0xD0C;
    pub const RX: u32 = 0xD10;
    pub const RY: u32 = 0xD14;
    pub const STICK_LEN2: u32 = 0xD28;
    pub const STICK_ANGLE: u32 = 0xD2C;
    pub const STICK_YAW: u32 = 0xD30;
    pub const CAM_HEADING: u32 = 0xD34;
    pub const LOCKON_BTN: u32 = 0xE08;
    pub const LOCKON_ON: u32 = 0xE0C;
    pub const LOCKON_PRESSED: u32 = 0xE10;
    pub const M_E14: u32 = 0xE14;
    pub const M_JUMP: u32 = 0xE18;
    pub const M_LIGHT: u32 = 0xE20;
    pub const M_STRONG: u32 = 0xE24;
    pub const M_E28: u32 = 0xE28;
    pub const M_E30: u32 = 0xE30;
    pub const M_E34: u32 = 0xE34;
    pub const M_E38: u32 = 0xE38;
    pub const M_E3C: u32 = 0xE3C;
    pub const M_RUN: u32 = 0xE48;
    pub const M_BLADE: u32 = 0xE50;
    pub const M_E5C: u32 = 0xE5C;
    pub const M_E60: u32 = 0xE60;
    pub const M_E64: u32 = 0xE64;
    pub const M_E68: u32 = 0xE68;
    pub const STRONG_HOLD_T: u32 = 0xE80;
    pub const LIGHT_HOLD_T: u32 = 0xE84;
    pub const PAD_SOURCE: u32 = 0x2564;
    pub const STICK_HOLD: u32 = 0x37E8;
    pub const BLADE_LATCH: u32 = 0x3BCC;
    pub const PREV_STICKS: u32 = 0x3BD4;
    pub const RUN_HELD: u32 = 0x40CC;
    pub const AR_TOGGLE: u32 = 0x53E8;
    pub const AR_PREV: u32 = 0x53EC;
}

/// Counters `0x00B93790` decrements by one while non-zero (byte offsets).
pub const PAD_COUNTERS: [u32; 22] = [
    0x25B4, 0x25BC, 0x25B8, 0x25B0, 0x2568, 0x256C, 0x2570, 0x2580, 0x2598, 0x2574, 0x2584,
    0x2578, 0x2588, 0x25A4, 0x25AC, 0xE70, 0x2590, 0x2594, 0xE74, 0xE78, 0xE7C, 0x25A8,
];

/// Stick length squared of the walk threshold (300 squared).
pub const WALK_LEN2: f32 = 90_000.0;
/// The per-tick step (1/60).
pub const TICK: f32 = 0.016_666_668;

/// Engine calls of the batch-13 pad / helper functions. Defaults answer "nothing".
pub trait PadEngine {
    /// `DAT_01B7B910` (source 0) / `DAT_01B7B940` (source 1): the 12-word pad block.
    fn pad_source(&mut self, _src: i32) -> [u32; 12] {
        [0; 12]
    }
    /// `vtable +0x32C`: Blade Mode on.
    fn blade_mode(&mut self) -> bool {
        false
    }
    /// `0x00B7A260`.
    fn b7a260(&mut self) {}
    /// The camera heading `0x00B93790` stores at `+0xD34`: `atan2` of the camera's
    /// `+0x1C0` / `+0x1B0` vectors (camera at `+0x2320`) turned by the actor matrix `+0xF0`.
    fn camera_heading(&mut self) -> f32 {
        0.0
    }
    /// The stick vector turned by the matrix `+0xD40` and measured by `0x00A8EC30`
    /// (inferred: the vector is the stick direction of `angle`).
    fn stick_world_yaw(&mut self, _angle: f32) -> f32 {
        0.0
    }
    /// `0x00B84E50`.
    fn b84e50(&mut self) {}
    /// `0x00A8CAB0`: current action id.
    fn action(&mut self) -> u32 {
        0
    }
    /// `0x00A8CAC0`.
    fn sub_action(&mut self) -> u32 {
        0
    }
    /// `0x00A8C760(bit)`: motion flag.
    fn motion_flag(&mut self, _bit: u32) -> bool {
        false
    }
    /// `vtable +0x354`.
    fn vt354(&mut self) -> bool {
        false
    }
    /// `vtable +0x1FC`.
    fn vt1fc(&mut self) -> bool {
        false
    }
    /// `0x00416910(n)`.
    fn key_416910(&mut self, _n: u32) -> bool {
        false
    }
    /// `0x00416D50(n)`.
    fn key_416d50(&mut self, _n: u32) -> bool {
        false
    }
    /// `0x009C5600`.
    fn c9c5600(&mut self) -> bool {
        false
    }
    /// `0x00A1D280(n)`.
    fn a1d280(&mut self, _n: u32) -> bool {
        false
    }
    /// `0x00B85D20`.
    fn b85d20(&mut self) {}
    /// `vtable +0x320(dt)`.
    fn step(&mut self, _dt: f32) {}
    /// `0x00B8CD60`: the parry / common input.
    fn parry(&mut self) -> bool {
        false
    }
    /// `0x00A8CAF0(id, 0, 0, 0)`.
    fn set_action(&mut self, _id: u32) {}
    /// `0x00D45A70(name)`: the current phase is `name`.
    fn phase_is(&mut self, _name: &str) -> bool {
        false
    }
    /// `vtable +0x3EC`: free run allowed.
    fn free_run_allowed(&mut self) -> bool {
        false
    }
    /// `0x00B8A510`: start the free run.
    fn start_free_run(&mut self) {}
    /// `0x00D82980(n)` on `+0x7CC`.
    fn d82980(&mut self, _n: u32) -> bool {
        false
    }
    /// `0x00C1B9A0()->vtable +0x2C`.
    fn c1b9a0_2c(&mut self) {}
    /// `vtable +0x3B4`: the damage rate (the damage is `_ftol(rate * dmg)`, `0x00FDBC60`).
    fn damage_rate(&mut self) -> f32 {
        1.0
    }
    /// `0x00B87840(dmg)`.
    fn apply_damage(&mut self, _dmg: i32) {}
    /// `0x00C13920()->vtable +0x78`.
    fn c13920_78(&mut self) -> i32 {
        0
    }
    /// `0x0094E5E0(0x23A6F56D)` non-null and its `vtable +0x34` (`None` = no object).
    fn object_23a6f56d_34(&mut self) -> Option<bool> {
        None
    }
    /// `vtable +0x3E0(id, arg)`: spawn an effect / event.
    fn vt3e0(&mut self, _id: u32, _arg: u32) {}
    /// `0x00C209F0()->vtable +0x14(n)`.
    fn c209f0_14(&mut self, _n: u32) {}
    /// `0x00B877B0(n, 0)`.
    fn b877b0(&mut self, _n: i32) {}
    /// `0x00E26E90(obj)`: inferred true when the object's `+0x94` bit 0 is set (the
    /// path that does not log the object id).
    fn obj_valid(&mut self, _obj: u32) -> bool {
        true
    }
    /// The word at `obj + 0x280`.
    fn obj_280(&mut self, _obj: u32) -> u32 {
        0
    }
    fn set_obj_280(&mut self, _obj: u32, _v: u32) {}
    /// `0x00B87970`.
    fn b87970(&mut self) {}
    /// `0x00AA36F0` (thunk).
    fn aa36f0(&mut self) {}
    /// `DAT_01BE9FCC`-list (sub weapon 1) / `DAT_01BE9FE0`-list (sub weapon 2) id, or -1.
    fn subwep_id(&mut self, _n: u32) -> u32 {
        u32::MAX
    }
    /// `0x00A82090(name, id, 0)`: model handle (0 = none).
    fn model(&mut self, _name: &str, _id: u32) -> u32 {
        0
    }
    /// `0x00B8AAE0`.
    fn b8aae0(&mut self) {}
    /// `0x00B887D0`.
    fn b887d0(&mut self) {}
    /// `0x00A9E060(slot)`: detach slot.
    fn detach(&mut self, _slot: u32) {}
    /// `0x00A8C5F0(slot, a, model, bone, e)`: attach.
    fn attach(&mut self, _slot: u32, _a: u32, _model: u32, _bone: u32, _e: u32) {}
    /// `0x00A7C960(0x00A7C7F0())`.
    fn a7c960(&mut self) {}
    /// `0x00A81330` / `0x00A7C8A0`: the attached object resolves.
    fn attached_object(&mut self) -> bool {
        false
    }
    /// The attached object's `vtable +0x20`, then its `+0x518` = this actor.
    fn attached_init(&mut self) {}
    /// `0x00A81330()`: own handle.
    fn handle(&mut self) -> u32 {
        0
    }
    /// `0x009DBCF0`.
    fn c9dbcf0(&mut self) {}
    /// `0x00B7B380(handle, pos, 1)`: the lock-on hit marker.
    fn hit_marker(&mut self, _handle: u32) {}
    /// `vtable +0x1AC(rec+0x144, rec, rec+0x12C, matrix)`: hit without a part.
    fn vt1ac(&mut self) {}
    /// `0x00AA07C0(rec, flags, this)`: the hit effect.
    fn hit_effect(&mut self, _flags: u32) {}
    /// `0x00B8A740`, `0x00B8A670`.
    fn b8a740(&mut self) {}
    fn b8a670(&mut self) {}
    /// `vtable +4(&DAT_01BE9F20)` + RTTI cast of the attached object succeeded.
    fn attached_cast(&mut self) -> bool {
        false
    }
    /// `0x00B88480()`: the mesh owner (`false` = none).
    fn b88480(&mut self) -> bool {
        false
    }
    /// `0x00C11AC0` / `0x00C11BE0` / `0x00C11FD0` on the `0x00B88480` object.
    fn mesh_pass(&mut self, _which: u32) {}
    /// `0x00A94480(3)`.
    fn a94480(&mut self) -> u32 {
        0
    }
    /// `0x00A12210(0x720)` part: `Some((x +0x50, y +0x54))` and sets its `+0xA2 |= 0x1000`.
    fn part_720(&mut self) -> Option<(f32, f32)> {
        None
    }
}

/// Original: 0x00B93700 (per-frame clears, before the state update)
pub fn frame_clears_b93700(w: &mut Words, e: &mut impl PadEngine) {
    w.setf(0x8A8, 0.01);
    for off in [0x2658, 0x265C, 0x2660, 0x2664, 0x2668] {
        w.set(off, 0);
    }
    if w.f(0x2384) <= 0.0 {
        w.set(0x2380, 0);
    } else {
        let v = w.f(0x2384) - w.f(o::DT);
        w.setf(0x2384, v);
    }
    if 0.0 < w.f(0x238C) {
        let v = w.f(0x238C) - w.f(o::DT);
        w.setf(0x238C, v);
    } else {
        w.set(0x2388, 0);
    }
    e.b85d20();
}

/// Original: 0x00B93790 (Pl0000 vtable slot 240: the pad update)
pub fn pad_update_b93790(w: &mut Words, g: &Globals, e: &mut impl PadEngine) {
    let pad_off = |i: u32| o::PAD + i * 4;
    let clear_pad = |w: &mut Words| {
        for i in 0..12 {
            w.set(pad_off(i), 0);
        }
    };
    if g.g070 & 0x20_0000 != 0 {
        clear_pad(w);
    } else {
        let src = w.i(o::PAD_SOURCE);
        if src == 0 || src == 1 {
            let block = e.pad_source(src);
            for (i, v) in block.into_iter().enumerate() {
                w.set(pad_off(i as u32), v);
            }
        }
        for i in 0..4 {
            let v = w.u(o::LX + i * 4);
            w.set(o::PREV_STICKS + i * 4, v);
        }
    }
    if g.g070 & 0x20_0000 != 0 || g.g060 & 0x4800_0000 != 0 {
        clear_pad(w);
    }
    if g.g070 & 0x10_0000 != 0 {
        w.set(o::LX, 0);
        w.and(o::HELD, !0x10);
        w.set(o::LY, 0);
        w.and(o::PRESSED, !0x10);
        w.and(o::RELEASED, !0x10);
    }
    if g.g070 & 0x2_0000 != 0 {
        for off in [o::RX, o::RY, o::PREV_STICKS, o::PREV_STICKS + 4] {
            w.set(off, 0);
        }
    }
    if g.g070 & 0x8_0000 != 0 {
        w.set(o::PREV_STICKS + 8, 0);
        w.and(o::HELD, 0xFFFF_FF1F);
        w.set(o::PREV_STICKS + 12, 0);
        w.and(o::PRESSED, 0xFFFF_FF1F);
        w.and(o::RELEASED, 0xFFFF_FF1F);
    }
    if g.g094 & 0x2_0000 != 0 {
        for off in [o::LX, o::HELD, o::LY, o::PRESSED, o::PREV_STICKS + 8, o::RELEASED, o::PREV_STICKS + 12] {
            w.set(off, 0);
        }
    }
    if g.g094 & 2 != 0 {
        let m = !w.u(o::M_STRONG) & !w.u(o::M_LIGHT);
        for off in [o::HELD, o::PRESSED, o::RELEASED] {
            w.and(off, m);
        }
    }
    if w.u(o::BLADE_LATCH) != 0 {
        w.set(o::PREV_STICKS + 8, 0);
        let m = !w.u(o::M_BLADE);
        w.set(o::PREV_STICKS + 12, 0);
        for off in [o::HELD, o::PRESSED, o::RELEASED] {
            w.and(off, m);
        }
    }
    if !e.blade_mode() {
        w.set(o::BLADE_LATCH, 0);
    }
    e.b7a260();
    let heading = e.camera_heading();
    w.setf(o::CAM_HEADING, heading);
    let (lx, ly) = (w.f(o::LX), w.f(o::LY));
    let len2 = ly * ly + lx * lx;
    w.setf(o::STICK_LEN2, len2);
    if w.i(o::STICK_HOLD) < 1 {
        let yaw = w.u(o::YAW);
        w.set(o::STICK_YAW, yaw);
        if 0.0 < len2 {
            let a = (-lx).atan2(-ly);
            w.setf(o::STICK_ANGLE, a);
            let y = e.stick_world_yaw(a);
            w.setf(o::STICK_YAW, y);
        }
    } else if len2 <= 0.0 {
        w.set(o::STICK_HOLD, 0);
    } else {
        w.setf(o::STICK_ANGLE, (-lx).atan2(-ly));
    }
    if -1 < w.i(o::STICK_HOLD) {
        let v = w.i(o::STICK_HOLD) - 1;
        w.seti(o::STICK_HOLD, v);
    }
    e.b84e50();
    for off in PAD_COUNTERS {
        if w.u(off) != 0 {
            let v = w.i(off) - 1;
            w.seti(off, v);
        }
    }
    // Light / strong presses: 10 frames (14 in action 0x4E with motion flag 2).
    for (mask, ctr) in [(o::M_LIGHT, 0x2568), (o::M_STRONG, 0x256C)] {
        if w.press(mask) {
            w.seti(ctr, 10);
            if e.action() == 0x4E && e.motion_flag(2) {
                w.seti(ctr, 0xE);
            }
        }
    }
    if w.press(o::M_E60) {
        w.seti(0xE78, 0xF);
    }
    if w.press(o::M_E68) {
        w.seti(0x2590, 0xF);
    }
    let dt = w.f(o::DT);
    let t = if w.hold(o::M_STRONG) { dt + w.f(o::STRONG_HOLD_T) } else { 0.0 };
    w.setf(o::STRONG_HOLD_T, t);
    let t = if w.hold(o::M_LIGHT) { dt + w.f(o::LIGHT_HOLD_T) } else { 0.0 };
    w.setf(o::LIGHT_HOLD_T, t);
    // AR toggle (`+0x53E8`).
    w.set(o::AR_TOGGLE, 0);
    if g.g060 & 0x6800_0000 == 0 && !e.vt354() && !e.vt1fc() && !e.key_416910(6) {
        let prev = w.u(o::AR_PREV);
        if prev != 0 && w.u(o::PRESSED) & 8 != 0 {
            w.set(o::AR_TOGGLE, w.u(o::AR_TOGGLE) ^ 1);
        }
        if e.key_416d50(0x19) && prev == 0 {
            w.set(o::AR_TOGGLE, w.u(o::AR_TOGGLE) ^ 1);
        }
    }
    w.set(o::AR_PREV, 0);
    if w.press(o::M_E5C) {
        w.seti(0xE7C, 0xF);
    }
    let f2608 = w.u(0x2608);
    if w.f(o::STICK_LEN2) <= WALK_LEN2 {
        w.set(0x257C, 0);
    } else {
        let v = w.i(0x257C) + 1;
        w.seti(0x257C, v);
    }
    let any_attack = e.c9c5600() && (w.press(o::M_LIGHT) || w.press(o::M_STRONG));
    let dodge = |w: &mut Words| {
        w.seti(0x2570, 10);
        let y = w.u(o::STICK_YAW);
        w.set(0x1070, y);
        w.set(0x2574, 0);
        w.set(0x104C, 0);
        w.set(0x2578, 0);
    };
    if w.press(o::M_E28) && w.u(0x2574) == 0 && !w.hold(o::M_JUMP) {
        w.seti(0x2578, 8);
        let n = w.i(0x257C);
        if n != 0 && n < 0xF {
            dodge(w);
        }
    }
    let n = w.i(0x257C);
    if any_attack || (w.u(0x2578) != 0 && n != 0 && n < 0xF && f2608 != 0) {
        dodge(w);
    }
    let pressed = w.u(o::PRESSED);
    let side = |w: &mut Words| {
        w.seti(0x2580, 10);
        let y = w.u(o::STICK_YAW);
        w.set(0x258C, y);
        w.set(0x2584, 0);
        w.set(0x2588, 0);
    };
    if w.u(o::M_E30) & pressed != 0 && w.u(0x2584) == 0 {
        side(w);
    }
    if w.u(0x2588) != 0 && WALK_LEN2 < w.f(o::STICK_LEN2) && f2608 != 0 {
        side(w);
    }
    if w.u(o::M_E38) & pressed != 0 {
        w.seti(0x25A8, 10);
    }
    if w.u(o::M_E34) & pressed != 0 {
        w.seti(0x25A4, 10);
    }
    if w.u(o::M_E3C) & pressed != 0 {
        w.seti(0x25AC, 10);
    }
    // FLDZ / FCOMP / TEST AH,0x41 / JP: cleared when +0x2BD8 >= 0 (not when NaN).
    let f2bd8 = w.f(0x2BD8);
    if w.u(0x2BB8) != 0 || f2bd8 >= 0.0 {
        w.set(0x2568, 0);
    }
    if pressed & w.u(o::M_E64) != 0 {
        w.seti(0x2594, 0xF);
    }
    let held = w.u(o::HELD);
    let run = w.u(o::M_RUN) & held != 0 && w.f(o::STICK_LEN2) > WALK_LEN2;
    w.set(o::RUN_HELD, run as u32);
    w.set(o::LOCKON_PRESSED, 0);
    if g.g094 & 0x400 == 0 && w.u(o::LOCKON_BTN) & pressed != 0 {
        w.set(o::LOCKON_PRESSED, 1);
        let on = (w.u(o::LOCKON_ON) == 0) as u32;
        w.set(o::LOCKON_ON, on);
    }
    if held & w.u(o::M_E64) == 0 {
        w.set(0x2594, 0);
    }
    if w.u(o::M_E68) & held == 0 {
        w.set(0x2590, 0);
    }
    if (0 < w.i(0x2590) && 0 < w.i(0x2594)) || e.a1d280(0x15) {
        w.set(0x2594, 0);
        w.set(0x2590, 0);
        w.seti(0xE70, 0xC);
    }
    if w.u(o::M_E5C) & w.u(o::HELD) == 0 {
        w.set(0xE7C, 0);
    }
    if w.u(o::M_E60) & w.u(o::HELD) == 0 {
        w.set(0xE78, 0);
    }
    if (0 < w.i(0xE78) && 0 < w.i(0xE7C)) || e.a1d280(0x14) {
        w.set(0xE7C, 0);
        w.set(0xE78, 0);
        w.seti(0xE74, 0xC);
    }
    if w.press(o::M_E14) {
        w.seti(0x25B0, 10);
    }
    if w.u(0x25B0) != 0 && w.f(o::STICK_LEN2) <= WALK_LEN2 {
        let v = w.u(0x25C0);
        w.set(0x25B4, v);
        w.set(0x25BC, 0);
        w.set(0x25B0, 0);
    }
    w.seti(0x25C0, 0xF);
    if w.u(0x25B4) != 0 && WALK_LEN2 < w.f(o::STICK_LEN2) {
        w.set(0x25B4, 0);
    }
}

/// Original: 0x00B94140 (inputs of actions 0xC9 / 0xCA: lying, get up)
pub fn getup_input_b94140(w: &mut Words, e: &mut impl PadEngine) {
    e.step(TICK);
    if w.u(o::PHASE) == 0 || e.parry() || e.sub_action() != 1 {
        return;
    }
    if e.motion_flag(0) && w.u(o::PRESSED) & (w.u(o::M_RUN) | w.u(o::M_JUMP)) != 0 {
        e.set_action(0xCC);
    }
    if e.motion_flag(0xB) && w.u(0x2694) != 0 {
        e.set_action(0xCF);
        w.setf(o::YAW, wrap_angle(w.f(0x2698) + std::f32::consts::PI));
    }
}

/// Original: 0x00B94500 (the jump input; `jump` is the first argument, `free_run` the
/// second; the third is pushed by the callers but never read: `RET 0xC`)
pub fn jump_input_b94500(w: &mut Words, g: &Globals, jump: bool, free_run: bool, e: &mut impl PadEngine) -> bool {
    let mut press = w.press(o::M_JUMP);
    if w.u(0x25B4) != 0 || w.u(0x25B8) != 0 {
        press = false;
    }
    if g.g090 & 0x10 != 0 {
        return false;
    }
    if g.g090 & 0x400 != 0 {
        press = false;
    }
    if e.phase_is("breakdown_1") || e.phase_is("breakdown_2") {
        return false;
    }
    if free_run && w.hold(o::M_RUN) && e.free_run_allowed() && w.f(o::STICK_LEN2) > WALK_LEN2 {
        w.set(0x25B4, 0);
        w.set(0x25BC, 0);
        e.start_free_run();
        return true;
    }
    if press && jump {
        if e.d82980(0x1D) {
            return false;
        }
        let n = w.i(0x261C) + 1;
        w.seti(0x261C, n);
        w.setf(0x2C5C, -1.0);
        w.set(0x25B4, 0);
        w.set(0x25BC, 0);
        e.set_action(4);
        return true;
    }
    w.set(0x25B4, 0);
    w.set(0x25BC, 0);
    w.set(0x25B8, 0);
    false
}

/// Original: 0x00B94640 (take damage; the death event 199 is skipped in phase `P720_QTE`)
pub fn take_damage_b94640(w: &mut Words, g: &Globals, mut dmg: i32, forced: bool, e: &mut impl PadEngine) {
    e.c1b9a0_2c();
    if 0 < dmg {
        dmg = ((e.damage_rate() * dmg as f32) as i32).max(1);
    }
    e.apply_damage(dmg);
    w.setf(0x31A8, 180.0);
    let forced = g.g090 & 0x100 != 0 || forced;
    if g.g094 & 8 == 0 && !forced {
        if w.i(o::HP) < 1
            && e.c13920_78() == 1
            && matches!(e.object_23a6f56d_34(), Some(true))
            && !e.phase_is("P720_QTE")
        {
            e.vt3e0(199, 0);
            e.c209f0_14(0xF);
        }
    } else if w.i(o::HP) < 1 {
        e.b877b0(1 - w.i(o::HP));
        if g.g094 & 8 != 0 {
            w.set(0xB8C, 1);
        }
    }
}

/// Original: 0x00B94790 (sound object `+0x118C` bits, then `0x00B87970` / `0x00AA36F0`)
pub fn sound_bits_b94790(w: &mut Words, e: &mut impl PadEngine) {
    let obj = w.u(0x118C);
    if obj != 0 {
        if e.obj_valid(obj) {
            let v = e.obj_280(obj) | 1;
            e.set_obj_280(obj, v);
        }
        if e.obj_valid(obj) {
            let v = e.obj_280(obj) & !2;
            e.set_obj_280(obj, v);
        }
    }
    let obj = w.u(0x118C);
    if w.u(0x3184) == 1 && obj != 0 && e.obj_valid(obj) {
        let v = e.obj_280(obj) & !1;
        e.set_obj_280(obj, v);
    }
    if w.u(0x1404) != 0 {
        e.b87970();
    }
    e.aa36f0();
}

/// Original: 0x00B948D0 (sub weapon 1 model)
pub fn sub_weapon1_b948d0(w: &mut Words, e: &mut impl PadEngine) {
    let id = e.subwep_id(1);
    let m = e.model("Pl0010_SUBWEP1", id);
    e.b8aae0();
    if m != 0 {
        e.attach(5, w.u(0x4F0), m, w.u(0x1424), u32::MAX);
        e.a7c960();
    }
    if e.attached_object() {
        e.attached_init();
    }
}

/// Original: 0x00B949B0 (sub weapon 2 model)
pub fn sub_weapon2_b949b0(w: &mut Words, e: &mut impl PadEngine) {
    let id = e.subwep_id(2);
    e.detach(6);
    let m = e.model("Pl0010_SUBWEP2", id);
    if m != 0 {
        e.attach(6, w.u(0x4F0), m, 0x701, 0);
        e.a7c960();
    }
    e.b887d0();
    if e.attached_object() {
        e.attached_init();
    }
    w.setf(0x26DC, -1.0);
    w.set(0x1424, 0x701);
    w.set(0x1420, 0x701);
    w.set(0x1428, 0);
}

/// The hit record fields `0x00B94DA0` reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HitRecord {
    /// `+0x84` (i16): part index, -1 = none.
    pub part: i16,
    /// `+0x8C` flags.
    pub flags_8c: u32,
}

/// Original: 0x00B94DA0 (Pl0000 vtable `+0x19C`: hit received)
pub fn hit_received_b94da0(w: &Words, rec: &HitRecord, flags: u32, e: &mut impl PadEngine) {
    let h = e.handle();
    e.c9dbcf0();
    let mut marker = true;
    if w.u(0x11A4) != 0 && rec.flags_8c & 0x1000_0000 != 0 {
        marker = false;
    }
    if w.u(o::ACTION_618) == 0x60 {
        marker = false;
    }
    if flags & 1 != 0 && marker {
        e.hit_marker(h);
    }
    if flags & 2 != 0 && marker {
        e.hit_marker(h);
    }
    if rec.part == -1 {
        e.vt1ac();
        return;
    }
    e.hit_effect(flags);
}

/// Direction of part `0x720`'s offset; later tests override earlier ones (strict bounds).
pub fn part_dir_b954d0(prev: u32, x: f32, y: f32) -> u32 {
    let mut d = prev;
    if x < 0.01 && -0.01 < x && y < 0.01 && -0.01 < y {
        d = 0;
    }
    if x < -0.09 {
        d = 1;
    }
    if 0.09 < x {
        d = 2;
    }
    if 0.09 < y {
        d = 3;
    }
    if y < -0.09 {
        d = 4;
    }
    d
}

/// Original: 0x00B954D0 (object update of part `0x720`: sub-weapon pose by direction)
pub fn part_update_b954d0(w: &mut Words, e: &mut impl PadEngine) {
    e.b8a740();
    if w.u(0x1400) == 2 {
        if e.attached_object() && e.attached_cast() && e.b88480() {
            e.mesh_pass(0xC11FD0);
        }
        e.b8a670();
        return;
    }
    if w.u(0x13F8) == 0 {
        w.set(0x13F8, 1);
        return;
    }
    let h = e.handle();
    let a = e.a94480();
    if h == 0 {
        return;
    }
    let Some((x, y)) = e.part_720() else { return };
    let old = w.u(0x13F4);
    let d = part_dir_b954d0(old, x, y);
    if old == d {
        return;
    }
    if (old == 0 && e.attached_object()) || old != 0 {
        e.detach(4);
    }
    w.set(0x13F4, d);
    let f4f0 = w.u(0x4F0);
    match d {
        0 => {
            if e.attached_object() {
                e.attach(4, a, h, 0x700, 0);
            }
        }
        1 => e.attach(4, f4f0, h, 0x700, 0),
        2 => e.attach(4, f4f0, h, 0x701, 0),
        3 => e.attach(4, f4f0, h, 0x702, 0),
        _ => e.attach(4, f4f0, h, 0x703, 0),
    }
    if e.b88480() {
        if d == 0 {
            e.mesh_pass(0xC11AC0);
        } else if (1..=4).contains(&d) {
            e.mesh_pass(0xC11BE0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct E {
        log: Vec<String>,
        flags: Vec<u32>,
        parry: bool,
        sub: u32,
        free: bool,
        d829: bool,
        breakdown: bool,
        src: [u32; 12],
        attached: bool,
        part: Option<(f32, f32)>,
    }
    impl PadEngine for E {
        fn pad_source(&mut self, _s: i32) -> [u32; 12] {
            self.src
        }
        fn motion_flag(&mut self, b: u32) -> bool {
            self.flags.contains(&b)
        }
        fn parry(&mut self) -> bool {
            self.parry
        }
        fn sub_action(&mut self) -> u32 {
            self.sub
        }
        fn set_action(&mut self, id: u32) {
            self.log.push(format!("act {id:#x}"));
        }
        fn phase_is(&mut self, _n: &str) -> bool {
            self.breakdown
        }
        fn free_run_allowed(&mut self) -> bool {
            self.free
        }
        fn start_free_run(&mut self) {
            self.log.push("free".into());
        }
        fn d82980(&mut self, _n: u32) -> bool {
            self.d829
        }
        fn attach(&mut self, s: u32, _a: u32, _m: u32, b: u32, _e: u32) {
            self.log.push(format!("attach {s} {b:#x}"));
        }
        fn detach(&mut self, s: u32) {
            self.log.push(format!("detach {s}"));
        }
        fn attached_object(&mut self) -> bool {
            self.attached
        }
        fn handle(&mut self) -> u32 {
            7
        }
        fn part_720(&mut self) -> Option<(f32, f32)> {
            self.part
        }
        fn hit_marker(&mut self, _h: u32) {
            self.log.push("marker".into());
        }
        fn hit_effect(&mut self, _f: u32) {
            self.log.push("fx".into());
        }
        fn vt1ac(&mut self) {
            self.log.push("1ac".into());
        }
    }

    #[test]
    fn frame_clears_tick_timers() {
        let mut w = Words::default();
        w.setf(o::DT, 0.5);
        w.setf(0x2384, 1.0);
        w.set(0x2388, 9);
        w.set(0x265C, 3);
        frame_clears_b93700(&mut w, &mut E::default());
        assert_eq!(w.f(0x2384), 0.5);
        assert_eq!(w.u(0x2388), 0);
        assert_eq!(w.u(0x265C), 0);
        assert_eq!(w.f(0x8A8), 0.01);
    }

    #[test]
    fn pad_update_copies_and_presses() {
        let mut w = Words::default();
        w.set(o::M_LIGHT, 0x40);
        w.set(o::LOCKON_BTN, 0x200);
        let mut e = E::default();
        e.src[1] = 0x240; // pressed: light + lock-on
        e.src[4] = 300f32.to_bits();
        e.src[5] = 400f32.to_bits();
        pad_update_b93790(&mut w, &Globals::default(), &mut e);
        assert_eq!(w.u(0x2568), 0, "+0x2BD8 = 0.0 clears the light press");
        assert_eq!(w.f(o::STICK_LEN2), 250_000.0);
        assert_eq!(w.u(o::LOCKON_ON), 1);
        assert_eq!(w.u(o::LOCKON_PRESSED), 1);
        assert_eq!(w.u(0x257C), 1);
        assert_eq!(w.u(o::PREV_STICKS), 300f32.to_bits());
        assert_eq!(w.u(0x25C0), 0xF);
    }

    #[test]
    fn pad_update_light_press_kept_when_2bd8_negative() {
        let mut w = Words::default();
        w.set(o::M_LIGHT, 0x40);
        w.setf(0x2BD8, -1.0);
        w.seti(0x2568, 3);
        let mut e = E::default();
        e.src[1] = 0x40;
        pad_update_b93790(&mut w, &Globals::default(), &mut e);
        assert_eq!(w.u(0x2568), 10);
    }

    #[test]
    fn pad_update_counters_and_global_clear() {
        let mut w = Words::default();
        w.seti(0x25A8, 3);
        w.seti(0xE70, 1);
        let mut e = E::default();
        e.src[1] = 0xFFFF;
        pad_update_b93790(&mut w, &Globals { g070: 0x20_0000, ..Default::default() }, &mut e);
        assert_eq!(w.u(o::PRESSED), 0);
        assert_eq!(w.u(0x25A8), 2);
        assert_eq!(w.u(0xE70), 0);
    }

    #[test]
    fn jump_input_paths() {
        let mut w = Words::default();
        w.set(o::M_JUMP, 1);
        w.set(o::PRESSED, 1);
        let mut e = E::default();
        assert!(jump_input_b94500(&mut w, &Globals::default(), true, false, &mut e));
        assert_eq!(e.log, ["act 0x4"]);
        assert_eq!(w.u(0x261C), 1);
        assert_eq!(w.f(0x2C5C), -1.0);
        // A pending +0x25B8 drops the press and clears the buffers.
        w.seti(0x25B8, 2);
        assert!(!jump_input_b94500(&mut w, &Globals::default(), true, false, &mut e));
        assert_eq!(w.u(0x25B8), 0);
        // Free run first.
        w.set(o::M_RUN, 2);
        w.set(o::HELD, 2);
        w.setf(o::STICK_LEN2, 100_000.0);
        e.free = true;
        assert!(jump_input_b94500(&mut w, &Globals::default(), true, true, &mut e));
        assert_eq!(e.log.last().unwrap(), "free");
        // Global bit 0x10 blocks everything.
        assert!(!jump_input_b94500(&mut w, &Globals { g090: 0x10, ..Default::default() }, true, true, &mut e));
    }

    #[test]
    fn getup_inputs() {
        let mut w = Words::default();
        w.set(o::PHASE, 1);
        w.set(o::M_RUN, 4);
        w.set(o::PRESSED, 4);
        w.set(0x2694, 1);
        w.setf(0x2698, 0.0);
        let mut e = E { sub: 1, flags: vec![0, 0xB], ..Default::default() };
        getup_input_b94140(&mut w, &mut e);
        assert_eq!(e.log, ["act 0xcc", "act 0xcf"]);
        assert!((w.f(o::YAW).abs() - std::f32::consts::PI).abs() < 1e-5);
    }

    #[test]
    fn hit_marker_rules() {
        let mut w = Words::default();
        let mut e = E::default();
        hit_received_b94da0(&w, &HitRecord { part: 2, flags_8c: 0 }, 3, &mut e);
        assert_eq!(e.log, ["marker", "marker", "fx"]);
        e.log.clear();
        w.set(o::ACTION_618, 0x60);
        hit_received_b94da0(&w, &HitRecord { part: -1, flags_8c: 0 }, 3, &mut e);
        assert_eq!(e.log, ["1ac"]);
    }

    #[test]
    fn part_direction_switch() {
        assert_eq!(part_dir_b954d0(3, 0.0, 0.0), 0);
        assert_eq!(part_dir_b954d0(3, 0.01, 0.0), 3, "bounds are strict");
        assert_eq!(part_dir_b954d0(0, -0.1, 0.1), 3);
        let mut w = Words::default();
        w.set(0x13F8, 1);
        let mut e = E { part: Some((0.1, 0.0)), ..Default::default() };
        part_update_b954d0(&mut w, &mut e);
        assert_eq!(e.log, ["attach 4 0x701"]);
        assert_eq!(w.u(0x13F4), 2);
    }

    #[test]
    fn sub_weapon2_writes() {
        let mut w = Words::default();
        sub_weapon2_b949b0(&mut w, &mut E::default());
        assert_eq!(w.u(0x1424), 0x701);
        assert_eq!(w.f(0x26DC), -1.0);
    }
}
