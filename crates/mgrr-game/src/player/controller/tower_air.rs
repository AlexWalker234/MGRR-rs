//! `Pl0000` actions `0x38` (the tower brake, `0x00BA48C0`) and `0x39` (the
//! jump off the tower, `0x00BA4EC0`), and the inputs that join them to the
//! tower run `0x3A` (`0x00B7FCB0`, `0x00B7FD30`, `0x00B7FD70`).
//!
//! The family on RAY's leaning tower (`docs/bosses.md`): the run `0x3A`
//! (`tower.rs`) with the stick pulled back past 400 goes to the brake `0x38`
//! (sub-state 4: the stop unit `0x4B1`, then the lean blend loop); the jump
//! button in either goes to the jump `0x39`; the jump's landing returns to the
//! brake (sub-state 2); the brake returns to the run after more than eight
//! frames with the stick under 300.

use super::super::vitals;
use super::*;

/// `DAT_018A80E0`: the scale every tower speed is multiplied by.
const SCALE: f32 = 1.05;

impl Controller {
    /// Original: 0x00A8CAF0 (action request)
    ///
    /// An action request from one of the tower inputs (`0x00A8CAF0`): the
    /// new action starts at its sub-state on the next frame.
    pub(super) fn tower_request(&mut self, (action, step): vitals::ActionRequest) {
        match action {
            0x3A => {
                self.set(Act::TowerRun);
                self.tower.step = 0;
            }
            0x38 => {
                self.set(Act::TowerBrake);
                self.tower.step = step;
            }
            0x39 => {
                self.set(Act::TowerJump);
                self.tower.step = 0;
            }
            _ => {}
        }
    }

    /// The motion has played out (`0x00A94CE0(0)`); like the run's units,
    /// these are flagged to loop in the map, so one pass counts.
    fn tower_unit_ended(&self) -> bool {
        self.player.cur.as_ref().is_some_and(|t| t.loops > 0 || t.finished())
    }

    /// The proxy standing on the face: a ray along the up vector from the
    /// foot sphere's centre (radius 0.35). *Inferred* for the proxy's
    /// support / sweep test (`0x008E2740`, `0x008EB310` at 1/30 s).
    fn tower_supported(&self, world: &CollisionWorld) -> bool {
        let r = freerun::RADIUS;
        world.raycast_except(self.body.pos + self.up * r, -self.up, r + 0.1, CollisionWorld::invisible_wall).is_some()
    }

    /// Original: 0x00B7ADE0 (the tower actions' share of the integrator)
    ///
    /// The part of the integrator `0x00B7ADE0` the tower actions use: the
    /// vertical speed `+0x894` along the up vector (rising: minus the fall
    /// `+0x8A8` a frame, stopping at 0; otherwise (minus the fall) × 0.999),
    /// the landing test (descending and supported: `+0x8A0`, speed 0), and
    /// the displacement `up · speed · dt` for the proxy. The apex hang
    /// (`+0x3BC8`) is not ported.
    pub(super) fn tower_integrate(&mut self, world: &CollisionWorld, dt: f32) -> Vec3 {
        let w = &mut self.tower;
        if w.vy <= 0.0 {
            w.vy = (w.vy - w.gravity * dt) * AIR_DAMP.powf(dt);
        } else {
            w.vy = (w.vy - w.gravity * dt).max(0.0);
        }
        w.landed = false;
        if self.tower.vy < 0.0 && self.tower_supported(world) {
            self.tower.landed = true;
            self.tower.vy = 0.0;
        }
        self.up * (self.tower.vy * dt)
    }

    /// The sideways speed from the stick's x (`+0x924`): pushed right past
    /// 200 `(x - 200) · 0.00125 · -kr · 1.05`, left `(x + 200) · -0.00125 ·
    /// kl · 1.05`. Returns it with the lean target (-1 right, +1 left).
    fn tower_side(sx: f32, kr: f32, kl: f32) -> (f32, f32) {
        let (mut side, mut target) = (0.0, 0.0);
        if sx > 200.0 {
            side = (sx - 200.0) * 0.00125 * -kr * SCALE;
            target = -1.0;
        }
        if sx < -200.0 {
            side += (sx + 200.0) * -0.00125 * kl * SCALE;
            target = 1.0;
        }
        (side, target)
    }

    /// Forward and left unit vectors in the up frame.
    fn tower_axes(&self) -> (Vec3, Vec3) {
        let frame = Quat::from_rotation_arc(Vec3::Y, self.up);
        let fwd = frame * Quat::from_rotation_y(self.yaw) * Vec3::Z;
        let left = frame * Quat::from_rotation_y(wrap_angle(self.yaw + std::f32::consts::FRAC_PI_2)) * Vec3::Z;
        (fwd, left)
    }

    /// Original: 0x00BA48C0 (action 0x38), 0x00B7FCB0 (its input)
    ///
    /// One frame of action `0x38` (`0x00BA48C0`; `dt` in frames) and its input
    /// `0x00B7FCB0`. Step 0 plays `0x4AE` and goes on to step 2 the same
    /// frame; step 2 starts the three-unit lean blend (node "WAIT",
    /// `0x00A9F4C0`; children `0x4AF` / `0x4AE` / `0x4B0` added in that order
    /// by `0x00A9F600` at the integer positions (0, 0, -1 / 0 / +1), which
    /// `0x00E33A10` stores as floats; the lean is the node's z, `0x00A947E0`
    /// → `0x00E36510`) and loops in step 3; sub-state 4 plays the stop
    /// `0x4B1` (step 5) and returns to step 2 when it ends. Every frame the
    /// up vector follows the face (`0x00B8F840(0.05)`), Raiden moves forward
    /// 0.15 × 1.05 a frame (step 3: the stick pulled back past 200 slows it by
    /// (y - 200) · 0.00125 · 0.04 · 1.05, step 5: 0.06), sideways by the
    /// stick's x (-0.13 / 0.13), and in step 3 the blend's lean eases 0.08 a
    /// frame toward the stick side. The fall `+0x8A8` is 0.3 (0.0005 falling /
    /// 0.01 otherwise in step 3), the integrator keeps him on the face.
    /// Not ported: the camera values (`0x00A93610`: `+0x590` 0.1, `+0x594`
    /// 0.5) and `+0x13FC` = 1 (read only by the sheath visibility
    /// `0x00B8A740`, not live). `+0x3EAC` (70°) and `+0x3EB0` (0.8) have no
    /// reader in the exe (instruction search, 2026-10-19), `+0x3EA8` = 0 is
    /// not traced; the roll `+0x98` is left as the run had it.
    pub(super) fn tower_brake(&mut self, pad: &PadState, world: &CollisionWorld, dt: f32) {
        let fy = pad.left.y.max(-1000.0);
        let sx = pad.left.x;
        let mut loop3 = false;
        let mut stop5 = false;
        match self.tower.step {
            0 => {
                self.play_id(TOWER_BRAKE_UNITS[0], 0.0);
                self.tower.gravity = 0.3;
                self.tower.speed = 0.0;
                // (`break`: the tail adds one more.)
                self.tower.step = 2;
            }
            1 => self.tower.step = 2,
            2 => {
                self.play_id(TOWER_BRAKE_UNITS[0], 4.0);
                let mut left = self.unit_track(TOWER_BRAKE_UNITS[1]);
                let mut right = self.unit_track(TOWER_BRAKE_UNITS[2]);
                if let (Some(l), Some(r)) = (left.as_mut(), right.as_mut()) {
                    l.looping = true;
                    r.looping = true;
                    // Children added 0x4AF, 0x4AE, 0x4B0: the first (0x4AF)
                    // gives the node its length.
                    self.player.lean = Some(
                        super::super::motion::Lean::new(l.clone(), r.clone(), 0.0)
                            .with_first(super::super::motion::LeanFirst::Left),
                    );
                }
                self.tower.step = 3;
                self.tower.side = 0.0;
                self.tower.gravity = 0.3;
                self.tower.lean = 0.0;
                self.tower.timer = 0.0;
                loop3 = true;
            }
            3 => loop3 = true,
            4 => {
                self.play_id(TOWER_BRAKE_UNITS[3], 4.0);
                self.tower.step = 5;
                self.tower.side = 0.0;
                self.tower.gravity = 0.3;
                self.tower.lean = 0.0;
                stop5 = true;
            }
            5 => stop5 = true,
            _ => {}
        }
        let mut delta = Vec3::ZERO;
        if loop3 || stop5 {
            self.tower_follow_face(world, 0.05, dt);
            if stop5 && self.tower_unit_ended() {
                self.tower.step = 2;
            }
            let mut s = 0.15 * SCALE;
            if fy > 200.0 {
                s -= (fy - 200.0) * 0.00125 * if loop3 { 0.04 } else { 0.06 } * SCALE;
            }
            self.tower.speed = s;
            let (side, target) = Self::tower_side(sx, 0.13, 0.13);
            self.tower.side = side;
            let (fwd, left) = self.tower_axes();
            delta = fwd * (dt * s) + left * (side * dt);
            if loop3 {
                self.tower.lean += (target - self.tower.lean) * 0.08;
                if let Some(l) = self.player.lean.as_mut() {
                    l.param = self.tower.lean * super::super::motion::LEAN_RANGE;
                }
                // `+0x8A8` by the vertical speed's sign.
                self.tower.gravity = if self.tower.vy < 0.0 { 0.0005 } else { 0.01 };
                self.tower.timer += dt;
            }
        }
        delta += self.tower_integrate(world, dt);
        self.tower_move(world, delta);
        self.root_off = true;
        // The input `0x00B7FCB0`.
        if let Some(req) = vitals::air_dash_input(self.tower.step as i32, pad.pressed, action::JUMP, pad.left.y, self.tower.timer) {
            self.tower_request(req);
        }
    }

    /// Original: 0x00BA4EC0 (action 0x39), 0x00B7FD30 (its input)
    ///
    /// One frame of action `0x39` (`0x00BA4EC0`; `dt` in frames) and its
    /// input `0x00B7FD30`. Step 0: the take-off `0x4B6` (blend 1/15 s),
    /// 15 frames of invincibility, the up vector snapped to the face found at
    /// the start (`+0x3EC0`), the forward speed × 0.94, and the vertical speed
    /// 0.26 (0.29 below y 65; the fall is 0.008 rising / 0.005 falling, set at
    /// the end of every frame, so the first 0.2 never acts). Steps 0 / 1 end
    /// with the unit, then step 2 plays the air loop `0x4B7` and step 3 keeps
    /// the forward speed and moves sideways by the stick's x (-0.08 / 0.08,
    /// 0.085 in steps 2 / 3). The up vector no longer follows the face; the
    /// landing test returns to action `0x38` at sub-state 2.
    pub(super) fn tower_jump(&mut self, pad: &PadState, world: &CollisionWorld, dt: f32) {
        let sx = pad.left.x;
        let early = self.tower.step <= 1;
        match self.tower.step {
            0 => {
                self.play_id(TOWER_JUMP_UNITS[0], 4.0);
                self.tower.gravity = 0.2;
                self.tower.vy = if self.body.pos.y < 65.0 { 0.29 } else { 0.26 };
                self.invincible = 15.0;
                self.tower.speed *= 0.94;
                self.set_up(self.tower.face);
                self.tower.step = 1;
            }
            2 => {
                self.play_id(TOWER_JUMP_UNITS[1], 2.0);
                self.tower.step = 3;
            }
            _ => {}
        }
        if early && self.tower_unit_ended() {
            self.tower.step += 1;
        }
        let (side, _) = Self::tower_side(sx, 0.08, if early { 0.08 } else { 0.085 });
        self.tower.side = side;
        let (fwd, left) = self.tower_axes();
        self.tower.gravity = if self.tower.vy < 0.0 { 0.005 } else { 0.008 };
        let mut delta = fwd * (dt * self.tower.speed) + left * (side * dt);
        delta += self.tower_integrate(world, dt);
        self.tower_move(world, delta);
        self.root_off = true;
        // The input `0x00B7FD30`.
        if let Some(req) = vitals::land_into_38(self.tower.landed) {
            self.tower_request(req);
        }
    }
}
