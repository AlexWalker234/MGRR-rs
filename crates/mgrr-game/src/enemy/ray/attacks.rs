use super::*;

impl Ray {
    /// A part-QTE window opened by a parried attack (`+0x204C` = kind,
    /// `+0x2054` = 10, `+0x2050` = 60, phase flag 0x2D): no slow, no glow,
    /// skipped once the part's cuts are done (`open_qte`).
    pub(super) fn parry_window(&mut self, kind: u32) {
        self.open_qte(kind, false, false);
    }

    pub(super) fn laser_aim(&mut self, t: &TargetInfo) {
        if self.finished() {
            self.step = 2;
        }
        if t.present && t.hdist2 > 400.0 {
            self.turn(0.1, 0.01 * DEG, 3.0 * DEG);
        }
    }

    pub(super) fn laser_hold(&mut self, t: &TargetInfo, dt: f32) {
        self.timer -= dt;
        if self.finished() || self.timer < 0.0 {
            self.step = 4;
        }
        if t.present && t.hdist2 > 400.0 {
            self.turn(0.1, 0.01 * DEG, 1.0 * DEG);
        }
    }

    pub(super) fn laser_fire(&mut self) {
        if self.crossed(60.0) || self.crossed(268.0) {
            self.fx_stop.push((4, 60.0));
            if self.beam.is_none() {
                self.laser_flag();
            }
            self.beam = Some(Beam { param: 0x15, aim: None });
        }
        if self.crossed(207.0) || self.crossed(450.0) {
            self.beam = None;
        }
        if self.finished() {
            self.beam = None;
            self.set_wait();
            self.arm_cooldown(60.0);
        }
    }

    pub(super) fn stomp_lift(&mut self, foot_d: f32, stop: f32) {
        self.set_root_scale(0.9);
        if self.finished() {
            self.count -= 1;
            // (The exe goes to the recovery whatever the count: the second
            // stomp is never reached from here.)
            let _ = (foot_d, stop);
            self.step = 4;
        }
    }

    pub(super) fn stomp_down(&mut self, foot_d: f32, stop: f32) {
        if self.finished() {
            self.step = 4;
            self.count -= 1;
            if self.count > 0 {
                self.step = 2;
            }
            if foot_d > stop || self.hit_target {
                self.step = 4;
            }
        }
    }

    pub(super) fn stomp_end(&mut self) {
        if self.finished() {
            self.set_wait();
            self.arm_cooldown(60.0);
        }
    }

    pub(super) fn barrage_mark(&mut self, t: &TargetInfo, dt: f32) {
        self.timer -= dt;
        if self.timer < 0.0 {
            self.step = 4;
        }
        self.timer2 -= dt;
        if self.timer2 >= 0.0 || self.marks.len() > 5 {
            return;
        }
        self.timer2 += 4.0;
        let away = (self.body.pos - t.pos).with_y(0.0).normalize_or(Vec3::Y);
        let d = self.rng.float(0.0, 3.0) + 5.0;
        let mut p = t.pos + away * d;
        p.x += self.rng.float(-8.0, 8.0);
        p.z += self.rng.float(-8.0, 8.0);
        self.marks.push(p);
        self.effects_out.push((0xC4, p));
    }

    pub(super) fn barrage_fire(&mut self, dt: f32) {
        self.timer2 -= dt;
        if self.timer2 < 0.0 && (self.count as usize) < self.marks.len().min(6) {
            let i = self.count as usize;
            if let Some((from, dir)) = self.tube(SHOULDER_TUBES[i % 6]) {
                self.missiles.push(MissileReq { from, dir, target: self.marks[i], param: 0x14, speed: 1.0, kind: MissileKind::Shoulder, range: 800.0, damage: None });
            }
            self.set_flag(flag::BARRAGE);
            self.count += 1;
            self.timer2 = 3.0;
        }
        self.timer -= dt;
        if self.timer < 0.0 {
            self.step = 6;
        }
    }

    pub(super) fn barrage_end(&mut self) {
        if self.finished() {
            self.set_wait();
            self.arm_cooldown(60.0);
        }
    }

    pub(super) fn blade_slam_swing(&mut self, t: &TargetInfo) {
        if self.set_type != 3 && self.flag(0x19) {
            self.blade_area = self.bone_world(PARTNER_BONE).map(|m| m.transform_point3(Vec3::new(0.0, 0.0, 8.7)));
        }
        if self.flag(10) && t.present {
            if let Some(m) = self.bone_world(PARTNER_BONE) {
                let tip = m.transform_point3(Vec3::new(0.0, 0.0, 8.7));
                if Vec2::new(tip.x - t.pos.x, tip.z - t.pos.z).length() < 16.0 {
                    self.slow = Some((60.0, 0.01));
                }
            }
        }
        if self.finished() {
            self.step = 3;
            if self.set_type == 3 {
                self.step = 5;
                self.set_flag(0x13);
            }
        }
    }

    pub(super) fn blade_slam_end(&mut self) {
        if self.finished() {
            self.set_wait();
            self.arm_cooldown(60.0);
        }
    }

    pub(super) fn laser2_aim(&mut self, t: &TargetInfo, dt: f32) {
        self.timer -= dt;
        if self.timer < 0.0 {
            self.step = 4;
        }
        let away = (t.pos - self.body.pos).with_y(0.0).normalize_or(Vec3::Y);
        let want = t.pos + away * 10.0;
        let mut d = (want - self.aim) * 0.1;
        if d.length_squared() > 9.0 {
            d = d.normalize() * 3.0;
        }
        self.aim += d;
    }

    pub(super) fn laser2_sweep(&mut self, t: &TargetInfo, dt: f32) {
        self.aim.x += self.aim_vel.x * dt;
        self.aim.z += self.aim_vel.z * dt;
        self.aim_vel *= 1.02f32.powf(dt);
        self.timer2 = wrap(self.timer2 + dt * 2.0 * DEG);
        let to = (t.pos - self.aim).normalize_or(Vec3::Y);
        self.aim.x += to.x * 0.03 * dt;
        self.aim.z += to.z * 0.03 * dt;
        self.beam = Some(Beam { param: 0x16, aim: Some(self.aim) });
        self.timer -= dt;
        if self.timer < 0.0 {
            self.step = 8;
            self.count3 -= 1;
            if self.count3 < 1 || t.hdist2 <= 625.0 {
                self.step = 10;
            }
            if self.weak {
                self.step = 8;
            }
        }
    }

    pub(super) fn arm_missiles_fire(&mut self, t: &TargetInfo, dt: f32) {
        self.timer2 -= dt;
        if self.timer2 < 0.0 {
            self.set_flag(flag::ARM_MISSILES);
            if let Some((from, dir)) = self.tube(ARM_PODS[self.count as usize % 16]) {
                self.missiles.push(MissileReq { from, dir, target: t.pos, param: 0x13, speed: 2.0, kind: MissileKind::Arm, range: 800.0, damage: None });
            }
            self.count = (self.count + 1) % 16;
            self.timer2 = if self.set_type == 0 { 20.0 } else { 15.0 };
        }
        self.timer -= dt;
        if self.timer < 0.0 {
            self.step = 4;
        }
    }

    /// `0x00AF4780` (0x1A): the short volley, one unit `2064`: in its frames
    /// 100..260 one missile every 15 frames from the pods `0x806`.. once
    /// round (16; `0x3B003`, bullet kind 2 — 3 with `SetType` 3 —, param
    /// `0x13`, flag 0x3B); at its end the wait (the blade slam with `SetType`
    /// 3). It turns 0.06 a frame, ≤ 4°·dt, in `Flag0` bit 0.
    /// DEVIATION: bullet kind 2 (a rising, slowing homing missile, inline
    /// in `0x00AE8970`) flies as kind 4 (`MissileKind::Arm`).
    pub(super) fn arm_missiles2(&mut self, input: &TickIn) {
        let t = input.target;
        let dt = input.time;
        if self.step == 0 {
            self.play(0x86, 0.267, 1.0);
            self.beam = None;
            self.timer2 = 0.0;
            self.count = 0;
            self.count2 = 0;
            self.step = 1;
        }
        if self.step == 1 {
            if self.finished() {
                self.set_wait();
                self.cooldown = by_difficulty(self.difficulty, 60.0, 30.0, 6.0);
                if self.set_type == 3 {
                    self.request(action::BLADE_SLAM, 0);
                }
            }
            let f = self.frame();
            if f > 100.0 && f <= 260.0 {
                self.set_flag(flag::ARM_MISSILES);
                self.timer2 -= dt;
                if self.timer2 < 0.0 && self.count2 == 0 {
                    if let Some((from, dir)) = self.tube(ARM_PODS[self.count as usize % 16]) {
                        self.missiles.push(MissileReq { from, dir, target: t.pos, param: 0x13, speed: 2.0, kind: MissileKind::Arm, range: 800.0, damage: None });
                    }
                    self.count += 1;
                    self.timer2 = 15.0;
                    if self.count > 15 {
                        self.count2 = 1;
                    }
                }
            }
        }
        if self.flag(0) && t.present {
            self.turn(0.06, 0.01 * DEG, dt * 4.0 * DEG);
        }
    }

    /// Step 4 of the jump: another jump (step 1) or the press (step 5) by
    /// the jumps left, the angle and the distance (the last request wins).
    pub(super) fn jump_land(&mut self, t: &TargetInfo) {
        let press_check = |s: &mut Self| {
            if s.count < 2 && s.flag(4) && t.abs_rel_yaw < 40.0 * DEG && t.dist2 > 625.0 {
                s.request(action::JUMP, 5);
            }
        };
        if self.count < 1 {
            press_check(self);
        } else {
            if self.flag(4) && t.abs_rel_yaw < 120.0 * DEG && t.dist2 <= 900.0 {
                self.request(action::JUMP, 1);
                if self.count < 2 {
                    self.request(action::JUMP, 5);
                }
            }
            if self.count < 1 || !self.flag(4) || t.abs_rel_yaw >= 60.0 * DEG || t.dist2 > 1444.0 {
                press_check(self);
            } else if self.count < 2 {
                if self.rng.int(0, 1) != 0 {
                    self.request(action::JUMP, 5);
                }
                press_check(self);
            }
        }
        if self.finished() {
            self.set_wait();
            self.cooldown = by_difficulty(self.difficulty, 180.0, 60.0, 6.0);
        }
    }

    /// `0x00AE97E0` (every frame after the actions): the motion's flags
    /// switch hit bodies off for Raiden's blows (`0x008F0450(name, 0x10000,
    /// on)`): `Flag1` bit 0x32 the arms' (`hand`, `kata`), 0x33 the tail's,
    /// 0x34 the body's and core's. Matched by substring of the body's name
    /// (`em0200_COL._<bone>_<part>`).
    pub fn hurtbox_on(&self, part: &str) -> bool {
        let name = format!("_{part}");
        if self.flag(0x32) && (name.contains("hand") || name.contains("kata")) {
            return false;
        }
        if self.flag(0x33) && name.contains("tail") {
            return false;
        }
        if self.flag(0x34) && (name.contains("_body") || name.contains("_core")) {
            return false;
        }
        true
    }

    /// `0x00AE9670` (vtable `+0x1A4`): the result of one of RAY's attacks on
    /// Raiden — landed (`+0x1D1C` / `+0x1D20`), or parried with hit kind
    /// `0xAF`..`0xB5` (`+0x1F98`).
    pub fn attack_result(&mut self, no: u32, landed: bool, parried: bool) {
        if landed {
            self.hit_target = true;
        }
        if parried && hit_kind(no).is_some_and(|k| (0xAF..=0xB5).contains(&k)) {
            self.parried_flag = true;
        }
    }

    /// Event 0x10 on RAY (`0x00AE8F30`): the QTE `0x2F`; the sword, its
    /// arm's and hand's hit bodies off.
    pub fn start_qte1(&mut self) {
        self.beam = None;
        self.path = None;
        self.leap_curve = None;
        self.cut_region = 0x10;
        self.event = Some(RayEvent::Qte1);
        self.request(action::QTE, 0);
    }
}
