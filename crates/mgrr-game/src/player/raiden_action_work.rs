//! Raiden action inputs (aerial, stance `0x60`, free run, the walk tail, duel `0x7B`),
//! the attack multiplier tables, the ViewRay filter and the small `Pl0000` helpers, on
//! the controller's [`RaidenWork`] (`Controller::work`).
//!
//! The controller's own state handlers (`controller/action_inputs.rs`,
//! `controller/attacks.rs`, `controller/freestrong.rs`) drive the moves; these methods
//! hold the exe's full input order with the engine calls behind [`InputsEngine`]
//! (defaults answer "nothing").

use super::raiden_pad::{GameFlags, RaidenWork, TICK, WALK_LEN2};
use crate::player::controller::wrap_angle;

/// Stick length squared above which the walk tail starts the run (900 squared).
pub const RUN_LEN2: f32 = 810_000.0;
/// The attack-chooser config `0x00C07A90` passes to `0x00C070A0` (ten words).
pub const FREE_RUN_CHOOSER_CFG: [u32; 10] = [0, 0, 1, 1, 0, 0, 0, 0, 1, 1];
/// The chooser config the aerial `0x5E` input `0x00C096E0` builds for its landing
/// phase (listing at `0x00C0985E`: `EDI` = 0, `EBX` = 1).
pub const AERIAL_5E_CHOOSER_CFG: [u32; 10] = [0, 1, 1, 1, 1, 0, 1, 0, 1, 1];
/// The chooser config `0x00C0AD40` (duel attack 0x7B input) builds on its stack for both
/// of its `0x00C070A0` calls (from the listing at `0x00C0ADD8`): words 4 and 6 are set,
/// so the chooser only runs inside its window (see [`chooser_window`]).
pub const DUEL_INPUT_CHOOSER_CFG: [u32; 10] = [0, 0, 1, 1, 1, 1, 1, 0, 1, 1];

/// Original: 0x00C070A0 (the window) -- with config word 4 or 6 set, the chooser needs
/// motion flag 1 (`0x00A8C760(1)`), or motion flag 0x18 with `+0x39E0`; otherwise it
/// runs at any time. Under Sam's duel (`DAT_01BEA090 & 0x10`) a closed window returns 0
/// before the presses are read, so the duel's `0x7B` re-entry from `0x00C0AD40` is only
/// taken inside that window (settled batch 13).
pub fn chooser_window(cfg: &[u32; 10], flag1: bool, flag18: bool, f39e0: u32) -> bool {
    if cfg[4] != 0 || cfg[6] != 0 {
        flag1 || (flag18 && f39e0 != 0)
    } else {
        true
    }
}
/// Grab ids `0x00B8D3B0` asks the target about, in order.
pub const GRAB_IDS: [u32; 4] = [0x26, 0x3B, 0x35, 0x3E];
/// `0x00B8D3B0` reach: 2.25 (`DAT_0163DE00`), 6.25 (`DAT_0163D190`) when the target
/// answers id `0x3E`; height reach factor 1.2 (`DAT_0163B568`).
pub const GRAB_REACH: f32 = 2.25;
pub const GRAB_REACH_3E: f32 = 6.25;
pub const GRAB_HEIGHT_K: f32 = 1.2;

/// Original: 0x00B8A4C0 (`Pl0010` vtable `+0x3EC`: the free run allowed) -- none of
/// `DAT_01BEA090` `0x10` / `0x1000000` / `0x4000`, `+0x3860` and `+0x25B8` clear, and
/// either the run held (`+0x40CC`) or the free run not left (`+0x5080` = 0).
pub fn free_run_allowed(f090: u32, f3860: u32, f25b8: i32, run_held: bool, f5080: u32) -> bool {
    if f090 & (0x10 | 0x0100_0000 | 0x4000) != 0 || f3860 != 0 || f25b8 != 0 {
        return false;
    }
    run_held || f5080 == 0
}

/// The `Pl0000` words of the action inputs and helpers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InputWork {
    /// `+0xB78`: 1 unless motion flag 0 is set (written first by every input).
    pub fb78: bool,
    /// `+0x894` bounce (0.3 from the aerial strong with `+0x27C0`).
    pub bounce: f32,
    pub f27c0: u32,
    /// `+0x27D0`: the result word of the last blow that landed (`0x00BDA310`).
    pub f27d0: u32,
    /// Set by the aerial `0x5E` input on a forced event in phase 3: `vtable
    /// +0x314`, `+0x890..+0x89C`, `+0x1020..+0x102C` and the pitch `+0x90` zeroed.
    pub stop_5e: bool,
    /// `+0x341C`: the chance slow's frames.
    pub chance_slow: f32,
    pub ff50: u32,
    pub f90: u32,
    /// `+0x40..+0x48` position, `+0x50..+0x58` the grab point.
    pub pos: [f32; 3],
    pub grab_point: [f32; 3],
    pub f4170: u32,
    /// `+0x4198` (0.25 after the free-run jump).
    pub f4198: f32,
    /// `+0x41E0`: a ground record exists (the free-run analyzer `0x00B95720`).
    pub f41e0: u32,
    /// `+0x5084`: the `0x00B7E410` fallback (only written 0, by `0x00C02660`).
    pub f5084: u32,
    pub f5088: u32,
    pub f508c: u32,
    pub f5080: u32,
    pub f2688: u32,
    pub f2620: u32,
    /// `+0xB74`: the blade is not in the hand.
    pub sheathed: bool,
    pub f7d0: u32,
    pub f33d0: u32,
    /// `+0x2628`: the duel attack's motion counter.
    pub duel_count: i32,
    /// `+0x27D0`, `+0x27D8`, `+0x2644`, `+0x26D4` (cleared by the duel attack).
    pub duel_clears: [u32; 4],
    /// `+0x8F4`: the turn goal.
    pub turn_goal: f32,
    /// `+0xAB0` / `+0xB70`.
    pub fab0: u32,
    pub fb70: u32,
    /// The byte `+0x1078`, `+0x2BB4`, `+0x764`.
    pub f1078: u8,
    pub f2bb4: u32,
    pub f764: u32,
    /// `+0x2F4..+0x300`, `+0x304`, `+0x5D8` (the idle test of `0x00B92BE0`).
    pub busy: [u32; 4],
    pub f304: i32,
    pub f5d8: f32,
    /// Accessory words `+0xA40`, `+0xA50`, `+0xA60`, `+0xA70`, `+0xAEC`, `+0x760`, `+0xAE8`.
    pub fa40: u32,
    pub fa50: u32,
    pub fa60: u32,
    pub fa70: u32,
    pub faec: u32,
    pub f760: u32,
    pub fae8: u32,
    pub tables: MultTables,
}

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
    /// `0x00EAA6E0(10.0, 0)`.
    fn eaa6e0(&mut self) {}
    fn vt3e0(&mut self, _id: u32, _arg: u32) {}
    /// `0x00A94BC0(layer, dt)`.
    fn a94bc0(&mut self, _layer: u32, _dt: f32) {}
    fn c8e6d00(&mut self) {}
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

impl RaidenWork {
    fn b78(&mut self, e: &mut impl InputsEngine) {
        self.inputs.fb78 = !e.motion_flag(0);
    }

    /// The Blade Mode gate shared by `0x00B8D3B0` and `0x00C0AD40`.
    fn blade_gate(&self, g: &GameFlags, e: &mut impl InputsEngine) -> bool {
        g.f090 & 0x8000 == 0
            && (e.motion_flag(0x17) || e.motion_flag(1) || 0.0 < self.inputs.chance_slow)
            && e.blade_allowed()
    }

    /// Original: 0x00B8D240 (aerial light input)
    pub fn aerial_light(&mut self, e: &mut impl InputsEngine) {
        self.b78(e);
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
        if self.phase != 0 && e.motion_flag(1) {
            e.b86b00(1, 0, 1, 1);
        }
    }

    /// Original: 0x00B8D2F0 (aerial strong input; `+0x27C0` sets the bounce `+0x894` = 0.3)
    pub fn aerial_strong(&mut self, e: &mut impl InputsEngine) {
        self.b78(e);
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
        if self.phase != 0 {
            if e.motion_flag(1) && e.b86b00(1, 1, 1, 1) {
                return;
            }
            if self.inputs.f27c0 != 0 {
                self.inputs.bounce = 0.3;
            }
        }
    }

    /// Original: 0x00C096E0 (action 0x5E input; also 0xB4's `0x00C0E940`) -- `+0xB78`,
    /// `vtable +0x1D4(1)`, the parry; phase 3: a forced event (`vtable +0x34C`) stops
    /// the motion and goes to the fall `0xB`, a landed blow (`+0x27D0` bit 0) to phase
    /// 6, the landing test `vtable +0x320(1/60)` to the next phase; the landing test
    /// runs (result unread) in the other phases. Then Blade Mode from the air; in
    /// phase 5 (the landing) the chooser, the jump, the walk / run; in phase 7 (the
    /// bounce) `0x00B86B00(1, 1, 1, 1)`.
    pub fn aerial_5e(&mut self, e: &mut impl InputsEngine) {
        self.b78(e);
        e.vt1d4();
        if e.parry() {
            return;
        }
        if self.phase == 3 {
            if e.vt34c() {
                self.inputs.stop_5e = true;
                e.set_action(0xB);
                return;
            }
            if self.inputs.f27d0 & 1 != 0 {
                self.phase = 6;
                return;
            }
            if e.step(TICK) {
                self.phase += 1;
                return;
            }
        } else {
            e.step(TICK);
        }
        if e.blade_air() {
            e.start_blade();
            return;
        }
        if self.phase == 5 {
            if e.chooser(Some(&AERIAL_5E_CHOOSER_CFG)) {
                return;
            }
            if e.motion_flag(0) && e.jump_input(true, true) {
                return;
            }
            let len2 = self.pad.stick_len2;
            if e.motion_flag(0) && WALK_LEN2 < len2 {
                e.set_action(if len2 <= RUN_LEN2 { 2 } else { 3 });
                return;
            }
        }
        if self.phase == 7 {
            e.b86b00(1, 1, 1, 1);
        }
    }

    /// `yaw` is Raiden's `+0x94`.
    /// Original: 0x00B8D3B0 (action 0x60 input: stance, grab of a nearby target)
    pub fn stance(&mut self, g: &mut GameFlags, yaw: f32, e: &mut impl InputsEngine) {
        self.inputs.ff50 = 0;
        self.b78(e);
        e.vt1d4();
        let phase = self.phase as i32;
        if phase == 4 {
            if e.step(TICK) {
                e.da9610();
                e.set_action(0xB);
                return;
            }
        } else {
            e.step(TICK);
        }
        if self.blade_gate(g, e) {
            self.inputs.f90 = 0;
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
                let p = self.inputs.pos;
                let (dx, dz) = (p[0] - t[0], p[2] - t[2]);
                if !((dx * dx + dz * dz).sqrt() < reach) {
                    return;
                }
                if e.target_144() * GRAB_HEIGHT_K < p[1] - t[1] {
                    return;
                }
                for id in GRAB_IDS {
                    if !e.target_msg(id) {
                        continue;
                    }
                    let t = e.target_pos();
                    let y = if id == 0x26 || id == 0x3B { e.target_140() + t[1] } else { t[1] };
                    self.inputs.grab_point = [t[0], y, t[2]];
                    e.set_target_yaw(yaw);
                    g.f060 |= 0x200_0000;
                    e.grab_start();
                    e.grab_msgs(id);
                }
            }
        }
    }

    /// The walk tail every action input ends with (`0x00B94500`, chooser, free run, walk/run).
    fn walk_tail(&self, g: &GameFlags, e: &mut impl InputsEngine) {
        self.walk_tail_with(g, e, None)
    }

    /// [`Self::walk_tail`] with the caller's chooser config for the button-0 chooser.
    fn walk_tail_with(&self, g: &GameFlags, e: &mut impl InputsEngine, cfg: Option<&[u32; 10]>) {
        let _ = e.motion_flag(0x1C);
        let fr = e.motion_flag(0x11);
        let j = e.motion_flag(0x1C);
        if e.jump_input(j, fr) {
            return;
        }
        if e.motion_flag(0) {
            if e.chooser(cfg) {
                return;
            }
            if e.free_run_allowed() {
                e.start_free_run();
                return;
            }
        }
        let len2 = self.pad.stick_len2;
        if e.motion_flag(0) && WALK_LEN2 < len2 {
            if g.f090 & 0x100_0000 == 0 && g.f090 & 0x10 == 0 && RUN_LEN2 < len2 {
                e.set_action(3);
                return;
            }
            e.set_action(2);
        }
    }

    /// Original: 0x00C0A340 (action input: attack recovery with the motion flag 0x2B branch)
    pub fn action_input_c0a340(&mut self, g: &GameFlags, e: &mut impl InputsEngine) {
        self.b78(e);
        e.step(TICK);
        let phase = self.phase as i32;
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
            self.walk_tail(g, e);
        }
    }

    /// Original: 0x00C0A9A0 (action input with the forced-event end `vtable +0x34C`)
    pub fn action_input_c0a9a0(&mut self, g: &GameFlags, e: &mut impl InputsEngine) {
        self.b78(e);
        e.step(TICK);
        if e.parry() {
            return;
        }
        if e.vt34c() {
            e.leave();
            return;
        }
        if (self.phase as i32) < 4 {
            if e.blade_air() {
                e.start_blade();
                return;
            }
            if e.chooser(None) {
                return;
            }
        }
        self.walk_tail(g, e);
    }

    /// Original: 0x00C0AD40 (action input of the duel attack 0x7B)
    pub fn action_input_c0ad40(&mut self, g: &GameFlags, e: &mut impl InputsEngine) {
        self.b78(e);
        e.step(TICK);
        if e.parry() {
            return;
        }
        if self.blade_gate(g, e) {
            e.start_blade();
            return;
        }
        let cfg = Some(&DUEL_INPUT_CHOOSER_CFG);
        if !e.chooser(cfg) {
            self.walk_tail_with(g, e, cfg);
        }
    }

    /// Original: 0x00C07A90 (free-run input)
    pub fn free_run_input(&mut self, e: &mut impl InputsEngine) {
        self.frame_flags[2] = 1; // +0x2660
        if e.phase_is("breakdown_1") || e.phase_is("breakdown_2") {
            return;
        }
        e.a91ca0();
        if e.c4fd00() {
            e.b8a620();
            e.set_action(6);
            return;
        }
        if e.b90920() {
            return;
        }
        if self.inputs.f4170 == 0 && e.jump_input(true, false) {
            e.b8a620();
            self.inputs.f4198 = 0.25;
            if e.action() == 4 {
                e.set_action(5);
            }
            return;
        }
        let m = self.pad.masks;
        let pressed = self.pad.block.pressed;
        let held = self.pad.block.held;
        if (pressed & m.strong != 0 || self.pad.counters.strong_press != 0) && self.pad.run_held && !e.b80980() {
            self.pad.counters.strong_press = 0;
            e.set_action(0x7A);
            return;
        }
        let iw = &mut self.inputs;
        if iw.f41e0 == 0 && iw.f5088 == 0 && iw.f2688 == 0 && (pressed & m.light != 0 || self.pad.counters.light_press != 0) {
            self.pad.counters.light_press = 0;
            iw.f2620 = 0;
            iw.sheathed = false;
            e.set_action(0x5B);
            if e.b80980() {
                e.set_action(0xB1);
            }
            e.b8a620();
            return;
        }
        if super::vitals::jump_pressed(iw.f41e0 != 0, pressed, m.strong, iw.f5084 != 0) && iw.f5088 == 0 && e.b86a90() {
            e.set_action(0x5E);
            e.b8a620();
            return;
        }
        if iw.f508c != 0 && iw.f41e0 == 0 {
            e.set_action(0x5D);
            e.b8a620();
            return;
        }
        let run = held & m.run != 0;
        if !run && e.chooser(Some(&FREE_RUN_CHOOSER_CFG)) {
            e.b8a620();
            return;
        }
        if run && !e.d82980(8) {
            e.start_free_run();
            return;
        }
        if !e.a9f760(0xAB) {
            if e.blade_allowed() {
                e.b8a620();
                e.start_blade();
            }
        } else {
            if held & m.blade != 0 && e.motion_flag(0x17) && !e.bc32b0() && !e.bda140() && e.c416db0() && !e.key_416d50(0) {
                e.ab_event_9();
            }
            if e.c606de0(iw.f7d0)
                && !e.bc32b0()
                && !e.bda140()
                && e.target().is_some()
                && e.target_msg(0x24)
                && e.handle_class() == 0x20140
                && e.motion_flag(0x20)
            {
                e.b85350(iw.f33d0);
            }
        }
        if !e.blade_mode() {
            if !e.free_run_allowed() {
                e.b8a620();
                e.leave();
            }
            if iw.f5080 != 0 {
                e.b8a620();
                e.leave();
            }
        }
    }

    /// Original: 0x00B9BFD0 (duel attack 0x7B state)
    pub fn duel(&mut self, g: &GameFlags, e: &mut impl InputsEngine) {
        e.b884c0();
        e.vt314();
        match self.phase {
            0 => {
                self.inputs.duel_count += 1;
                let mut id = 0x467;
                if g.f090 & 0x8000_0000 == 0 {
                    id = 0x474;
                    if self.inputs.duel_count == 2 {
                        id = 0x475;
                        self.inputs.duel_count = 0;
                    }
                }
                e.play_motion(id);
                self.phase = 1;
                e.b86010(1);
                e.b7b270(0.3, 0.000_174_532_92, 1.047_197_6);
                e.b94fc0();
                self.inputs.duel_clears = [0; 4];
                self.inputs.f2620 = 0;
            }
            1 => {}
            _ => return,
        }
        self.f11a4 = 1;
        if e.motion_flag(5) {
            let locked = matches!(e.target(), Some(true)) && e.b86410() && e.target_228();
            if locked {
                e.b7b270(0.05, 0.000_174_532_92, 0.034_906_585);
            } else if WALK_LEN2 < self.pad.stick_len2 {
                self.inputs.turn_goal = self.pad.stick_yaw;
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
    pub fn state_exit_b7c8a0(&mut self, g: &GameFlags, e: &mut impl InputsEngine) {
        e.eaa6e0();
        self.inputs.fab0 = 1;
        if g.f064 & 0x1000 == 0 {
            e.vt3e0(0xC9, 0xA00);
        }
        self.inputs.fb70 = 0;
    }

    /// Original: 0x00B7C900 (state exit: `+0xAB0` = 2)
    pub fn state_exit_b7c900(&mut self, e: &mut impl InputsEngine) {
        e.eaa6e0();
        self.inputs.fab0 = 2;
        self.inputs.fb70 = 0;
    }

    /// Original: 0x00B7D560 (Pl0000 vtable 0x394: motion layer reset outside Blade Mode)
    pub fn layer_reset(&mut self, e: &mut impl InputsEngine) {
        if e.blade_mode() {
            return;
        }
        self.inputs.f1078 = 0;
        e.a94bc0(1, TICK);
        e.a94bc0(2, TICK);
        self.inputs.f2bb4 = 0;
    }

    /// Original: 0x00B7D840 (Pl0000 message mode switch)
    pub fn mode_switch(&mut self, mode: u32, e: &mut impl InputsEngine) {
        if self.inputs.f764 != 0 {
            e.c8e6d00();
        }
        match mode {
            1 => {
                self.inputs.sheathed = false;
                e.leave();
            }
            2 => {
                self.inputs.sheathed = true;
                e.leave();
            }
            3 => {}
            _ => e.leave(),
        }
    }

    /// Original: 0x00B92BE0 (forced Blade Mode exit request: `0x00D82510(0xB, arg)` when the
    /// actor is idle: `+0x2F4..+0x300` zero, `+0x304` < 1, `+0x5D8` <= 0, or forced)
    pub fn blade_exit_request(&self, force: bool) -> bool {
        let i = &self.inputs;
        (i.busy == [0; 4] && i.f304 < 1 && i.f5d8 <= 0.0) || force
    }

    /// Original: 0x00B8DCC0 (vtable +0x3A8, attack multiplier: weapon entry × costume
    /// `DAT_01BEA024` × `DAT_01BEA010 % 4` rows); see [`MultTables::attack_mult`].
    pub fn attack_mult(&self, g010: u32, g024: u32, e: &mut impl InputsEngine) -> f32 {
        let kind = e.kind_58();
        let entry = e.entry_5c(kind);
        self.inputs.tables.attack_mult(kind, entry, g024, g010)
    }

    /// Original: 0x00B8DD50 (vtable +0x3AC, second multiplier, table `+0x19D4`); see
    /// [`MultTables::attack_mult2`].
    pub fn attack_mult2(&self, g010: u32, g024: u32, e: &mut impl InputsEngine) -> f32 {
        let kind = e.kind_68();
        let entry = e.entry_70(kind);
        self.inputs.tables.attack_mult2(kind, entry, g024, g010)
    }

    /// `stack_w` is the word the exe stores at the object's `+0x58C` and `+0x57C`: an
    /// uninitialised stack local (`[ESP+0x20]`, never written in the function), so the
    /// caller supplies it.
    /// Original: 0x00B901D0 (accessory object spawn)
    pub fn accessory(&mut self, stack_w: u32, e: &mut impl SpawnEngine) {
        e.a8d280();
        let i = &mut self.inputs;
        let (b, on) = if i.fa40 == 0 { (3u32, false) } else { (10, true) };
        i.fa70 = (i.fa70 & 0xFFFF_00FF) | (b << 8);
        if on {
            i.faec |= 0x2_0000;
        } else {
            i.faec &= !0x2_0000;
        }
        let key = e.d73bd0(i.fa60);
        if !e.d7dea0(i.fa50, key) {
            return;
        }
        e.obj_set(0x380, i.fa60);
        e.obj_set(0x38C, 1);
        e.obj_vt20(i.fa50);
        e.d77c50(self.handle);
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
        i.f760 = h;
        e.a8c370(h);
        e.d7b0f0();
        e.obj_set(0x38C, 1);
        e.d7b890();
        i.fae8 = h;
    }

    /// Original: 0x00B7C5B0 (use an item point: action 0x2A, placed by bone 0xF01)
    pub fn item_point(&mut self, e: &mut impl SpawnEngine) -> bool {
        let interact = self.pad.block.pressed & self.pad.masks.interact != 0;
        if !(interact || self.pad.counters.interact_press != 0) {
            return false;
        }
        let Some(point_yaw) = e.item_point() else { return false };
        e.a7c960();
        self.pad.counters.interact_press = 0;
        e.c9484d0();
        e.set_action(0x2A);
        let (pos, mut rot) = e.bone_f01();
        rot[1] = wrap_angle(point_yaw + rot[1]);
        let pos = e.point_transform(pos);
        e.place(pos, rot);
        true
    }
}

/// Original: 0x00B8DAA0 ("Pl0000 ViewRay": cast + the filter that drops hits on `ignore`
/// or between two `0x201A0`-class objects)
pub fn view_ray(from: [f32; 4], to: [f32; 4], ignore: u32, e: &mut impl InputsEngine) -> i32 {
    let Some((r, a, b)) = e.view_ray(from, to) else { return 0 };
    if a != 0 && ignore != 0 && e.hit_owner(a) == ignore {
        return 0;
    }
    if b == 0 || ignore == 0 {
        return r;
    }
    let ob = e.hit_owner(b);
    if ob != ignore && (ob == 0 || e.obj_class(ob) & 0xF_FFF0 != 0x201A0 || e.obj_class(ignore) & 0xF_FFF0 != 0x201A0) {
        return r;
    }
    0
}

/// Original: 0x00B8DE70 (weapon mesh bits `+0x280` by weapon kind 3 / 7)
pub fn weapon_mesh_bits(e: &mut impl InputsEngine) {
    // Each write is guarded by its own 0x00E26E90 check.
    fn apply(e: &mut impl InputsEngine, v: &mut u32, ops: [(u32, bool); 3]) {
        for (bit, set) in ops {
            if e.obj_valid() {
                *v = if set { *v | bit } else { *v & !bit };
            }
        }
    }
    let Some(mut v) = e.mesh_280() else { return };
    apply(e, &mut v, [(0x200, true), (0x400, false), (0x800, false)]);
    if e.kind_58() == 3 {
        apply(e, &mut v, [(0x200, false), (0x400, true), (0x800, false)]);
    }
    if e.kind_58() == 7 {
        apply(e, &mut v, [(0x200, false), (0x400, false), (0x800, true)]);
    }
    e.set_mesh_280(v);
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

/// One `0x14`-byte multiplier entry: four floats (from `entry - 8`) and the fifth word,
/// which holds the unscaled single values for some entries.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MultEntry {
    pub v: [f32; 4],
    pub single: f32,
}

/// The four contiguous multiplier tables `+0x1434` (72 entries), `+0x19D4` (36),
/// `+0x1CA4` (17) and `+0x1DF8` (4), as one array like the exe lays them out.
#[derive(Clone, Debug, PartialEq)]
pub struct MultTables {
    pub entries: [MultEntry; 129],
}

impl Default for MultTables {
    /// Original: 0x00AC0310 (Pl0000 constructor, the table part): every word of the
    /// `+0x142C` (72), `+0x19CC` (36), `+0x1C9C` (17) and `+0x1DF0` (4) entries is 1.0.
    fn default() -> Self {
        MultTables { entries: [MultEntry { v: [1.0; 4], single: 1.0 }; 129] }
    }
}

/// The battle-parameter table (`pl0010_battleParameter.bin`) as the `+0x754` object:
/// `vtable +0x34 / +0x3C / +0x44 / +0x4C` = the float columns f0..f3 of the record with
/// that id, and the scale `0x00B7EE70` at `difficulty` (`0x009C4BF0`).
pub struct BattleParamTable<'a> {
    pub table: &'a mgrr_formats::battle_param::BattleParams,
    pub difficulty: u32,
}

impl BattleParamTable<'_> {
    /// The id getters fall back to the first record (pl0010 has no ids 0 / 1, which the
    /// `+0x1434` groups 10 / 11 and the `+0x1CA4` entries 15 / 16 ask for).
    fn rec(&self, id: i32) -> Option<&mgrr_formats::battle_param::BattleParam> {
        self.table.by_id_or_first(id as u32)
    }
    fn col(&self, id: i32, c: usize) -> f32 {
        self.rec(id).map_or(0.0, |r| r.floats[c])
    }
}

impl ParamTable for BattleParamTable<'_> {
    /// Original: 0x00B7EE70 (vtable `+0x5C` / `+0x64` / `+0x6C` / `+0x74` by difficulty
    /// 0 / 2 / 3 / 4: the column when above 0, else 1; difficulty 1 is 1).
    fn scale(&mut self, id: i32) -> f32 {
        let col = mgrr_formats::battle_param::BattleParams::difficulty_column(self.difficulty);
        match (self.rec(id), col) {
            (Some(r), Some(c)) if r.by_difficulty[c] > 0.0 => r.by_difficulty[c],
            _ => 1.0,
        }
    }
    fn v34(&mut self, id: i32) -> f32 {
        self.col(id, 0)
    }
    fn v3c(&mut self, id: i32) -> f32 {
        self.col(id, 1)
    }
    fn v44(&mut self, id: i32) -> f32 {
        self.col(id, 2)
    }
    fn v4c(&mut self, id: i32) -> f32 {
        self.col(id, 3)
    }
}

/// First ids of the twelve 6-entry groups of the `+0x1434` table (no -1 skip here).
pub const TABLE_1434_IDS: [i32; 12] = [0x10E, 0x115, 0x122, 0x12F, 0x136, 0x144, 0x14B, 0x152, 0x136, 0x10E, 0, 0];
/// The single unscaled `vtable +0x34(id)` words (exe offset, id).
pub const TABLE_SINGLES: [(u32, i32); 24] = [
    (0x14B4, 0x11B), (0x14C8, 0x11C), (0x14DC, 0x11D), (0x14F0, 0x11E), (0x1504, 0x11F),
    (0x1518, 0x120), (0x152C, 0x128), (0x1540, 0x129), (0x1554, 0x12A), (0x1568, 0x12B),
    (0x157C, 0x12C), (0x1590, 0x12D), (0x161C, 0x13C), (0x1630, 0x13D), (0x1644, 0x13E),
    (0x1658, 0x13F), (0x166C, 0x140), (0x1680, 0x141), (0x17FC, 0x13C), (0x1810, 0x13D),
    (0x1824, 0x13E), (0x1838, 0x13F), (0x184C, 0x140), (0x1860, 0x141),
];
/// First ids of the six 6-entry groups of the `+0x19D4` table (-1 skips).
pub const TABLE_19D4_IDS: [i32; 6] = [-1, -1, 0x161, 0x168, 0x16F, -1];
/// Ids of the 17 entries of the `+0x1CA4` table (-1 skips; 0 is loaded).
pub const TABLE_1CA4_IDS: [i32; 17] = [
    0x179, 0x17B, 0x17A, 0x17C, 0x17D, 0x182, 0x183, 0x184, 0x185, 0x186, 0x17E, 0x17F, 0x180, 0x179, 0x179, 0, 0,
];
/// Ids of the 4 entries of the `+0x1DF8` table.
pub const TABLE_1DF8_IDS: [i32; 4] = [-1, 0x188, 0x189, 0x18A];

impl MultTables {
    /// Start entries of the four tables.
    pub const ATTACK: usize = 0;
    pub const SECOND: usize = 72;
    pub const DIFFICULTY: usize = 108;
    pub const MODE: usize = 125;

    /// The multiplier the exe reads at `table + idx * 0x14` (the entry's third float).
    /// An index outside the block reads other `Pl0000` words in the exe; it gives 0 here.
    pub fn value(&self, table: usize, idx: i32) -> f32 {
        usize::try_from(table as i64 + idx as i64).ok().and_then(|i| self.entries.get(i)).map_or(0.0, |e| e.v[2])
    }

    /// `+0x1CA4[costume] × +0x1DF8[g010 % 4]`, the tail both multipliers share (the
    /// exe's signed modulo of `DAT_01BEA010 & 0x80000003`).
    fn costume_mode(&self, costume: u32, g010: u32) -> f32 {
        self.value(Self::DIFFICULTY, costume as i32) * self.value(Self::MODE, (g010 as i32) % 4)
    }

    /// Original: 0x00B8DCC0 (attack multiplier). `kind` is the player manager's main
    /// weapon (`0x00C13920` vtable `+0x58`) and `upgrade` its record's byte `+1`
    /// (`+0x5C(kind)`, `None` without a record): weapon 8 reads `+0x17F4` (entry 48),
    /// a record `+0x1434[upgrade + kind · 6]`, no record 1.0.
    pub fn attack_mult(&self, kind: i32, upgrade: Option<u8>, costume: u32, g010: u32) -> f32 {
        let f = if kind == 8 {
            self.value(Self::ATTACK, 48)
        } else if let Some(b) = upgrade {
            self.value(Self::ATTACK, b as i32 + kind * 6)
        } else {
            1.0
        };
        f * self.costume_mode(costume, g010)
    }

    /// Original: 0x00B8DD50 (second multiplier): `kind` is the slot-2 weapon
    /// (`vtable +0x68`), `upgrade` from `+0x70(kind)`: `+0x19D4[upgrade + kind · 6]`,
    /// 1.0 without a record.
    pub fn attack_mult2(&self, kind: i32, upgrade: Option<u8>, costume: u32, g010: u32) -> f32 {
        let f = match upgrade {
            Some(b) => self.value(Self::SECOND, b as i32 + kind * 6),
            None => 1.0,
        };
        f * self.costume_mode(costume, g010)
    }

    fn load_entry(&mut self, i: usize, id: i32, t: &mut impl ParamTable) {
        let s = t.scale(id);
        self.entries[i].v = [t.v34(id) * s, t.v3c(id) * s, t.v44(id) * s, t.v4c(id) * s];
    }

    /// Original: 0x00B7EF20 (load the attack / damage multiplier tables from the parameter
    /// table `+0x754`; nothing without one)
    pub fn load(&mut self, has_table: bool, t: &mut impl ParamTable) {
        if !has_table {
            return;
        }
        for (g, first) in TABLE_1434_IDS.into_iter().enumerate() {
            for k in 0..6 {
                self.load_entry(Self::ATTACK + g * 6 + k, first + k as i32, t);
            }
        }
        for (off, id) in TABLE_SINGLES {
            // The fifth word of the entry whose floats start at `off - 0x10`.
            let i = ((off - 8 - 0x1434) / 0x14) as usize;
            self.entries[i].single = t.v34(id);
        }
        for (g, first) in TABLE_19D4_IDS.into_iter().enumerate() {
            if first == -1 {
                continue;
            }
            for k in 0..6 {
                self.load_entry(Self::SECOND + g * 6 + k, first + k as i32, t);
            }
        }
        for (k, id) in TABLE_1CA4_IDS.into_iter().enumerate() {
            if id != -1 {
                self.load_entry(Self::DIFFICULTY + k, id, t);
            }
        }
        for (k, id) in TABLE_1DF8_IDS.into_iter().enumerate() {
            if id != -1 {
                self.load_entry(Self::MODE + k, id, t);
            }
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
        let mut w = RaidenWork::default();
        let mut e = E { step: true, flags: vec![0], ..Default::default() };
        w.aerial_light(&mut e);
        assert_eq!(e.log, ["act 0xc"]);
        assert!(!w.inputs.fb78);
    }

    #[test]
    fn aerial_5e_input_phases() {
        // Phase 3: a landed blow (+0x27D0 bit 0) wins over the landing.
        let mut w = RaidenWork { phase: 3, ..Default::default() };
        w.inputs.f27d0 = 1;
        w.aerial_5e(&mut E { step: true, ..Default::default() });
        assert_eq!(w.phase, 6);
        // The landing test → phase 4, no Blade Mode check that frame.
        let mut w = RaidenWork { phase: 3, ..Default::default() };
        let mut e = E { step: true, blade_air: true, ..Default::default() };
        w.aerial_5e(&mut e);
        assert_eq!(w.phase, 4);
        assert!(e.log.is_empty());
        // Phase 5: the walk tail with motion flag 0 and the stick past 300.
        let mut w = RaidenWork { phase: 5, ..Default::default() };
        w.pad.stick_len2 = 100_000.0;
        let mut e = E { flags: vec![0], ..Default::default() };
        w.aerial_5e(&mut e);
        assert_eq!(e.log, ["act 0x2"]);
        assert!(!w.inputs.fb78);
        // Blade Mode from the air in the other phases.
        let mut w = RaidenWork { phase: 1, ..Default::default() };
        let mut e = E { blade_air: true, ..Default::default() };
        w.aerial_5e(&mut e);
        assert_eq!(e.log, ["blade"]);
    }

    #[test]
    fn aerial_strong_bounce() {
        let mut w = RaidenWork { phase: 1, ..Default::default() };
        w.inputs.f27c0 = 1;
        w.aerial_strong(&mut E::default());
        assert_eq!(w.inputs.bounce, 0.3);
    }

    #[test]
    fn stance_grab_in_reach() {
        let mut w = RaidenWork { phase: 3, ..Default::default() };
        w.inputs.pos[0] = 2.0;
        let mut g = GameFlags::default();
        let mut e = E { target: Some(true), msgs: vec![0x35], height: 1.0, ..Default::default() };
        w.stance(&mut g, 0.0, &mut e);
        assert_eq!(e.log, ["grab 0x35"]);
        assert_eq!(g.f060, 0x200_0000);
        // 2.25 reach: 2.5 away is too far.
        w.inputs.pos[0] = 2.5;
        let mut e = E { target: Some(true), msgs: vec![0x35], height: 1.0, ..Default::default() };
        w.stance(&mut g, 0.0, &mut e);
        assert!(e.log.is_empty());
        // Target answering 0x3E reaches 6.25.
        let mut e = E { target: Some(true), msgs: vec![0x3E], height: 1.0, ..Default::default() };
        w.stance(&mut g, 0.0, &mut e);
        assert_eq!(e.log, ["grab 0x3e"]);
    }

    #[test]
    fn view_ray_filter() {
        let mut e = E { ray: Some((5, 1, 2)), owners: vec![(1, 9)], ..Default::default() };
        assert_eq!(view_ray([0.0; 4], [0.0; 4], 9, &mut e), 0);
        let mut e = E { ray: Some((5, 0, 2)), owners: vec![(2, 8)], classes: vec![(8, 0x201A3), (9, 0x201A0)], ..Default::default() };
        assert_eq!(view_ray([0.0; 4], [0.0; 4], 9, &mut e), 0);
        e.classes[0].1 = 0x10000;
        assert_eq!(view_ray([0.0; 4], [0.0; 4], 9, &mut e), 5);
    }

    #[test]
    fn multiplier_rows() {
        let mut w = RaidenWork::default();
        let t = &mut w.inputs.tables.entries;
        t[MultTables::ATTACK + 2 + 6].v[2] = 2.0;
        t[MultTables::DIFFICULTY + 1].v[2] = 3.0;
        t[MultTables::MODE + 3].v[2] = 0.5;
        let mut e = E { kind: 1, entry: Some(2), ..Default::default() };
        assert_eq!(w.attack_mult(7, 1, &mut e), 3.0);
        let mut e = E { kind: 1, entry: None, ..Default::default() };
        assert_eq!(w.attack_mult(7, 1, &mut e), 1.5);
    }

    #[test]
    fn table_load_layout() {
        struct P;
        impl ParamTable for P {
            fn v34(&mut self, id: i32) -> f32 {
                id as f32
            }
            fn v44(&mut self, id: i32) -> f32 {
                id as f32 + 0.5
            }
        }
        let mut t = MultTables::default();
        t.load(true, &mut P);
        assert_eq!(t.value(MultTables::ATTACK, 0), 270.5);
        assert_eq!(t.entries[6].single, 0x11B as f32, "+0x14B4 is entry 6's fifth word");
        assert_eq!(t.value(MultTables::SECOND, 0), 1.0, "group 0 is skipped (constructor 1.0)");
        assert_eq!(t.value(MultTables::SECOND, 12), 0x161 as f32 + 0.5);
        assert_eq!(t.value(MultTables::MODE, 1), 0x188 as f32 + 0.5);
        let mut u = MultTables::default();
        u.load(false, &mut P);
        assert_eq!(u, MultTables::default());
    }

    #[test]
    fn mesh_bits_by_kind() {
        let mut e = E { mesh: Some(0xC00), kind: 3, ..Default::default() };
        weapon_mesh_bits(&mut e);
        assert_eq!(e.mesh, Some(0x400));
        let mut e = E { mesh: Some(0), kind: 0, ..Default::default() };
        weapon_mesh_bits(&mut e);
        assert_eq!(e.mesh, Some(0x200));
    }

    #[test]
    fn duel_chooser_window() {
        assert!(!chooser_window(&DUEL_INPUT_CHOOSER_CFG, false, false, 0));
        assert!(chooser_window(&DUEL_INPUT_CHOOSER_CFG, true, false, 0));
        assert!(chooser_window(&DUEL_INPUT_CHOOSER_CFG, false, true, 1));
        assert!(chooser_window(&FREE_RUN_CHOOSER_CFG, false, false, 0));
    }

    #[test]
    fn walk_tail_run_and_walk() {
        let mut w = RaidenWork::default();
        w.pad.stick_len2 = 900_000.0;
        let mut e = E { flags: vec![0], ..Default::default() };
        w.action_input_c0a9a0(&GameFlags::default(), &mut e);
        assert_eq!(e.log, ["act 0x3"]);
        let mut e = E { flags: vec![0], ..Default::default() };
        w.action_input_c0a9a0(&GameFlags { f090: 0x10, ..Default::default() }, &mut e);
        assert_eq!(e.log, ["act 0x2"]);
    }

    #[test]
    fn c0a340_phase_gates() {
        let mut w = RaidenWork { phase: 3, ..Default::default() };
        let mut e = E { blade_ok: true, ..Default::default() };
        w.action_input_c0a340(&GameFlags::default(), &mut e);
        assert_eq!(e.log, ["blade"]);
        w.phase = 6;
        let mut e = E { blade_ok: true, ..Default::default() };
        w.action_input_c0a340(&GameFlags::default(), &mut e);
        assert!(e.log.is_empty());
    }

    #[test]
    fn free_run_allowed_b8a4c0() {
        assert!(free_run_allowed(0, 0, 0, false, 0));
        assert!(!free_run_allowed(0, 0, 0, false, 1));
        assert!(free_run_allowed(0, 0, 0, true, 1));
        for f in [0x10, 0x0100_0000, 0x4000] {
            assert!(!free_run_allowed(f, 0, 0, true, 0));
        }
        assert!(!free_run_allowed(0, 1, 0, true, 0));
        assert!(!free_run_allowed(0, 0, 1, true, 0));
    }

    #[test]
    fn free_run_ground_presses() {
        // On the ground (`+0x41E0`) neither the light (`0x5B`) nor `0x00B7E410`'s
        // strong press (`0x5E`) is taken; in the air the strong press is.
        let mut w = RaidenWork::default();
        w.pad.masks.strong = 2;
        w.pad.masks.light = 4;
        w.pad.block.pressed = 6;
        w.inputs.f41e0 = 1;
        let mut e = E::default();
        w.free_run_input(&mut e);
        assert!(!e.log.iter().any(|l| l == "act 0x5b" || l == "act 0x5e"));
        w.inputs.f41e0 = 0;
        w.pad.block.pressed = 2;
        assert!(super::super::vitals::jump_pressed(false, 2, 2, false));
    }

    #[test]
    fn free_run_light_and_strong() {
        let mut w = RaidenWork::default();
        w.pad.masks.strong = 2;
        w.pad.block.pressed = 2;
        w.pad.run_held = true;
        let mut e = E::default();
        w.free_run_input(&mut e);
        assert_eq!(e.log, ["act 0x7a"]);
        assert_eq!(w.frame_flags[2], 1);
        let mut w = RaidenWork::default();
        w.pad.counters.light_press = 3;
        let mut e = E::default();
        w.free_run_input(&mut e);
        assert_eq!(e.log, ["act 0x5b"]);
        assert_eq!(w.pad.counters.light_press, 0);
    }

    #[test]
    fn free_run_idle_5080_leaves() {
        // The free-run Idle's `+0x5080` (its requests ran) leaves the free run even
        // with the run allowed; without it the run stays.
        let mut w = RaidenWork::default();
        let mut e = E { free: true, ..Default::default() };
        w.free_run_input(&mut e);
        assert!(!e.log.iter().any(|l| l == "leave"));
        w.inputs.f5080 = 1;
        let mut e = E { free: true, ..Default::default() };
        w.free_run_input(&mut e);
        assert_eq!(e.log.iter().filter(|l| *l == "leave").count(), 1);
    }

    #[test]
    fn duel_motion_cycle() {
        let mut w = RaidenWork::default();
        let g = GameFlags::default();
        let mut e = E::default();
        w.duel(&g, &mut e);
        assert_eq!(e.log, ["mot 0x474", "leave"]);
        w.phase = 0;
        let mut e = E::default();
        w.duel(&g, &mut e);
        assert_eq!(e.log[0], "mot 0x475");
        assert_eq!(w.inputs.duel_count, 0);
        assert_eq!(w.f11a4, 1);
    }

    #[test]
    fn blade_exit_request() {
        let mut w = RaidenWork::default();
        assert!(w.blade_exit_request(false));
        w.inputs.f304 = 1;
        assert!(!w.blade_exit_request(false));
        assert!(w.blade_exit_request(true));
    }

    #[test]
    fn mode_switch() {
        let mut w = RaidenWork::default();
        let mut e = E::default();
        w.mode_switch(2, &mut e);
        assert!(w.inputs.sheathed);
        w.mode_switch(3, &mut e);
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
        let mut w = RaidenWork::default();
        w.inputs.fa40 = 1;
        let mut s = S(vec![]);
        w.accessory(7, &mut s);
        assert_eq!((w.inputs.fa70 >> 8) & 0xFF, 10);
        assert_eq!(w.inputs.faec, 0x2_0000);
        assert_eq!(w.inputs.fae8, 0x55);
        assert!(s.0.contains(&(0x57C, 7)));
    }

    #[test]
    fn item_point_needs_input() {
        struct S;
        impl SpawnEngine for S {
            fn item_point(&mut self) -> Option<f32> {
                Some(1.0)
            }
        }
        let mut w = RaidenWork::default();
        assert!(!w.item_point(&mut S));
        w.pad.counters.interact_press = 4;
        assert!(w.item_point(&mut S));
        assert_eq!(w.pad.counters.interact_press, 0);
    }

    #[test]
    #[ignore]
    fn retail_mult_tables() {
        let vfs = mgrr_vfs::Vfs::open_default().expect("install");
        let bytes = vfs.read("pl/pl0010.dat").unwrap();
        let dat = mgrr_formats::dat::Dat::parse(&bytes).unwrap();
        let t = mgrr_formats::battle_param::BattleParams::parse(dat.get("pl0010_battleParameter.bin").unwrap()).unwrap();
        let mut missing = Vec::new();
        let groups = TABLE_1434_IDS.iter().chain(TABLE_19D4_IDS.iter()).filter(|&&f| f != -1).flat_map(|&f| (0..6).map(move |k| f + k));
        let singles = TABLE_SINGLES.iter().map(|&(_, id)| id);
        let rest = TABLE_1CA4_IDS.iter().chain(TABLE_1DF8_IDS.iter()).copied().filter(|&id| id != -1);
        for id in groups.chain(singles).chain(rest) {
            if t.get(id as u32).is_none() {
                missing.push(id);
            }
        }
        missing.dedup();
        println!("missing ids: {missing:x?}");
        let mut m = MultTables::default();
        m.load(true, &mut BattleParamTable { table: &t, difficulty: 1 });
        println!("attack[0] {} difficulty[0] {} mode {:?}", m.value(MultTables::ATTACK, 0), m.value(MultTables::DIFFICULTY, 0), (0..4).map(|k| m.value(MultTables::MODE, k)).collect::<Vec<_>>());
        let e = crate::player::energy::EnergyParams::from_table(&t, 1);
        assert_eq!(m.value(MultTables::ATTACK, 0), e.weapon_gain);
        assert_eq!(m.value(MultTables::DIFFICULTY, 0), e.costume_gain);
    }
}
