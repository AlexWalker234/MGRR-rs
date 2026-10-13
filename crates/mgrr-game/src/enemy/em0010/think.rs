use super::*;

impl Soldier {
    /// Action 4 (`0x00B42230`). DEVIATION: the exe then runs to the place
    /// (`0x2C`, `0x2D`) and the caution manager decides; here the soldier is
    /// "found" when the look ends (*inferred*).
    pub(super) fn notice(&mut self, t: &TargetInfo, out: &mut TickOut) {
        match self.step {
            0 => {
                // The look motion by where the target is: 0x28 front, 0x29
                // left/right... (`local_50` 0x28..0x2B by the dot products).
                let fwd = Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos());
                let right = Vec3::new(fwd.z, 0.0, -fwd.x);
                let to = (t.pos - self.body.pos).normalize_or_zero();
                let side = to.dot(right);
                let idx = if side > 0.5 {
                    1
                } else if side < -0.5 {
                    2
                } else if to.dot(fwd) <= 0.0 {
                    3
                } else {
                    0
                };
                self.play(0x28 + idx, 8.0 / 60.0, 1.0);
                self.step = 1;
                // `0x00B42230`: one of two lines (bit 0 of `0x00DDE2A0(1, 1000)`).
                let line = if self.rng.next_u32() & 1 == 0 { "em0010_vo_line_nortice1" } else { "em0010_vo_line_action_nortice" };
                out.sounds.push((0.0, line.into()));
            }
            1 if self.finished() || self.motion.seconds() > 1.2 => {
                self.step = 2;
                self.found(out);
            }
            _ => {}
        }
        self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
    }

    /// The blade's think by action (`0x00B5D0A0`): `0xE` → `0x00B54DB0`,
    /// `0x10` / `0x11` → `0x00B55850` / `0x00B55C60`, `0x12` → `0x00B56070`,
    /// `0x13` → `0x00B56420`, `0x14` → `0x00B567C0`. The others (`0xF`,
    /// `0xA`, `0xB`, 4) are not R-00's blade fight.
    ///
    /// Not modelled (no R-00 counterpart in the port): grenades
    /// (`0x00B34DA0` → `0x19`), navigation links (`0x00B2EA70` /
    /// `0x00B2E920` → `0x120000` / `0x120004`, `0x00AC4D60` → `0x26` /
    /// `0x27`: no R-00 data sets them, `ledge.rs`; the ledge `0x00B2E9B0`
    /// → `0x120001` is ported there), the comrade slots (`0x00B52C90` → `0x10008`, `0x00B529E0`
    /// → `0xA0021`, `0x00B52B60` → `0x1000C`), the weapon switch
    /// `0x00B3AD10` and the `+0xDDA` bit 0 mode; `+0xDD4` bit 22 is
    /// `direct` (`0x00B3FF10`).
    pub(super) fn think(&mut self, input: &TickIn, out: &mut TickOut) {
        match self.action {
            action::COMBAT_WAIT => self.think_blade(input, out),
            action::START_WALK => self.think_walk(input, out),
            a if a == action::STRAFE[0] => self.think_strafe(input, out, ROOM_NX),
            a if a == action::STRAFE[1] => self.think_strafe(input, out, ROOM_PX),
            a if a == action::STRAFE[2] => self.think_back(input, out),
            action::RUN => self.think_run(input, out),
            // `0x00B3CA20` / `0x00B3DD80`: on the first frame a guard
            // chance → the stance.
            action::HIT_LIGHT | action::HIT_LIGHT_2 => {
                if self.step == 0 && self.guard_chance(&input.target) {
                    self.request(action::GUARD);
                }
            }
            action::START_ATTACK => self.think_start_attack(&input.target),
            action::RUN_TO => {
                // `0x00B567C0`: the ledge jump (`ledge.rs`), then blocked →
                // a side strafe.
                if self.step != 0 && self.run_ledge() {
                    return;
                }
                if self.step != 0 && self.blocked {
                    self.blocked = false;
                    let a = if self.rng.int(0, 1) != 0 { action::STRAFE[0] } else { action::STRAFE[1] };
                    self.request(a);
                }
            }
            _ => {}
        }
    }

    /// The slashes by distance (the last request wins): jump slash, combo
    /// under 3.5 m (`0x00B54DB0`; the strafes: slash under 2 m), the turning
    /// slashes under 2.5 m.
    pub(super) fn attack_choice(&mut self, t: &TargetInfo, out: &mut TickOut, combo: bool) {
        self.request(action::JUMP_SLASH);
        if combo && t.dist2 < 12.25 {
            self.request(action::COMBO);
        }
        out.arm_cooldown = Some(self.attack_interval);
        if t.dist2 < 4.0 {
            self.request(action::SLASH);
            if !combo && t.abs_rel_yaw > 120f32.to_radians() {
                self.request(action::TURN_SLASH);
            }
        }
        if t.dist2 < 6.25 {
            if t.abs_rel_yaw > 60f32.to_radians() {
                self.request(action::SLASH_2);
            }
            if t.abs_rel_yaw > 120f32.to_radians() {
                self.request(action::TURN_SLASH);
            }
        }
    }

    /// Hit while in sight: a step away, then (faced) a back step or, 1 in
    /// 4, the guard stance `0x110001` (`0x00B54DB0` and the strafes'
    /// thinks).
    pub(super) fn step_away(&mut self, t: &TargetInfo) {
        let i = self.rng.int(0, 2) as usize;
        self.request(action::STEP[i]);
        if self.faced(t) {
            let j = self.rng.int(0, 1) as usize;
            self.request(action::BACK_STEP[j]);
            if self.rng.int(0, 3) == 1 {
                self.request(action::GUARD);
            }
        }
    }

    /// The combat wait's think (`Em0010_thinkBlade` `0x00B54DB0`).
    pub(super) fn think_blade(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = input.target;
        if self.step == 0 || !t.present {
            return;
        }
        let deg = |d: f32| d.to_radians();
        if self.blocked {
            match self.rng.int(0, 100) % 3 {
                0 if self.room[ROOM_BACK] => return self.request(action::STRAFE[2]),
                1 if self.room[ROOM_NX] => return self.request(action::STRAFE[0]),
                2 if self.room[ROOM_PX] => return self.request(action::STRAFE[1]),
                _ => {}
            }
        }
        // Lost from sight (or no straight way) while searching: run to it.
        if self.searching() && self.wait_left < 0.0 && t.dist2 > 12.25 && (!self.visible() || !self.direct) {
            return self.request(action::RUN_TO);
        }
        if self.can_attack(input) && t.dist2 < 25.0 {
            return self.attack_choice(&t, out, true);
        }
        if t.dist2 <= 36.0 && self.visible() {
            if self.rng.int(0, 1) == 0 {
                if self.room[ROOM_PX] {
                    self.request(action::STRAFE[1]);
                }
            } else if self.room[ROOM_NX] {
                self.request(action::STRAFE[0]);
            }
        }
        if !self.no_jump() && t.dist2 <= 4.0 {
            let i = self.rng.int(0, 2) as usize;
            self.request(action::STEP[i]);
        }
        if self.visible() && ((t.dist2 > 36.0 && t.abs_rel_yaw < deg(30.0)) || (t.dist2 > 100.0 && t.abs_rel_yaw < deg(45.0))) {
            return self.request(action::RUN);
        }
        if self.direct && t.rel_yaw > deg(45.0) {
            return self.request(action::TURN[2]);
        }
        if self.direct && t.rel_yaw < deg(-45.0) {
            return self.request(action::TURN[1]);
        }
        if t.attacking_me && self.visible() {
            return self.step_away(&t);
        }
        if self.direct && (self.timer < 0.0 || !self.visible()) {
            if self.rng.int(0, 1) == 0 {
                if self.room[ROOM_PX] {
                    return self.request(action::STRAFE[1]);
                }
            } else if self.room[ROOM_NX] {
                return self.request(action::STRAFE[0]);
            }
        }
        if self.timer2 >= 120.0 {
            self.timer2 = 0.0;
        }
    }

    /// The side strafes' think (`0x00B55850` / `0x00B55C60`): no room on
    /// that side → `SetWait`; lost from sight → run to it; the attack
    /// within 6 m; hit → step away; unseen for a second → a step.
    pub(super) fn think_strafe(&mut self, input: &TickIn, out: &mut TickOut, room: usize) {
        let t = input.target;
        let dt = input.time;
        if self.step != 0 {
            if !self.room[room] {
                return self.set_wait();
            }
            if t.present {
                if self.searching() && !self.visible() && self.wait_left < 0.0 && t.dist2 > 12.25 {
                    return self.request(action::RUN_TO);
                }
                if self.can_attack(input) && t.dist2 < 36.0 {
                    return self.attack_choice(&t, out, false);
                }
                if t.attacking_me && self.visible() {
                    return self.step_away(&t);
                }
                if self.visible() {
                    self.timer2 = (self.timer2 - dt).max(0.0);
                } else {
                    self.timer2 += dt;
                    if self.timer2 > 60.0 {
                        if self.rng.int(0, 1) != 0 && self.room[ROOM_NX] {
                            self.request(action::STEP[1]);
                        } else if self.room[ROOM_PX] {
                            self.request(action::STEP[2]);
                        }
                    }
                }
            }
        }
        if self.step != 0 && t.dist2 > 100.0 && !self.blocked {
            self.set_wait();
        }
    }

    /// The back strafe's think (`0x00B56070`): as the side ones with the
    /// attack within 5 m, back to the wait beyond 5 m; faced in sight at
    /// 2.5..4.5 m within 45° → the slash `0x10008`.
    pub(super) fn think_back(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = input.target;
        if self.step != 0 {
            if !self.room[ROOM_BACK] {
                return self.set_wait();
            }
            if t.present {
                if self.searching() && !self.visible() && self.wait_left < 0.0 && t.dist2 > 12.25 {
                    return self.request(action::RUN_TO);
                }
                if self.can_attack(input) && t.dist2 < 25.0 {
                    return self.attack_choice(&t, out, false);
                }
                if t.attacking_me && self.visible() {
                    return self.step_away(&t);
                }
            }
            if t.dist2 > 25.0 && !self.blocked {
                return self.set_wait();
            }
        }
        if self.visible() && self.faced(&t) && t.dist2 < 20.25 && t.dist2 > 6.25 && t.abs_rel_yaw < 45f32.to_radians() {
            self.request(action::SLASH_3);
        }
    }

    /// The run's think (`0x00B56420`): the running slash (`0x10009`, 1 in
    /// 2 within 5 m), else by the run's roll `+0x940` a jump slash under
    /// 4 m (roll 1) or the combo under 2.5 m; lost from sight for half a
    /// second → a side strafe; blocked → a side strafe; back to the wait in
    /// sight within 3.5 m and 80°. The search stack's top 2 stops it.
    pub(super) fn think_run(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = input.target;
        let dt = input.time;
        if self.caution_mgr.search.top() == Some(2) {
            return;
        }
        if self.step != 0 {
            // `0x00B56420`: the ledge jump comes before the attacks.
            if self.run_ledge() {
                return;
            }
            if t.present && self.can_attack(input) {
                let odd = self.rng.int(0, 100) & 1 != 0;
                let a = if t.dist2 < 25.0 && odd {
                    Some(action::RUN_SLASH)
                } else if self.run_roll == 1 {
                    (t.dist2 < 16.0).then_some(action::JUMP_SLASH)
                } else {
                    (t.dist2 < 6.25).then_some(action::COMBO)
                };
                if let Some(a) = a {
                    self.request(a);
                    out.arm_cooldown = Some(self.attack_interval);
                    return;
                }
            }
            if !self.visible() {
                self.timer2 += dt;
                if self.timer2 > 30.0 && self.direct {
                    let a = if self.rng.int(0, 1) == 0 { action::STRAFE[1] } else { action::STRAFE[0] };
                    self.request(a);
                }
            } else {
                self.timer2 = (self.timer2 - dt).max(0.0);
            }
            if self.blocked {
                self.blocked = false;
                let a = if self.rng.int(0, 1) == 0 { action::STRAFE[1] } else { action::STRAFE[0] };
                return self.request(a);
            }
        }
        if self.visible() && t.dist2 < 12.25 && t.abs_rel_yaw < 80f32.to_radians() {
            self.set_wait();
        }
    }

    /// After a turn (`0x00B56940`): 1 in 4 within 5 m on screen a jump
    /// slash, plus the combo under 3 m (`+0xDDC` = 0: the soldiers of R-00).
    pub(super) fn turn_attack(&mut self, input: &TickIn, out: &mut TickOut) -> bool {
        let t = &input.target;
        if self.no_jump() || self.weapons[0] != 1 || !t.present || t.dist2 >= 25.0 {
            return false;
        }
        if self.rng.int(0, 3) != 0 {
            return false;
        }
        self.request(action::JUMP_SLASH);
        if t.dist2 < 9.0 {
            self.request(action::COMBO);
        }
        out.arm_cooldown = Some(self.attack_interval);
        true
    }

    /// During / after a step (`0x00B56DB0`): the same draw within 30°, but
    /// the slash needs `+0xDDC` bit 0x80 or 0x20, which R-00's soldiers do
    /// not have (`SetType` 0xC / 0xD set them): the draw only.
    pub(super) fn step_attack(&mut self, input: &TickIn, _out: &mut TickOut) -> bool {
        let t = &input.target;
        if self.no_jump() || self.weapons[0] != 1 || !t.present || t.dist2 >= 25.0 || t.abs_rel_yaw >= 30f32.to_radians() {
            return false;
        }
        let _ = self.rng.int(0, 3);
        false
    }

    /// `0xB` (`0x00B29A70`): the idle `4`, 1 in 3 `5`, 1 in 50 one of
    /// `7` / `8` / `9`, the rifle's `0x30`; `+0x920` = 10, `+0x924` =
    /// 3..6 s (1 in 4: 1..1.5 s); replayed when it ends. The rifle's second
    /// idle (`0x2E3` / `0x2E5`, 1 in 20 `0x2E4`) after `+0x924`.
    pub(super) fn wait_no_weapon(&mut self, dt: f32) {
        match self.step {
            0 => {
                let mut id = 4;
                if self.rng.int(0, 100) % 3 == 0 {
                    id = 5;
                }
                if self.rng.int(0, 1000) % 50 == 0 {
                    id = [7, 8, 9][self.rng.int(0, 2) as usize];
                }
                if self.weapons[0] == 2 {
                    id = 0x30;
                }
                self.play(id, 1.0 / 6.0, 1.0);
                self.step = 1;
                self.timer = 10.0;
                self.timer2 = self.rng.int(0, 3) as f32 * 60.0 + 180.0;
                if self.rng.int(0, 3) == 2 {
                    self.timer2 = self.rng.int(0, 30) as f32 + 60.0;
                }
            }
            1 => {
                if self.weapons[0] != 2 || self.timer2 > 0.0 {
                    if self.finished() {
                        self.step = 0;
                    }
                } else {
                    self.step = 2;
                }
            }
            2 => {
                let mut id = [0x2E3, 0x2E5][self.rng.int(0, 1) as usize];
                if self.rng.int(0, 100) % 20 == 0 {
                    id = 0x2E4;
                }
                self.play(id, 1.0 / 6.0, 1.0);
                self.step = 3;
            }
            _ => {
                if self.finished() {
                    self.step = 0;
                }
            }
        }
        if self.timer > 0.0 {
            self.timer -= dt;
        }
        if self.timer2 > 0.0 {
            self.timer2 -= dt;
        }
    }
}
