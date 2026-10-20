use super::*;

impl Ray {
    /// The action dispatcher (`0x00B016A0`).
    pub(super) fn execute(&mut self, input: &TickIn, out: &mut TickOut) {
        let dt = input.time;
        let t = input.target;
        // `0x00AC80A0` is called by every action that moves by its motion;
        // the scale is 1 unless the action says otherwise.
        self.set_root_scale(1.0);
        self.blade_area = None;
        match self.action {
            action::WAIT => {
                if self.step == 0 {
                    if self.weak {
                        self.play(0xDC, 0.267, 1.0);
                    } else {
                        self.play_pair(0x05, 0x06, 0.267, 1.0);
                    }
                    self.timer = self.wait_timer();
                    self.count = 0;
                    self.timer2 = 0.0;
                    self.step = 1;
                }
                if self.step == 1 {
                    self.update_posture(&t);
                    // Below Hard, Raiden within 22 m holds the wait 240 frames once.
                    if self.difficulty < 2 && self.count == 0 && t.hdist2 <= 484.0 {
                        self.count = 1;
                        self.timer = 240.0;
                    }
                }
                if self.timer > 0.0 {
                    // (The exe's frame delta is never exactly 1: the timer
                    // ends below zero.)
                    self.timer -= dt;
                    if self.timer <= 0.0 {
                        self.timer = -1e-3;
                    }
                }
            }
            action::WALK => self.walk(input),
            action::LEAP => self.leap(input),
            action::CHARGE => self.charge(input),
            action::MISSILES => self.missiles_shoulder(input),
            action::HOP => {
                // Inline (`0x00B016A0` case 5): unit `0x1E`, 10 frames of blend.
                if self.step == 0 {
                    self.play_from(0x1E, 0.1667, 1.0, 0.0);
                    self.step = 1;
                } else if self.finished() {
                    self.set_wait();
                }
            }
            action::HOP_BACK => {
                // `0x00AF1390`: the same unit at 1.3, pushed back along the
                // facing + π at its start by half the root motion's speed
                // (in `tick`); at its end the jump is requested, then the
                // wait (the last request wins).
                if self.step == 0 {
                    self.play_from(0x1E, 0.1667, 1.3, 0.0);
                    self.hop_yaw = wrap(self.yaw + std::f32::consts::PI);
                    self.step = 1;
                } else if self.finished() {
                    self.request(action::JUMP, 0);
                    self.set_wait();
                }
            }
            action::TURN_R90 | action::TURN_R180 | action::TURN_L90 | action::TURN_L180 => {
                // Inline: the posture pair at 0.9 (1.2 one in three) speed,
                // the root motion scaled 1.5 (1 near, `+0x1D0C`); turning
                // toward Raiden beyond 20 m in its `Flag0` bit-0 window.
                if self.step == 0 {
                    let (far, near) = match self.action {
                        action::TURN_R90 => (0x2B, 0x30),
                        action::TURN_R180 => (0x2D, 0x32),
                        action::TURN_L90 => (0x2C, 0x31),
                        _ => (0x2E, 0x33),
                    };
                    let speed = if self.rng.int(0, 2) == 1 { 1.2 } else { 0.9 };
                    self.play_pair(far, near, 0.267, speed);
                    self.timer = if self.posture_near { 1.0 } else { 1.5 };
                    self.step = 1;
                }
                if self.step == 1 {
                    self.update_posture(&t);
                    self.set_root_scale(self.timer);
                    if self.finished() {
                        self.set_wait();
                    }
                }
                if self.flag(0) && t.hdist2 > 400.0 {
                    self.turn(0.1, 0.01 * DEG, 1.0 * DEG);
                }
            }
            action::LASER => self.laser(input, out),
            action::ROAR => {
                // `0x00AF1FF0`: the posture pair `0008` / `0208`.
                if self.step == 0 {
                    self.play_pair(0x07, 0x08, 0.267, 1.0);
                    self.beam = None;
                    self.step = 1;
                }
                self.update_posture(&t);
                if self.finished() {
                    self.set_wait();
                    self.roar_cooldown = 3600.0;
                }
            }
            action::STOMP_R | action::STOMP_L => self.stomp(input),
            action::BARRAGE => self.barrage(input),
            action::ARM_SLAM => self.arm_slam(input),
            action::BLADE_SLAM => self.blade_slam(input),
            action::LASER2 => self.laser2(input),
            action::ARM_MISSILES => self.arm_missiles(input),
            action::ARM_MISSILES2 => self.arm_missiles2(input),
            action::TAIL | action::TAIL2 => self.tail(input),
            action::JUMP => self.jump(input),
            action::TAIL_HIT => self.reaction(0xA7, input),
            action::STAGGER => self.reaction(0xB0, input),
            action::LEG_L => self.reaction(0xB2, input),
            action::LEG_R => self.reaction(0xB3, input),
            action::ARM_STUCK => self.reaction(0xB1, input),
            action::QTE => self.qte(),
            action::PART_HEAD | action::PART_TAIL | action::PART_LFOOT | action::PART_RFOOT => self.sever(),
            action::ARMLESS => {
                if self.step == 0 {
                    // `0x00AF6980` step 0: `DAT_018A9EEC` = 0.
                    self.boss_flag = false;
                    self.play(0x10B, 0.0, 1.0);
                    self.step = 1;
                }
            }
            action::CUT | action::EVENT => {}
            _ => self.set_wait(),
        }
    }

    /// `0x00AF0630`: the walk — start (`0010` / `0210`), five loops, stop,
    /// all posture pairs; it turns toward Raiden 0.2° a frame at most while
    /// walking (`+0x1F90` is set every frame by the update `0x00B01870`; the
    /// route turn of `0x00A979D0` needs a route, RAY's set has none). At its
    /// end the roar follows when `+0x203C` is set.
    pub(super) fn walk(&mut self, input: &TickIn) {
        let t = input.target;
        match self.step {
            0 => {
                self.play_pair(0x10, 0x1F, 0.267, 1.0);
                self.timer = self.rng.int(1, 5) as f32 * 60.0;
                self.count = 0;
                self.step = 1;
            }
            1 => {
                self.update_posture(&t);
                if self.finished() {
                    self.step = 2;
                }
            }
            2 => {
                self.play_pair(0x11, 0x20, 0.0167, 1.0);
                self.step = 3;
            }
            3 => {
                self.update_posture(&t);
                if self.motion_end() {
                    self.count += 1;
                    if self.count > 4 {
                        self.step = 4;
                    }
                }
            }
            4 => {
                self.play_pair(0x12, 0x21, 0.5, 1.0);
                self.step = 5;
            }
            5 => {
                self.update_posture(&t);
                if self.finished() {
                    self.set_wait();
                }
            }
            _ => {}
        }
        if self.step < 4 {
            self.turn(0.1, 0.01 * DEG, 0.2 * DEG);
        }
    }

    /// `0x00AFD4E0`: the leap. `0060` (from frame 110 along the path),
    /// `0061` in the air, `0062` landing. The point: Raiden's position moved
    /// `Lcg(−10, 10)` m along the line from RAY to him (`0x00AFB020` looks for
    /// a route point first; RAY's set has none — `pa15_path.bin` is empty);
    /// weak, an end of the arena (`(95, 10.17, 74)` or `(105, 10.4, −77.52)`).
    /// The path is the two-segment Bézier of `0x00AFB2B0` over 60 frames
    /// (plus half a frame per metre beyond 30 m). Afterwards: laser 2 (the
    /// head laser once it was used) beyond 40 m ahead, a charge one in two
    /// beyond 60 m or when the leap replaced a charge, laser 2 when weak.
    pub(super) fn leap(&mut self, input: &TickIn) {
        let t = input.target;
        match self.step {
            0 => {
                self.play(0x0A, 0.267, 1.0);
                self.timer = 600.0;
                self.timer2 = 20.0;
                self.count = 0;
                let line = (t.pos - self.body.pos).normalize_or(Vec3::Z);
                let mut to = t.pos + line * self.rng.int(-10, 10) as f32;
                if self.weak {
                    self.timer2 = 28.0;
                    to = if self.body.pos.z <= 0.0 { Vec3::new(95.0, 10.17, 74.0) } else { Vec3::new(105.0, 10.4, -77.52) };
                }
                self.saved = to;
                self.leap_t = 0.0;
                self.leap_prev_t = 0.0;
                self.leap_from_prev = self.leap_from;
                self.leap_from = -1;
                self.leap_curve = None;
                self.path = None;
                let d = Vec2::new(to.x - self.body.pos.x, to.z - self.body.pos.z).length();
                self.leap_frames = 60.0;
                if d > 30.0 {
                    self.leap_frames = (d - 30.0) * 0.5 + 60.0;
                }
                self.step = 1;
            }
            1 => {
                // From frame 110 of `0060` (`0x00A950A0`).
                if self.frame() > 110.0 && self.leap_curve.is_none() {
                    self.leap_curve = Some(leap_curve(self.body.pos, self.saved));
                }
                if self.leap_curve.is_some() {
                    self.follow_leap(input.time);
                }
                if self.finished() {
                    self.step = 2;
                }
            }
            2 => {
                self.play(0x0B, 0.0333, 1.0);
                self.step = 3;
                self.follow_leap(input.time);
                if self.leap_t >= 2.0 {
                    self.step = 4;
                }
            }
            3 => {
                self.follow_leap(input.time);
                if self.leap_t >= 2.0 {
                    self.step = 4;
                }
            }
            4 => {
                self.play(0x0C, 0.0833, 1.0);
                self.leap_curve = None;
                self.step = 5;
                self.leap_end(input);
            }
            5 => self.leap_end(input),
            _ => {}
        }
        if self.step == 3 {
            self.turn(0.1, 0.01 * DEG, 2.0 * DEG);
            if self.weak {
                self.turn(0.2, 0.01 * DEG, 8.0 * DEG);
            }
        }
    }


    /// `0x00AEBF20`: the charge. Parried (`+0x1F98`) once running: the
    /// stagger and the head's part-QTE window (`+0x204C` = `0xC`, 10 frames
    /// of delay, 60 frames, phase flag 0x2D) unless the head is cut through.
    /// `2100` (blend 16 frames) turning in (0.3 a frame, 7° / 10° / 14°),
    /// the run `2101` up to 480 frames turning (0.1 / 0.12 / 0.15 a frame,
    /// 0.5° / 1° / 2° × dt) until Raiden is behind or the "Ray" probe was
    /// blocked (the think), 20 frames, then `2102` once the run's phase is in
    /// its first 5 frames; the root motion scaled 1.15 / 1.3 on Hard and
    /// above with Raiden beyond 55 / 80 m. Afterwards the turns toward him.
    pub(super) fn charge(&mut self, input: &TickIn) {
        let t = input.target;
        let dt = input.time;
        if self.step != 0 && self.parried_flag {
            self.request(action::STAGGER, 0);
            self.body_breaks = 0;
            self.parry_window(0xC);
            return;
        }
        let (turn_start, rate, per_frame) = match self.difficulty {
            2 => (10.0 * DEG, 0.12, 1.0 * DEG),
            d if d > 2 => (14.0 * DEG, 0.15, 2.0 * DEG),
            _ => (7.0 * DEG, 0.1, 0.5 * DEG),
        };
        if self.step == 0 {
            self.count2 = 0;
            self.step = 1;
        }
        match self.step {
            1 => {
                self.play(0x16, 0.267, 1.0);
                self.timer = 600.0;
                self.timer2 = 1.0;
                if self.difficulty > 1 {
                    if t.hdist2 > 3025.0 {
                        self.timer2 = 1.15;
                    }
                    if t.hdist2 > 6400.0 {
                        self.timer2 = 1.3;
                    }
                }
                self.parried_flag = false;
                self.count = 0;
                self.step = 2;
                self.charge_start(dt, turn_start);
            }
            2 => self.charge_start(dt, turn_start),
            3 => {
                self.play(0x17, 0.0, 1.0);
                self.timer = 480.0;
                self.step = 4;
                self.charge_run(input, rate, per_frame);
            }
            4 => self.charge_run(input, rate, per_frame),
            5 => {
                self.step = 6;
                self.timer = 20.0;
                self.charge_brake(dt);
            }
            6 => self.charge_brake(dt),
            7 => {
                self.play(0x18, 0.267, 1.0);
                self.count2 += 1;
                self.timer = 600.0;
                self.step = 8;
                self.charge_end(input);
            }
            8 => self.charge_end(input),
            _ => {}
        }
    }

    /// Tube direction and position of a missile bone.
    pub(super) fn tube(&self, id: i16) -> Option<(Vec3, Vec3)> {
        let m = self.bone_world(id)?;
        Some((m.w_axis.truncate(), m.z_axis.truncate().normalize_or_zero()))
    }

    /// `0x00AF0AC0`: `0080`; from frame 15, a missile every 5 frames from
    /// the shoulder tubes, two salvos of six (`0x3B002`, param `0x14`,
    /// 1 m a frame, range 800): the first around where RAY stood (±5 m), the
    /// second on Raiden (±1 m, three times in four ±5 more). At its end,
    /// with the cooldown over and Raiden beyond 40 m within ±50°: the tail,
    /// then one in three each the charge and the barrage.
    pub(super) fn missiles_shoulder(&mut self, input: &TickIn) {
        let t = input.target;
        let dt = input.time;
        match self.step {
            0 => {
                self.play(0x1D, 0.267, 1.0);
                self.timer2 = 0.0;
                self.count = 0;
                self.count2 = 0;
                self.saved = self.body.pos;
                self.step = 1;
            }
            1 => {
                self.timer2 -= dt;
                if self.frame() >= 15.0 && self.timer2 < 0.0 && self.count2 < 2 {
                    if let Some((from, dir)) = self.tube(SHOULDER_TUBES[self.count as usize % 6]) {
                        let mut target = self.saved + Vec3::new(self.rng.float(-5.0, 5.0), 0.0, self.rng.float(-5.0, 5.0));
                        if self.count2 & 1 != 0 {
                            target = t.pos + Vec3::new(self.rng.float(-1.0, 1.0), 0.0, self.rng.float(-1.0, 1.0));
                            if self.rng.int(0, 3) != 0 {
                                target += Vec3::new(self.rng.float(-5.0, 5.0), 0.0, self.rng.float(-5.0, 5.0));
                            }
                        }
                        self.missiles.push(MissileReq { from, dir, target, param: 0x14, speed: 1.0, kind: MissileKind::Shoulder, range: 800.0, damage: None });
                    }
                    self.count += 1;
                    self.timer2 = 5.0;
                    if self.count > 5 {
                        self.count2 += 1;
                        self.count = 0;
                    }
                }
                if self.finished() {
                    self.set_wait();
                    if self.cooldown < 0.0 && t.hdist2 > 1600.0 && t.abs_rel_yaw < 50.0 * DEG {
                        self.request(action::TAIL, 0);
                        if self.rng.int(0, 2) == 1 {
                            self.request(action::CHARGE, 0);
                        }
                        if self.rng.int(0, 2) == 1 {
                            self.request(action::BARRAGE, 0);
                        }
                    }
                }
            }
            _ => {}
        }
        self.turn(0.1, 0.01 * DEG, 0.2 * DEG);
    }

    /// `0x00AF95F0`: the head laser. `2020` with RAY's own effect 4 (the
    /// charge glow on `+0x1590`), turning 3° a frame beyond 20 m; `2021`
    /// (30 frames at most, 1° a frame); `2022`: at frames 60 and 268 the
    /// glow stops and the beam bullet starts (param `0x15`, hit `0xBA`; flag
    /// 0x30 / 0x31), ending at 207 and 450; no turning while it fires.
    pub(super) fn laser(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = input.target;
        let dt = input.time;
        match self.step {
            0 => {
                self.play(0x70, 0.267, 1.0);
                self.beam = None;
                out.effects.push(4);
                self.step = 1;
                self.laser_aim(&t);
            }
            1 => self.laser_aim(&t),
            2 => {
                self.play(0x71, 0.0833, 1.0);
                self.timer = 30.0;
                self.step = 3;
                self.laser_hold(&t, dt);
            }
            3 => self.laser_hold(&t, dt),
            4 => {
                self.play(0x72, 0.0833, 1.0);
                self.step = 5;
                self.laser_fire();
            }
            5 => self.laser_fire(),
            _ => {}
        }
    }
}
