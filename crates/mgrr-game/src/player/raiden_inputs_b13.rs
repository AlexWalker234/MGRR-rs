//! Batch 13: Raiden action inputs (aerial, stance 0x60, free run, walk tails, duel 0x7B),
//! the codec / damage multipliers, the ViewRay filter and the small `Pl0000` helpers.
//!
//! Same model as [`super::raiden_pad_b13`]: actor words by byte offset, engine calls via
//! [`InputsEngine`] in exe order. Defaults answer "nothing".
#![allow(dead_code)]

use super::raiden_pad_b13::{o, Globals, Words, TICK, WALK_LEN2};
use crate::player::controller::wrap_angle;

/// Stick length squared above which the walk tail starts the run (900 squared).
pub const RUN_LEN2: f32 = 810_000.0;
/// The attack-chooser config `0x00C07A90` passes to `0x00C070A0` (ten words).
pub const FREE_RUN_CHOOSER_CFG: [u32; 10] = [0, 0, 1, 1, 0, 0, 0, 0, 1, 1];
/// Grab ids `0x00B8D3B0` asks the target about, in order.
pub const GRAB_IDS: [u32; 4] = [0x26, 0x3B, 0x35, 0x3E];
/// `0x00B8D3B0` reach: 2.25 (`DAT_0163DE00`), 6.25 (`DAT_0163D190`) when the target
/// answers id `0x3E`; height reach factor 1.2 (`DAT_0163B568`).
pub const GRAB_REACH: f32 = 2.25;
pub const GRAB_REACH_3E: f32 = 6.25;
pub const GRAB_HEIGHT_K: f32 = 1.2;

pub trait InputsEngine {
    /// `0x00A8C760(bit)`.
    fn motion_flag(&mut self, _bit: u32) -> bool {
        false
    }
    /// `vtable +0x1D4(1)`.
    fn vt1d4(&mut self) {}
    /// `vtable +0x320(dt)`; some callers read its result (step finished).
    fn step(&mut self, _dt: f32) -> bool {
        false
    }
    /// `0x00B8CD60`.
    fn parry(&mut self) -> bool {
        false
    }
    /// `0x00A8CAF0(id, 0, 0, 0)`.
    fn set_action(&mut self, _id: u32) {}
    /// `0x00A8CAB0`.
    fn action(&mut self) -> u32 {
        0
    }
    /// `0x00B89F30`.
    fn blade_air(&mut self) -> bool {
        false
    }
    /// `0x00B89E20`.
    fn blade_allowed(&mut self) -> bool {
        false
    }
    /// `0x00B7E090(0)`.
    fn start_blade(&mut self) {}
    /// `0x00B86B00(a, b, c, d)`.
    fn b86b00(&mut self, _a: u32, _b: u32, _c: u32, _d: u32) -> bool {
        false
    }
    /// `0x00DA9610`.
    fn da9610(&mut self) {}
    /// `0x00A81330` + `0x00A7C8A0`: `None` no handle, `Some(false)` handle without object.
    fn target(&mut self) -> Option<bool> {
        None
    }
    /// Target `vtable +0x14C(id, Raiden +0x4F0)`.
    fn target_msg(&mut self, _id: u32) -> bool {
        false
    }
    /// Target position `+0x40..+0x48`.
    fn target_pos(&mut self) -> [f32; 3] {
        [0.0; 3]
    }
    /// Target `vtable +0x144` (height) / `+0x140` (grab height offset).
    fn target_144(&mut self) -> f32 {
        0.0
    }
    fn target_140(&mut self) -> f32 {
        0.0
    }
    fn set_target_yaw(&mut self, _yaw: f32) {}
    /// `0x00B8A040(0,0,0)`, then `0x00DB3E80(20.0, 0, &DAT_01BEA1D0)`.
    fn grab_start(&mut self) {}
    /// Raiden `vtable +0x150(id, own handle)`, then the target's `+0x150(id, +0x4F0)`.
    fn grab_msgs(&mut self, _id: u32) {}
    /// `0x00708E60`.
    fn c708e60(&mut self) {}
    /// `0x00C070A0(cfg)`: the attack chooser.
    fn chooser(&mut self, _cfg: Option<&[u32; 10]>) -> bool {
        false
    }
    /// `0x00B94500(jump, free_run, _)`.
    fn jump_input(&mut self, _jump: bool, _free_run: bool) -> bool {
        false
    }
    /// `vtable +0x3EC`.
    fn free_run_allowed(&mut self) -> bool {
        false
    }
    /// `0x00B8A510`.
    fn start_free_run(&mut self) {}
    /// `vtable +0x34C`.
    fn vt34c(&mut self) -> bool {
        false
    }
    /// `vtable +0x388(0)`.
    fn leave(&mut self) {}
    /// `vtable +0x32C`.
    fn blade_mode(&mut self) -> bool {
        false
    }
    // --- free run (0x00C07A90) ---
    fn phase_is(&mut self, _name: &str) -> bool {
        false
    }
    fn a91ca0(&mut self) {}
    /// `0x00C4FD00(pos, out)` then (when true) `0x00B8A620`, `0x00B7A710(out)`.
    fn c4fd00(&mut self) -> bool {
        false
    }
    fn b90920(&mut self) -> bool {
        false
    }
    /// `0x00B8A620`.
    fn b8a620(&mut self) {}
    fn b80980(&mut self) -> bool {
        false
    }
    fn b7e410(&mut self) -> bool {
        false
    }
    fn b86a90(&mut self) -> bool {
        false
    }
    fn d82980(&mut self, _n: u32) -> bool {
        false
    }
    fn a9f760(&mut self, _n: u32) -> bool {
        false
    }
    fn bc32b0(&mut self) -> bool {
        false
    }
    fn bda140(&mut self) -> bool {
        false
    }
    fn c416db0(&mut self) -> bool {
        false
    }
    fn key_416d50(&mut self, _n: u32) -> bool {
        false
    }
    /// `0x00B7DF20(0x52A, &DAT_01643514)` then `0x00B89C20(0,0,9,+0x4F0,0,30,30,0)`.
    fn ab_event_9(&mut self) {}
    /// `0x00606DE0(+0x7D0)`.
    fn c606de0(&mut self, _v: u32) -> bool {
        false
    }
    /// The `0x00A81330` object's `+0x24` class word.
    fn handle_class(&mut self) -> u32 {
        0
    }
    /// `0x00B85350(+0x33D0, 0.01, 0.01, 0, 0, 0.1)`.
    fn b85350(&mut self, _v: u32) {}
    // --- duel 0x7B (0x00B9BFD0) ---
    fn b884c0(&mut self) {}
    fn vt314(&mut self) {}
    /// `0x00AA4080(id, 0, 1/6, 1.0, 0x8000000, 0, 1.0)`.
    fn play_motion(&mut self, _id: u32) {}
    fn b86010(&mut self, _n: u32) {}
    /// `0x00B7B270(a, b, c, 0)`: turn to the target.
    fn b7b270(&mut self, _a: f32, _b: f32, _c: f32) {}
    fn b94fc0(&mut self) {}
    fn b86410(&mut self) -> bool {
        false
    }
    fn target_228(&mut self) -> bool {
        false
    }
    /// `vtable +0x308(a, b, c, 0)`: turn to `+0x8F4`.
    fn vt308(&mut self, _a: f32, _b: f32, _c: f32) {}
    /// `0x00A92F90()`: sum of the motion object's `+0xD0 + +0xC4 + +0xB8`.
    fn motion_sum(&mut self) -> i32 {
        0
    }
    fn e36060(&mut self) -> bool {
        false
    }
    /// `0x00B94790(1.0, 1.0)`.
    fn b94790(&mut self) {}
    // --- helpers ---
    /// `0x00EAA6E0(10.0, 0)`.
    fn eaa6e0(&mut self) {}
    fn vt3e0(&mut self, _id: u32, _arg: u32) {}
    /// `0x00A94BC0(layer, dt)`.
    fn a94bc0(&mut self, _layer: u32, _dt: f32) {}
    fn c8e6d00(&mut self) {}
    // --- multipliers / mesh bits ---
    /// `0x00C13920()->vtable +0x58` / `+0x68`: weapon kind.
    fn kind_58(&mut self) -> i32 {
        0
    }
    fn kind_68(&mut self) -> i32 {
        0
    }
    /// `+0x5C(kind)` / `+0x70(kind)`: the entry's byte `+1` (`None` = no manager or entry).
    fn entry_5c(&mut self, _kind: i32) -> Option<u8> {
        None
    }
    fn entry_70(&mut self, _kind: i32) -> Option<u8> {
        None
    }
    /// `0x00A92F90()` mesh object: `Some(+0x280)` when `+0x94` bit 0 is set.
    fn mesh_280(&mut self) -> Option<u32> {
        None
    }
    fn set_mesh_280(&mut self, _v: u32) {}
    /// `0x00E26E90(obj)` (inferred: true when the object's `+0x94` bit 0 is set).
    fn obj_valid(&mut self) -> bool {
        true
    }
    // --- ViewRay ---
    /// `0x0090B130` with the "Pl0000 ViewRay" query (layer 4, mask
    /// `0x009F8B40() << 16 | 6`): `None` no hit, else (result, hit a, hit b).
    fn view_ray(&mut self, _from: [f32; 4], _to: [f32; 4]) -> Option<(i32, u32, u32)> {
        None
    }
    /// `0x008F7780(hit)`: the owning object (0 = none).
    fn hit_owner(&mut self, _hit: u32) -> u32 {
        0
    }
    /// The object's `+0x4B0` class word.
    fn obj_class(&mut self, _obj: u32) -> u32 {
        0
    }
}

fn b78(w: &mut Words, e: &mut impl InputsEngine) {
    w.set(0xB78, 1);
    if e.motion_flag(0) {
        w.set(0xB78, 0);
    }
}

/// Original: 0x00B8D240 (aerial light input)
pub fn aerial_light_b8d240(w: &mut Words, e: &mut impl InputsEngine) {
    b78(w, e);
    e.vt1d4();
    if e.parry() {
        return;
    }
    if e.step(TICK) {
        e.set_action(0xC);
        return;
    }
    if e.blade_air() {
        e.start_blade();
        return;
    }
    if w.u(o::PHASE) != 0 && e.motion_flag(1) {
        e.b86b00(1, 0, 1, 1);
    }
}

/// Original: 0x00B8D2F0 (aerial strong input; `+0x27C0` sets the bounce `+0x894` = 0.3)
pub fn aerial_strong_b8d2f0(w: &mut Words, e: &mut impl InputsEngine) {
    b78(w, e);
    e.vt1d4();
    if e.step(TICK) {
        e.set_action(0xC);
        return;
    }
    if e.parry() {
        return;
    }
    if e.blade_air() {
        e.start_blade();
        return;
    }
    if w.u(o::PHASE) != 0 {
        if e.motion_flag(1) && e.b86b00(1, 1, 1, 1) {
            return;
        }
        if w.u(0x27C0) != 0 {
            w.setf(0x894, 0.3);
        }
    }
}

/// The Blade Mode gate shared by `0x00B8D3B0` and `0x00C0AD40`.
fn blade_gate(w: &Words, g: &Globals, e: &mut impl InputsEngine) -> bool {
    g.g090 & 0x8000 == 0
        && (e.motion_flag(0x17) || e.motion_flag(1) || 0.0 < w.f(0x341C))
        && e.blade_allowed()
}

/// Original: 0x00B8D3B0 (action 0x60 input: stance, grab of a nearby target)
pub fn stance_b8d3b0(w: &mut Words, g: &mut Globals, e: &mut impl InputsEngine) {
    w.set(0xF50, 0);
    b78(w, e);
    e.vt1d4();
    let phase = w.i(o::PHASE);
    if phase == 4 {
        if e.step(TICK) {
            e.da9610();
            e.set_action(0xB);
            return;
        }
    } else {
        e.step(TICK);
    }
    if blade_gate(w, g, e) {
        w.set(0x90, 0);
        e.da9610();
        e.start_blade();
        return;
    }
    if phase <= 2 {
        return;
    }
    match e.target() {
        None => {}
        Some(false) => {
            e.da9610();
            e.set_action(0xB);
        }
        Some(true) => {
            let reach = if e.target_msg(0x3E) { GRAB_REACH_3E } else { GRAB_REACH };
            let t = e.target_pos();
            let (dx, dz) = (w.f(0x40) - t[0], w.f(0x48) - t[2]);
            let dist = (dx * dx + dz * dz).sqrt();
            if !(dist < reach) {
                return;
            }
            let dy = w.f(0x44) - t[1];
            if e.target_144() * GRAB_HEIGHT_K < dy {
                return;
            }
            for id in GRAB_IDS {
                if !e.target_msg(id) {
                    continue;
                }
                let t = e.target_pos();
                let y = if id == 0x26 || id == 0x3B { e.target_140() + t[1] } else { t[1] };
                w.setf(0x54, y);
                w.setf(0x50, t[0]);
                w.setf(0x58, t[2]);
                e.set_target_yaw(w.f(o::YAW));
                g.g060 |= 0x200_0000;
                e.grab_start();
                e.grab_msgs(id);
            }
        }
    }
}

/// Original: 0x00B8DAA0 ("Pl0000 ViewRay": cast + the filter that drops hits on `ignore`
/// or between two `0x201A0`-class objects)
pub fn view_ray_b8daa0(from: [f32; 4], to: [f32; 4], ignore: u32, e: &mut impl InputsEngine) -> i32 {
    let Some((r, a, b)) = e.view_ray(from, to) else { return 0 };
    if a != 0 && ignore != 0 && e.hit_owner(a) == ignore {
        return 0;
    }
    if b == 0 || ignore == 0 {
        return r;
    }
    let ob = e.hit_owner(b);
    if ob != ignore {
        if ob == 0 || e.obj_class(ob) & 0xF_FFF0 != 0x201A0 || e.obj_class(ignore) & 0xF_FFF0 != 0x201A0 {
            return r;
        }
    }
    0
}

/// `DAT_01BEA010 % 4` (C remainder, may be negative) as the row of the `+0x1DF8` table.
fn mod4(v: u32) -> i32 {
    (v as i32) % 4
}

fn row(w: &Words, base: u32, idx: i32) -> f32 {
    w.f(base.wrapping_add((idx * 0x14) as u32))
}

/// Original: 0x00B8DCC0 (attack multiplier: weapon entry × difficulty `DAT_01BEA024` ×
/// `DAT_01BEA010 % 4` rows)
pub fn attack_mult_b8dcc0(w: &Words, g010: u32, g024: u32, e: &mut impl InputsEngine) -> f32 {
    let kind = e.kind_58();
    let entry = e.entry_5c(kind);
    let f = if kind == 8 {
        w.f(0x17F4)
    } else if let Some(b) = entry {
        row(w, 0x1434, b as i32 + kind * 6)
    } else {
        1.0
    };
    f * row(w, 0x1CA4, g024 as i32) * row(w, 0x1DF8, mod4(g010))
}

/// Original: 0x00B8DD50 (second multiplier, table `+0x19D4`)
pub fn attack_mult_b8dd50(w: &Words, g010: u32, g024: u32, e: &mut impl InputsEngine) -> f32 {
    let kind = e.kind_68();
    let f = match e.entry_70(kind) {
        Some(b) => row(w, 0x19D4, b as i32 + kind * 6),
        None => 1.0,
    };
    f * row(w, 0x1CA4, g024 as i32) * row(w, 0x1DF8, mod4(g010))
}

/// Original: 0x00B8DE70 (weapon mesh bits `+0x280` by weapon kind 3 / 7)
pub fn weapon_mesh_bits_b8de70(e: &mut impl InputsEngine) {
    let Some(mut v) = e.mesh_280() else { return };
    // Each write is guarded by its own 0x00E26E90 check.
    let apply = |e: &mut dyn FnMut() -> bool, v: &mut u32, ops: [(u32, bool); 3]| {
        for (bit, set) in ops {
            if e() {
                *v = if set { *v | bit } else { *v & !bit };
            }
        }
    };
    apply(&mut || e.obj_valid(), &mut v, [(0x200, true), (0x400, false), (0x800, false)]);
    if e.kind_58() == 3 {
        apply(&mut || e.obj_valid(), &mut v, [(0x200, false), (0x400, true), (0x800, false)]);
    }
    if e.kind_58() == 7 {
        apply(&mut || e.obj_valid(), &mut v, [(0x200, false), (0x400, false), (0x800, true)]);
    }
    e.set_mesh_280(v);
}

/// Original: 0x00B92BE0 (forced Blade Mode exit request: `0x00D82510(0xB, arg)` when the
/// actor is idle: `+0x2F4..+0x300` zero, `+0x304` < 1, `+0x5D8` <= 0, or forced)
pub fn blade_exit_request_b92be0(w: &Words, force: bool) -> bool {
    (w.u(0x2F4) == 0
        && w.u(0x2F8) == 0
        && w.u(0x2FC) == 0
        && w.u(0x300) == 0
        && w.i(0x304) < 1
        && w.f(0x5D8) <= 0.0)
        || force
}

/// The walk tail every action input ends with (`0x00B94500`, chooser, free run, walk/run).
fn walk_tail(w: &Words, g: &Globals, e: &mut impl InputsEngine) {
    let _f1c_a = e.motion_flag(0x1C);
    let fr = e.motion_flag(0x11);
    let j = e.motion_flag(0x1C);
    if e.jump_input(j, fr) {
        return;
    }
    if e.motion_flag(0) {
        if e.chooser(None) {
            return;
        }
        if e.free_run_allowed() {
            e.start_free_run();
            return;
        }
    }
    if e.motion_flag(0) && WALK_LEN2 < w.f(o::STICK_LEN2) {
        if g.g090 & 0x100_0000 == 0 && g.g090 & 0x10 == 0 && RUN_LEN2 < w.f(o::STICK_LEN2) {
            e.set_action(3);
            return;
        }
        e.set_action(2);
    }
}

/// Original: 0x00C0A340 (action input: attack recovery with the motion flag 0x2B branch)
pub fn action_input_c0a340(w: &mut Words, g: &Globals, e: &mut impl InputsEngine) {
    b78(w, e);
    e.step(TICK);
    let phase = w.i(o::PHASE);
    if 5 < phase || e.parry() {
        return;
    }
    let chosen = if !e.motion_flag(0x2B) {
        if phase < 2 {
            if e.blade_air() {
                e.start_blade();
                return;
            }
            e.c708e60();
            if e.chooser(None) {
                return;
            }
            false
        } else {
            if e.blade_allowed() {
                e.start_blade();
                return;
            }
            e.c708e60();
            e.chooser(None)
        }
    } else {
        e.vt1d4();
        if e.blade_air() {
            e.start_blade();
            return;
        }
        e.motion_flag(1) && e.b86b00(1, 0, 1, 1)
    };
    if !chosen {
        walk_tail(w, g, e);
    }
}

/// Original: 0x00C0A9A0 (action input with the forced-event end `vtable +0x34C`)
pub fn action_input_c0a9a0(w: &mut Words, g: &Globals, e: &mut impl InputsEngine) {
    b78(w, e);
    e.step(TICK);
    if e.parry() {
        return;
    }
    if e.vt34c() {
        e.leave();
        return;
    }
    if w.i(o::PHASE) < 4 {
        if e.blade_air() {
            e.start_blade();
            return;
        }
        if e.chooser(None) {
            return;
        }
    }
    walk_tail(w, g, e);
}

/// Original: 0x00C0AD40 (action input of the duel attack 0x7B)
pub fn action_input_c0ad40(w: &mut Words, g: &Globals, e: &mut impl InputsEngine) {
    b78(w, e);
    e.step(TICK);
    if e.parry() {
        return;
    }
    if blade_gate(w, g, e) {
        e.start_blade();
        return;
    }
    if !e.chooser(None) {
        walk_tail(w, g, e);
    }
}

/// Original: 0x00C07A90 (free-run input)
pub fn free_run_input_c07a90(w: &mut Words, e: &mut impl InputsEngine) {
    w.set(0x2660, 1);
    if e.phase_is("breakdown_1") || e.phase_is("breakdown_2") {
        return;
    }
    e.a91ca0();
    if e.c4fd00() {
        e.set_action(6);
        return;
    }
    if e.b90920() {
        return;
    }
    if w.u(0x4170) == 0 && e.jump_input(true, false) {
        e.b8a620();
        w.setf(0x4198, 0.25);
        if e.action() == 4 {
            e.set_action(5);
        }
        return;
    }
    if (w.press(o::M_STRONG) || w.u(0x256C) != 0) && w.u(o::RUN_HELD) != 0 && !e.b80980() {
        w.set(0x256C, 0);
        e.set_action(0x7A);
        return;
    }
    if w.u(0x41E0) == 0
        && w.u(0x5088) == 0
        && w.u(0x2688) == 0
        && (w.press(o::M_LIGHT) || w.u(0x2568) != 0)
    {
        w.set(0x2568, 0);
        w.set(0x2620, 0);
        w.set(0xB74, 0);
        e.set_action(0x5B);
        if e.b80980() {
            e.set_action(0xB1);
        }
        e.b8a620();
        return;
    }
    if e.b7e410() && w.u(0x5088) == 0 && e.b86a90() {
        e.set_action(0x5E);
        e.b8a620();
        return;
    }
    if w.u(0x508C) != 0 && w.u(0x41E0) == 0 {
        e.set_action(0x5D);
        e.b8a620();
        return;
    }
    if !w.hold(o::M_RUN) && e.chooser(Some(&FREE_RUN_CHOOSER_CFG)) {
        e.b8a620();
        return;
    }
    if w.hold(o::M_RUN) && !e.d82980(8) {
        e.start_free_run();
        return;
    }
    if !e.a9f760(0xAB) {
        if e.blade_allowed() {
            e.b8a620();
            e.start_blade();
        }
    } else {
        if w.hold(o::M_BLADE)
            && e.motion_flag(0x17)
            && !e.bc32b0()
            && !e.bda140()
            && e.c416db0()
            && !e.key_416d50(0)
        {
            e.ab_event_9();
        }
        if e.c606de0(w.u(0x7D0))
            && !e.bc32b0()
            && !e.bda140()
            && e.target().is_some()
            && e.target_msg(0x24)
            && e.handle_class() == 0x20140
            && e.motion_flag(0x20)
        {
            e.b85350(w.u(0x33D0));
        }
    }
    if !e.blade_mode() {
        if !e.free_run_allowed() {
            e.b8a620();
            e.leave();
        }
        if w.u(0x5080) != 0 {
            e.b8a620();
            e.leave();
        }
    }
}

/// Original: 0x00B9BFD0 (duel attack 0x7B state)
pub fn duel_b9bfd0(w: &mut Words, g: &Globals, e: &mut impl InputsEngine) {
    e.b884c0();
    e.vt314();
    match w.i(o::PHASE) {
        0 => {
            let n = w.i(0x2628) + 1;
            w.seti(0x2628, n);
            let mut id = 0x467;
            if g.g090 & 0x8000_0000 == 0 {
                id = 0x474;
                if n == 2 {
                    id = 0x475;
                    w.set(0x2628, 0);
                }
            }
            e.play_motion(id);
            w.seti(o::PHASE, 1);
            e.b86010(1);
            e.b7b270(0.3, 0.000_174_532_92, 1.047_197_6);
            e.b94fc0();
            for off in [0x27D0, 0x27D8, 0x2620, 0x2644, 0x26D4] {
                w.set(off, 0);
            }
        }
        1 => {}
        _ => return,
    }
    w.set(0x11A4, 1);
    if e.motion_flag(5) {
        let locked = matches!(e.target(), Some(true)) && e.b86410() && e.target_228();
        if locked {
            e.b7b270(0.05, 0.000_174_532_92, 0.034_906_585);
        } else if WALK_LEN2 < w.f(o::STICK_LEN2) {
            let y = w.u(o::STICK_YAW);
            w.set(0x8F4, y);
            e.vt308(0.05, 0.001_745_329_2, 0.034_906_585);
        }
    }
    if e.motion_sum() != 0 && !e.e36060() {
        e.b94790();
        return;
    }
    e.leave();
}

/// Original: 0x00B7C8A0 (state exit: `+0xAB0` = 1, effect 0xC9 on `+0xA00`)
pub fn state_exit_b7c8a0(w: &mut Words, g: &Globals, e: &mut impl InputsEngine) {
    e.eaa6e0();
    w.set(0xAB0, 1);
    if g.g064 & 0x1000 == 0 {
        e.vt3e0(0xC9, 0xA00);
    }
    w.set(0xB70, 0);
}

/// Original: 0x00B7C900 (state exit: `+0xAB0` = 2)
pub fn state_exit_b7c900(w: &mut Words, e: &mut impl InputsEngine) {
    e.eaa6e0();
    w.set(0xAB0, 2);
    w.set(0xB70, 0);
}

/// Original: 0x00B7D560 (Pl0000 vtable 0x394: motion layer reset outside Blade Mode)
pub fn layer_reset_b7d560(w: &mut Words, e: &mut impl InputsEngine) {
    if e.blade_mode() {
        return;
    }
    // Byte +0x1078 = 0 (low byte of the word).
    w.and(0x1078, 0xFFFF_FF00);
    e.a94bc0(1, TICK);
    e.a94bc0(2, TICK);
    w.set(0x2BB4, 0);
}

/// Original: 0x00B7D840 (Pl0000 message mode switch)
pub fn mode_switch_b7d840(w: &mut Words, mode: u32, e: &mut impl InputsEngine) {
    if w.u(0x764) != 0 {
        e.c8e6d00();
    }
    match mode {
        1 => {
            w.set(0xB74, 0);
            e.leave();
        }
        2 => {
            w.set(0xB74, 1);
            e.leave();
        }
        3 => {}
        _ => e.leave(),
    }
}

/// Engine calls of `0x00B901D0` and `0x00B7C5B0`.
pub trait SpawnEngine {
    fn a8d280(&mut self) {}
    /// `0x00D73BD0(&+0xA60)`.
    fn d73bd0(&mut self, _a60: u32) -> u32 {
        0
    }
    /// `0x00D7DEA0(1, +0xA50, key)`: the created object (false = none).
    fn d7dea0(&mut self, _a50: u32, _key: u32) -> bool {
        false
    }
    /// A word store into the created object.
    fn obj_set(&mut self, _off: u32, _v: u32) {}
    /// Object `vtable +0x20(0x1E, +0xA50, 0)`.
    fn obj_vt20(&mut self, _a50: u32) {}
    /// `0x00D77C50(+0x4F0, 0)`.
    fn d77c50(&mut self, _f4f0: u32) {}
    /// `0x00A4AED0(5)`.
    fn a4aed0(&mut self) -> u32 {
        0
    }
    /// `0x00A8C370(obj, h)`, `0x00D7B0F0`, `0x00D7B890`.
    fn a8c370(&mut self, _h: u32) {}
    fn d7b0f0(&mut self) {}
    fn d7b890(&mut self) {}
    /// `0x009452B0(out)`: an item point in reach; `Some(its yaw)` (`+4` of `0x00A7C8D0()`).
    fn item_point(&mut self) -> Option<f32> {
        None
    }
    /// `0x00A7C960(0x00A7C7F0())`.
    fn a7c960(&mut self) {}
    /// `0x009484D0`.
    fn c9484d0(&mut self) {}
    fn set_action(&mut self, _id: u32) {}
    /// Bone `0xF01` record (`0x00A7C8A0(0xF01)` / `0x00A12210`): position `+0x50` and
    /// rotation `+0x90`.
    fn bone_f01(&mut self) -> ([f32; 4], [f32; 4]) {
        ([0.0; 4], [0.0; 4])
    }
    /// `D3DXVec3TransformNormal` by the item point's matrix (`0x00A7C8A0() + 0x10`).
    fn point_transform(&mut self, v: [f32; 4]) -> [f32; 4] {
        v
    }
    /// `vtable +0x7C(pos, rot)` (inferred argument order: the decompile lost it).
    fn place(&mut self, _pos: [f32; 4], _rot: [f32; 4]) {}
}

/// Original: 0x00B901D0 (accessory object spawn). `stack_w` is the word the exe stores at
/// the object's `+0x58C` and `+0x57C`: an uninitialised stack local (`[ESP+0x20]`, never
/// written in the function), so the caller supplies it.
pub fn accessory_b901d0(w: &mut Words, stack_w: u32, e: &mut impl SpawnEngine) {
    e.a8d280();
    let (b, on) = if w.u(0xA40) == 0 { (3u32, false) } else { (10, true) };
    let v = (w.u(0xA70) & 0xFFFF_00FF) | (b << 8);
    w.set(0xA70, v);
    if on {
        w.or(0xAEC, 0x2_0000);
    } else {
        w.and(0xAEC, !0x2_0000);
    }
    let key = e.d73bd0(w.u(0xA60));
    if !e.d7dea0(w.u(0xA50), key) {
        return;
    }
    e.obj_set(0x380, w.u(0xA60));
    e.obj_set(0x38C, 1);
    e.obj_vt20(w.u(0xA50));
    e.d77c50(w.u(0x4F0));
    for (off, v) in [
        (0x594, 0.3f32.to_bits()),
        (0x590, 0.1f32.to_bits()),
        (0x580, (-std::f32::consts::FRAC_PI_2).to_bits()),
        (0x584, 0),
        (0x588, 0),
        (0x58C, stack_w),
        (0x570, 0),
        (0x574, 0),
        (0x578, 0.2f32.to_bits()),
        (0x57C, stack_w),
    ] {
        e.obj_set(off, v);
    }
    let h = e.a4aed0();
    w.set(0x760, h);
    e.a8c370(h);
    e.d7b0f0();
    e.obj_set(0x38C, 1);
    e.d7b890();
    w.set(0xAE8, h);
}

/// Original: 0x00B7C5B0 (use an item point: action 0x2A, placed by bone 0xF01)
pub fn item_point_b7c5b0(w: &mut Words, e: &mut impl SpawnEngine) -> bool {
    if !(w.press(o::M_E38) || w.u(0x25A8) != 0) {
        return false;
    }
    let Some(point_yaw) = e.item_point() else { return false };
    e.a7c960();
    w.set(0x25A8, 0);
    e.c9484d0();
    e.set_action(0x2A);
    let (pos, mut rot) = e.bone_f01();
    rot[1] = wrap_angle(point_yaw + rot[1]);
    let pos = e.point_transform(pos);
    e.place(pos, rot);
    true
}

/// The parameter table at `+0x754` (`vtable +0x34 / +0x3C / +0x44 / +0x4C`, by id) and the
/// scale `0x00B7EE70(id)`.
pub trait ParamTable {
    fn scale(&mut self, _id: i32) -> f32 {
        1.0
    }
    fn v34(&mut self, _id: i32) -> f32 {
        0.0
    }
    fn v3c(&mut self, _id: i32) -> f32 {
        0.0
    }
    fn v44(&mut self, _id: i32) -> f32 {
        0.0
    }
    fn v4c(&mut self, _id: i32) -> f32 {
        0.0
    }
}

/// First ids of the twelve 6-entry groups of the `+0x1434` table (no -1 skip here).
pub const TABLE_1434_IDS: [i32; 12] = [0x10E, 0x115, 0x122, 0x12F, 0x136, 0x144, 0x14B, 0x152, 0x136, 0x10E, 0, 0];
/// The single unscaled `vtable +0x34(id)` words (offset, id).
pub const TABLE_SINGLES: [(u32, i32); 24] = [
    (0x14B4, 0x11B), (0x14C8, 0x11C), (0x14DC, 0x11D), (0x14F0, 0x11E), (0x1504, 0x11F),
    (0x1518, 0x120), (0x152C, 0x128), (0x1540, 0x129), (0x1554, 0x12A), (0x1568, 0x12B),
    (0x157C, 0x12C), (0x1590, 0x12D), (0x161C, 0x13C), (0x1630, 0x13D), (0x1644, 0x13E),
    (0x1658, 0x13F), (0x166C, 0x140), (0x1680, 0x141), (0x17FC, 0x13C), (0x1810, 0x13D),
    (0x1824, 0x13E), (0x1838, 0x13F), (0x184C, 0x140), (0x1860, 0x141),
];
/// First ids of the six 6-entry groups of the `+0x19D4` table (group stride 0x78; -1 skips).
pub const TABLE_19D4_IDS: [i32; 6] = [-1, -1, 0x161, 0x168, 0x16F, -1];
/// Ids of the 17 entries of the `+0x1CA4` table (-1 skips; 0 is loaded).
pub const TABLE_1CA4_IDS: [i32; 17] = [
    0x179, 0x17B, 0x17A, 0x17C, 0x17D, 0x182, 0x183, 0x184, 0x185, 0x186, 0x17E, 0x17F, 0x180, 0x179, 0x179, 0, 0,
];
/// Ids of the 4 entries of the `+0x1DF8` table.
pub const TABLE_1DF8_IDS: [i32; 4] = [-1, 0x188, 0x189, 0x18A];

/// One 0x14-byte entry: four floats from `base - 8`, each value times `scale(id)`.
fn table_entry(w: &mut Words, base: u32, id: i32, t: &mut impl ParamTable) {
    let s = t.scale(id);
    let v = [t.v34(id), t.v3c(id), t.v44(id), t.v4c(id)];
    for (k, x) in v.into_iter().enumerate() {
        w.setf(base - 8 + k as u32 * 4, x * s);
    }
}

/// Original: 0x00B7EF20 (load the attack / damage multiplier tables from the parameter
/// table `+0x754`; nothing without one)
pub fn load_tables_b7ef20(w: &mut Words, has_table: bool, t: &mut impl ParamTable) {
    if !has_table {
        return;
    }
    let mut base = 0x1434;
    for first in TABLE_1434_IDS {
        for k in 0..6 {
            table_entry(w, base, first + k, t);
            base += 0x14;
        }
    }
    for (off, id) in TABLE_SINGLES {
        let v = t.v34(id);
        w.setf(off, v);
    }
    for (g, first) in TABLE_19D4_IDS.into_iter().enumerate() {
        if first == -1 {
            continue;
        }
        for k in 0..6 {
            table_entry(w, 0x19D4 + g as u32 * 0x78 + k as u32 * 0x14, first + k, t);
        }
    }
    for (k, id) in TABLE_1CA4_IDS.into_iter().enumerate() {
        if id != -1 {
            table_entry(w, 0x1CA4 + k as u32 * 0x14, id, t);
        }
    }
    for (k, id) in TABLE_1DF8_IDS.into_iter().enumerate() {
        if id != -1 {
            table_entry(w, 0x1DF8 + k as u32 * 0x14, id, t);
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
        step: bool,
        blade_air: bool,
        blade_ok: bool,
        chooser: bool,
        free: bool,
        target: Option<bool>,
        msgs: Vec<u32>,
        tpos: [f32; 3],
        height: f32,
        kind: i32,
        entry: Option<u8>,
        mesh: Option<u32>,
        ray: Option<(i32, u32, u32)>,
        owners: Vec<(u32, u32)>,
        classes: Vec<(u32, u32)>,
    }
    impl InputsEngine for E {
        fn motion_flag(&mut self, b: u32) -> bool {
            self.flags.contains(&b)
        }
        fn step(&mut self, _dt: f32) -> bool {
            self.step
        }
        fn set_action(&mut self, id: u32) {
            self.log.push(format!("act {id:#x}"));
        }
        fn blade_air(&mut self) -> bool {
            self.blade_air
        }
        fn blade_allowed(&mut self) -> bool {
            self.blade_ok
        }
        fn start_blade(&mut self) {
            self.log.push("blade".into());
        }
        fn chooser(&mut self, _c: Option<&[u32; 10]>) -> bool {
            self.chooser
        }
        fn free_run_allowed(&mut self) -> bool {
            self.free
        }
        fn start_free_run(&mut self) {
            self.log.push("free".into());
        }
        fn leave(&mut self) {
            self.log.push("leave".into());
        }
        fn target(&mut self) -> Option<bool> {
            self.target
        }
        fn target_msg(&mut self, id: u32) -> bool {
            self.msgs.contains(&id)
        }
        fn target_pos(&mut self) -> [f32; 3] {
            self.tpos
        }
        fn target_144(&mut self) -> f32 {
            self.height
        }
        fn grab_msgs(&mut self, id: u32) {
            self.log.push(format!("grab {id:#x}"));
        }
        fn kind_58(&mut self) -> i32 {
            self.kind
        }
        fn entry_5c(&mut self, _k: i32) -> Option<u8> {
            self.entry
        }
        fn mesh_280(&mut self) -> Option<u32> {
            self.mesh
        }
        fn set_mesh_280(&mut self, v: u32) {
            self.mesh = Some(v);
        }
        fn view_ray(&mut self, _f: [f32; 4], _t: [f32; 4]) -> Option<(i32, u32, u32)> {
            self.ray
        }
        fn hit_owner(&mut self, h: u32) -> u32 {
            self.owners.iter().find(|p| p.0 == h).map_or(0, |p| p.1)
        }
        fn obj_class(&mut self, ob: u32) -> u32 {
            self.classes.iter().find(|p| p.0 == ob).map_or(0, |p| p.1)
        }
        fn play_motion(&mut self, id: u32) {
            self.log.push(format!("mot {id:#x}"));
        }
    }

    #[test]
    fn aerial_light_order() {
        let mut w = Words::default();
        let mut e = E { step: true, flags: vec![0], ..Default::default() };
        aerial_light_b8d240(&mut w, &mut e);
        assert_eq!(e.log, ["act 0xc"]);
        assert_eq!(w.u(0xB78), 0);
    }

    #[test]
    fn aerial_strong_bounce() {
        let mut w = Words::default();
        w.set(o::PHASE, 1);
        w.set(0x27C0, 1);
        aerial_strong_b8d2f0(&mut w, &mut E::default());
        assert_eq!(w.f(0x894), 0.3);
    }

    #[test]
    fn stance_grab_in_reach() {
        let mut w = Words::default();
        w.set(o::PHASE, 3);
        w.setf(0x40, 2.0);
        let mut g = Globals::default();
        let mut e = E { target: Some(true), msgs: vec![0x35], height: 1.0, ..Default::default() };
        stance_b8d3b0(&mut w, &mut g, &mut e);
        assert_eq!(e.log, ["grab 0x35"]);
        assert_eq!(g.g060, 0x200_0000);
        // 2.25 reach: 2.5 away is too far.
        w.setf(0x40, 2.5);
        let mut e = E { target: Some(true), msgs: vec![0x35], height: 1.0, ..Default::default() };
        stance_b8d3b0(&mut w, &mut g, &mut e);
        assert!(e.log.is_empty());
        // Target answering 0x3E reaches 6.25.
        let mut e = E { target: Some(true), msgs: vec![0x3E], height: 1.0, ..Default::default() };
        stance_b8d3b0(&mut w, &mut g, &mut e);
        assert_eq!(e.log, ["grab 0x3e"]);
    }

    #[test]
    fn view_ray_filter() {
        let mut e = E { ray: Some((5, 1, 2)), owners: vec![(1, 9)], ..Default::default() };
        assert_eq!(view_ray_b8daa0([0.0; 4], [0.0; 4], 9, &mut e), 0);
        let mut e = E { ray: Some((5, 0, 2)), owners: vec![(2, 8)], classes: vec![(8, 0x201A3), (9, 0x201A0)], ..Default::default() };
        assert_eq!(view_ray_b8daa0([0.0; 4], [0.0; 4], 9, &mut e), 0);
        e.classes[0].1 = 0x10000;
        assert_eq!(view_ray_b8daa0([0.0; 4], [0.0; 4], 9, &mut e), 5);
    }

    #[test]
    fn multiplier_rows() {
        let mut w = Words::default();
        w.setf(0x1434 + (2 + 6) * 0x14, 2.0);
        w.setf(0x1CA4 + 0x14, 3.0);
        w.setf(0x1DF8 + 3 * 0x14, 0.5);
        let mut e = E { kind: 1, entry: Some(2), ..Default::default() };
        assert_eq!(attack_mult_b8dcc0(&w, 7, 1, &mut e), 3.0);
        let mut e = E { kind: 1, entry: None, ..Default::default() };
        assert_eq!(attack_mult_b8dcc0(&w, 7, 1, &mut e), 1.5);
    }

    #[test]
    fn mesh_bits_by_kind() {
        let mut e = E { mesh: Some(0xC00), kind: 3, ..Default::default() };
        weapon_mesh_bits_b8de70(&mut e);
        assert_eq!(e.mesh, Some(0x400));
        let mut e = E { mesh: Some(0), kind: 0, ..Default::default() };
        weapon_mesh_bits_b8de70(&mut e);
        assert_eq!(e.mesh, Some(0x200));
    }

    #[test]
    fn walk_tail_run_and_walk() {
        let mut w = Words::default();
        w.setf(o::STICK_LEN2, 900_000.0);
        let mut e = E { flags: vec![0], ..Default::default() };
        action_input_c0a9a0(&mut w, &Globals::default(), &mut e);
        assert_eq!(e.log, ["act 0x3"]);
        let mut e = E { flags: vec![0], ..Default::default() };
        action_input_c0a9a0(&mut w, &Globals { g090: 0x10, ..Default::default() }, &mut e);
        assert_eq!(e.log, ["act 0x2"]);
    }

    #[test]
    fn c0a340_phase_gates() {
        let mut w = Words::default();
        w.set(o::PHASE, 3);
        let mut e = E { blade_ok: true, ..Default::default() };
        action_input_c0a340(&mut w, &Globals::default(), &mut e);
        assert_eq!(e.log, ["blade"]);
        w.set(o::PHASE, 6);
        let mut e = E { blade_ok: true, ..Default::default() };
        action_input_c0a340(&mut w, &Globals::default(), &mut e);
        assert!(e.log.is_empty());
    }

    #[test]
    fn free_run_light_and_strong() {
        let mut w = Words::default();
        w.set(o::M_STRONG, 2);
        w.set(o::PRESSED, 2);
        w.set(o::RUN_HELD, 1);
        let mut e = E::default();
        free_run_input_c07a90(&mut w, &mut e);
        assert_eq!(e.log, ["act 0x7a"]);
        let mut w = Words::default();
        w.seti(0x2568, 3);
        let mut e = E::default();
        free_run_input_c07a90(&mut w, &mut e);
        assert_eq!(e.log, ["act 0x5b"]);
        assert_eq!(w.u(0x2568), 0);
    }

    #[test]
    fn duel_motion_cycle() {
        let mut w = Words::default();
        let g = Globals::default();
        let mut e = E::default();
        duel_b9bfd0(&mut w, &g, &mut e);
        assert_eq!(e.log, ["mot 0x474", "leave"]);
        w.set(o::PHASE, 0);
        let mut e = E::default();
        duel_b9bfd0(&mut w, &g, &mut e);
        assert_eq!(e.log[0], "mot 0x475");
        assert_eq!(w.u(0x2628), 0);
        assert_eq!(w.u(0x11A4), 1);
    }

    #[test]
    fn blade_exit_request() {
        let mut w = Words::default();
        assert!(blade_exit_request_b92be0(&w, false));
        w.set(0x304, 1);
        assert!(!blade_exit_request_b92be0(&w, false));
        assert!(blade_exit_request_b92be0(&w, true));
    }

    #[test]
    fn mode_switch() {
        let mut w = Words::default();
        let mut e = E::default();
        mode_switch_b7d840(&mut w, 2, &mut e);
        assert_eq!(w.u(0xB74), 1);
        mode_switch_b7d840(&mut w, 3, &mut e);
        assert_eq!(e.log, ["leave"]);
    }

    #[test]
    fn accessory_flags() {
        struct S(Vec<(u32, u32)>);
        impl SpawnEngine for S {
            fn d7dea0(&mut self, _a: u32, _k: u32) -> bool {
                true
            }
            fn a4aed0(&mut self) -> u32 {
                0x55
            }
            fn obj_set(&mut self, off: u32, v: u32) {
                self.0.push((off, v));
            }
        }
        let mut w = Words::default();
        w.set(0xA40, 1);
        let mut s = S(vec![]);
        accessory_b901d0(&mut w, 7, &mut s);
        assert_eq!((w.u(0xA70) >> 8) & 0xFF, 10);
        assert_eq!(w.u(0xAEC), 0x2_0000);
        assert_eq!(w.u(0xAE8), 0x55);
        assert!(s.0.contains(&(0x57C, 7)));
    }

    #[test]
    fn item_point_needs_input() {
        struct S;
        impl SpawnEngine for S {
            fn item_point(&mut self) -> Option<f32> {
                Some(0.5)
            }
        }
        let mut w = Words::default();
        assert!(!item_point_b7c5b0(&mut w, &mut S));
        w.seti(0x25A8, 3);
        assert!(item_point_b7c5b0(&mut w, &mut S));
        assert_eq!(w.u(0x25A8), 0);
    }

    #[test]
    fn param_tables() {
        struct T;
        impl ParamTable for T {
            fn scale(&mut self, _id: i32) -> f32 {
                2.0
            }
            fn v34(&mut self, id: i32) -> f32 {
                id as f32
            }
            fn v4c(&mut self, _id: i32) -> f32 {
                1.5
            }
        }
        let mut w = Words::default();
        load_tables_b7ef20(&mut w, true, &mut T);
        assert_eq!(w.f(0x1434 - 8), 0x10E as f32 * 2.0);
        assert_eq!(w.f(0x1434 - 8 + 4 * 3), 3.0);
        assert_eq!(w.f(0x14B4), 0x11B as f32, "singles are not scaled");
        assert_eq!(w.f(0x19D4 + 2 * 0x78 - 8), 0x161 as f32 * 2.0);
        assert_eq!(w.u(0x19D4 - 8), 0, "group -1 skipped");
        assert_eq!(w.f(0x1DF8 + 0x14 - 8), 0x188 as f32 * 2.0);
        let mut w = Words::default();
        load_tables_b7ef20(&mut w, false, &mut T);
        assert!(w.0.is_empty());
    }
}
