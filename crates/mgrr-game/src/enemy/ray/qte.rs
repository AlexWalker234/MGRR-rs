use super::*;

impl Ray {
    /// The reactions: the tail hit `0x26` (`0x00AF6180`, `4010`, then the
    /// roar), the stagger `0x27` (`0x00AF6240`, `4020`: the roar, then the
    /// missiles or a leap, one in three the jump within 40 m and ±60°, the
    /// leap when weak — the last request wins), the legs `0x28` / `0x29`
    /// (`0x00AF63A0`, `4430` / `4440`: the missiles or a leap), the arm stuck
    /// `0x2A` (`0x00AF6520`, `4420`: the wait). All but the arm keep RAY's
    /// part-QTE area up (`0x00AEDAA0`); the stagger, the legs and the arm
    /// keep the body pool full.
    pub(super) fn reaction(&mut self, id: u32, input: &TickIn) {
        if self.action != action::TAIL_HIT {
            self.pools[0] = self.pools_max[0];
        }
        if self.step == 0 {
            let blend = match self.action {
                action::TAIL_HIT => 0.0,
                action::ARM_STUCK => 0.0333,
                _ => 0.1667,
            };
            self.play(id, blend, 1.0);
            self.beam = None;
            self.path = None;
            if self.action != action::TAIL_HIT {
                self.reactions += 1;
            }
            self.step = 1;
        }
        if self.step != 1 || !self.finished() {
            return;
        }
        let t = input.target;
        match self.action {
            action::TAIL_HIT => self.request(action::ROAR, 0),
            action::STAGGER => {
                self.request(action::ROAR, 0);
                let a = if self.blocked_behind(input.world) { action::LEAP } else { action::MISSILES };
                self.request(a, 0);
                if self.rng.int(0, 2) == 1 && t.abs_rel_yaw < 60.0 * DEG && t.dist2 <= 1600.0 {
                    self.request(action::JUMP, 0);
                }
                if self.weak {
                    self.request(action::LEAP, 0);
                }
            }
            action::ARM_STUCK => {
                self.set_wait();
                self.arm_cooldown(60.0);
            }
            _ => {
                self.set_wait();
                self.arm_cooldown(60.0);
                let a = if self.blocked_behind(input.world) { action::LEAP } else { action::MISSILES };
                self.request(a, 0);
            }
        }
    }

    /// `0x00B00770`: RAY's side of the QTE, its steps following Raiden's
    /// (`FUN_00A8CAC0` of the partner): `9060`, the struggle `9061` (frame
    /// from Raiden's push), the throw `9063`, `9064`, then the arm run and
    /// cut `90C0`..`90C8` (teleported to (64, 11, 0) facing +X at `90C0`,
    /// to (98.04, 10.2, −25.3) at `90C7`); the arm is gone at `90C5`.
    pub(super) fn qte(&mut self) {
        let ps = self.partner_step;
        match self.step {
            0 => {
                self.beam = None;
                self.path = None;
                // `0x00B009AB`: the cut parts' effects (`+0x1BC0`) stop.
                self.ctl_stops_out.push((ctl::PART, 1.0));
                self.play(0xFC, 0.0, 1.0);
                self.step = 1;
            }
            1 => {
                if ps >= 2 && self.finished() {
                    self.step = 2;
                }
            }
            2 => {
                self.play(0xFD, 0.0, 0.0);
                self.step = 3;
            }
            3 => {
                // The struggle: RAY's motion goes with Raiden's push.
                self.speed = self.partner_weight.clamp(0.0, 1.0);
                if ps >= 4 {
                    self.step = 4;
                }
            }
            4 => {
                self.play(0xFE, 0.0333, 1.0);
                self.step = 5;
            }
            5 if ps >= 6 && self.finished() => self.step = 6,
            6 => {
                self.play(0xFF, 0.0333, 0.0);
                self.step = 7;
            }
            7 => {
                // `FUN_00A95EE0(0, partner)`: in step with Raiden's `9064`.
                self.speed = self.partner_weight.clamp(0.0, 1.0);
                if ps >= 8 {
                    self.step = 8;
                }
            }
            8 => {
                self.play(0x100, 0.0, 1.0);
                self.body.pos = Vec3::new(64.0, 11.0, 0.0);
                self.yaw = std::f32::consts::FRAC_PI_2;
                self.step = 9;
            }
            9 if self.finished() => self.step = 10,
            10 => {
                self.play(0x101, 0.0, 1.0);
                self.step = 11;
            }
            11 if self.finished() => self.step = 12,
            12 => {
                // `0x00B00770` step 0xC: `sword_R` off, `Em0200RightHand`
                // (`em0201`, `0x20201`) made on RAY (`0x00ACF8B0`), playing
                // `0000` (its startup `0x00AFFE60`, `m017_01` hidden).
                self.play(0x102, 0.0, 1.0);
                if !self.hidden.contains(&"sword_R") {
                    self.hidden.push("sword_R");
                }
                self.props_out.push((0x20201, "0000"));
                self.step = 13;
            }
            13 if self.finished() => self.step = 14,
            14 => {
                self.play(0x103, 0.0, 1.0);
                self.step = 15;
            }
            15 if self.finished() => self.step = 16,
            16 => {
                self.play(0x104, 0.0, 1.0);
                self.step = 17;
            }
            17 if self.finished() => self.step = 18,
            18 => {
                self.play(0x105, 0.0, 1.0);
                self.step = 19;
            }
            19 if self.finished() => self.step = 20,
            20 => {
                // Step 0x14: the hand plays `90c5` (`0x00AEA310`).
                self.play(0x106, 0.0, 1.0);
                self.props_out.push((0x20201, "90c5"));
                self.step = 21;
            }
            21 => {
                if self.flag(10) && !self.hidden.contains(&"right_arm") {
                    // The arm comes off (`kata_R`, `right_arm` hidden, the cap
                    // `qterh` shown; the hand's `m017_01` shown).
                    self.hidden.extend(["right_arm", "kata_R", "sword_R", "wp_ar"]);
                    self.props_out.push((0x20201, "+m017_01"));
                }
                if self.finished() {
                    self.step = 22;
                }
            }
            22 => {
                self.play(0x107, 0.0, 1.0);
                self.props_out.push((0x20201, "90c6"));
                self.step = 23;
            }
            23 if self.finished() => self.step = 24,
            24 => {
                self.play(0x108, 0.0, 1.0);
                self.props_out.push((0x20201, "90c7"));
                self.body.pos = Vec3::new(98.04, 10.2, -25.3);
                self.yaw = 0.0;
                self.step = 25;
            }
            25 if self.finished() => self.step = 26,
            26 => {
                self.play(0x109, 0.0, 1.0);
                self.step = 27;
            }
            27 if self.finished() => {
                // The hand deleted with the QTE's end (`0x009FDDE0`).
                self.props_out.push((0x20201, ""));
                self.request(action::ARMLESS, 0);
            }
            _ => {}
        }
    }
}
