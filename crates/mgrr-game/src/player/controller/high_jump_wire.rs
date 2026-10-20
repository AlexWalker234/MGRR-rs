//! The live side of `player::raiden_high_jump`: the engine adapter that lets the
//! controller run `AnywayHighJumpStatePl0010` / `HighOverJumpStatePl0010` enter
//! (`0x00BA8CD0` / `0x00BAB090`), update (`0x00BC9690` / `0x00BCA620`) and execute
//! (`0x00BDCC40` / `0x00BDEB40`) in the exe's form.

use super::*;
use crate::player::freerun::RADIUS;
use crate::player::raiden_body_states::BodyEngine;
use crate::player::raiden_high_jump::{self as hj, HighJumpEngine};

/// [`BodyEngine`] + [`HighJumpEngine`] over the live controller.
struct CtlHigh<'a, 'w> {
    c: &'a mut Controller,
    pad: Option<&'a PadState>,
    world: Option<&'w CollisionWorld>,
    target_yaw: Option<f32>,
    run_held: bool,
    /// The proxy's velocity y (`0x008E0CE0`): last frame's flight step.
    vel_y: f32,
    /// The state the frame's requests ask for (applied by the caller).
    next: Option<Act>,
    /// A wall state started (`0x00BD3620`): the state left, the rest of the frame
    /// is void (the exe's pending request `+0x24` stops the flight).
    left: bool,
}

impl CtlHigh<'_, '_> {
    fn ground(&self) -> Option<f32> {
        self.world.and_then(|w| physics::ground_distance(w, self.c.body.pos, GROUND_TEST_DEPTH))
    }
}

impl BodyEngine for CtlHigh<'_, '_> {
    /// `0x00D82510(0x13, 100)`: Landing (the collision back first).
    fn request(&mut self, id: u32, _prio: u32) {
        if id == 0x13 && !self.left {
            self.c.vault.collide = true;
            self.next = Some(Act::Land);
        }
    }
    fn unit_finished(&mut self, id: u32) -> bool {
        self.c.unit_id == Some(id) && self.c.player.finished()
    }
    fn layer_playing(&mut self, n: u32) -> bool {
        self.c.unit_plays(n)
    }
    fn frame_passed(&mut self, n: u32, frame: u32) -> bool {
        self.c.unit_id == Some(n) && self.c.player.frame() >= frame as f32
    }
    /// `0x00A96070(handle, 0x80, 1)`: the air unit's root flag 0x80.
    fn stop(&mut self, handle: i32, flags: u32) {
        if flags & 0x80 != 0 && handle >= 0 && self.c.unit_id == Some(handle as u32) {
            self.c.root_off = true;
        }
    }
    fn proxy_ground(&mut self) -> bool {
        self.c.body.grounded
    }
    /// `0x00B8AF00`: the free-run stick yaw with the turn set just before (`+0x40D4`
    /// `+0x170` rate, `+0x174` degrees, threshold 0).
    // inferred: `+0x170` / `+0x174` are `kParkourInterpolateTurnRate` /
    // `kParkourInterpolateTurnMaxAngle` (`MotionConstants::parkour_turn_*`).
    fn stick_yaw(&mut self) {
        if let Some(t) = self.target_yaw {
            let k = &self.c.lib.constants;
            self.c.yaw = turn_toward(self.c.yaw, t, k.parkour_turn_rate, k.parkour_turn_max_angle.to_radians(), 0.0);
        }
    }
}

impl HighJumpEngine for CtlHigh<'_, '_> {
    /// `0x00AA3F60(id)`: the take-off with a 3-frame blend, the air unit with 2 (the
    /// map's own when set).
    fn play_unit(&mut self, id: u32) -> i32 {
        let fade = if id == hj::UNIT_AIR { 2.0 } else { 3.0 };
        if id == hj::UNIT_AIR {
            self.c.high.air = true;
        }
        if self.c.play_id(id, fade) {
            id as i32
        } else {
            -1
        }
    }
    /// `0x00D83250`: the launch angle and speed.
    fn launch(&mut self, dist: f32, height: f32, g: f32) -> (f32, f32) {
        ballistic_launch(dist, height, g)
    }
    /// `0x00BB90C0`: the parkour end check (FreeFall / Landing).
    fn bb90c0(&mut self) -> bool {
        if self.left {
            return false;
        }
        let Some(w) = self.world else { return false };
        match self.c.parkour_end_check(w) {
            Some(a) => {
                self.next = Some(a);
                true
            }
            None => false,
        }
    }
    /// `0x00BD3620(.., 100)`, once the air unit passed frame 8 (inferred: `0x00A95270`
    /// reports the frame crossing, so one request per jump).
    fn wall_request(&mut self) {
        if self.left || self.c.high.wall_checked {
            return;
        }
        self.c.high.wall_checked = true;
        if let (Some(p), Some(w)) = (self.pad, self.world) {
            self.left = self.c.wall_request(p, w);
        }
    }
    fn proxy_vel_y(&mut self) -> f32 {
        self.vel_y
    }
    /// `0x00BB91F0`: the collision back; Landing with ground within 0.36 m or
    /// grounded, else FreeFall.
    fn let_go(&mut self) {
        if self.left {
            return;
        }
        self.c.vault.collide = true;
        let ground = self.ground();
        self.next = Some(if crate::player::zangeki_helpers::early_end_lands(ground, self.c.body.grounded) {
            Act::Land
        } else {
            Act::Fall { ninja: self.run_held }
        });
    }
    /// `vtable +0x70`: the flight step in Raiden's frame, moved by the physics pass
    /// (`controller/tick.rs`, the proxy's gravity off).
    fn move_local(&mut self, step: [f32; 3]) {
        if !self.left {
            self.c.high.step = Vec3::from(step);
        }
    }
}

impl Controller {
    /// The `Pl0000` / analyzer words of `raiden_high_jump::HighJumpIn` this frame
    /// (`ground`: the `+0x41E0` / `+0x41E4` probe).
    fn high_in(&self, stick2: f32, ground: Option<f32>) -> hj::HighJumpIn {
        let a = &self.analysis;
        let k = &self.lib.constants;
        hj::HighJumpIn {
            pos_y: self.body.pos.y,
            proxy_fc: RADIUS,
            // The proxy's gravity `+0xF4` (free run: the world's × 5, downwards).
            gravity: -physics::FREERUN_GRAVITY,
            // `+0x1C0` / `+0x1CC`: kept by the high-over enter only; not traced.
            proxy_1c0: 0.0,
            proxy_1cc: 0.0,
            wall_548: if a.wall.valid { a.wall.dist } else { f32::MAX },
            // `+0x490`: the `_hvk_4m` bodies of phase 0x710 only (not R-00).
            rec_490: false,
            rec_46c: 0.0,
            rec_3f8: a.high.dist,
            rec_3fc: a.high.height,
            stop_94: a.short_cliff.in_range,
            stop_24: a.long_cliff.in_range,
            f41e0: ground.is_some(),
            f41e4: ground.unwrap_or(0.0),
            stick2,
            walk_limit: k.lower_limit_of_walk,
            k170: k.parkour_turn_rate,
            k174: k.parkour_turn_max_angle,
            kf8: k.freerun("kSpeedRateOfHighObstacle", 1.5),
        }
    }

    /// Original: 0x00BA8CD0 / 0x00BAB090 -- the high jumps' enter on the live
    /// controller (the state's init `0x00B81620` first).
    pub(super) fn high_jump_enter(&mut self, anyway: bool) {
        self.high = HighJumpWork { w: hj::HighJumpWork::init(), ..Default::default() };
        let i = self.high_in(0.0, None);
        let mut w = self.high.w;
        let mut turn = self.high.turn;
        let (mut p104, mut f4170) = (0, 0);
        let mut e = CtlHigh { c: self, pad: None, world: None, target_yaw: None, run_held: false, vel_y: 0.0, next: None, left: false };
        hj::enter(&mut w, anyway, &i, &mut turn, &mut p104, &mut f4170, &mut e);
        self.high.w = w;
        self.high.turn = turn;
        if p104 == 1 {
            // `+0x764 +0x104` = 1: the proxy's gravity off (`Controller::vault.collide`).
            self.vault.collide = false;
        }
    }

    /// Original: 0x00BC9690 / 0x00BCA620 then 0x00BDCC40 / 0x00BDEB40 -- one frame of
    /// a high jump: the update, then (no state asked for) the execute. Returns the
    /// state to enter; a wall state is entered directly (`0x00BD3620`).
    pub(super) fn high_jump_frame(&mut self, anyway: bool, pad: &PadState, world: &CollisionWorld, target_yaw: Option<f32>, run_held: bool, dt: f32) -> Option<Act> {
        let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
        let i = self.high_in(pad.stick_len2(), ground);
        let mut w = self.high.w;
        let mut turn = self.high.turn;
        let vel_y = std::mem::take(&mut self.high.step).y;
        let (mut ctx30, mut ctx0c) = (0, 0);
        let mut e = CtlHigh { c: self, pad: Some(pad), world: Some(world), target_yaw, run_held, vel_y, next: None, left: false };
        hj::update(&w, &i, &mut ctx30, &mut e);
        if e.next.is_none() {
            hj::execute(&mut w, anyway, &i, &mut turn, &mut ctx0c, dt, &mut e);
        }
        let next = e.next;
        self.high.w = w;
        self.high.turn = turn;
        next
    }
}
