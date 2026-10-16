use super::*;

impl Soldier {
    /// Guard broken `0xA000B` (`0x00B3DFA0`) and `0xA0015` (`0x00B36970`):
    /// down `0x1DF`, lying `0x1E0` (one loop, *inferred* end of the looping
    /// unit), up `0x1E1`, the attack timer, `SetWait`, the "awake" line.
    pub(super) fn down_up(&mut self, out: &mut TickOut) {
        match (self.action, self.step) {
            (action::GUARD_BROKEN, 0) => {
                self.play(0x1DF, 0.0, 1.0);
                self.guards = 0;
                self.step = 1;
            }
            (action::GUARD_BROKEN, _) => {
                if self.finished() {
                    self.request_step(action::DOWN_UP, 2);
                }
            }
            (_, 0) => {
                // `0x00B36970` (pure form `b38_steps::step_b36970`): the
                // mirror bit `+0x1748 & 1` mirrors all three units.
                self.play_flags(0x1DF, 2.0 / 60.0, 1.0, self.limb.arm_mirror);
                self.step = 1;
            }
            (_, 1) => {
                if self.finished() {
                    self.step = 2;
                }
            }
            (_, 2) => {
                self.play_flags(0x1E0, 0.0, 1.0, self.limb.arm_mirror);
                self.step = 3;
            }
            (_, 3) => {
                if self.loop_done() {
                    self.step = 4;
                }
            }
            (_, 4) => {
                self.play_flags(0x1E1, 0.0, 1.0, self.limb.arm_mirror);
                self.step = 5;
            }
            _ => {
                if self.finished() {
                    self.arm_attack_cooldown();
                    self.set_wait();
                    out.sounds.push((0.0, "em0010_vo_line_action_awake".into()));
                }
            }
        }
    }

    /// The current unit ended, or a looping one went round once.
    pub(super) fn loop_done(&self) -> bool {
        self.motion.cur.as_ref().is_none_or(|t| t.finished() || t.loops > 0)
    }

    /// The end of a reaction (`0x00B3B400` "get up"): `0xA0011`, or the
    /// legless state. A dying soldier (`+0x4E4`) holds its last step until
    /// the vanish timer of `0x00B345B0` ends it.
    pub(super) fn reaction_end(&mut self, from_hold: bool) {
        if self.dying {
            self.step = HOLD;
            return;
        }
        if self.legless() {
            self.set_wait();
        } else if from_hold {
            // `0x00B3B440`: `0xA0010`.
            self.request(action::GET_UP_HOLD);
        } else {
            self.request(action::GET_UP);
        }
    }

    /// One reaction motion, then get up: `0xA000C` thrown `0x1AD`
    /// (`0x00B3E070`), `0xA000F` `0x1D9` (`0x00B3E4C0`), `0xA0014` lifted
    /// `0x1DB` (`0x00B3EAC0`, with the attack timer), `0xA0017` / `0xA0018`
    /// `0x191` / `0x192`. The cut-kind reactions `0x00B3B110` (cut kind
    /// 0x10 only) are not ported; the lift's rise (`0x00A8E520`) neither.
    pub(super) fn one_reaction(&mut self) {
        if self.step == 0 {
            let (id, blend) = match self.action {
                action::THROWN => (0x1AD, 0.0),
                action::HIT_LOW => (0x1D9, 0.0),
                action::LIFTED => (0x1DB, 2.0 / 60.0),
                action::HIT_A0017 => (0x191, 2.0 / 60.0),
                _ => (0x192, 2.0 / 60.0),
            };
            self.play(id, blend, 1.0);
            if matches!(self.action, action::THROWN | action::HIT_LOW | action::LIFTED) {
                self.guards = 0;
            }
            self.step = 1;
            return;
        }
        if self.step == 1 && self.finished() {
            if self.action == action::LIFTED {
                self.arm_attack_cooldown();
            }
            let hold = matches!(self.action, action::THROWN | action::HIT_A0017 | action::HIT_A0018);
            self.reaction_end(hold);
        }
    }

    /// Launched `0xA0012` (`0x00B3D760`): `0x1A7` with the vertical speed
    /// `+0x894` = parameter `0x53` (0.13, *inferred* metres a frame) and
    /// 8 invincible frames, `0x1A8` until it lands → `0xA0009` (`0x00B3DC20`:
    /// `0x1A9`, the attack timer, get up). Blown away `0xA0019`
    /// (`0x00B3E740`): `0x4CB` turned from the hit → `0x4CC` while in the
    /// air → `0x4CD`, the attack timer, get up. The launch hangs at the top
    /// (`hang.rs`, parameter `0x52`). Not ported: the effect `0x3D`, vt+0x1D4 /
    /// +0x314 / +0x318.
    pub(super) fn launched(&mut self) {
        let on_ground = self.body.grounded;
        match (self.action, self.step) {
            (action::LAUNCHED, 0) => {
                self.play(0x1A7, 0.0, 1.0);
                self.body.vel_y = param_float(&self.params, 0x53) * 60.0;
                self.hang.arm(param_float(&self.params, 0x52));
                self.body.grounded = false;
                self.invuln = 8.0;
                self.guards = 0;
                self.step = 1;
            }
            (action::LAUNCHED, 1) => {
                if self.finished() {
                    self.step = 2;
                }
            }
            (action::LAUNCHED, 2) => {
                self.play(0x1A8, 0.1, 1.0);
                self.step = 3;
            }
            (action::LAUNCHED, _) => {
                if on_ground {
                    self.request(action::LANDING);
                }
            }
            (action::LANDING, 0) => {
                self.play(0x1A9, 1.0 / 60.0, 1.0);
                self.guards = 0;
                self.step = 1;
            }
            (action::LANDING, _) => {
                if self.finished() {
                    self.arm_attack_cooldown();
                    self.reaction_end(false);
                }
            }
            (_, 0) => {
                self.play(0x4CB, 2.0 / 60.0, 1.0);
                self.yaw = wrap(self.yaw + self.hit_dir + std::f32::consts::PI);
                // The blow now comes from straight ahead.
                self.hit_dir = -std::f32::consts::PI;
                self.step = 1;
            }
            (_, 1) => {
                if self.finished() {
                    self.step = if on_ground { 4 } else { 2 };
                }
            }
            (_, 2) => {
                self.play(0x4CC, 2.0 / 60.0, 1.0);
                self.step = 3;
            }
            (_, 3) => {
                if on_ground {
                    self.step = 4;
                }
            }
            (_, 4) => {
                self.play(0x4CD, 2.0 / 60.0, 1.0);
                self.step = 5;
            }
            _ => {
                if self.finished() {
                    self.arm_attack_cooldown();
                    self.reaction_end(false);
                }
            }
        }
    }

    /// Get up `0xA0010` (`0x1AB`) / `0xA0011` (`0x1AA`) (`0x00B3E5B0`): at
    /// the end the attack timer and `SetWait`; a blade soldier within
    /// 2.5 m with the shared cooldown over strikes back — `0x10001` beyond
    /// 60°, `0x10005` beyond 120°.
    pub(super) fn get_up(&mut self, input: &TickIn) {
        if self.step == 0 {
            let id = if self.action == action::GET_UP_HOLD { 0x1AB } else { 0x1AA };
            self.play(id, 2.0 / 60.0, 1.0);
            self.step = 1;
            return;
        }
        if self.finished() {
            self.arm_attack_cooldown();
            self.set_wait();
            let t = &input.target;
            if self.weapons[0] == 1 && t.present && input.global_cooldown <= 0.0 && t.dist2 < 6.25 {
                if t.abs_rel_yaw > 60f32.to_radians() {
                    self.request(action::SLASH_2);
                }
                if t.abs_rel_yaw > 120f32.to_radians() {
                    self.request(action::TURN_SLASH);
                }
            }
        }
    }

    /// A limb cut off in Blade Mode (`limb` = the mesh prefix): the cut's
    /// damage (battle parameter `0x7A`, `0x00B392C0`), the weapon dropped
    /// with the right arm, death with the head; else `LIMB_CUT`.
    pub fn sever(&mut self, limb: &'static str, damage: i32, dir: f32) {
        if !self.alive() || self.severed.contains(&limb) {
            return;
        }
        self.severed.push(limb);
        self.caution = Caution::Battle;
        self.hit_dir = wrap(dir - self.yaw);
        if limb.starts_with("R_arm_") {
            self.drawn = false;
            self.weapons[0] = 0;
        }
        self.hp -= damage;
        if self.hp <= 0 || limb == "head" {
            self.hp = 0;
            self.death_kind = self.rng.int(0, 2);
            self.request(action::DEATH);
            return;
        }
        self.request(action::LIMB_CUT);
    }

    /// The soldier's attack was parried (`0xA0002`; `perfect` = the counter
    /// stuns it: `0xA0005`, *inferred* to be what the counter's hit flag
    /// `0x800000` requests in `Em0010_onHit`).
    pub fn parried(&mut self, perfect: bool) {
        if !self.alive() {
            return;
        }
        if perfect {
            self.request(action::STUN);
        } else {
            self.request(action::PARRIED);
        }
    }

    /// Open to the Zandatsu (`Em0010` vtable +0x1D8 → `+0x68C`): the dispatchers
    /// (`0x00B52E40`, `0x00B5D0A0`, ...) clear the flag each frame and set it
    /// only in the reeling reactions `0xA0005`..`0xA0008`, `0xA0012`,
    /// `0xA0014` (ours: `0xA0007` is not ported). A Blade Mode cut through the body of such a soldier is the
    /// cut kind `0x10` of `Em0010_cutEvaluate` (`0x00B392C0`): the spine.
    pub fn datsu_able(&self) -> bool {
        self.alive()
            && (matches!(
                self.action,
                action::STUN
                    | action::STUN_HIT
                    | action::STUN_AGAIN
                    | action::LAUNCHED
                    | action::LIFTED
                    // The legless dispatcher `0x00B51FC0` sets it in `0x6000C..0x6000F`; the
                    // knock-back `0x6000B` sets it through its fall (steps 0..3).
                    | action::LEGLESS_LAUNCH
                    | action::LEGLESS_DEAD_LAUNCH
                    | action::LEGLESS_DEAD_AIR
                    | action::LEGLESS_DEAD_FALL
            ) || (self.action == action::LEGLESS_KNOCK && self.step <= 3))
    }

    /// Original: 0x00B3DBC0 (Em0010 action 0xA0008, reeling on)
    ///
    /// Reeling (`0xA0005` `0x00B3D760`, `0xA0006` `0x00B3D940`, `0xA0008`
    /// `0x00B3DBC0`): open to the Zandatsu until the timer runs out
    /// (`stunned`, frames), then back to the wait (`0xA0009`).
    pub(super) fn stun(&mut self) {
        match (self.action, self.step) {
            (action::STUN, 0) => {
                self.play(0x1A7, 0.0, 1.0);
                // Param 0x47 (10; *inferred* to be seconds) arms the timer.
                self.stunned = param_float(&self.params, 0x47).max(1.0) * 60.0;
                self.step = 1;
            }
            (action::STUN, 1) if self.finished() => {
                self.play(0x1A8, 0.0, 1.0);
                self.step = 2;
            }
            (action::STUN_HIT, 0) => {
                let id = if self.rng.int(0, 1) == 0 { 0x1E3 } else { 0x1E4 };
                self.play(id, 0.0, 1.0);
                self.step = 1;
            }
            (action::STUN_HIT, 1) if self.finished() => self.request(action::STUN_AGAIN),
            (action::STUN_AGAIN, 0) => {
                self.play(0x1A8, 2.0 / 60.0, 1.0);
                self.step = 1;
            }
            _ => {}
        }
        if matches!((self.action, self.step), (action::STUN, 2) | (action::STUN_AGAIN, 1)) && self.stunned <= 0.0 {
            self.stunned = 0.0;
            if self.dying {
                self.step = HOLD;
            } else {
                self.set_wait();
            }
        }
    }

    /// `0xA0000` / `0xA0001` / `0xA0002` (`0x00B50B00`, `0x00B3CC60`,
    /// `0x00B3CE80`).
    pub(super) fn hit_reaction(&mut self, input: &TickIn) {
        if self.step == 0 {
            let d = self.hit_dir;
            // The exe's side windows: 45°..135° either side.
            const Q: f32 = std::f32::consts::FRAC_PI_4;
            const Q3: f32 = 3.0 * std::f32::consts::FRAC_PI_4;
            let id = match self.action {
                action::HIT_LIGHT => {
                    let front = [0x195, 0x196, 0x197][self.rng.int(0, 2) as usize];
                    if d * d < 0.616_85 {
                        if self.rng.int(0, 1) == 0 {
                            0x198
                        } else {
                            0x199
                        }
                    } else if d > Q && d < Q3 {
                        if self.rng.int(0, 1) == 0 {
                            0x19A
                        } else {
                            0x19B
                        }
                    } else if d < -Q && d > -Q3 {
                        if self.rng.int(0, 1) == 0 {
                            0x19C
                        } else {
                            0x19D
                        }
                    } else {
                        front
                    }
                }
                action::HIT_HEAVY => {
                    if d * d >= 2.467_4 {
                        0x19F
                    } else if d > Q && d < Q3 {
                        0x1A1
                    } else if d < -Q && d > -Q3 {
                        0x1A2
                    } else {
                        0x1A0
                    }
                }
                // Parried: knocked back (`0x1D5` `5010`).
                _ => 0x1D5,
            };
            self.play(id, 2.0 / 60.0, 1.0);
            self.step = 1;
            return;
        }
        if self.finished() {
            // The light / heavy hits (`0x00B50B00` / `0x00B3CC60`) step
            // away and counter; the parried recoil (`0x00B3CE80`) only
            // re-arms the cooldown and waits.
            let was_light = self.action != action::PARRIED;
            self.arm_attack_cooldown();
            self.set_wait();
            // Close and in front: step away (`sVar2 + 0x19`).
            let t = &input.target;
            if was_light && t.present && t.dist2 < 30.25 && t.abs_rel_yaw < 60f32.to_radians() {
                let i = self.rng.int(0, 2) as usize;
                self.request(action::STEP[i]);
            }
            // The light hit's counter (`0x00B3CB30`): a blade soldier within
            // 2.5 m, 1 in 2 → the second slash (beyond 120° the turning one).
            if was_light && !self.no_jump() && matches!(self.weapons[0], 1 | 5 | 6 | 7) && t.present && t.dist2 < 6.25 && self.rng.int(0, 1) != 0 {
                self.request(action::SLASH_2);
                if t.abs_rel_yaw > 120f32.to_radians() {
                    self.request(action::TURN_SLASH);
                }
            }
        }
    }

    /// `0xA0004` (`0x00B3D300`): thrown down, lie, get up.
    pub(super) fn knockdown(&mut self) {
        let back = self.hit_dir * self.hit_dir < 2.467_4;
        match self.step {
            0 => {
                self.play(if back { 0x4C7 } else { 0x4C3 }, 2.0 / 60.0, 1.0);
                self.step = 1;
            }
            1 => {
                if self.finished() {
                    self.play(if back { 0x4C8 } else { 0x4C4 }, 0.0, 1.0);
                    self.timer = 40.0;
                    self.step = 2;
                }
            }
            2 => {
                self.timer -= 1.0;
                if self.timer <= 0.0 {
                    self.play(if back { 0x4C9 } else { 0x4C5 }, 5.0 / 60.0, 1.0);
                    self.step = 3;
                }
            }
            _ => {
                if self.finished() && self.step != HOLD {
                    self.arm_attack_cooldown();
                    // `0x00B3D300`: a dying soldier holds.
                    if self.dying {
                        self.step = HOLD;
                    } else {
                        self.set_wait();
                    }
                }
            }
        }
    }

    /// Original: 0x00B3F320 (Em0010 action 0xB0000)
    ///
    /// `0xB0000` (`0x00B3F320`): the death motion by variant (`0x1B0..0x1B2`
    /// `41a0..41a2`, 232..342 frames), then up to 60 random frames after it
    /// ends the body vanishes (step 2 calls `0x00B346D0` and starts the 180-frame
    /// wait before the removal `0x009FDDE0`, which the port skips: the vanish hides
    /// the body, `0x00B2AA90`). The spark death and the dying timer (240..360
    /// frames from the kill, `0x00B345B0`) start at the blow
    /// (`Soldier::kill`); whichever runs out first vanishes the body.
    pub(super) fn death(&mut self, out: &mut TickOut) {
        match self.step {
            0 => {
                let speed = self.rng.float(0.9, 1.2);
                self.play(0x1B0 + self.death_kind.clamp(0, 2) as u32, 1.0 / 60.0, speed);
                self.timer = self.rng.float(0.0, 60.0);
                self.step = 1;
            }
            1 => {
                if self.finished() {
                    self.timer -= 1.0;
                    if self.timer <= 0.0 {
                        self.step = 2;
                    }
                }
            }
            2 => {
                // `0x00B346D0` (the dying timer may have run it already).
                self.vanish_now(out);
            }
            _ => {}
        }
    }
}
