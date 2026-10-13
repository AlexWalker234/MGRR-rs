use super::*;

/// RAY's eye-effect controller (`0x00AFA5D0`).
const EYE_CTL: u32 = 0x16F0;

impl Ray {
    /// One 60 Hz tick.
    pub fn tick(&mut self, input: &TickIn) -> TickOut {
        let mut out = TickOut::default();
        let dt = input.time;
        self.age += 1;
        out.effects_at.append(&mut self.effects_out);
        out.effects.append(&mut self.fx_owned);
        out.effects_stop.append(&mut self.fx_stop);
        // `0x00AFA5D0` (after the actions in the exe; here before them, a
        // frame earlier): the eyes' effect 2 runs unless the motion has
        // `Flag1` bit 0x35, which stops it (30 frames) and shows the `eye`
        // meshes. (Not for `SetType` 2.)
        if self.kind == RayBody::Ray01 && self.set_type != 2 {
            // The effect goes on RAY's controller `+0x16F0` (`0x00DFFB30`)
            // and the stop is that controller's `0x00EAA6E0(30, 0)`.
            if !self.eye_fx && !self.flag(0x35) {
                self.eye_fx = true;
                out.ctl_fx.push(crate::enemy::em0010::CtlFx::new(2, EYE_CTL));
            } else if self.eye_fx && self.flag(0x35) {
                self.eye_fx = false;
                out.ctl_stops.push((EYE_CTL, 30.0));
            }
        }
        self.missiles.clear();
        self.stream_shots.clear();
        self.pods.clear();
        self.slow = None;
        // `0x00AEAFE0`: the fight clock (+0x30C8) and its hint flag.
        if self.kind == RayBody::Ray01 && input.target.present && !self.scripted() {
            self.fight_time += dt;
            if self.fight_time > 1800.0 {
                self.set_flag(flag::FIGHT_TIME);
            }
        }
        // `0x00AEAFE0` counts the cooldowns down every frame.
        self.cooldown -= dt;
        if self.roar_cooldown > 0.0 {
            self.roar_cooldown -= dt;
        }
        if self.stunned > 0.0 {
            self.stunned -= dt;
        }
        // `0x00AE9EA0`: the part-QTE window's delay, then its frames.
        if self.qte_kind.is_some() {
            self.qte_delay -= dt;
            if self.qte_delay < 0.0 {
                self.qte_time -= dt;
            }
            if self.qte_time < 0.0 {
                self.qte_kind = None;
                self.qte_delay = 0.0;
                self.qte_time = 0.0;
            }
        }
        let t = input.target;
        if t.present {
            self.face = Some(t.pos);
            if self.caution != Caution::Battle {
                self.caution = Caution::Battle;
            }
        }
        if self.kind == RayBody::Ray01 {
            // `0x00AEAFE0`: the walk mode's clock (`+0x21DC` 1 for 900
            // frames, 2 for 1200) and the "Ray" probe ahead.
            self.walk_mode_time -= dt;
            if self.walk_mode_time < 0.0 {
                if self.walk_mode == 1 {
                    self.walk_mode = 2;
                    self.walk_mode_time = 1200.0;
                } else {
                    self.walk_mode = 1;
                    self.walk_mode_time = 900.0;
                }
            }
            self.probe_ahead(input.world);
            // The glow-off at most actions' start (`0x00AED150`) clears
            // `+0x1D20`.
            if self.step == 0 && !self.scripted() {
                self.hit_target = false;
            }
            if self.step == 0 && clears_effects_at_start(self.action) {
                self.ctl_stops_out.push((ctl::STOMP, 10.0));
            }
            if t.present && !self.scripted() {
                self.think(input, &mut out);
            }
            self.execute(input, &mut out);
        } else {
            if t.present && !self.scripted() {
                self.think2(input);
            }
            self.execute2(input, &mut out);
        }
        out.ctl_stops.append(&mut self.ctl_stops_out);
        out.ctl_fx.append(&mut self.ctl_fx_out);
        self.hit_now = [false; 3];
        let mut sounds = Vec::new();
        let f0 = self.frame();
        let name = self.motion.name().to_string();
        let root = self.motion.step(self.speed * dt, &mut sounds);
        self.last_step = if self.motion.name() == name { (f0, self.frame()) } else { (0.0, self.frame()) };
        // A wrap of a loop: the crossing restarts from 0.
        if self.last_step.1 < self.last_step.0 {
            self.last_step = (-1.0, self.last_step.1);
        }
        out.sounds.extend(sounds);
        self.yaw = wrap(self.yaw + root.yaw);
        let delta = Quat::from_rotation_y(self.yaw) * root.translation;
        match self.action {
            action::CUT => {}
            _ if self.scripted() => {
                // Paired motions carry the root themselves.
                self.body.pos += delta;
            }
            _ if self.path.is_some() || self.leap_curve.is_some() => {}
            _ => {
                let mut d = Vec3::new(delta.x, 0.0, delta.z);
                // `0x00AF1390`: the hop back also moves back along its
                // start's facing + pi by half the root motion's speed.
                if self.action == action::HOP_BACK {
                    d += Vec3::new(self.hop_yaw.sin(), 0.0, self.hop_yaw.cos()) * d.length() * 0.5;
                }
                self.move_ground(input.world, d);
            }
        }
        out.effects_stop.append(&mut self.fx_stop);
        self.look_update(&t, dt);
        self.pose_now();
        out
    }

    /// The requests the actions make this frame (`+0x1544`..`+0x1560`, bit
    /// k = `+0x1544 + 4k`), from their state: charge `0x00AEBF20`
    /// (`+0x154C`, `+0x1550`), arm / blade slams `0x00AF2480` /
    /// `0x00AF2B30` (`+0x1550`), tail hit `0x00AF6180` and armless
    /// `0x00AF6980` (`+0x154C`..`+0x1554`), head laser `0x00AF95F0` (steps
    /// 2 / 3 `+0x1544`; step 5 frames 0-237 `+0x1544`, 90-237 `+0x155C`,
    /// 268-453 `+0x1548`, 358-453 `+0x1558`), jump `0x00AF52A0` (steps
    /// 1..4, frames 55-80: `+0x1558`, `+0x155C`).
    pub(super) fn look_requests(&self) -> u8 {
        const YAW_ON: u8 = 1;
        const PITCH_ON: u8 = 2;
        const HEAD_OFF: u8 = 4;
        const SPINE_OFF: u8 = 8;
        const HOLD_PITCH: u8 = 0x20;
        const HOLD_YAW: u8 = 0x40;
        let f = self.frame();
        let within = |a: f32, b: f32| (a..=b).contains(&f);
        match self.action {
            action::CHARGE => HEAD_OFF | SPINE_OFF,
            action::ARM_SLAM | action::BLADE_SLAM => SPINE_OFF,
            action::TAIL_HIT | action::ARMLESS => HEAD_OFF | SPINE_OFF | 0x10,
            action::LASER => match self.step {
                2 | 3 => YAW_ON,
                5 => {
                    let mut r = 0;
                    if within(0.0, 237.0) {
                        r |= YAW_ON;
                    }
                    if within(90.0, 237.0) {
                        r |= HOLD_YAW;
                    }
                    if within(268.0, 453.0) {
                        r |= PITCH_ON;
                    }
                    if within(358.0, 453.0) {
                        r |= HOLD_PITCH;
                    }
                    r
                }
                _ => 0,
            },
            action::JUMP if (1..=4).contains(&self.step) && within(55.0, 80.0) => HOLD_PITCH | HOLD_YAW,
            _ => 0,
        }
    }

    /// The look-at part of `0x00B01870` (`Em0200`) / `0x005599B0`
    /// (`Em020a`): Raiden's position (object `+0x40`) as the point, the
    /// controllers released first (`0x00A84720`), then driven
    /// (`0x00A84780`). DEVIATION (*inferred*): `+0x4A0` (1 turns them off)
    /// is taken as 0 outside the scripted events, `DAT_01BEA060`'s event
    /// bits as clear, `+0x1F80` and the `+0xA84` carrier test as off.
    pub(super) fn look_update(&mut self, t: &TargetInfo, dt: f32) {
        self.look_on = false;
        if !t.present || self.scripted() || self.world.is_empty() {
            return;
        }
        let to_model = self.root().inverse();
        let base = !self.flag(0x13);
        if self.kind == RayBody::Ray02 {
            let target = to_model.transform_point3(t.pos);
            let mut look = std::mem::take(&mut self.look);
            for c in &mut look {
                if let Some(m) = self.bone(c.bone) {
                    c.update(&m, target, [base; 2], [false; 2]);
                }
            }
            self.look = look;
            self.look_on = true;
            return;
        }
        // `0x00B01870`: off in the part QTEs' cuts (0x32, 0x39, 0x3A).
        if matches!(self.action, action::PART_HEAD | 0x39 | 0x3A) {
            return;
        }
        let mut req = self.look_requests();
        if self.action != action::LASER2 {
            if let Some(head) = self.bone_world(6) {
                // Raiden in a frame at bone 6 turned by its facing only.
                let fwd = head.transform_vector3(Vec3::Z);
                let frame = Mat4::from_rotation_translation(Quat::from_rotation_y(fwd.x.atan2(fwd.z)), head.w_axis.truncate());
                let l = frame.inverse().transform_point3(t.pos);
                let foot = |id: i16| self.bone_pos(id).map_or(f32::INFINITY, |p| Vec2::new(p.x - t.pos.x, p.z - t.pos.z).length());
                let (fl, fr) = (foot(LEFT_FOOT), foot(RIGHT_FOOT));
                if !self.look_front {
                    self.look_front = l.z > 0.0 && fl >= 8.0 && fr >= 8.0;
                } else if l.z < -2.0 || fl < 7.0 || fr < 7.0 {
                    self.look_front = false;
                }
                if !self.look_freeze {
                    self.look_freeze = self.look_front && l.x < 4.0 && l.x > -4.0 && l.z <= 5.0;
                } else if !self.look_front || l.x > 5.0 || l.x < -5.0 || l.z > 6.0 {
                    self.look_freeze = false;
                }
            }
        }
        if !self.look_front {
            req |= 4 | 8;
        }
        let (mut raw, mut low) = (t.pos, t.pos.with_y(t.pos.y.min(self.body.pos.y)));
        if self.look_hold > 0.0 {
            raw = self.aim;
            low = self.aim;
            self.look_hold -= dt;
        }
        let r = |b: u8| req & b != 0;
        let spine_yaw = base && !r(8);
        let head_pitch = (base || r(2)) && !r(4);
        let head_yaw = !r(4) && (r(1) || base);
        let hold_pitch = r(0x20) || self.look_freeze;
        let hold_yaw = r(0x40) || self.look_freeze;
        let spine_hold = r(0x80) || self.look_freeze;
        let (raw, low) = (to_model.transform_point3(raw), to_model.transform_point3(low));
        let mut look = std::mem::take(&mut self.look);
        for c in &mut look {
            let Some(m) = self.bone(c.bone) else { continue };
            if c.model_axis {
                c.update(&m, raw, [false, spine_yaw], [spine_hold; 2]);
            } else {
                c.update(&m, low, [head_pitch, head_yaw], [hold_pitch, hold_yaw]);
            }
        }
        self.look = look;
        self.look_on = true;
    }

    /// Root motion over the ground. DEVIATION: the exe's 18 m proxy
    /// (`CAPSULE`) only meets the arena's bounds (its collision filter was
    /// not traced; against all of our stage geometry it jams): here RAY
    /// follows the ground under its root (eased 0.5 m a frame) and stops at
    /// walls 12 m up (buildings; it steps over cars and trees). The roof
    /// body (`Em020a`) keeps its own y: the lane height (`lane.rs`).
    pub(super) fn move_ground(&mut self, world: &crate::collision::CollisionWorld, delta: Vec3) {
        let mut to = self.body.pos + delta;
        let skip = crate::collision::CollisionWorld::invisible_wall;
        if delta.length_squared() > 1e-8 {
            let d = delta.normalize();
            if world.raycast_except(self.body.pos + Vec3::Y * 12.0, d, delta.length() + 10.0, skip).is_some_and(|h| h.normal.y.abs() < 0.5) {
                to = self.body.pos;
            }
        }
        // The roof body's y is its lane height (`lane.rs`), not the ground.
        if self.kind == RayBody::Ray02 {
            self.body.vel_y = 0.0;
            self.body.pos = Vec3::new(to.x, self.body.pos.y, to.z);
            return;
        }
        if let Some(h) = world.raycast_except(to + Vec3::Y * 6.0, Vec3::NEG_Y, 40.0, skip).filter(|h| h.normal.y > 0.7) {
            to.y = self.body.pos.y + (h.point.y - self.body.pos.y).clamp(-0.5, 0.5);
            self.body.grounded = true;
            self.body.ground_y = h.point.y;
        }
        self.body.vel_y = 0.0;
        self.body.pos = to;
    }

    /// A track of animation-map unit `id` (for the blend nodes' children).
    pub(super) fn track_of(&mut self, id: u32) -> Option<Track> {
        let u = self.lib.map.get(id).cloned()?;
        let m = self.lib.motion(&u.motion)?;
        let seq = self.lib.seq(&u.motion);
        Some(Track { name: u.motion.clone(), motion: m, seq, frame: u.start_frame.unwrap_or(0.0), looping: u.looping, loops: 0, root_scale: Vec3::ONE, mirror: u.mirror })
    }

    /// The stomps' 3-child node ("RHUMITUKE" / "LHUMITUKE",
    /// `0x00AFDCF0` / `0x00AFE400`): children at positions 0 (near), 1 (mid),
    /// 2 (far), parameter `+0x924` in 0..2. On `motion::Lean`: the mid motion
    /// at the centre, near at −60, far at +60. The node's first child (its
    /// clock, `0x00E2EAF0`) is the near one (`0x55`), not the centre.
    pub(super) fn play_triple(&mut self, near: u32, mid: u32, far: u32, blend: f32) {
        if !self.play(mid, blend, 1.0) {
            return;
        }
        if let (Some(l), Some(r)) = (self.track_of(near), self.track_of(far)) {
            self.motion.lean = Some(Lean::new(l, r, (self.blend_w - 1.0) * LEAN_RANGE).with_first(LeanFirst::Left));
        }
    }

    /// `FUN_00A947E0(0, 0, 0, w)`: the blend node's parameter.
    pub(super) fn set_node_param(&mut self, p: f32) {
        if let Some(l) = self.motion.lean.as_mut() {
            l.param = p;
        }
    }

    /// `0x00AECFE0`: the posture weight `+0x1D10`: toward 1 by 0.1 a frame
    /// once Raiden is within 40 m (`+0x1D0C` set), back toward 0 by 0.06
    /// once he is beyond 47 m; 0 for `SetType` 1; fed to the posture node.
    pub(super) fn update_posture(&mut self, t: &TargetInfo) {
        if self.posture_near {
            self.posture += (1.0 - self.posture) * 0.1;
            if t.dist2 > 2209.0 {
                self.posture_near = false;
            }
        } else {
            self.posture += -self.posture * 0.06;
            if t.dist2 <= 1600.0 {
                self.posture_near = true;
            }
        }
        if self.set_type == 1 {
            self.posture = 0.0;
            self.posture_near = false;
        }
        let p = self.posture * LEAN_RANGE;
        self.set_node_param(p);
    }

    /// `0x00AEAFE0`'s "Ray" probe (layer `0x19`): from 8 m behind RAY's head
    /// bone 6 to 15 m in front of it along RAY's facing; a hit counts
    /// `+0x1F9C` up and holds it for 10 frames (`+0x1FA0`), else it falls
    /// back to 0. DEVIATION: our stage has no collision layers; the probe
    /// skips the `musen` walls as RAY's other probes do.
    pub(super) fn probe_ahead(&mut self, world: &crate::collision::CollisionWorld) {
        let Some(head) = self.bone_pos(HEAD_TOP_BONE) else { return };
        let fwd = Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos());
        let from = head - fwd * 8.0;
        if world.raycast_except(from, fwd, 23.0, crate::collision::CollisionWorld::invisible_wall).is_some() {
            self.blocked_ahead += 1;
            self.blocked_hold = 10;
        } else {
            if self.blocked_hold != 0 {
                self.blocked_hold -= 1;
            }
            if self.blocked_hold == 0 {
                self.blocked_ahead = 0;
            }
        }
    }

    /// `+0x1CFC`: RAY has no right arm (`SetType` 4, `0x00AF6E90`).
    pub(super) fn armless(&self) -> bool {
        self.set_type == 4
    }

    /// `0x00AE9AB0` (the tail's think): its own cursor `+0x2020`; `SetType`
    /// 0 picks from the first row, else the second, or with its hit points
    /// at or below the battle parameter the third (by the far cursor); laser
    /// 2 once used becomes the head laser.
    pub(super) fn pattern_tail(&mut self) {
        const ROWS: [[u32; 8]; 3] = [[0x18, 3, 0x18, 0x14, 0xB, 0x14, 0x18, 3], [0x18, 0x1A, 0x18, 0x14, 0xB, 0x14, 0x18, 0x1A], [0x19, 0x1A, 0x19, 0x14, 0x19, 0x18, 0x19, 0x1A]];
        let i = (self.pattern[3] & 7) as usize;
        let a = if self.set_type == 0 {
            ROWS[0][i]
        } else {
            // DEVIATION: the third row's hit-point threshold
            // (`FUN_00FDBC60`, a battle parameter) is not traced; R-00's RAY
            // is `SetType` 0.
            let _ = ROWS[2];
            ROWS[1][i]
        };
        let a = if a == action::LASER2 && self.laser2_used { action::LASER } else { a };
        self.request(a, 0);
        self.pattern[3] = (self.pattern[3] + 1) % 8;
    }

    /// Plays a unit from frame `start` (`FUN_00AA4080`'s sixth argument;
    /// −1 elsewhere: the unit's own start).
    pub(super) fn play_from(&mut self, id: u32, blend: f32, speed: f32, start: f32) {
        if self.play(id, blend, speed) {
            if let Some(t) = self.motion.cur.as_mut() {
                t.frame = start;
            }
        }
    }

    pub(super) fn leap_end(&mut self, input: &TickIn) {
        let t = input.target;
        if !self.finished() {
            return;
        }
        self.set_wait();
        if t.abs_rel_yaw < 90.0 * DEG && t.hdist2 > 1600.0 {
            self.request(if self.laser2_used { action::LASER } else { action::LASER2 }, 0);
        }
        if t.abs_rel_yaw < 90.0 * DEG && t.hdist2 > 3600.0 && self.rng.int(0, 1) != 0 {
            self.request(action::CHARGE, 0);
        }
        if self.leap_from_prev == 3 && t.abs_rel_yaw < 90.0 * DEG && t.hdist2 > 1600.0 {
            self.request(action::CHARGE, 0);
        }
        if self.weak {
            self.request(action::LASER2, 0);
        }
    }

    /// Moves along the leap's Bézier: the path's x / z first follow where
    /// RAY was pushed since the last frame (`0x00AEBE20`), then RAY is put
    /// on the path at `[0x24A]`, which runs 0 → 2 at 2 / frames a frame.
    pub(super) fn follow_leap(&mut self, dt: f32) {
        let Some(mut c) = self.leap_curve else { return };
        let was = bezier2(&c, self.leap_prev_t);
        let drift = Vec3::new(self.body.pos.x - was.x, 0.0, self.body.pos.z - was.z);
        if self.leap_t > 0.0 {
            for p in &mut c {
                *p += drift;
            }
        }
        self.leap_curve = Some(c);
        let p = bezier2(&c, self.leap_t.min(2.0));
        self.leap_prev_t = self.leap_t;
        self.leap_t += 2.0 / self.leap_frames.max(1.0) * dt;
        self.body.pos = p;
        self.body.vel_y = 0.0;
        self.body.grounded = self.leap_t >= 2.0;
    }

    pub(super) fn charge_start(&mut self, dt: f32, turn_start: f32) {
        let _ = dt;
        if self.finished() {
            self.step = 3;
        }
        self.set_root_scale(self.timer2);
        if self.flag(0) {
            self.turn(0.3, 0.01 * DEG, turn_start);
        }
    }

    pub(super) fn charge_run(&mut self, input: &TickIn, rate: f32, per_frame: f32) {
        let t = input.target;
        let dt = input.time;
        self.timer -= dt;
        if t.abs_rel_yaw > 90.0 * DEG || self.timer < 0.0 {
            self.step = 5;
        }
        self.set_root_scale(self.timer2);
        // DEVIATION: the turn toward the `TOWER` object (`0xF0012`) when it
        // stands within 15° of Raiden's line is left out: `ba0012` is not in
        // the first fight's rooms.
        self.turn(rate, 0.01 * DEG, dt * per_frame);
    }

    pub(super) fn charge_brake(&mut self, dt: f32) {
        self.timer -= dt;
        let f = self.frame();
        if self.timer < 0.0 && f > 0.0 && f <= 5.0 {
            self.step = 7;
        }
        self.set_root_scale(self.timer2);
    }

    pub(super) fn charge_end(&mut self, input: &TickIn) {
        let t = input.target;
        if self.finished() {
            self.set_wait();
        }
        if self.flag(4) && t.dist2 > 100.0 {
            if t.rel_yaw > 45.0 * DEG {
                self.request(action::TURN_L90, 0);
            }
            if t.rel_yaw > 125.0 * DEG {
                self.request(action::TURN_L180, 0);
            }
            if t.rel_yaw < -45.0 * DEG {
                self.request(action::TURN_R90, 0);
            }
            if t.rel_yaw < -125.0 * DEG {
                self.request(action::TURN_R180, 0);
            }
        }
    }
}
