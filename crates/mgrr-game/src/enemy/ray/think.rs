use super::*;

impl Ray {
    /// The per-action think (`0x00AFFFF0`).
    pub(super) fn think(&mut self, input: &TickIn, out: &mut TickOut) {
        let _ = out;
        let t = input.target;
        let d = self.difficulty;
        match self.action {
            action::WAIT => self.think_wait(input),
            // `0x00AEBD10`.
            action::WALK => {
                self.walk_time += input.time;
                if self.step != 0 && self.step < 4 {
                    self.timer -= input.time;
                    if self.step == 3 && t.abs_rel_yaw > 80.0 * DEG {
                        self.step = 4;
                    } else if self.walk_mode == 1 {
                        if self.step == 3 && t.hdist2 < 900.0 {
                            self.step = 4;
                        } else if self.walk_time > 300.0 && t.hdist2 > 2500.0 {
                            self.request(action::CHARGE, 0);
                        }
                    } else if t.dist2 <= 2500.0 {
                        self.request(action::LEAP, 0);
                    }
                }
            }
            action::CHARGE => {
                // The run stops: blocked ahead for more than 3 frames,
                // Raiden behind, or `+0x1FAC` (never set in R-00).
                if self.step == 4 && (self.blocked_ahead > 3 || t.abs_rel_yaw > 90.0 * DEG) {
                    self.step = 5;
                }
            }
            // `0x00AEC5E0` / `0x00AEC6D0` (Hard and above).
            action::STOMP_R | action::STOMP_L if self.step != 0 && d > 1 => {
                if self.flag(4) && !self.hit_target && t.hdist2 <= 1225.0 && t.hdist2 > 25.0 && t.abs_rel_yaw < 150.0 * DEG {
                    let a = if self.stomp_chain & 1 == 0 { action::JUMP } else { action::MISSILES };
                    self.request(a, 0);
                    self.stomp_chain += 1;
                }
                if self.flag(4) && !self.hit_target && t.hdist2 <= 1225.0 && t.hdist2 > 400.0 && t.abs_rel_yaw < 150.0 * DEG {
                    self.pattern_mid();
                }
            }
            // `0x00AEC7C0` (Hard and above): the tail.
            action::BARRAGE if self.step != 0 && d > 1 => {
                if self.flag(4) && t.hdist2 <= 5625.0 && t.hdist2 > 1600.0 && t.abs_rel_yaw < 90.0 * DEG {
                    self.request(action::TAIL, 0);
                }
            }
            // `0x00AEC860`: weak, Raiden within 40 m → the blade slam.
            action::LASER2 if self.weak && t.hdist2 < 1600.0 => {
                self.beam = None;
                self.request(action::BLADE_SLAM, 0);
            }
            // `0x00AEC8D0`: both tests run; the last request wins.
            action::ARM_MISSILES if self.step != 0 => {
                if self.flag(4) && t.hdist2 <= 2025.0 && t.hdist2 > 400.0 && t.abs_rel_yaw < 90.0 * DEG && !self.armless() {
                    self.request(action::BLADE_SLAM, 0);
                }
                if self.flag(4) && t.hdist2 <= 5625.0 && t.hdist2 > 1600.0 && t.abs_rel_yaw < 150.0 * DEG {
                    self.request(action::TAIL, 0);
                }
            }
            // `0x00AECA00` (Hard and above).
            action::ARM_MISSILES2 if self.step != 0 && d > 1 => {
                if self.flag(4) && t.hdist2 <= 5625.0 && t.hdist2 > 1600.0 && t.abs_rel_yaw < 150.0 * DEG {
                    self.request(action::TAIL, 0);
                }
            }
            // `0x00AECA80` (Hard and above): a charge, or one in three the
            // pattern `0x00AE9AB0`.
            action::TAIL | action::TAIL2 if self.step != 0 && d > 1 => {
                let far = self.flag(4) && t.hdist2 <= 40000.0 && t.hdist2 > 2500.0 && t.abs_rel_yaw < 90.0 * DEG;
                if far {
                    self.request(action::CHARGE, 0);
                }
                if self.rng.int(0, 2) == 0 && far {
                    self.pattern_tail();
                }
            }
            // `0x00AF5240` (below Hard): after a jump that hit Raiden, the
            // hop back (or a leap when blocked behind).
            action::JUMP if d < 2 && self.hit_target && self.flag(4) => {
                let a = if self.blocked_behind(input.world) { action::LEAP } else { action::HOP_BACK };
                self.request(a, 0);
            }
            _ => {}
        }
    }

    /// The wait's think (`0x00AF91B0`).
    pub(super) fn think_wait(&mut self, input: &TickIn) {
        let t = input.target;
        if self.weak {
            self.request(action::LEAP, 0);
            return;
        }
        if self.step == 0 {
            return;
        }
        // Debug aid: `MGRR_RAY_PICK=0x14` makes every pick after a wait that
        // action.
        if let Some(a) = std::env::var("MGRR_RAY_PICK").ok().and_then(|v| u32::from_str_radix(v.trim_start_matches("0x"), 16).ok()) {
            if self.timer <= 0.0 {
                self.request(a, 0);
                return;
            }
        }
        let d = self.difficulty;
        let body_limit = if d > 2 {
            2
        } else if d > 1 {
            3
        } else if d == 1 {
            5
        } else {
            8
        };
        if body_limit < self.part_hits[0] && self.hit_now[0] {
            self.part_hits[0] = 0;
            let a = if self.blocked_behind(input.world) { action::LEAP } else { action::MISSILES };
            self.request(a, 0);
            if self.rng.int(0, 2) != 0 {
                self.request(action::JUMP, 0);
            }
            if d > 1 && self.rng.int(0, 2) != 0 {
                self.request(action::JUMP, 0);
            }
            return;
        }
        let leg_limit = if d > 2 {
            3
        } else if d == 2 {
            5
        } else {
            8
        };
        if leg_limit < self.part_hits[1] && self.hit_now[1] {
            self.part_hits[1] = 0;
            self.request(action::STOMP_R, 0);
            return;
        }
        if leg_limit < self.part_hits[2] && self.hit_now[2] {
            self.part_hits[2] = 0;
            self.request(action::STOMP_L, 0);
            return;
        }
        if self.timer < 0.0 {
            if self.cooldown < 0.0 && t.hdist2 <= 100.0 {
                let a = if self.blocked_behind(input.world) { action::LEAP } else { action::HOP_BACK };
                self.request(a, 0);
                return;
            }
            if self.cooldown < 0.0 && t.hdist2 <= 225.0 {
                let a = if self.blocked_behind(input.world) { action::LEAP } else { action::HOP };
                self.request(a, 0);
                return;
            }
            if t.abs_rel_yaw < 60.0 * DEG && t.hdist2 < 676.0 && t.hdist2 > 225.0 {
                self.pattern_near(input);
                return;
            }
            if t.dist2 > 10000.0 {
                self.request(action::CHARGE, 0);
            }
        }
        if self.timer <= 0.0 {
            if self.cooldown < 0.0 && t.hdist2 > 625.0 && t.hdist2 < 1225.0 && t.abs_rel_yaw < 60.0 * DEG {
                self.pattern_mid();
                return;
            }
            if self.cooldown < 0.0 && t.hdist2 > 1225.0 && t.hdist2 < 3600.0 && t.abs_rel_yaw < 60.0 * DEG {
                self.pattern_far();
                return;
            }
        }
        let mut limit = 400.0;
        if self.timer <= 0.0 {
            limit = 100.0;
            if t.dist2 > 2500.0 {
                self.request(action::WALK, 0);
            }
        }
        if t.dist2 > limit {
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

    /// `0x00AF6BF0` (15–26 m ahead): beyond 12 m a stomp with the foot
    /// within 7 m of Raiden (bone `0x20` → `0x13`, then `0x2B` → `0x12`,
    /// which wins) or the jump; nearer, or with no foot near, a coin: the
    /// wait or the hop back (a leap when blocked behind).
    pub(super) fn pattern_near(&mut self, input: &TickIn) {
        const TABLE: [u32; 8] = [0x13, 0x1D, 0x12, 0x13, 0x1D, 0x13, 0x13, 0x1D];
        let mut a = TABLE[(self.pattern[0] & 7) as usize];
        let t = input.target.pos;
        let near = |p: Option<Vec3>| p.is_some_and(|p| Vec2::new(p.x - t.x, p.z - t.z).length() < 7.0);
        let hd = Vec2::new(self.body.pos.x - t.x, self.body.pos.z - t.z).length();
        let mut coin = hd < 12.0;
        if !coin && (a == action::STOMP_L || a == action::STOMP_R) {
            let l = near(self.bone_pos(LEFT_FOOT));
            let r = near(self.bone_pos(RIGHT_FOOT));
            if r {
                a = action::STOMP_R;
            } else if l {
                a = action::STOMP_L;
            } else {
                coin = true;
            }
        }
        if coin {
            a = action::WAIT;
            if self.rng.int(0, 1) != 0 {
                a = if self.blocked_behind(input.world) { action::LEAP } else { action::HOP_BACK };
            }
        }
        // (Action 0 is requested too: the wait restarts.)
        self.request(a, 0);
        self.pattern[0] = (self.pattern[0] + 1) % 8;
    }

    /// `0x00AE9920` (25–35 m): the barrage / charge, or the arm slams when
    /// angry: `SetType` 0 with half its hit points gone or a part cut
    /// (`+0xDC4`), or `SetType` 1 (not without the right arm, `+0x1CFC`).
    /// A charge with the "Ray" probe blocked for more than a frame becomes
    /// a leap that remembers it (`+0x2044` = 3).
    pub(super) fn pattern_mid(&mut self) {
        const ANGRY: [u32; 8] = [0x16, 0x16, 3, 0x16, 0x16, 3, 0x16, 0x16];
        const NORMAL: [u32; 8] = [0x14, 3, 3, 0x14, 3, 0x14, 0x14, 3];
        let i = (self.pattern[1] & 7) as usize;
        let mut a = NORMAL[i];
        if self.set_type == 0 && !self.armless() && (self.hp as f32 <= self.max_hp as f32 * 0.5 || self.cut_parts != 0) {
            a = ANGRY[i];
        }
        if self.set_type == 1 && !self.armless() {
            a = ANGRY[i];
        }
        if a == action::CHARGE && self.blocked_ahead > 1 {
            a = action::LEAP;
            self.leap_from = 3;
        }
        self.request(a, 0);
        self.pattern[1] = (self.pattern[1] + 1) % 8;
    }

    /// `0x00AE9A30` (35–60 m): barrage, head laser, tail, the short arm
    /// missiles `0x1A` (the tail is the head laser when `+0x1D04` is set,
    /// never in R-00).
    pub(super) fn pattern_far(&mut self) {
        const TABLE: [u32; 8] = [0x14, 0xB, 0x1B, 0x1A, 0x1A, 0x14, 0xB, 0x1B];
        let a = TABLE[(self.pattern[2] & 7) as usize];
        self.request(a, 0);
        self.pattern[2] = (self.pattern[2] + 1) % 8;
    }

    /// The wait's timer by difficulty (`[0x248]`: 90 / 30 / 10 frames).
    pub(super) fn wait_timer(&self) -> f32 {
        by_difficulty(self.difficulty, 90.0, 30.0, 10.0)
    }

    pub(super) fn arm_cooldown(&mut self, normal: f32) {
        self.cooldown = by_difficulty(self.difficulty, normal, 30.0, 6.0);
    }
}
