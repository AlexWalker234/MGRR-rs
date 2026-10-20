//! Raiden's exe pad work (`Pl0000 +0xCF8..`, the press counters `+0x2568..+0x25C0`) and
//! the per-frame helpers next to the pad update (`0x00B93700`..`0x00B954D0`).
//!
//! The controller owns one [`RaidenWork`] (`Controller::work`) and runs
//! [`RaidenWork::frame_clears`] and [`RaidenPad::update`] at the start of every tick
//! (`controller/tick.rs`); the hit path calls [`RaidenWork::take_damage`] and the action
//! inputs' tail calls [`RaidenWork::jump_input`]. Engine calls the controller cannot
//! answer yet go through [`PadEngine`] (defaults answer "nothing").

use crate::player::controller::wrap_angle;

/// The `DAT_01BEAxxx` game-flag words these functions read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameFlags {
    /// `DAT_01BEA060`.
    pub f060: u32,
    /// `DAT_01BEA064`.
    pub f064: u32,
    /// `DAT_01BEA070`.
    pub f070: u32,
    /// `DAT_01BEA090`.
    pub f090: u32,
    /// `DAT_01BEA094`.
    pub f094: u32,
}

/// The 12-word pad block `+0xCF8..+0xD28` (a copy of `DAT_01B7B910` / `DAT_01B7B940`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PadBlock {
    /// `+0xCF8`.
    pub held: u32,
    /// `+0xCFC`.
    pub pressed: u32,
    /// `+0xD00` (not read by these functions).
    pub fd00: u32,
    /// `+0xD04`.
    pub released: u32,
    /// `+0xD08` / `+0xD0C` left stick, `+0xD10` / `+0xD14` right stick (pad units).
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,
    /// `+0xD18..+0xD24`.
    pub tail: [u32; 4],
}

/// The button mask words `+0xE08..+0xE68` (key config), in the pad's bit layout
/// (`input::pad`: the port's bits are the exe's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadMasks {
    /// `+0xE08`: lock-on (RB).
    pub lock_on: u32,
    /// `+0xE14` (RT): pressed with the stick at rest it holds the jump off 15 frames.
    pub e14: u32,
    /// `+0xE18` (A).
    pub jump: u32,
    /// `+0xE1C` (0).
    pub e1c: u32,
    /// `+0xE20` (X).
    pub light: u32,
    /// `+0xE24` (Y).
    pub strong: u32,
    /// `+0xE28` (X): the parry / dodge press.
    pub e28: u32,
    pub e2c: u32,
    /// `+0xE30` (B): the side request.
    pub e30: u32,
    /// `+0xE34` (B).
    pub e34: u32,
    /// `+0xE38` (B: Zandatsu / grab / interact).
    pub interact: u32,
    /// `+0xE3C` (LB: sub-weapon stance).
    pub sub_weapon: u32,
    pub e40: u32,
    pub e44: u32,
    /// `+0xE48` (RT).
    pub run: u32,
    pub e4c: u32,
    /// `+0xE50` (LT).
    pub blade: u32,
    pub e54: u32,
    pub e58: u32,
    /// `+0xE5C` (B) / `+0xE60` (Y): the `+0xE74` pair.
    pub e5c: u32,
    pub e60: u32,
    /// `+0xE64` (A) / `+0xE68` (X): the `+0xE70` pair.
    pub e64: u32,
    pub e68: u32,
}

impl PadMasks {
    /// The masks of pad layout `layout` (`DAT_01B77E30`): layouts 2 / 3 swap the
    /// shoulder buttons (LB / RB, LT / RT).
    /// Original: 0x00B79E20 (Pl0000 key config: the mask words `+0xE08..+0xE68`)
    pub fn layout(layout: u32) -> Self {
        use crate::input::pad;
        let swap = layout == 2 || layout == 3;
        let (lb, rb, lt, rt) = if swap { (pad::LT, pad::RT, pad::LB, pad::RB) } else { (pad::LB, pad::RB, pad::LT, pad::RT) };
        PadMasks {
            lock_on: rb,
            e14: rt,
            jump: pad::A,
            e1c: 0,
            light: pad::X,
            strong: pad::Y,
            e28: pad::X,
            e2c: rt,
            e30: pad::B,
            e34: pad::B,
            interact: pad::B,
            sub_weapon: lb,
            e40: rt,
            e44: pad::B,
            run: rt,
            e4c: rt,
            blade: lt,
            e54: lt,
            e58: pad::DPAD_DOWN,
            e5c: pad::B,
            e60: pad::Y,
            e64: pad::A,
            e68: pad::X,
        }
    }
}

impl Default for PadMasks {
    /// Layout 0.
    fn default() -> Self {
        Self::layout(0)
    }
}

/// The frame counters `0x00B93790` runs down by one while non-zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PadCounters {
    /// `+0x25B4`: while set the jump press is dropped (`0x00B94500`).
    pub jump_hold_off: i32,
    pub f25bc: i32,
    /// `+0x25B8`: also drops the jump press.
    pub f25b8: i32,
    /// `+0x25B0`: the `+0xE14` press.
    pub e14_press: i32,
    /// `+0x2568`: the light press (10 frames).
    pub light_press: i32,
    /// `+0x256C`: the strong press (10 frames).
    pub strong_press: i32,
    /// `+0x2570`: the dodge request (10 frames, yaw in `dodge_yaw`).
    pub dodge: i32,
    /// `+0x2580`: the `+0xE30` request (10 frames, yaw in `side_yaw`).
    pub side: i32,
    pub f2598: i32,
    pub f2574: i32,
    pub f2584: i32,
    /// `+0x2578`: the `+0xE28` press (8 frames).
    pub e28_press: i32,
    pub f2588: i32,
    /// `+0x25A4`: the `+0xE34` press.
    pub e34_press: i32,
    /// `+0x25AC`: the sub-weapon press.
    pub sub_weapon_press: i32,
    /// `+0xE70`: `+0xE64` and `+0xE68` pressed together (12 frames).
    pub e64_e68_combo: i32,
    /// `+0x2590`.
    pub e68_press: i32,
    /// `+0x2594`.
    pub e64_press: i32,
    /// `+0xE74`: `+0xE5C` and `+0xE60` pressed together (12 frames).
    pub e5c_e60_combo: i32,
    /// `+0xE78`.
    pub e60_press: i32,
    /// `+0xE7C`.
    pub e5c_press: i32,
    /// `+0x25A8`: the interact press (item points, `0x00B7C5B0`).
    pub interact_press: i32,
}

impl PadCounters {
    /// The counters in the exe's decrement order.
    fn all_mut(&mut self) -> [&mut i32; 22] {
        [
            &mut self.jump_hold_off,
            &mut self.f25bc,
            &mut self.f25b8,
            &mut self.e14_press,
            &mut self.light_press,
            &mut self.strong_press,
            &mut self.dodge,
            &mut self.side,
            &mut self.f2598,
            &mut self.f2574,
            &mut self.f2584,
            &mut self.e28_press,
            &mut self.f2588,
            &mut self.e34_press,
            &mut self.sub_weapon_press,
            &mut self.e64_e68_combo,
            &mut self.e68_press,
            &mut self.e64_press,
            &mut self.e5c_e60_combo,
            &mut self.e60_press,
            &mut self.e5c_press,
            &mut self.interact_press,
        ]
    }
}

/// Stick length squared of the walk threshold (300 squared).
pub const WALK_LEN2: f32 = 90_000.0;
/// The per-tick step (1/60).
pub const TICK: f32 = 0.016_666_668;

/// Raiden's pad work.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RaidenPad {
    pub block: PadBlock,
    pub masks: PadMasks,
    pub counters: PadCounters,
    /// `+0x2564`: the pad source (0 / 1; anything else keeps the block).
    pub source: i32,
    /// `+0x3BD4..+0x3BE0`: the previous frame's sticks (lx, ly, rx, ry).
    pub prev_sticks: [f32; 4],
    /// `+0xD28`.
    pub stick_len2: f32,
    /// `+0xD2C`: `atan2(-lx, -ly)`.
    pub stick_angle: f32,
    /// `+0xD30`: the stick's world yaw (Raiden's yaw without a push).
    pub stick_yaw: f32,
    /// `+0xD34`.
    pub cam_heading: f32,
    /// `+0x37E8`: frames the stick yaw is held.
    pub stick_hold: i32,
    /// `+0x3BCC`: the Blade Mode button is ignored until Blade Mode ends.
    pub blade_latch: bool,
    /// `+0xE0C` / `+0xE10`.
    pub lock_on: bool,
    pub lock_on_pressed: bool,
    /// `+0xE80` / `+0xE84`: how long strong / light are held (`+0x910` units).
    pub strong_hold: f32,
    pub light_hold: f32,
    /// `+0x40CC`: run held with the stick past 300.
    pub run_held: bool,
    /// `+0x53E8` / `+0x53EC`.
    pub ar_toggle: bool,
    pub ar_prev: bool,
    /// `+0x257C`: frames the stick is past 300.
    pub stick_frames: i32,
    pub f2608: u32,
    /// `+0x1070` / `+0x104C`.
    pub dodge_yaw: f32,
    pub f104c: u32,
    /// `+0x258C`.
    pub side_yaw: f32,
    /// `+0x25C0` (15 every frame).
    pub e14_reload: i32,
    /// `+0x2BB8` / `+0x2BD8`: clear the light press (see [`RaidenPad::update`]).
    pub f2bb8: u32,
    /// `+0x2BD8`: while >= 0 the light press `+0x2568` is dropped. Only `0x00BC4200`
    /// writes it (-1.0 under `DAT_01BEA060 & 0x2000000`, else -`+0x910` while >= 0), so
    /// it is 0 (inferred: the zeroed object) until the first deflect update, then < 0.
    pub f2bd8: f32,
}

/// Engine calls of the pad / damage / sub-weapon functions.
pub trait PadEngine {
    /// `DAT_01B7B910` (source 0) / `DAT_01B7B940` (source 1).
    fn pad_source(&mut self, _src: i32) -> PadBlock {
        PadBlock::default()
    }
    /// `vtable +0x32C`.
    fn blade_mode(&mut self) -> bool {
        false
    }
    fn b7a260(&mut self) {}
    /// The camera heading (`+0xD34`).
    fn camera_heading(&mut self) -> f32 {
        0.0
    }
    /// The stick's world yaw from its angle.
    fn stick_world_yaw(&mut self, angle: f32) -> f32 {
        angle
    }
    /// `0x00B84E50` (the stick commands).
    fn b84e50(&mut self) {}
    /// `0x00A8CAB0` / the sub action.
    fn action(&mut self) -> u32 {
        0
    }
    fn sub_action(&mut self) -> u32 {
        0
    }
    /// `0x00A8C760(bit)`.
    fn motion_flag(&mut self, _bit: u32) -> bool {
        false
    }
    fn vt354(&mut self) -> bool {
        false
    }
    fn vt1fc(&mut self) -> bool {
        false
    }
    fn key_416910(&mut self, _n: u32) -> bool {
        false
    }
    fn key_416d50(&mut self, _n: u32) -> bool {
        false
    }
    fn c9c5600(&mut self) -> bool {
        false
    }
    fn a1d280(&mut self, _n: u32) -> bool {
        false
    }
    fn b85d20(&mut self) {}
    fn step(&mut self, _dt: f32) {}
    /// `0x00B8CD60`.
    fn parry(&mut self) -> bool {
        false
    }
    /// `0x00A8CAF0(id, 0, 0, 0)`.
    fn set_action(&mut self, _id: u32) {}
    fn phase_is(&mut self, _name: &str) -> bool {
        false
    }
    /// `vtable +0x3EC`.
    fn free_run_allowed(&mut self) -> bool {
        false
    }
    /// `0x00B8A510`.
    fn start_free_run(&mut self) {}
    fn d82980(&mut self, _n: u32) -> bool {
        false
    }
    fn c1b9a0_2c(&mut self) {}
    /// `vtable +0x3B4`: the damage rate.
    fn damage_rate(&mut self) -> f32 {
        1.0
    }
    /// `0x00B87840(dmg)`.
    fn apply_damage(&mut self, _dmg: i32) {}
    /// `+0x870` after the damage.
    fn hp(&mut self) -> i32 {
        1
    }
    fn c13920_78(&mut self) -> i32 {
        0
    }
    fn object_23a6f56d_34(&mut self) -> Option<bool> {
        None
    }
    fn vt3e0(&mut self, _id: u32, _arg: u32) {}
    fn c209f0_14(&mut self, _n: u32) {}
    /// `0x00B877B0(n, 0)`: restore life.
    fn b877b0(&mut self, _n: i32) {}
    fn obj_valid(&mut self, _obj: u32) -> bool {
        false
    }
    fn obj_280(&mut self, _obj: u32) -> u32 {
        0
    }
    fn set_obj_280(&mut self, _obj: u32, _v: u32) {}
    fn b87970(&mut self) {}
    fn aa36f0(&mut self) {}
    fn subwep_id(&mut self, _n: u32) -> u32 {
        0
    }
    fn model(&mut self, _name: &str, _id: u32) -> u32 {
        0
    }
    fn b8aae0(&mut self) {}
    fn b887d0(&mut self) {}
    fn detach(&mut self, _slot: u32) {}
    fn attach(&mut self, _slot: u32, _a: u32, _model: u32, _bone: u32, _e: u32) {}
    fn a7c960(&mut self) {}
    fn attached_object(&mut self) -> bool {
        false
    }
    fn attached_init(&mut self) {}
    fn handle(&mut self) -> u32 {
        0
    }
    fn c9dbcf0(&mut self) {}
    fn hit_marker(&mut self, _handle: u32) {}
    fn vt1ac(&mut self) {}
    fn hit_effect(&mut self, _flags: u32) {}
    fn b8a740(&mut self) {}
    fn b8a670(&mut self) {}
    fn attached_cast(&mut self) -> bool {
        false
    }
    fn b88480(&mut self) -> bool {
        false
    }
    /// One of the mesh passes `0x00C11AC0` / `0x00C11BE0` / `0x00C11FD0`.
    fn mesh_pass(&mut self, _which: u32) {}
    fn a94480(&mut self) -> u32 {
        0
    }
    fn part_720(&mut self) -> Option<(f32, f32)> {
        None
    }
}

impl RaidenPad {
    fn press(&self, mask: u32) -> bool {
        self.block.pressed & mask != 0
    }
    fn hold(&self, mask: u32) -> bool {
        self.block.held & mask != 0
    }

    /// The jump press of this frame (`+0xCFC & +0xE18`).
    pub fn jump_pressed(&self) -> bool {
        self.press(self.masks.jump)
    }

    fn clear_block(&mut self) {
        self.block = PadBlock::default();
    }

    fn mask_buttons(&mut self, m: u32) {
        self.block.held &= m;
        self.block.pressed &= m;
        self.block.released &= m;
    }

    /// `yaw` is Raiden's `+0x94`, `dt` the `+0x910` step.
    /// Original: 0x00B93790 (Pl0000 vtable slot 240: the pad update)
    pub fn update(&mut self, g: &GameFlags, yaw: f32, dt: f32, e: &mut impl PadEngine) {
        if g.f070 & 0x20_0000 != 0 {
            self.clear_block();
        } else {
            if self.source == 0 || self.source == 1 {
                self.block = e.pad_source(self.source);
            }
            let b = &self.block;
            self.prev_sticks = [b.lx, b.ly, b.rx, b.ry];
        }
        if g.f070 & 0x20_0000 != 0 || g.f060 & 0x4800_0000 != 0 {
            self.clear_block();
        }
        if g.f070 & 0x10_0000 != 0 {
            self.block.lx = 0.0;
            self.block.ly = 0.0;
            self.mask_buttons(!0x10);
        }
        if g.f070 & 0x2_0000 != 0 {
            self.block.rx = 0.0;
            self.block.ry = 0.0;
            self.prev_sticks[0] = 0.0;
            self.prev_sticks[1] = 0.0;
        }
        if g.f070 & 0x8_0000 != 0 {
            self.prev_sticks[2] = 0.0;
            self.prev_sticks[3] = 0.0;
            self.mask_buttons(0xFFFF_FF1F);
        }
        if g.f094 & 0x2_0000 != 0 {
            self.block.lx = 0.0;
            self.block.ly = 0.0;
            self.block.held = 0;
            self.block.pressed = 0;
            self.block.released = 0;
            self.prev_sticks[2] = 0.0;
            self.prev_sticks[3] = 0.0;
        }
        if g.f094 & 2 != 0 {
            self.mask_buttons(!self.masks.strong & !self.masks.light);
        }
        if self.blade_latch {
            self.prev_sticks[2] = 0.0;
            self.prev_sticks[3] = 0.0;
            self.mask_buttons(!self.masks.blade);
        }
        if !e.blade_mode() {
            self.blade_latch = false;
        }
        e.b7a260();
        self.cam_heading = e.camera_heading();
        let (lx, ly) = (self.block.lx, self.block.ly);
        self.stick_len2 = ly * ly + lx * lx;
        if self.stick_hold < 1 {
            self.stick_yaw = yaw;
            if 0.0 < self.stick_len2 {
                self.stick_angle = (-lx).atan2(-ly);
                self.stick_yaw = e.stick_world_yaw(self.stick_angle);
            }
        } else if self.stick_len2 <= 0.0 {
            self.stick_hold = 0;
        } else {
            self.stick_angle = (-lx).atan2(-ly);
        }
        if -1 < self.stick_hold {
            self.stick_hold -= 1;
        }
        e.b84e50();
        for c in self.counters.all_mut() {
            if *c != 0 {
                *c -= 1;
            }
        }
        // Light / strong presses: 10 frames (14 in action 0x4E with motion flag 2).
        for strong in [false, true] {
            let mask = if strong { self.masks.strong } else { self.masks.light };
            if self.press(mask) {
                let n = if e.action() == 0x4E && e.motion_flag(2) { 0xE } else { 10 };
                if strong {
                    self.counters.strong_press = n;
                } else {
                    self.counters.light_press = n;
                }
            }
        }
        if self.press(self.masks.e60) {
            self.counters.e60_press = 0xF;
        }
        if self.press(self.masks.e68) {
            self.counters.e68_press = 0xF;
        }
        self.strong_hold = if self.hold(self.masks.strong) { dt + self.strong_hold } else { 0.0 };
        self.light_hold = if self.hold(self.masks.light) { dt + self.light_hold } else { 0.0 };
        // AR toggle (`+0x53E8`).
        self.ar_toggle = false;
        if g.f060 & 0x6800_0000 == 0 && !e.vt354() && !e.vt1fc() && !e.key_416910(6) {
            if self.ar_prev && self.block.pressed & 8 != 0 {
                self.ar_toggle = !self.ar_toggle;
            }
            if e.key_416d50(0x19) && !self.ar_prev {
                self.ar_toggle = !self.ar_toggle;
            }
        }
        self.ar_prev = false;
        if self.press(self.masks.e5c) {
            self.counters.e5c_press = 0xF;
        }
        let f2608 = self.f2608;
        if self.stick_len2 <= WALK_LEN2 {
            self.stick_frames = 0;
        } else {
            self.stick_frames += 1;
        }
        let any_attack = e.c9c5600() && (self.press(self.masks.light) || self.press(self.masks.strong));
        if self.press(self.masks.e28) && self.counters.f2574 == 0 && !self.hold(self.masks.jump) {
            self.counters.e28_press = 8;
            if self.stick_frames != 0 && self.stick_frames < 0xF {
                self.dodge();
            }
        }
        let n = self.stick_frames;
        if any_attack || (self.counters.e28_press != 0 && n != 0 && n < 0xF && f2608 != 0) {
            self.dodge();
        }
        if self.press(self.masks.e30) && self.counters.f2584 == 0 {
            self.side();
        }
        if self.counters.f2588 != 0 && WALK_LEN2 < self.stick_len2 && f2608 != 0 {
            self.side();
        }
        if self.press(self.masks.interact) {
            self.counters.interact_press = 10;
        }
        if self.press(self.masks.e34) {
            self.counters.e34_press = 10;
        }
        if self.press(self.masks.sub_weapon) {
            self.counters.sub_weapon_press = 10;
        }
        // FLDZ / FCOMP / TEST AH,0x41 / JP: cleared when +0x2BD8 >= 0 (not when NaN).
        if self.f2bb8 != 0 || self.f2bd8 >= 0.0 {
            self.counters.light_press = 0;
        }
        if self.press(self.masks.e64) {
            self.counters.e64_press = 0xF;
        }
        self.run_held = self.hold(self.masks.run) && self.stick_len2 > WALK_LEN2;
        self.lock_on_pressed = false;
        if g.f094 & 0x400 == 0 && self.press(self.masks.lock_on) {
            self.lock_on_pressed = true;
            self.lock_on = !self.lock_on;
        }
        if !self.hold(self.masks.e64) {
            self.counters.e64_press = 0;
        }
        if !self.hold(self.masks.e68) {
            self.counters.e68_press = 0;
        }
        let c = &mut self.counters;
        if (0 < c.e68_press && 0 < c.e64_press) || e.a1d280(0x15) {
            c.e64_press = 0;
            c.e68_press = 0;
            c.e64_e68_combo = 0xC;
        }
        if !self.hold(self.masks.e5c) {
            self.counters.e5c_press = 0;
        }
        if !self.hold(self.masks.e60) {
            self.counters.e60_press = 0;
        }
        let c = &mut self.counters;
        if (0 < c.e60_press && 0 < c.e5c_press) || e.a1d280(0x14) {
            c.e5c_press = 0;
            c.e60_press = 0;
            c.e5c_e60_combo = 0xC;
        }
        if self.press(self.masks.e14) {
            self.counters.e14_press = 10;
        }
        if self.counters.e14_press != 0 && self.stick_len2 <= WALK_LEN2 {
            self.counters.jump_hold_off = self.e14_reload;
            self.counters.f25bc = 0;
            self.counters.e14_press = 0;
        }
        self.e14_reload = 0xF;
        if self.counters.jump_hold_off != 0 && WALK_LEN2 < self.stick_len2 {
            self.counters.jump_hold_off = 0;
        }
    }

    /// The `+0x2BD8` part of the deflect update (`vtable +0x3D0`, every frame from the
    /// object update `0x00BF2740`, after the pad update; the rest is `controller` work).
    /// Original: 0x00BC4200 (timer +0x2BD8 only)
    pub fn deflect_timer(&mut self, g: &GameFlags, dt: f32) {
        if g.f060 & 0x200_0000 != 0 {
            self.f2bd8 = -1.0;
        } else if 0.0 <= self.f2bd8 {
            self.f2bd8 -= dt;
        }
    }

    fn dodge(&mut self) {
        self.counters.dodge = 10;
        self.dodge_yaw = self.stick_yaw;
        self.counters.f2574 = 0;
        self.f104c = 0;
        self.counters.e28_press = 0;
    }

    fn side(&mut self) {
        self.counters.side = 10;
        self.side_yaw = self.stick_yaw;
        self.counters.f2584 = 0;
        self.counters.f2588 = 0;
    }
}

/// What [`RaidenWork::jump_input`] decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JumpInput {
    None,
    /// `0x00B8A510`: back into the free run.
    FreeRun,
    /// Action 4.
    Jump,
}

/// The `Pl0000` words of the pad-side functions that are not pad work.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RaidenWork {
    pub pad: RaidenPad,
    /// The action inputs' words (`raiden_action_work`).
    pub inputs: super::raiden_action_work::InputWork,
    /// `+0x8A8` (0.01 every frame).
    pub f8a8: f32,
    /// `+0x2658..+0x2668`, cleared every frame. `+0x265C` is the walk flag
    /// (`Controller::walk_flag`), `+0x2660` the free-run input ran (`0x00C07A90`).
    pub frame_flags: [u32; 5],
    /// `+0x2380` / `+0x2384` and `+0x2388` / `+0x238C`: a flag with its timer (the flag
    /// is cleared once the timer is out).
    pub f2380: u32,
    pub f2384: f32,
    pub f2388: u32,
    pub f238c: f32,
    /// `+0x261C`: jumps started.
    pub jumps: i32,
    /// `+0x2C5C`: the jump's forced-rise timer (`Controller::jump_force` runs it).
    pub jump_force: f32,
    /// `+0x31A8`: frames after a hit (180).
    pub hit_cooldown: f32,
    /// `+0xB8C`: set when a forced hit restores life in the `DAT_01BEA094 & 8` mode.
    pub fb8c: bool,
    /// `+0x118C` sound object, `+0x3184`, `+0x1404`.
    pub sound_obj: u32,
    pub f3184: u32,
    pub f1404: u32,
    /// `+0x4F0` own handle, `+0x1420` / `+0x1424` / `+0x1428` sub-weapon bones, `+0x26DC`.
    pub handle: u32,
    pub f1420: u32,
    pub sub_bone: u32,
    pub f1428: u32,
    pub f26dc: f32,
    /// `+0x11A4`, `+0x618` (the action).
    pub f11a4: u32,
    pub action_618: u32,
    /// `+0x13F4` part `0x720`'s direction, `+0x13F8` its first-frame latch, `+0x1400`.
    pub part_dir: u32,
    pub part_ready: bool,
    pub f1400: u32,
    /// `+0x61C` phase, `+0x2694` / `+0x2698` (the get-up turn).
    pub phase: u32,
    pub f2694: u32,
    pub f2698: f32,
}

/// The hit record fields `0x00B94DA0` reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HitRecord {
    /// `+0x84` (i16): part index, -1 = none.
    pub part: i16,
    /// `+0x8C` flags.
    pub flags_8c: u32,
}

/// Damage after a hit (`+0x31A8`).
pub const HIT_COOLDOWN: f32 = 180.0;

impl RaidenWork {
    /// `dt` is `+0x910`.
    /// Original: 0x00B93700 (per-frame clears, before the state update)
    pub fn frame_clears(&mut self, dt: f32, e: &mut impl PadEngine) {
        self.f8a8 = 0.01;
        self.frame_flags = [0; 5];
        if self.f2384 <= 0.0 {
            self.f2380 = 0;
        } else {
            self.f2384 -= dt;
        }
        if 0.0 < self.f238c {
            self.f238c -= dt;
        } else {
            self.f2388 = 0;
        }
        e.b85d20();
    }

    /// Original: 0x00B94140 (inputs of actions 0xC9 / 0xCA: lying, get up)
    pub fn getup_input(&mut self, yaw: &mut f32, e: &mut impl PadEngine) {
        e.step(TICK);
        if self.phase == 0 || e.parry() || e.sub_action() != 1 {
            return;
        }
        let m = self.pad.masks.run | self.pad.masks.jump;
        if e.motion_flag(0) && self.pad.block.pressed & m != 0 {
            e.set_action(0xCC);
        }
        if e.motion_flag(0xB) && self.f2694 != 0 {
            e.set_action(0xCF);
            *yaw = wrap_angle(self.f2698 + std::f32::consts::PI);
        }
    }

    /// `jump` / `free_run` are the first two arguments; the third is pushed by the
    /// callers but never read (`RET 0xC`).
    /// Original: 0x00B94500 (the jump input)
    pub fn jump_input(&mut self, g: &GameFlags, jump: bool, free_run: bool, e: &mut impl PadEngine) -> JumpInput {
        let mut press = self.pad.press(self.pad.masks.jump);
        let c = &self.pad.counters;
        if c.jump_hold_off != 0 || c.f25b8 != 0 {
            press = false;
        }
        if g.f090 & 0x10 != 0 {
            return JumpInput::None;
        }
        if g.f090 & 0x400 != 0 {
            press = false;
        }
        if e.phase_is("breakdown_1") || e.phase_is("breakdown_2") {
            return JumpInput::None;
        }
        if free_run && self.pad.hold(self.pad.masks.run) && e.free_run_allowed() && self.pad.stick_len2 > WALK_LEN2 {
            let c = &mut self.pad.counters;
            c.jump_hold_off = 0;
            c.f25bc = 0;
            e.start_free_run();
            return JumpInput::FreeRun;
        }
        let c = &mut self.pad.counters;
        if press && jump {
            if e.d82980(0x1D) {
                return JumpInput::None;
            }
            self.jumps += 1;
            self.jump_force = -1.0;
            c.jump_hold_off = 0;
            c.f25bc = 0;
            e.set_action(4);
            return JumpInput::Jump;
        }
        c.jump_hold_off = 0;
        c.f25bc = 0;
        c.f25b8 = 0;
        JumpInput::None
    }

    /// Original: 0x00B94640 (take damage; the death event 199 is skipped in phase `P720_QTE`)
    pub fn take_damage(&mut self, g: &GameFlags, mut dmg: i32, forced: bool, e: &mut impl PadEngine) {
        e.c1b9a0_2c();
        if 0 < dmg {
            // `0x00FDBC60` is `_ftol` (truncation).
            dmg = ((e.damage_rate() * dmg as f32) as i32).max(1);
        }
        e.apply_damage(dmg);
        self.hit_cooldown = HIT_COOLDOWN;
        let forced = g.f090 & 0x100 != 0 || forced;
        if g.f094 & 8 == 0 && !forced {
            if e.hp() < 1 && e.c13920_78() == 1 && matches!(e.object_23a6f56d_34(), Some(true)) && !e.phase_is("P720_QTE") {
                e.vt3e0(199, 0);
                e.c209f0_14(0xF);
            }
        } else if e.hp() < 1 {
            let n = 1 - e.hp();
            e.b877b0(n);
            if g.f094 & 8 != 0 {
                self.fb8c = true;
            }
        }
    }

    /// Original: 0x00B94790 (sound object `+0x118C` bits, then `0x00B87970` / `0x00AA36F0`)
    pub fn sound_bits(&mut self, e: &mut impl PadEngine) {
        let obj = self.sound_obj;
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
        if self.f3184 == 1 && obj != 0 && e.obj_valid(obj) {
            let v = e.obj_280(obj) & !1;
            e.set_obj_280(obj, v);
        }
        if self.f1404 != 0 {
            e.b87970();
        }
        e.aa36f0();
    }

    /// Original: 0x00B948D0 (sub weapon 1 model)
    pub fn sub_weapon1(&mut self, e: &mut impl PadEngine) {
        let id = e.subwep_id(1);
        let m = e.model("Pl0010_SUBWEP1", id);
        e.b8aae0();
        if m != 0 {
            e.attach(5, self.handle, m, self.sub_bone, u32::MAX);
            e.a7c960();
        }
        if e.attached_object() {
            e.attached_init();
        }
    }

    /// Original: 0x00B949B0 (sub weapon 2 model)
    pub fn sub_weapon2(&mut self, e: &mut impl PadEngine) {
        let id = e.subwep_id(2);
        e.detach(6);
        let m = e.model("Pl0010_SUBWEP2", id);
        if m != 0 {
            e.attach(6, self.handle, m, 0x701, 0);
            e.a7c960();
        }
        e.b887d0();
        if e.attached_object() {
            e.attached_init();
        }
        self.f26dc = -1.0;
        self.sub_bone = 0x701;
        self.f1420 = 0x701;
        self.f1428 = 0;
    }

    /// Original: 0x00B94DA0 (Pl0000 vtable `+0x19C`: hit received)
    pub fn hit_received(&self, rec: &HitRecord, flags: u32, e: &mut impl PadEngine) {
        let h = e.handle();
        e.c9dbcf0();
        let marker = !(self.f11a4 != 0 && rec.flags_8c & 0x1000_0000 != 0) && self.action_618 != 0x60;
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

    /// Original: 0x00B954D0 (object update of part `0x720`: sub-weapon pose by direction)
    pub fn part_update(&mut self, e: &mut impl PadEngine) {
        e.b8a740();
        if self.f1400 == 2 {
            if e.attached_object() && e.attached_cast() && e.b88480() {
                e.mesh_pass(0xC11FD0);
            }
            e.b8a670();
            return;
        }
        if !self.part_ready {
            self.part_ready = true;
            return;
        }
        let h = e.handle();
        let a = e.a94480();
        if h == 0 {
            return;
        }
        let Some((x, y)) = e.part_720() else { return };
        let old = self.part_dir;
        let d = part_dir(old, x, y);
        if old == d {
            return;
        }
        if (old == 0 && e.attached_object()) || old != 0 {
            e.detach(4);
        }
        self.part_dir = d;
        let me = self.handle;
        match d {
            0 => {
                if e.attached_object() {
                    e.attach(4, a, h, 0x700, 0);
                }
            }
            1 => e.attach(4, me, h, 0x700, 0),
            2 => e.attach(4, me, h, 0x701, 0),
            3 => e.attach(4, me, h, 0x702, 0),
            _ => e.attach(4, me, h, 0x703, 0),
        }
        if e.b88480() {
            if d == 0 {
                e.mesh_pass(0xC11AC0);
            } else if (1..=4).contains(&d) {
                e.mesh_pass(0xC11BE0);
            }
        }
    }
}

/// Direction of part `0x720`'s offset; later tests override earlier ones (strict bounds).
/// Original: 0x00B954D0 (the direction tests)
pub fn part_dir(prev: u32, x: f32, y: f32) -> u32 {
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
        src: PadBlock,
        attached: bool,
        part: Option<(f32, f32)>,
        hp: i32,
    }
    impl PadEngine for E {
        fn pad_source(&mut self, _s: i32) -> PadBlock {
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
        fn damage_rate(&mut self) -> f32 {
            0.5
        }
        fn apply_damage(&mut self, d: i32) {
            self.hp -= d;
        }
        fn hp(&mut self) -> i32 {
            self.hp
        }
        fn b877b0(&mut self, n: i32) {
            self.hp += n;
        }
    }

    #[test]
    fn frame_clears_tick_timers() {
        let mut w = RaidenWork { f2384: 1.0, f2388: 9, frame_flags: [3; 5], ..Default::default() };
        w.frame_clears(0.5, &mut E::default());
        assert_eq!(w.f2384, 0.5);
        assert_eq!(w.f2388, 0);
        assert_eq!(w.frame_flags, [0; 5]);
        assert_eq!(w.f8a8, 0.01);
    }

    #[test]
    fn pad_update_copies_and_presses() {
        let mut p = RaidenPad::default();
        p.masks.light = 0x40;
        p.masks.lock_on = 0x200;
        let mut e = E::default();
        e.src.pressed = 0x240; // light + lock-on
        e.src.lx = 300.0;
        e.src.ly = 400.0;
        p.update(&GameFlags::default(), 0.0, 1.0, &mut e);
        assert_eq!(p.counters.light_press, 0, "+0x2BD8 = 0.0 clears the light press");
        assert_eq!(p.stick_len2, 250_000.0);
        assert!(p.lock_on && p.lock_on_pressed);
        assert_eq!(p.stick_frames, 1);
        assert_eq!(p.prev_sticks[0], 300.0);
        assert_eq!(p.e14_reload, 0xF);
    }

    #[test]
    fn pad_update_light_press_kept_when_2bd8_negative() {
        let mut p = RaidenPad { f2bd8: -1.0, ..Default::default() };
        p.masks.light = 0x40;
        p.counters.light_press = 3;
        let mut e = E::default();
        e.src.pressed = 0x40;
        p.update(&GameFlags::default(), 0.0, 1.0, &mut e);
        assert_eq!(p.counters.light_press, 10);
    }

    #[test]
    fn pad_update_counters_and_global_clear() {
        let mut p = RaidenPad::default();
        p.counters.interact_press = 3;
        p.counters.e64_e68_combo = 1;
        let mut e = E::default();
        e.src.pressed = 0xFFFF;
        p.update(&GameFlags { f070: 0x20_0000, ..Default::default() }, 0.0, 1.0, &mut e);
        assert_eq!(p.block.pressed, 0);
        assert_eq!(p.counters.interact_press, 2);
        assert_eq!(p.counters.e64_e68_combo, 0);
    }

    #[test]
    fn jump_input_paths() {
        let mut w = RaidenWork::default();
        w.pad.masks.jump = 1;
        w.pad.block.pressed = 1;
        let mut e = E::default();
        assert_eq!(w.jump_input(&GameFlags::default(), true, false, &mut e), JumpInput::Jump);
        assert_eq!(e.log, ["act 0x4"]);
        assert_eq!(w.jumps, 1);
        assert_eq!(w.jump_force, -1.0);
        // A pending +0x25B8 drops the press and clears the buffers.
        w.pad.counters.f25b8 = 2;
        assert_eq!(w.jump_input(&GameFlags::default(), true, false, &mut e), JumpInput::None);
        assert_eq!(w.pad.counters.f25b8, 0);
        // Free run first.
        w.pad.masks.run = 2;
        w.pad.block.held = 2;
        w.pad.stick_len2 = 100_000.0;
        e.free = true;
        assert_eq!(w.jump_input(&GameFlags::default(), true, true, &mut e), JumpInput::FreeRun);
        assert_eq!(e.log.last().unwrap(), "free");
        // Global bit 0x10 blocks everything.
        assert_eq!(w.jump_input(&GameFlags { f090: 0x10, ..Default::default() }, true, true, &mut e), JumpInput::None);
    }

    #[test]
    fn take_damage_scales_and_restores() {
        let mut w = RaidenWork::default();
        let mut e = E { hp: 10, ..Default::default() };
        w.take_damage(&GameFlags::default(), 1, false, &mut e);
        assert_eq!(e.hp, 9, "0.5 * 1 truncates to 0, minimum 1");
        assert_eq!(w.hit_cooldown, HIT_COOLDOWN);
        w.take_damage(&GameFlags { f094: 8, ..Default::default() }, 40, false, &mut e);
        assert_eq!(e.hp, 1, "restored to 1");
        assert!(w.fb8c);
    }

    #[test]
    fn getup_inputs() {
        let mut w = RaidenWork { phase: 1, f2694: 1, ..Default::default() };
        w.pad.masks.run = 4;
        w.pad.block.pressed = 4;
        let mut yaw = 0.0;
        let mut e = E { sub: 1, flags: vec![0, 0xB], ..Default::default() };
        w.getup_input(&mut yaw, &mut e);
        assert_eq!(e.log, ["act 0xcc", "act 0xcf"]);
        assert!((yaw.abs() - std::f32::consts::PI).abs() < 1e-5);
    }

    #[test]
    fn hit_marker_rules() {
        let mut w = RaidenWork::default();
        let mut e = E::default();
        w.hit_received(&HitRecord { part: 2, flags_8c: 0 }, 3, &mut e);
        assert_eq!(e.log, ["marker", "marker", "fx"]);
        e.log.clear();
        w.action_618 = 0x60;
        w.hit_received(&HitRecord { part: -1, flags_8c: 0 }, 3, &mut e);
        assert_eq!(e.log, ["1ac"]);
    }

    #[test]
    fn part_direction_switch() {
        assert_eq!(part_dir(3, 0.0, 0.0), 0);
        assert_eq!(part_dir(3, 0.01, 0.0), 3, "bounds are strict");
        assert_eq!(part_dir(0, -0.1, 0.1), 3);
        let mut w = RaidenWork { part_ready: true, ..Default::default() };
        let mut e = E { part: Some((0.1, 0.0)), ..Default::default() };
        w.part_update(&mut e);
        assert_eq!(e.log, ["attach 4 0x701"]);
        assert_eq!(w.part_dir, 2);
    }

    #[test]
    fn sub_weapon2_writes() {
        let mut w = RaidenWork::default();
        w.sub_weapon2(&mut E::default());
        assert_eq!(w.sub_bone, 0x701);
        assert_eq!(w.f26dc, -1.0);
    }

    #[test]
    fn key_config_layouts() {
        let m = PadMasks::layout(0);
        assert_eq!((m.lock_on, m.e14, m.jump, m.light, m.strong, m.e28), (0x2000, 0x4000, 0x10, 0x40, 0x80, 0x40));
        assert_eq!((m.e30, m.e34, m.interact, m.sub_weapon, m.run, m.blade), (0x20, 0x20, 0x20, 0x400, 0x4000, 0x800));
        assert_eq!((m.e5c, m.e60, m.e64, m.e68, m.e58), (0x20, 0x80, 0x10, 0x40, 4));
        let m = PadMasks::layout(3);
        assert_eq!((m.lock_on, m.e14, m.sub_weapon, m.run, m.blade, m.e40), (0x4000, 0x2000, 0x800, 0x2000, 0x400, 0x2000));
        assert_eq!(PadMasks::default(), PadMasks::layout(0));
    }

    #[test]
    fn deflect_timer_drops_below_zero() {
        let mut p = RaidenPad::default();
        let g = GameFlags::default();
        p.deflect_timer(&g, 1.0);
        assert_eq!(p.f2bd8, -1.0);
        p.deflect_timer(&g, 1.0);
        assert_eq!(p.f2bd8, -1.0);
        let g = GameFlags { f060: 0x200_0000, ..Default::default() };
        p.f2bd8 = 5.0;
        p.deflect_timer(&g, 1.0);
        assert_eq!(p.f2bd8, -1.0);
    }
}
