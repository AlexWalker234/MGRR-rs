use super::*;

impl Controller {
    /// Effects of the feet (the exe's state executes): a foot touching down
    /// (`+0x594` / `+0x598` = 1, here the motion's footstep events) in the
    /// ninja run, a landing or a vault starts EST 10 at the contact
    /// (`FUN_00BD39D0(.., 0xA)`) and, with the ninja run held, EST 10 / 11 on
    /// the knee bones they name (`FUN_00BD3910(.., 0xB, 0xA)`): blue sparks.
    /// The run's own contact effect is EST 12 (`RunStatePl0010_execute`),
    /// empty in the retail pack; walk and idle start none. The start motion
    /// adds EST 10 at frame 16 (`DashStatePl0010_execute`).
    /// The rush (`0x52`, `0x00B986A0` + input `0x00C09080`): Y presses after
    /// frame 10 of the start (`+0x948`) lead into the loop (else straight
    /// to the finish); the loop lasts 60 frames, 30 more per Y while its
    /// 120-frame budget lasts, then the finish.
    pub(super) fn rush_tick(&mut self, pad: &PadState) {
        use super::super::combo::RUSH;
        let y = pad.pressed(action::STRONG_ATTACK);
        match self.rush.0 {
            0 => {
                if y && self.player.frame() > 10.0 {
                    self.rush.3 += 1;
                }
                if self.player.finished() {
                    if self.rush.3 == 0 {
                        self.rush.0 = 2;
                        self.play_id_fade(RUSH[2], 2.0);
                    } else {
                        self.rush = (1, 60.0, 120.0, self.rush.3);
                        self.play_id_fade(RUSH[1], 2.0);
                    }
                }
            }
            1 => {
                if y && self.rush.2 > 0.0 {
                    self.rush.1 = 30.0;
                }
                self.rush.1 -= 1.0;
                self.rush.2 -= 1.0;
                if self.rush.1 < 0.0 {
                    self.rush.0 = 2;
                    self.play_id_fade(RUSH[2], 2.0);
                }
            }
            _ => {}
        }
    }

    /// Plays map unit `id` with an explicit blend (the attack behaviours pass
    /// theirs to `Behavior_requestAnimationByMap`).
    pub(super) fn play_id_fade(&mut self, id: u32, fade: f32) -> bool {
        let Some(u) = self.lib.map.get(id).cloned() else { return false };
        self.play_motion_m(&u.motion, u.looping, fade, u.start_frame.unwrap_or(0.0), Vec3::ONE, u.mirror)
    }

    pub(super) fn foot_effects(&mut self, pad: &PadState, frame_before: f32) {
        let held = pad.held(action::NINJA_RUN);
        // The parkour states' executes call the foot effects (`0x00BD3910(0xB,
        // 10)` with the button, `0x00BD39D0(10)` at the contact points; the
        // other contact pair `+0x59C` / `+0x5A0` with 0xC / 0xD is not
        // tracked); MiddleCatLeap only with the button (`0x00BDF590`).
        let parkour = matches!(self.act, Act::DiveRoll | Act::WallPop | Act::WallGrab { .. } | Act::UnevenCliff | Act::CatLeap) || (self.act == Act::MiddleCatLeap && held);
        if parkour || matches!(self.act, Act::NinjaRun | Act::Land | Act::Vault) {
            for foot in std::mem::take(&mut self.player.steps_fired) {
                self.fx.push(FxEvent { est: 10, at: FxAt::Contact(foot) });
                if held {
                    self.fx.push(FxEvent { est: if foot == 0 { 10 } else { 11 }, at: FxAt::Root });
                }
            }
        }
        let start = [anim::NINJA_START, anim::NINJA_START_MIRROR].iter().any(|&id| self.lib.map.get(id).is_some_and(|u| self.player.is(&u.motion)));
        if self.act == Act::NinjaRun && start && frame_before < 16.0 && self.player.frame() >= 16.0 {
            self.fx.push(FxEvent { est: 10, at: FxAt::Contact(if self.player.mirrored() { 1 } else { 0 }) });
        }
    }

    /// The ninja run's flick test (`DashStatePl0010_execute` `0x00BDD4E0`;
    /// not during the start motion `0x36`). Updates the last stick.
    pub(super) fn quick_turn_wanted(&mut self, pad: &PadState, dt: f32) -> bool {
        let cur = Vec2::new(pad.left.x, -pad.left.y);
        let prev = self.qt_prev;
        self.qt_prev = cur;
        let starting = self.lib.map.get(anim::NINJA_START).is_some_and(|u| self.player.is(&u.motion));
        if starting || cur == Vec2::ZERO || prev == Vec2::ZERO {
            return false;
        }
        if self.qt_latched.is_none() && prev.length() - cur.length() >= QUICK_TURN_DROP {
            self.qt_latched = Some(prev);
            self.qt_time = 0.0;
        }
        let Some(latched) = self.qt_latched else { return false };
        self.qt_time += dt;
        if self.qt_time >= QUICK_TURN_WINDOW {
            self.qt_latched = None;
            return false;
        }
        if cur.length() >= QUICK_TURN_PUSH && cur.normalize_or_zero().dot(latched.normalize_or_zero()) <= QUICK_TURN_DOT {
            self.qt_latched = None;
            return true;
        }
        false
    }

    /// `Pl0000_jumpVelocity` (`0x00B8AE90`): with the stick past
    /// `kLowerLimitOfWalk`, |stick| · kMaxVelocityOfJump · 0.001 · 1.5 per
    /// frame along the facing (`0x00B8AD30`), else zero. In m/s.
    pub(super) fn jump_velocity(&self, pad: &PadState, k: &super::super::motion::Constants) -> Vec3 {
        if !self.moving(pad) {
            return Vec3::ZERO;
        }
        let fwd = Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos());
        fwd * pad.left.length() * k.max_velocity_of_jump * 0.001 * 1.5 * FRAMES_PER_SECOND
    }

    /// `0x00BABA60` (the jump's post-motion slot): the take-off's end hands
    /// the jump velocity to the proxy (its y = 0) and plays the air motion
    /// (`0x5F`, or `0x5E` with the stick past the walk limit and the ninja
    /// run held), phase 2; the air motion's end allows the landing
    /// (`+0x38`), its frame 15 is phase 3.
    pub(super) fn jump_post_motion(&mut self, ninja: bool, pad: &PadState, k: &super::super::motion::Constants) {
        let take_off = if ninja { anim::NINJA_JUMP } else { anim::JUMP };
        let playing = |c: &Self, id: u32| c.lib.map.get(id).is_some_and(|u| c.player.is(&u.motion));
        if self.jump.phase == 1 && playing(self, take_off) && self.player.finished() {
            self.air_vel = self.jump_velocity(pad, k);
            self.body.vel_y = 0.0;
            self.body.grounded = false;
            let ninja_now = self.moving(pad) && pad.held(action::NINJA_RUN);
            self.play_id(if ninja_now { anim::NINJA_JUMP_AIR } else { anim::JUMP_AIR }, 2.0);
            self.jump.phase = 2;
        }
        if playing(self, anim::JUMP_AIR) || playing(self, anim::NINJA_JUMP_AIR) {
            if self.player.finished() {
                self.jump.motion_ended = true;
            }
            if self.jump.phase == 2 && self.player.frame() >= 15.0 {
                self.jump.phase = 3;
            }
        }
    }

    /// The jump's landing tests (`0x00BDEE30` while descending, `0x00BABBC0`
    /// once the air motion ended): Landing (`0x13`) when `GroundTest` found
    /// ground within 0.36 m or the proxy stands; FreeFall (`0xE`) below the
    /// start height. Both are requested at priority 100; the landing is kept
    /// when both are (inferred: the context's tie rule was not traced).
    pub(super) fn jump_landing(&self, world: &CollisionWorld, _post: bool) -> Option<Act> {
        let probe = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
        if probe.is_some_and(|d| d <= JUMP_LAND_PROBE) || self.body.grounded {
            return Some(Act::Land);
        }
        if self.body.pos.y < self.jump.start_y {
            let ninja = matches!(self.act, Act::Jump { ninja: true });
            return Some(Act::Fall { ninja });
        }
        None
    }

    /// The actions' air steering (`0x00BBF670` / `0x00BC03D0` tails): the
    /// turn toward the locked target (`0x00B87C60`, 0.3 / 0.3° / 30°) or
    /// the stick (0.3 / 0.1° / 30°), and the horizontal velocity eased
    /// toward 0.12 m a frame along the stick (0.9), or toward rest (0.93).
    pub(super) fn action_air_steer(&mut self, dir: Option<Vec3>, target_yaw: Option<f32>) {
        let lock = if self.combat.locked { self.combat.target.map(|t| {
            let d = t - self.body.pos;
            d.x.atan2(d.z)
        }) } else { None };
        if let Some(t) = lock {
            self.yaw = turn_toward(self.yaw, t, TURN_RATE, TURN_MAX, 0.005_235_988);
        } else if let Some(t) = target_yaw {
            self.yaw = turn_toward(self.yaw, t, TURN_RATE, TURN_MAX, MOVE_TURN_THRESHOLD);
        }
        let (goal, k) = match dir {
            Some(d) => (d * AIR_SPEED, AIR_EASE),
            None => (Vec3::ZERO, AIR_EASE_REST),
        };
        self.air.vel.x = self.air.vel.x * k + goal.x * (1.0 - k);
        self.air.vel.z = self.air.vel.z * k + goal.z * (1.0 - k);
    }

    pub(super) fn steer_air(&mut self, dir: Option<Vec3>, pad: &PadState, ninja: bool, k: &super::super::motion::Constants, target_yaw: Option<f32>) {
        // The jump (`0x00BDEE30`) takes the jump velocity with the stick,
        // else keeps 0.8 of the last a frame; the free fall (`0x00BDE9A0`)
        // takes the jump velocity (zero without stick: the proxy clears x / z
        // every update, `0x008E9360`), or out of the free-run (context
        // `+0x14`) keeps its speed × kDeclineRateForFreeFall along the facing.
        let fwd = Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos());
        if ninja && matches!(self.act, Act::Fall { .. }) {
            let speed = Vec3::new(self.air_vel.x, 0.0, self.air_vel.z).length() * k.decline_rate_for_free_fall;
            self.air_vel = fwd * speed;
        } else if dir.is_some() {
            self.air_vel = self.jump_velocity(pad, k);
        } else if matches!(self.act, Act::Jump { .. }) {
            self.air_vel *= 0.8;
        } else {
            self.air_vel = Vec3::ZERO;
        }
        if let Some(t) = target_yaw {
            // `FreeFallStatePl0010_execute` (`0x00BDE9A0`): constant +0x168 /
            // +0x16C°, no threshold (used for jumps too; inferred).
            self.yaw = turn_toward(self.yaw, t, k.ninja_run_turn_rate, k.ninja_run_turn_max_angle.to_radians(), 0.0);
        }
    }

    pub(super) fn cancel_frame_reached(&self) -> bool {
        let Some(t) = &self.player.cur else { return false };
        self.lib.map.units.values().find(|u| u.motion == t.name).is_some_and(|u| u.cancel_start >= 0 && t.frame >= u.cancel_start as f32)
    }

    /// Plays an over-jump unit with its blend and a root-motion scale.
    pub(super) fn play_vault_unit(&mut self, id: u32, scale: Vec3, start: f32) {
        let Some(u) = self.lib.map.get(id).cloned() else { return };
        let start = if start > 0.0 { start } else { u.start_frame.unwrap_or(0.0) };
        self.play_motion(&u.motion, false, u.interpolate.unwrap_or(3.0), start, scale);
    }

    /// `0x00BB1110(first)`: the short cliff's unit by the record's height
    /// (`+0xC` at least `kSwitchHeightOfShortCliff` → up, `+0x10` ≤ −0.3 →
    /// down, else the "CliffOverShort" node) and the foot phase
    /// (`0x00B8AFD0`; the pair member by `by_foot_phase`, *inferred*): the
    /// first hop `0x82` / `0x83` up, `0x84` / `0x85` down, the second
    /// `0x87` / `0x88`, `0x89` / `0x8A`; the node `0x8C` / `0x8D`.
    pub(super) fn cliff_short_unit(&mut self, rec: freerun::Cliff, first: bool) -> u32 {
        let k = &self.lib.constants;
        let up = k.freerun("kSwitchHeightOfShortCliff", 0.3) <= rec.height;
        let down = rec.signed <= -0.3;
        let pair = if down {
            if first { [0x84, 0x85] } else { [0x89, 0x8A] }
        } else if up {
            if first { [0x82, 0x83] } else { [0x87, 0x88] }
        } else {
            [0x8C, 0x8D]
        };
        self.by_foot_phase(pair)
    }

    /// `0x00BB1050`: the distance scale of a cliff unit (the record's
    /// distance over `kBaseDistanceOfShortCliff` for the hop units, over
    /// `kBaseDistanceOfCliff` for the node, else `kBaseDistanceOfLongCliff`).
    pub(super) fn cliff_scale(&self, unit: u32, dist: f32) -> f32 {
        let k = &self.lib.constants;
        match unit {
            0x82..=0x85 | 0x87..=0x8A => dist / k.freerun("kBaseDistanceOfShortCliff", 2.0),
            0x8C | 0x8D => dist / k.freerun("kBaseDistanceOfCliff", 6.0),
            _ => dist / k.freerun("kBaseDistanceOfLongCliff", 5.0),
        }
    }

    /// A short cliff's hop (`0x00BB14D0` / `0x00BCC5F0`): the scale and
    /// rate `1 / scale` within 0.85..1.15, the height scale `|h| /
    /// kBaseHeightOfCliff` (1 below `kSwitchHeightOfShortCliff` unless going
    /// down), the root motion scaled (scale, height, scale); the node plays
    /// its child at `scale · 6` (DEVIATION: the nearest child, not the
    /// blend). The proxy's collision is off.
    pub(super) fn play_cliff_hop(&mut self, rec: freerun::Cliff, first: bool, fade: f32) {
        let k = self.lib.constants.clone();
        let unit = self.cliff_short_unit(rec, first);
        let scale = self.cliff_scale(unit, rec.dist);
        let mut yscale = rec.height / k.freerun("kBaseHeightOfCliff", 1.0);
        if !(k.freerun("kSwitchHeightOfShortCliff", 0.3) <= rec.height) && rec.signed > -0.3 {
            yscale = 1.0;
        }
        let rate = (1.0 / scale).clamp(0.85, 1.15);
        self.cliff.unit = unit;
        if unit == 0x8C || unit == 0x8D {
            let node = CLIFF_SHORT_NODE[(unit - 0x8C) as usize];
            let i = ((scale * 6.0).round() as i32).clamp(1, 6) as usize - 1;
            self.cliff.rate = 1.0;
            self.play_vault_unit(node[i], Vec3::ONE, 0.0);
        } else {
            self.cliff.rate = rate;
            if let Some(u) = self.lib.map.get(unit).cloned() {
                self.play_motion(&u.motion, false, fade, u.start_frame.unwrap_or(0.0), Vec3::new(scale, yscale, scale));
            }
        }
        self.vault.collide = false;
    }

    /// `HighOverJumpStatePl0010_enter` (`0x00BAB090`) /
    /// `AnywayHighJumpStatePl0010_enter` (`0x00BA8CD0`): `0xB3`, the
    /// collision off, the parkour turn; the speed scale `+0x58` 0.8 (its
    /// init `0x00B81620`, `DAT_0163BAD8`), 0.5 with the wall ahead nearer
    /// than 1 m; the launch peaking (the record's height, at most 3 m) +
    /// the radius up after the record's distance (the anyway jump: 3 m and
    /// 3 m) under the proxy's gravity (free run: the world's × 5).
    pub(super) fn start_high_jump(&mut self, anyway: bool) {
        self.set(Act::HighJump { anyway });
        // (The anyway jump takes the wall's height only for the `_hvk_4m`
        // bodies of phase 0x710, `+0x490`: not R-00.)
        let (dist, h) = if anyway {
            (3.0, 3.0)
        } else {
            (self.analysis.high.dist, self.analysis.high.height.min(3.0))
        };
        let (angle, speed) = ballistic_launch(dist, h + freerun::RADIUS, physics::FREERUN_GRAVITY);
        let near = self.analysis.wall.valid && self.analysis.wall.dist < 1.0;
        self.high = HighJumpWork { angle, speed, scale: if near { 0.5 } else { 0.8 }, ..Default::default() };
        self.vault.collide = false;
        self.play_id(HIGH_JUMP_UNITS[0], 3.0);
    }

    /// `ShortCliffOverJumpStatePl0010_enter` (`0x00BB14D0`) /
    /// `LongCliffOverJumpStatePl0010_enter` (`0x00BAC320`): the parkour turn;
    /// the long cliff's units `0x99` → `0x9A` (or `0x9B` → `0x9C`, the pair
    /// alternating, `+0x110`), the second scaled by (d / 4, 1, d / 4) at the
    /// rate 4 / d (at least 1).
    pub(super) fn start_cliff(&mut self, long: bool) {
        let pair = self.cliff.long_pair;
        self.set(Act::Cliff { long });
        self.cliff = CliffWork { long_pair: pair, rate: 1.0, ..Default::default() };
        if long {
            let (a, b) = if pair { (0x9B, 0x9C) } else { (0x99, 0x9A) };
            self.cliff.unit = a;
            self.cliff.second_unit = b;
            self.cliff.scale = self.analysis.long_cliff.dist * 0.25;
            self.vault.collide = true;
            self.play_vault_unit(a, Vec3::ONE, 0.0);
            // Past the edge already: no take-off travel.
            self.root_off = self.analysis.edge.is_some_and(|d| d <= 0.0);
        } else {
            let rec = self.analysis.short_cliff;
            self.play_cliff_hop(rec, true, 0.0);
            self.cliff.second = true;
        }
    }

    /// `LowOverJumpStatePl0010_enter` (`0x00BAC520`): `0xA6` with its root
    /// lift scaled by the record's height / `kBaseHeightOfLowObstacle`; the
    /// proxy's collision off (`+0x764` `+0x104`) until frame 10.
    /// `MiddleOverJumpStatePl0010_enter` (`0x00BAC920`): `0xA8`, then `0xAA`
    /// lifted by height / `kBaseHeightOfMiddleObstacle`, then `0xAC` when the
    /// ground a hop past the face is still high and the obstacle is thicker
    /// than 2 m (`DAT_0163B740`), else `0xAB`. Both save the turn
    /// parameters and set them to the parkour constants.
    pub(super) fn start_over_jump(&mut self, kind: u32) {
        match kind {
            freerun::kind::MIDDLE_CAT_LEAP => return self.start_middle_cat_leap(),
            freerun::kind::UNEVEN_CLIFF => return self.start_uneven_cliff(),
            freerun::kind::CAT_LEAP => return self.start_cat_leap(),
            _ => {}
        }
        if kind == freerun::kind::DIVE_ROLL {
            self.start_dive_roll();
            return;
        }
        if kind == freerun::kind::SLIDING {
            self.start_sliding();
            return;
        }
        if kind == freerun::kind::SHORT_CLIFF || kind == freerun::kind::LONG_CLIFF {
            self.start_cliff(kind == freerun::kind::LONG_CLIFF);
            return;
        }
        if kind == freerun::kind::HIGH_OVER_JUMP || kind == freerun::kind::ANYWAY_HIGH_JUMP {
            self.start_high_jump(kind == freerun::kind::ANYWAY_HIGH_JUMP);
            return;
        }
        let k = &self.lib.constants;
        let middle = kind == freerun::kind::MIDDLE_OVER_JUMP;
        let rec = if middle { self.analysis.middle } else { self.analysis.low };
        let base = if middle { k.freerun("kBaseHeightOfMiddleObstacle", 1.0) } else { k.freerun("kBaseHeightOfLowObstacle", 0.5) };
        let scale = rec.height / base;
        self.set(Act::Vault);
        self.vault = VaultWork { middle, thickness: rec.thickness, height_scale: scale, ..Default::default() };
        if middle {
            self.vault.unit = anim::MIDDLE_JUMP_OFF;
            self.play_vault_unit(anim::MIDDLE_JUMP_OFF, Vec3::ONE, 0.0);
            self.vault.onto = rec.far_high && rec.thickness > 2.0;
        } else {
            self.vault.unit = anim::LOW_OVER_JUMP;
            self.vault.last = true;
            self.play_vault_unit(anim::LOW_OVER_JUMP, Vec3::new(1.0, scale, 1.0), 0.0);
        }
    }
}
