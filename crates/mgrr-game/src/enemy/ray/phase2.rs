use super::*;

impl Ray {
    /// One of the run's missiles (`0x0054B430` / `0x0054BC30`): from left-arm
    /// pod `pod` along its bone, toward lane point `point`, homing on Raiden
    /// (`FUN_0043FED0(player, 0, 0)`).
    pub(super) fn fire_run_missile(&mut self, pod: usize, point: usize, up: bool) {
        if let Some((from, dir)) = self.tube(ARM_PODS[pod % 16]) {
            self.missiles.push(MissileReq { from, dir, target: run_point(point, up), param: 0, speed: RUN_MISSILE_SPEED, kind: MissileKind::Arm, range: RUN_MISSILE_RANGE, damage: Some(RUN_MISSILE_DAMAGE) });
        }
    }

    /// `0x0054B430` (roof action 0xE): unit `0x52` (`4f28`, no blend); in
    /// its `Flag0` bit-10 windows a missile every frame, every 10 frames in
    /// the bit-25 windows (`+0x924`), from pods `0x806`.. in turn (`+0x940`,
    /// 16) toward the lane's first 27 points (`+0x948`); at the unit's end
    /// the action-end callback (`0x00547EF0`, `+0x4A0` = 1) starts 0xF.
    pub(super) fn run_pods(&mut self, input: &TickIn) {
        let dt = input.time;
        if self.step == 0 {
            self.lane_y = self.body.pos.y;
            self.play(0x52, 0.0, 1.0);
            self.timer2 = 0.0;
            self.count = 0;
            self.count3 = 0;
            self.step = 1;
        }
        if self.finished() {
            self.request(action::R2_RUN_LOOP, 0);
            return;
        }
        let slow = self.flag(25);
        if self.flag(10) || slow {
            self.timer2 -= dt;
            if self.timer2 < 0.0 {
                self.fire_run_missile(self.count3 as usize, self.count as usize, false);
                self.timer2 = if slow { 10.0 } else { 1.0 };
                self.count3 = (self.count3 + 1) % 16;
                self.count = (self.count + 1) % 27;
            }
        }
    }

    /// `0x0054BC30` (roof action 0xF): the loop `0x3A` (`2068`, blend 16
    /// frames); a missile every 14 frames toward the lane's 30 points 5 m
    /// higher, every 20 skipping a pod while Raiden is within 25 m
    /// horizontally (`+0xA90` ≤ 625). Not ported: its steps 2 / 3 (range 40,
    /// every 7 frames), which nothing in R-00's flow was seen to request.
    pub(super) fn run_loop(&mut self, input: &TickIn) {
        let dt = input.time;
        if self.step == 0 {
            self.play(0x3A, 0.267, 1.0);
            self.timer2 = 0.0;
            self.count = 0;
            self.count3 = 0;
            self.step = 1;
        }
        self.timer2 -= dt;
        if self.timer2 < 0.0 {
            self.fire_run_missile(self.count3 as usize, self.count as usize, true);
            self.timer2 = 14.0;
            self.count3 += 1;
            if input.target.present && input.target.hdist2 <= 625.0 {
                self.timer2 = 20.0;
                self.count3 += 1;
            }
            if self.count3 > 15 {
                self.count3 = 0;
            }
            self.count = (self.count + 1) % 30;
        }
    }

    /// `0x00558D60` (roof action 0x16): the left-arm QTE, RAY's side — units
    /// `0x65` `9050`, `0x66` `9051`, `0x67` `9052`, `0x68` `9053`, `0x69`
    /// `9054`, `0x6B` `907f`, `0x78`..`0x7B` `9080`..`9083`, each after the
    /// last ends (Raiden's `0xF8` `0x00548800` plays the partner units
    /// `0x6D`.. and the two sides set each other's steps, `FUN_00A8CB60`); on
    /// `9054` frame 8 the arm's hit bodies go (vtable `+0x358(0x18)`), on
    /// frame 142 the hand object `Em020aLeftHand` (`em0205`) is let go; after
    /// `9083` phase event 3 (`FUN_00C81E40(3)`).
    /// At the start (step 0) the left arm (`left_arm`, `kata_L`,
    /// `missilepod_L`, `wp_al`) is hidden, the cap `qtelh` shown, and the
    /// hand object `Em020aLeftHand` (`em0205`, `0x20205`) made on RAY
    /// (`0x00ACF8B0`) plays `9050`; units `0x66`..`0x69` play `9051`..`9054`
    /// on it too (`0x00A9E290`). Not ported: `Em0200 Sho` (`0x20208`,
    /// `em0208`, removed on `9054` frame 8) and `Em0200_PlBlade` (`0x10102`
    /// on bone `0xE00`).
    pub(super) fn arm_qte(&mut self) {
        const UNITS: [u32; 10] = [0x65, 0x66, 0x67, 0x68, 0x69, 0x6B, 0x78, 0x79, 0x7A, 0x7B];
        const HAND: [&str; 5] = ["9050", "9051", "9052", "9053", "9054"];
        if self.step == 0 {
            self.beam = None;
            self.path = None;
            // `0x0055914F`: the cut parts' effects (`+0x1BC0`) stop.
            self.ctl_stops_out.push((ctl::PART, 1.0));
            if !self.hidden.contains(&"left_arm") {
                self.hidden.extend(["left_arm", "kata_L", "missilepod_L", "wp_al"]);
            }
        }
        let i = (self.step / 2) as usize;
        if i >= UNITS.len() {
            return;
        }
        if self.step.is_multiple_of(2) {
            self.play(UNITS[i], 0.0, 1.0);
            if let Some(m) = HAND.get(i) {
                self.props_out.push((0x20205, m));
            }
            self.step += 1;
            return;
        }
        // `9054` frame 142: the hand is let go (deleted).
        if UNITS[i] == 0x69 && self.crossed(142.0) {
            self.props_out.push((0x20205, ""));
        }
        if self.finished() {
            self.step += 1;
            if (self.step / 2) as usize >= UNITS.len() {
                self.event = Some(RayEvent::ArmCut);
            }
        }
    }

    /// Roof think: the wait picks the next attack of the cycle when its
    /// timer `+0xE84` ran out (`0x005473C0`: 5 laser, 6, 8, 7, 9, 1 move, 4
    /// missiles, 6, 1, 7, 9, 1, 4). The run is started by a hit
    /// (`start_run`), not by the think.
    pub(super) fn think2(&mut self, input: &TickIn) {
        if matches!(self.action, action::R2_TOWER_A | action::R2_TOWER_B) {
            self.tower_think(input);
            return;
        }
        if self.action != action::R2_WAIT || self.step == 0 || self.timer > 0.0 {
            return;
        }
        const CYCLE: [u32; 13] = [5, 6, 8, 7, 9, 1, 4, 6, 1, 7, 9, 1, 4];
        // 6 / 7 are the side steps (`0x00555980`), 8 the pod salvos
        // (`0x00556010`), 9 the arm shots (`0x00557130`).
        for _ in 0..CYCLE.len() {
            let a = CYCLE[self.cycle % CYCLE.len()];
            self.cycle += 1;
            let next = match a {
                5 => Some(action::R2_LASER),
                4 => Some(action::R2_MISSILES),
                1 => Some(action::R2_MOVE),
                6 => Some(action::R2_STEP),
                7 => Some(action::R2_STEP_MID),
                8 => Some(action::R2_SALVO),
                9 => Some(action::R2_ARM_SHOTS),
                _ => None,
            };
            if let Some(n) = next {
                self.request(n, 0);
                return;
            }
        }
    }

    /// The roof's actions (`0x00559860`).
    pub(super) fn execute2(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = input.target;
        let dt = input.time;
        let _ = out;
        self.lane_ease(dt);
        self.tower_tick(input);
        match self.action {
            action::R2_WAIT => {
                if self.step == 0 {
                    self.lane_drop();
                    self.play(0x08, 0.267, 1.0);
                    self.step = 1;
                    self.beam = None;
                }
                if self.timer > 0.0 {
                    self.timer -= dt;
                }
                self.turn(0.05, 1.0 * DEG, 0.5 * DEG);
            }
            action::R2_MOVE => {
                // `0x0054FF60`: `6080`, x to the middle lane (310), z back to
                // 132.5; then the wait. Its start stores y as the lane height
                // (`+0x20E8`) and `lane.rs` eases RAY 4 m down after frame 100.
                if self.step == 0 {
                    self.lane_y = self.body.pos.y;
                    self.play(0x27, 0.267, 1.0);
                    self.step = 1;
                }
                let k = (0.02 * dt).min(1.0);
                self.body.pos.x += (310.0 - self.body.pos.x) * k;
                self.body.pos.z += (132.5 - self.body.pos.z) * k;
                if self.finished() || (self.body.pos.z - 132.5).abs() < 0.3 {
                    if self.stream {
                        self.stream_moved = true;
                    }
                    self.set_wait();
                    self.timer = 30.0;
                }
            }
            action::R2_MISSILES => {
                // `0x005509C0`: `6401` → `6402` (300 f, a missile at Raiden
                // every 30 f, param `0x19`) → `6403`; then 3–4 s.
                match self.step {
                    0 => {
                        self.play(0x2A, 0.267, 1.0);
                        self.timer2 = 10.0;
                        self.count3 = 0;
                        // The head pool's first marker (`0x0054C910`) at
                        // (309.17, 21, 103.27), speed 0.2.
                        self.roof.pool.arm(Vec3::new(309.17, 21.0, 103.27), 0.2);
                        self.step = 1;
                    }
                    1 => {
                        self.body.pos.x += (310.0 - self.body.pos.x) * 0.4;
                        self.timer2 -= dt;
                        if self.finished() || self.timer2 < 0.0 {
                            self.step = 2;
                        }
                    }
                    2 => {
                        self.play(0x2B, 0.167, 1.0);
                        self.timer = 300.0;
                        self.timer2 = 0.0;
                        self.step = 3;
                    }
                    3 => {
                        self.timer -= dt;
                        // `0x005509C0` step 3: counts and fires only while
                        // Raiden's `vtable +0x1FC` is false, and a marker
                        // head is on him (`0x00548550`); else `+0x940` = 1.
                        if self.roof.target_flag_1fc {
                            self.roof.target_invuln = true;
                        } else {
                            self.timer2 -= dt;
                        }
                        if self.timer2 < 0.0 && self.roof.pool.any_armed_hit() {
                            if let Some((from, dir)) = self.tube(SHOULDER_TUBES[self.count3 as usize % 6]) {
                                self.missiles.push(MissileReq { from, dir, target: t.pos, param: 0x19, speed: 1.0, kind: MissileKind::Shoulder, range: 800.0, damage: None });
                            }
                            self.count3 = (self.count3 + 1) % 6;
                            self.timer2 = 30.0;
                        }
                        if self.timer < 0.0 {
                            self.step = 4;
                        }
                    }
                    4 => {
                        self.play(0x2C, 0.0, 1.0);
                        self.roof.pool.reset();
                        self.step = 5;
                    }
                    5 if self.finished() => {
                        self.set_wait();
                        self.timer = self.rng.float(3.0, 4.0) * 60.0;
                    }
                    _ => {}
                }
            }
            action::R2_LASER => {
                // `0x005552E0`: `6200` → `6201` (240 f) → `6202`, beams at
                // frames 40–200 and 260–450 (param `0x1A`).
                match self.step {
                    0 => {
                        self.play(0x09, 0.267, 1.0);
                        self.step = 1;
                    }
                    1 if self.finished() => self.step = 2,
                    2 => {
                        self.play(0x0A, 0.267, 1.0);
                        self.timer = 240.0;
                        self.step = 3;
                    }
                    3 => {
                        self.timer -= dt;
                        if self.timer < 0.0 {
                            self.step = 4;
                        }
                    }
                    4 => {
                        self.play(0x0B, 0.267, 1.0);
                        self.step = 5;
                    }
                    5 => {
                        if self.crossed(40.0) || self.crossed(260.0) {
                            self.beam = Some(Beam { param: 0x1A, aim: None });
                        }
                        if self.crossed(200.0) || self.crossed(450.0) {
                            self.beam = None;
                        }
                        if self.finished() {
                            self.beam = None;
                            self.set_wait();
                            self.timer = by_difficulty(self.difficulty, self.rng.float(3.0, 4.0) * 60.0, self.rng.float(0.5, 2.0) * 60.0, 6.0);
                        }
                    }
                    _ => {}
                }
                self.turn(0.05, 1.0 * DEG, 0.5 * DEG);
            }
            action::R2_STEP | action::R2_STEP_MID => {
                // `0x00555980` (actions 6 / 7): start `0x0D` / `0x10`, the
                // hold `0x0E` / `0x11` for 240 frames (60 above Hard), the end
                // `0x0F` / `0x12`; then the wait (3–4 s, 0.5–2 s on Hard, 6
                // frames above). Only during the start unit (steps 0 / 1), in
                // its `Flag0` bit-0 window, RAY slides (`0x00A981B0` with
                // `_CIpow` rates): x — action 6 toward Raiden's x + 3 m within
                // 300.5..318.5, action 7 to the middle lane 310
                // (`0x01881420`) — by 0.2^dt of the gap, at most 0.5 m a
                // frame; z to its lane's z − 3 (113.5, table `0x01881418`)
                // by 0.2^dt, at most 0.5 m (with the stream flag `+0x20E4`:
                // 0.3^dt, at most 1.5 m for 7 / 0.8 m for 6). The end unit
                // sets z to the lane (116.5) when it ends and eases it 0.2 a
                // frame. The y ease to `+0x20E8` is `lane.rs`. Not ported: the head-hit
                // interrupt (`+0x20FC` → action 0xC).
                let mid = self.action == action::R2_STEP_MID;
                let units = if mid { [0x10, 0x11, 0x12] } else { [0x0D, 0x0E, 0x0F] };
                match self.step {
                    0 => {
                        self.play(units[0], 0.267, 1.0);
                        self.step = 1;
                    }
                    1 if self.finished() => self.step = 2,
                    2 => {
                        self.play(units[1], 0.267, 1.0);
                        self.timer = if self.difficulty > 2 { 60.0 } else { 240.0 };
                        self.step = 3;
                    }
                    3 => {
                        self.timer -= dt;
                        if self.timer < 0.0 {
                            self.step = 4;
                        }
                    }
                    4 => {
                        self.play(units[2], 0.267, 1.0);
                        self.step = 5;
                    }
                    5 => {
                        if self.finished() {
                            self.set_wait();
                            self.timer = by_difficulty(self.difficulty, self.rng.float(3.0, 4.0) * 60.0, self.rng.float(0.5, 2.0) * 60.0, 6.0);
                            self.body.pos.z = ROOF_LANE_Z;
                        }
                        self.body.pos.z += (ROOF_LANE_Z - self.body.pos.z) * 0.2;
                    }
                    _ => {}
                }
                if self.step <= 1 && self.flag(0) {
                    let goal_x = if mid { 310.0 } else { t.present.then(|| (t.pos.x + 3.0).clamp(300.5, 318.5)).unwrap_or(self.body.pos.x) };
                    self.body.pos.x = approach(self.body.pos.x, goal_x, 0.2f32.powf(dt), 0.01, 0.5 * dt);
                    let (k, max) = match (self.stream, mid) {
                        (false, _) => (0.2f32, 0.5),
                        (true, true) => (0.3, 1.5),
                        (true, false) => (0.3, 0.8),
                    };
                    self.body.pos.z = approach(self.body.pos.z, ROOF_LANE_Z - 3.0, k.powf(dt), 0.01, max * dt);
                }
            }
            action::R2_STREAM => {
                // Ours (unreached): a stand-in for the stream. The exe's
                // modes `+0x2268` 1 / 2 are `stream.rs` (run after the
                // action switch); speeds by tube from `0x00551D10`.
                // DEVIATION: the paths climb the `NEWTOWER` in the exe;
                // ours arc from RAY toward Raiden.
                match self.step {
                    0 => {
                        self.play(0x2B, 0.267, 1.0);
                        self.timer2 = 0.0;
                        self.count3 = 0;
                        self.step = 1;
                    }
                    1 => {
                        self.timer2 -= dt;
                        if self.timer2 < 0.0 {
                            let i = self.count3 as usize % 6;
                            if let Some((from, dir)) = self.tube(SHOULDER_TUBES[i]) {
                                let speed = super::stream::MODE1_SPEED[i];
                                self.missiles.push(MissileReq { from, dir, target: t.pos, param: 0x1C, speed, kind: MissileKind::Stream, range: 800.0, damage: None });
                            }
                            self.count3 += 1;
                            // DEVIATION: every 30 frames (the exe: 5), a
                            // second's pause after six.
                            self.timer2 = if self.count3 % 6 == 0 { 60.0 } else { 30.0 };
                        }
                    }
                    _ => {}
                }
                self.turn(0.05, 1.0 * DEG, 0.5 * DEG);
            }
            action::R2_MISSILES3 => self.missiles3(input),
            action::R2_HEAD_HIT => self.head_hit_act(input),
            action::R2_STREAM_STOP => self.stream_stop_act(),
            action::R2_PLACE_A | action::R2_PLACE_B => self.tower_place_act(dt),
            action::R2_ACT15 => self.act15(),
            action::R2_HEAD_DOWN => self.head_down_act(input),
            action::R2_SALVO => self.salvo(input),
            action::R2_ARM_SHOTS => self.arm_shots(input),
            action::R2_STAGGER => self.reaction(0x2F, input),
            action::R2_RUN => self.run_pods(input),
            action::R2_RUN_LOOP => self.run_loop(input),
            action::R2_ARM_QTE => self.arm_qte(),
            action::R2_TOWER_A | action::R2_TOWER_B => self.tower_stomp(),
            action::R2_TOWER_END => self.tower_end_act(dt),
            action::R2_FINAL | action::CUT | action::EVENT => {}
            _ => self.set_wait(),
        }
        // `0x005599B0` after the action: effect timer, head pool, layer.
        self.roof_post(input);
        // `0x00559860` after the action: the stream by `+0x2268`.
        let mut stream = self.roof_stream;
        let shots = stream.tick(dt, self.difficulty, t.pos, self.newtower, |n| self.bone_world(0x800 + n as i16));
        self.roof_stream = stream;
        self.stream_shots.extend(shots);
    }
}
