use super::*;

impl Ray {
    /// `0x00AFDCF0` (0x12) / `0x00AFE400` (0x13): the stomp. Parried
    /// (`+0x1F98`) in steps 3..5: the leg reaction (`0x28` / `0x29`) and the
    /// leg's part-QTE window (`0x10` / `0xE`, 10 frames of delay). Else the
    /// 3-child node "RHUMITUKE" / "LHUMITUKE" — near, mid, far (`2234` /
    /// `2230` / `2238`, left `2244` / `2240` / `2248`) — lift and stomp, one
    /// or (one in four) two stomps, recover; the root motion at 0.9 while
    /// lifting. The node's parameter follows the stomping foot's distance
    /// to Raiden (bone `0x20` for 0x12, `0x2B` for 0x13; 0 near .. 2 far,
    /// eased 0.3 a frame in `Flag0` bit 0) and RAY turns so that its
    /// locator `0xF00` points at Raiden (0.1 a frame, ≤ 3°), both until an
    /// attack of RAY's hit Raiden (`+0x1D20`).
    pub(super) fn stomp(&mut self, input: &TickIn) {
        let right = self.action == action::STOMP_R;
        if (3..=5).contains(&self.step) && self.parried_flag {
            self.request(if right { action::LEG_L } else { action::LEG_R }, 0);
            // `0x00AFDD3B` / `0x00AFE44B`: the stomp effect's controller.
            self.ctl_stops_out.push((ctl::STOMP, 10.0));
            self.body_breaks = 0;
            self.parry_window(if right { 0x10 } else { 0xE });
            return;
        }
        let t = input.target;
        // The exe measures 0x12's stomp from bone 0x20 and 0x13's from 0x2B.
        let foot = if right { LEFT_FOOT } else { RIGHT_FOOT };
        let (near, mid, far) = if right { (0x55u32, 0x52u32, 0x58u32) } else { (0x5E, 0x5B, 0x61) };
        let (d_min, d0, d1, d2, k0, k1, stop) = if right { (9.873, 10.97, 19.4, 30.75, 0.118624, 0.0881057, 35.75) } else { (11.988, 13.32, 25.85, 37.4, 0.0798085, 0.0865801, 42.4) };
        let foot_pos = self.bone_pos(foot);
        let foot_d = foot_pos.map_or(0.0, |p| Vec2::new(p.x - t.pos.x, p.z - t.pos.z).length());
        match self.step {
            0 => {
                self.blend_w = 1.0;
                self.play_triple(near, mid, far, 0.5);
                // `0x00AFB740`: after `+0x3010`'s stop (fade 10), RAY's EST
                // `0xCE` on the locator `0xF00`, controller `+0x3010`
                // (`0x00DFFB20`), motion-bound (`0x00A8C930`, no handle).
                self.ctl_stops_out.push((ctl::STOMP, 10.0));
                self.ctl_fx_out.push(super::super::em0010::CtlFx::on_bone(0xCE, ctl::STOMP, PARTNER_BONE, Vec3::ZERO));
                self.count = if self.rng.int(0, 3) == 1 { 2 } else { 1 };
                self.hit_target = false;
                self.beam = None;
                self.parried_flag = false;
                self.step = 1;
                self.stomp_lift(foot_d, stop);
            }
            1 => self.stomp_lift(foot_d, stop),
            2 => {
                self.play_triple(near + 1, mid + 1, far + 1, 0.0833);
                self.step = 3;
                self.stomp_down(foot_d, stop);
            }
            3 => self.stomp_down(foot_d, stop),
            4 => {
                // `0x00AFE108`: the stomp effect stops (fade 10).
                self.ctl_stops_out.push((ctl::STOMP, 10.0));
                self.play_triple(near + 2, mid + 2, far + 2, 0.0833);
                self.step = 5;
                self.stomp_end();
            }
            5 => self.stomp_end(),
            _ => {}
        }
        if self.flag(0) && !self.hit_target && foot_d > d_min {
            let mut w = self.blend_w;
            if foot_d < d0 {
                w = 0.0;
            }
            if foot_d > d2 {
                w = 2.0;
            }
            if foot_d >= d0 && foot_d < d1 {
                w = (foot_d - d0) * k0;
            }
            if foot_d >= d1 && foot_d < d2 {
                w = (foot_d - d1) * k1 + 1.0;
            }
            self.blend_w += (w - self.blend_w) * 0.3;
        }
        self.set_node_param((self.blend_w - 1.0) * LEAN_RANGE);
        if self.flag(0) && !self.hit_target {
            if let Some(loc) = self.bone_pos(PARTNER_BONE) {
                let off = wrap((loc.x - self.body.pos.x).atan2(loc.z - self.body.pos.z) - self.yaw);
                let want = wrap((t.pos.x - self.body.pos.x).atan2(t.pos.z - self.body.pos.z) - off);
                self.yaw = turn_toward(self.yaw, want, 0.1, 3.0 * DEG, 0.1 * DEG);
            }
        }
    }

    /// `0x00AFEB10`: the marked barrage. `2000`; `2001` marks six points
    /// every 4 frames for 39 frames, each 5–8 m from Raiden toward RAY and
    /// ±8 m, with the pack's effect `0xC4` on it; `2001` again firing one
    /// shoulder missile (kind 6, param `0x14`) at each mark every 3 frames
    /// (78 frames), each stopping its mark; flag 0x2F; `2002`.
    pub(super) fn barrage(&mut self, input: &TickIn) {
        let t = input.target;
        let dt = input.time;
        match self.step {
            0 => {
                self.play(0x69, 0.267, 1.0);
                self.beam = None;
                self.step = 1;
            }
            1 => {
                if self.finished() {
                    self.step = 2;
                }
            }
            2 => {
                self.play(0x6A, 0.0, 1.0);
                self.timer2 = 4.0;
                self.timer = 39.0;
                self.marks.clear();
                self.step = 3;
                self.barrage_mark(&t, dt);
            }
            3 => self.barrage_mark(&t, dt),
            4 => {
                self.play(0x6A, 0.0, 1.0);
                self.timer = 78.0;
                self.count = 0;
                self.timer2 = 0.0;
                self.step = 5;
                self.barrage_fire(dt);
            }
            5 => self.barrage_fire(dt),
            6 => {
                self.play(0x6B, 0.0833, 1.0);
                self.step = 7;
                self.barrage_end();
            }
            7 => self.barrage_end(),
            _ => {}
        }
    }

    /// `0x00AF2480`: the arm slam (`2400` from frame 0, `2401` at ×2, `2402`
    /// at ×1.4). Parried (`+0x1F98`) in steps 1..5: stuck (`0x2A`). In
    /// `Flag0` bit 10 it closes in: during `2400` to 30 m of Raiden (1 % of
    /// the gap a frame), during `2402` to 35 m (0.1 %) and back out to 33 m
    /// (1 %). It turns 5° a frame toward Raiden beyond 15 m and 5°.
    pub(super) fn arm_slam(&mut self, input: &TickIn) {
        if (1..6).contains(&self.step) && self.parried_flag {
            self.body_breaks = 0;
            self.request(action::ARM_STUCK, 0);
            return;
        }
        let t = input.target;
        let dt = input.time;
        match self.step {
            0 => {
                self.play_from(0x74, 0.0833, 1.0, 0.0);
                self.beam = None;
                self.parried_flag = false;
                self.step = 1;
            }
            2 => {
                self.play_from(0x75, 0.0, 2.0, 0.0);
                self.step = 3;
            }
            4 => {
                self.play_from(0x76, 0.0833, 1.4, 0.0);
                self.step = 5;
            }
            _ => {}
        }
        match self.step {
            1 | 3 => {
                if self.finished() {
                    self.step += 1;
                }
            }
            5 => {
                if self.finished() {
                    self.set_wait();
                    self.arm_cooldown(60.0);
                }
            }
            _ => {}
        }
        if self.flag(10) {
            let d = (self.body.pos - t.pos).with_y(0.0);
            let len = d.length();
            let n = d.normalize_or(Vec3::Y);
            if self.step == 1 && len * len > 900.0 {
                self.body.pos += n * (30.0 - len) * 0.01 * dt;
            }
            if self.step == 5 {
                if len * len > 1225.0 {
                    self.body.pos += n * (35.0 - len) * 0.001 * dt;
                }
                if len * len < 1089.0 {
                    self.body.pos += n * (33.0 - len) * 0.01 * dt;
                }
            }
        }
        let hd = Vec2::new(self.body.pos.x - t.pos.x, self.body.pos.z - t.pos.z).length();
        if hd >= 15.0 && self.flag(0) && t.abs_rel_yaw > 5.0 * DEG {
            self.turn(0.1, 0.01 * DEG, 5.0 * DEG);
        }
    }

    /// `0x00AF2B30`: the blade-arm slam `2440` → `2442`. Flag 0x15. In its
    /// `Flag0` bit 0x19 window RAY carries a QTE area (kind `0x14`, type 9:
    /// Raiden's B + Y, `+0xE74`) at its locator `0xF00` + (0, 0, 8.7), radius
    /// 14, height 2.5 (`crate::boss`); in bit 10, with the blade tip there
    /// within 16 m of Raiden, the world slows (`FUN_00B7AB80(60, 0.01)`).
    /// In bit 0 the locator homes on Raiden (a tenth of the gap, at most
    /// 0.1 m a frame) and RAY turns hard (0.3 a frame, ≤ 16°). The parry of
    /// its `No` 0x10 (hit kind `0xB5`) is the other way into the QTE
    /// (`parried`).
    pub(super) fn blade_slam(&mut self, input: &TickIn) {
        let t = input.target;
        if self.step == 0 {
            self.step = 1;
            self.count = self.rng.int(0, 1) + 1;
            self.parried_flag = false;
            self.set_flag(flag::BLADE_SLAM);
        }
        match self.step {
            1 => {
                self.play(0x98, 0.267, 1.0);
                self.beam = None;
                self.step = 2;
                self.blade_slam_swing(&t);
            }
            2 => self.blade_slam_swing(&t),
            3 => {
                self.play(0x9A, 0.0167, 1.0);
                self.step = 4;
                self.blade_slam_end();
            }
            4 => self.blade_slam_end(),
            5 => {
                // `SetType` 3: the QTE starts by itself.
                self.event = Some(RayEvent::Qte1);
                self.request(action::QTE, 0);
                return;
            }
            _ => {}
        }
        if self.flag(0) {
            if let Some(p) = self.bone_pos(PARTNER_BONE) {
                let mut d = (t.pos - p).with_y(0.0) * 0.1;
                if d.length_squared() > 0.01 {
                    d = d.normalize() * 0.1;
                }
                self.body.pos += d;
            }
            self.turn(0.3, 0.01 * DEG, 16.0 * DEG);
        }
    }

    /// `Em0200_actLaser` / `actLaser2` when the beam bullet is created: phase
    /// flag 0x30, or 0x31 when 0x30 is already up (`0x00C81C60`).
    pub(super) fn laser_flag(&mut self) {
        self.set_flag(if self.lasered { flag::LASER_AGAIN } else { flag::LASER });
        self.lasered = true;
    }

    /// Queues a phase flag for the trigger system (drained every tick by
    /// `radio::collect_flags`).
    pub(super) fn set_flag(&mut self, f: u32) {
        if !self.flags.contains(&f) {
            self.flags.push(f);
        }
    }


    /// `0x00AF3100`: the sweeping laser. `2026` (head IK limits set, laser 2
    /// marked used, two sweeps); `2027` for 15 frames: the aim point
    /// (`+0x1570`) moves a tenth of the way (≤ 3 m a frame) toward 10 m
    /// beyond Raiden on RAY's line; `2028` fires (bullet `0x35`, param
    /// `0x16`, flag 0x30 / 0x31, the glow on `+0x1590` stopped); `2029` for
    /// 180 frames: the aim drifts by a velocity set at 0.2 m a frame toward
    /// Raiden, growing 1.02^dt, and creeps 0.03 m a frame toward him; then
    /// another sweep (`2027` 30 frames) unless the sweeps are used up or
    /// Raiden is within 25 m — weak, always — else `202A`.
    pub(super) fn laser2(&mut self, input: &TickIn) {
        let t = input.target;
        let dt = input.time;
        match self.step {
            0 => {
                self.play(0x7C, 0.267, 1.0);
                self.beam = None;
                self.count3 = 2;
                self.laser2_used = true;
                self.step = 1;
                self.laser2_limits(true);
            }
            1 => {
                if self.finished() {
                    self.step = 2;
                }
            }
            2 => {
                self.play(0x7D, 0.267, 1.0);
                self.timer = 15.0;
                self.count = 0;
                self.aim = t.pos;
                self.step = 3;
                self.laser2_aim(&t, dt);
            }
            3 => self.laser2_aim(&t, dt),
            4 => {
                self.play(0x7E, 0.0, 1.0);
                self.fx_stop.push((4, 30.0));
                if self.beam.is_none() {
                    self.laser_flag();
                }
                self.beam = Some(Beam { param: 0x16, aim: Some(self.aim) });
                self.step = 5;
            }
            5 => {
                if self.finished() {
                    self.step = 6;
                }
            }
            6 => {
                self.play(0x7F, 0.0, 1.0);
                self.timer = 180.0;
                self.count = 0;
                let to = t.pos - self.aim;
                self.aim_vel = to.normalize_or(Vec3::Y) * 0.2;
                self.timer2 = 0.0;
                self.step = 7;
                self.laser2_sweep(&t, dt);
            }
            7 => self.laser2_sweep(&t, dt),
            8 => {
                self.play(0x7D, 0.0833, 1.0);
                self.timer = 30.0;
                self.count = 0;
                self.beam = None;
                self.step = 9;
            }
            9 => {
                self.timer -= dt;
                if self.timer < 0.0 {
                    self.step = 2;
                }
            }
            10 => {
                self.play(0x80, 0.0833, 1.0);
                self.beam = None;
                self.step = 11;
            }
            11 => {
                if self.finished() {
                    self.set_wait();
                    self.arm_cooldown(60.0);
                    self.laser2_limits(false);
                }
            }
            _ => {}
        }
        // `0x00AF3100`: the saved point (`+0x1570`, the aim) is looked at
        // in steps 3, 5, 9 (2 frames on) and 7 (10).
        match self.step {
            3 | 5 | 9 => self.look_hold = 2.0,
            7 => self.look_hold = 10.0,
            _ => {}
        }
        if matches!(self.step, 1 | 5) && t.present && t.hdist2 > 400.0 {
            self.turn(0.1, 0.01 * DEG, 3.0 * DEG);
        }
    }

    /// `0x00AF3100` steps 0 / 0xB: the head controllers' limits for the
    /// laser 2 (pitch 9 / 25 / 25 degrees down, yaw 6 / 25 / 25 either way,
    /// 1 degree a frame) and back (`0x00AF6E90`'s, half a degree a frame).
    pub(super) fn laser2_limits(&mut self, wide: bool) {
        let (p, y, step): ([f32; 3], [f32; 3], f32) = if wide {
            ([0.157_079_64, 0.436_332_32, 0.436_332_32], [0.104_719_76, 0.436_332_32, 0.436_332_32], 0.017_453_292)
        } else {
            ([0.104_719_76, 0.174_532_92, 0.174_532_92], [0.104_719_76, 0.174_532_92, 0.174_532_92], 0.008_726_646)
        };
        for (k, c) in self.look.iter_mut().filter(|c| !c.model_axis).enumerate().take(3) {
            c.set_limits([p[k], -0.174_532_92, 0.1, 0.000_174_532_92, step], [y[k], -y[k], 0.1, 0.000_174_532_92, step]);
        }
    }

    /// `0x00AF4190`: arm pods open (`2060`), `2061` for 540 frames firing a
    /// missile every 20 frames (15 with `SetType` ≠ 0) from the pods
    /// `0x806`..`0x815` in turn (`0x3B003`, bullet kind 4, param `0x13`, 2 m
    /// a frame, range 800, flag 0x3B); `2062` closes.
    pub(super) fn arm_missiles(&mut self, input: &TickIn) {
        let t = input.target;
        let dt = input.time;
        match self.step {
            0 => {
                self.play(0x82, 0.267, 1.0);
                self.beam = None;
                self.step = 1;
            }
            1 => {
                if self.finished() {
                    self.step = 2;
                }
            }
            2 => {
                self.play(0x83, 0.0, 1.0);
                self.timer = 540.0;
                self.count = 0;
                self.timer2 = 0.0;
                self.step = 3;
                self.arm_missiles_fire(&t, dt);
            }
            3 => self.arm_missiles_fire(&t, dt),
            4 => {
                self.play(0x85, 0.0833, 1.0);
                self.step = 5;
            }
            5 => {
                if self.finished() {
                    self.set_wait();
                    self.cooldown = by_difficulty(self.difficulty, 60.0, 30.0, 6.0);
                }
            }
            _ => {}
        }
    }

    /// `0x00AF4CD0`: two tail swipes (`2040` then `2050`, or the other way
    /// round for 0x1C); within 30 m after the first it stops (missiles /
    /// leap). Parried (`+0x1F98`): the tail hit `0x26`, a half turn and the
    /// tail's part-QTE window (`0xD`) unless the tail is cut.
    pub(super) fn tail(&mut self, input: &TickIn) {
        let t = input.target;
        if self.step != 0 && self.parried_flag {
            self.request(action::TAIL_HIT, 0);
            self.body_breaks = 0;
            self.yaw = wrap(self.yaw + std::f32::consts::PI);
            self.parry_window(0xD);
            return;
        }
        let first = if self.action == action::TAIL2 { 0x8A } else { 0x89 };
        let second = if self.action == action::TAIL { 0x8A } else { 0x89 };
        match self.step {
            0 => {
                self.set_flag(flag::LEG_ATTACK);
                self.play(first, 0.267, 1.0);
                self.beam = None;
                self.parried_flag = false;
                self.step = 1;
            }
            2 => {
                self.play(second, 0.267, 1.0);
                self.beam = None;
                self.step = 3;
            }
            _ => {}
        }
        match self.step {
            1 => {
                if self.finished() {
                    self.step = 2;
                    if t.hdist2 <= 900.0 {
                        self.set_wait();
                        self.arm_cooldown(60.0);
                        let a = if self.blocked_behind(input.world) { action::LEAP } else { action::MISSILES };
                        self.request(a, 0);
                    }
                }
            }
            3 => {
                if self.finished() {
                    self.set_wait();
                    self.arm_cooldown(60.0);
                }
            }
            _ => {}
        }
        if self.flag(0) {
            self.turn(0.1, 0.01 * DEG, 10.0 * DEG);
        }
    }

    /// `0x00AF52A0`: jumps toward Raiden (crouch `2302` / `2300`, landing
    /// on him `2303` / `2301`; one or two, two or three on Hard and above),
    /// the press (`2307`, `2308`, lying `2309` 300 / 60 / 0 frames, getting
    /// up `230A`). Parried (`+0x1F98`) in steps 2..8: the stagger and the
    /// head's part-QTE window. In `Flag0` bit 0x19 RAY homes on Raiden
    /// (to 11 m, 10 m for the press; 0.4 of the gap, ≤ 0.5 m a frame); it
    /// turns 1° a frame beyond 15 m in bit 0.
    pub(super) fn jump(&mut self, input: &TickIn) {
        let t = input.target;
        let dt = input.time;
        if self.step > 1 && self.step < 9 && self.parried_flag {
            self.request(action::STAGGER, 0);
            self.body_breaks = 0;
            self.parry_window(0xC);
            return;
        }
        if self.step == 0 {
            self.step = 1;
            self.count = self.rng.int(0, 1) + 1;
            if self.difficulty > 1 {
                self.count = self.rng.int(0, 2) + 2;
            }
            self.set_flag(flag::LEG_ATTACK);
        }
        match self.step {
            1 => {
                self.jump_crouch();
                if self.finished() {
                    self.step = 3;
                }
            }
            2 => {
                if self.finished() {
                    self.step = 3;
                }
            }
            3 => {
                let id = if (self.reactions > 1 || self.difficulty > 1) && self.rng.int(0, 2) != 0 { 0x8D } else { 0x90 };
                self.play(id, 0.267, 1.0);
                self.beam = None;
                self.parried_flag = false;
                self.step = 4;
                self.jump_land(&t);
            }
            4 => self.jump_land(&t),
            5 => {
                self.play(0x92, 0.1333, 1.0);
                self.beam = None;
                self.step = 6;
            }
            6 | 8 => {
                if self.finished() {
                    self.step += 1;
                }
            }
            7 => {
                self.play(0x93, 0.0333, 1.0);
                self.step = 8;
            }
            9 => {
                self.play(0x94, 0.0667, 1.0);
                self.timer = by_difficulty(self.difficulty, 300.0, 60.0, 0.0);
                self.step = 10;
                self.timer -= dt;
                if self.timer < 0.0 {
                    self.step = 11;
                }
            }
            10 => {
                self.timer -= dt;
                if self.timer < 0.0 {
                    self.step = 11;
                }
            }
            11 => {
                self.play(0x95, 0.0667, 1.0);
                self.step = 12;
            }
            12 => {
                if self.finished() {
                    self.cooldown = by_difficulty(self.difficulty, 180.0, 60.0, 6.0);
                    self.set_wait();
                }
            }
            _ => {}
        }
        if self.flag(0x19) {
            let d = (self.body.pos - t.pos).with_y(0.0);
            let len = d.length();
            let keep = match self.step {
                2 | 4 => Some(11.0),
                6 | 8 => Some(10.0),
                _ => None,
            };
            if let Some(keep) = keep.filter(|k| len > *k) {
                let mut v = d.normalize_or(Vec3::Y) * (keep - len) * 0.4;
                if v.length_squared() > 0.25 {
                    v = v.normalize() * 0.5;
                }
                self.body.pos += v * dt;
            }
        }
        if self.flag(0) && t.dist2 > 225.0 {
            self.turn(0.1, 0.01 * DEG, 1.0 * DEG);
        }
    }

    /// The crouch: `2300`, or `2302` one in three after two reactions.
    pub(super) fn jump_crouch(&mut self) {
        let id = if self.reactions > 1 && self.rng.int(0, 2) != 0 { 0x8C } else { 0x8F };
        self.play(id, 0.267, 1.0);
        self.beam = None;
        self.count -= 1;
        self.parried_flag = false;
        self.step = 2;
    }
}
