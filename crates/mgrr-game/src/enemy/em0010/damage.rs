use super::*;

impl Soldier {
    /// Original: 0x00B3B5C0 (Em0010 killed), 0x00B345B0 (dying timer), 0x00B3BAF0 (timer count)
    ///
    /// The killing blow (`0x00B3B5C0`): the death spark and the dying timer
    /// (`0x00B345B0` with time -1: 240 + a random 0..120 frames, counted by
    /// `0x00B3BAF0`, then `0xB0002` vanishes the body), and the death action.
    pub(super) fn kill(&mut self) {
        self.death_kind = self.rng.int(0, 2);
        if self.vanish.is_none() {
            self.die_fx = true;
            self.vanish = Some(240.0 + self.rng.float(0.0, 120.0));
            // `0x00B345B0`: `+0x1170` stopped (fade 9).
            self.ctl_stops.push((ctl::DEATH2, 9.0));
        }
        // `0x00B3B5C0` / `0x00B4DDD0`: legless (`+0x1744` = 1) → `0x60008`.
        self.request(if self.limb.mode == 1 { action::LEGLESS_DEATH } else { action::DEATH });
    }

    /// Damage: `Em0010_onHit` (`0x00B4DDD0`, the parts R-00 needs): hit
    /// points, the reaction action by the hit's strength, death at 0.
    /// `dir` = yaw the attack travels along (attacker → soldier).
    pub fn take_hit(&mut self, damage: i32, dir: f32, heavy: bool, launch: bool) {
        if !self.alive() {
            return;
        }
        self.hit_dir = wrap(dir - self.yaw);
        self.hp -= damage;
        self.caution = Caution::Battle;
        // `Em0010_onHit`: a Zandatsu-able soldier (vtable +0x1D8, `+0x68C`)
        // does not die at 0 hit points, it reels again (`0xA0006`) and stays
        // open to the Zandatsu.
        if self.datsu_able() {
            self.hp = self.hp.max(0);
            self.request(action::STUN_HIT);
            return;
        }
        if self.hp <= 0 {
            self.hp = 0;
            self.kill();
            return;
        }
        if self.limb.mode == 1 {
            // `0x00B4DDD0`: a light hit in the legless mode is `0x60007`
            // (Raiden's blows take the heavier `0x6000B..` in `on_hit_inner`).
            if !launch && !heavy {
                self.request(action::LEGLESS_HIT);
            }
            return;
        }
        if launch {
            self.request(action::KNOCKDOWN);
        } else if heavy {
            self.request(action::HIT_HEAVY);
        } else {
            // `0x00B4DDD0`: `0xA0000`, the count `+0x13D4` up, odd →
            // `0xA000A`.
            self.request(action::HIT_LIGHT);
            self.hits += 1;
            if self.hits & 1 == 1 {
                self.request(action::HIT_LIGHT_2);
            }
        }
    }

    /// `Em0010_onHit` (`0x00B4DDD0`) for one of Raiden's hit records
    /// (`crate::raiden_hits`); `dir` = the yaw the blow travels along
    /// (Raiden → soldier). The guard stance blocks; else the guard roll,
    /// the damage, death, and the reaction the record's kind and `+0x8C` /
    /// `+0x90` bits ask for (the last request wins, as in the exe).
    ///
    /// The armour strip (kind `0x92`) is in `b4c_startup::hit_flags_b4f530`
    /// but not wired here yet. Not ported: the shield guard (`+0x377` bit 0x8000), the
    /// attacker's callback / grab (`+0x184` = 9), the
    /// kill record `0x00B354B0` and the dead soldiers' reactions
    /// (`0x00B3C880`), `0xA0002` step 2
    /// (kind `0x4F` while parried), `0xA000D` (`+0x8C` bit 0x20000 or kind
    /// `0x54`: no record of Raiden's carries them), `0xA0007`, the
    /// `0x110000` / `+0x13A8` guard breaks (nothing of the port requests
    /// `0x110000`).
    ///
    /// The result word (`local_4`, `HitReply`): 1; `+0x8C` bit 0x10000 (the
    /// cut flag) adds 0x40 when Raiden's energy is usable (`0x00BDA170`,
    /// `energy`); `+0x8C` 0x8000 or kind 0x92 turn 0x40 into 0x20; a rolled
    /// guard is 2; the lift `0xA0014` adds 0x20000 (0x20040 with the cut
    /// flag); death adds 0x80.
    pub fn on_hit(&mut self, hit: &crate::raiden_hits::RaidenHit, dir: f32, energy: bool) -> HitReply {
        let o = self.on_hit_inner(hit, dir, energy);
        HitReply { outcome: o, word: if o == HitOutcome::Ignored { None } else { Some(self.word) } }
    }

    pub(super) fn on_hit_inner(&mut self, hit: &crate::raiden_hits::RaidenHit, dir: f32, energy: bool) -> HitOutcome {
        if !self.alive() || self.invuln > 0.0 || matches!(hit.kind, 0 | 1 | 2 | 0x1B0 | 0x147) {
            return HitOutcome::Ignored;
        }
        self.word = 1;
        // The intake (`0x00B5CCC0`) clears `+0x13A4`.
        self.dead_launch = false;
        if hit.f8c & 0x1_0000 != 0 && energy {
            self.word |= 0x40;
        }
        if hit.f8c & 0x8000 != 0 || hit.kind == 0x92 {
            self.word = (self.word & !0x40) | 0x20;
        }
        // The intake (`0x00B5CCC0`) clears `+0xDD4` bit 0x8000000; a level
        // above 5 sets it.
        self.big_hit = hit.level > 5;
        let mut damage = hit.damage;
        if hit.kind == 0x9D || hit.f8c & 0x10 != 0 {
            damage = 0;
        }
        let cur = self.action;
        // vt+0x1D8 as the blow lands.
        let datsu = self.datsu_able();
        self.caution = Caution::Battle;
        // The guard stance (`+0x13B8` is set by the startup): facing
        // Raiden, the block (`0x110002`) up to the limit (1 at rank 2, else
        // 2 blows), then the counter (`0x110003`).
        let guarding = matches!(cur, action::GUARD | action::GUARD_BLOCK | action::GUARD_TURN);
        if self.hp >= 1 {
            // Raiden's blow: the record's hit stop (`+0x10`, rate 0.01) and
            // 2 invincible frames.
            if hit.stop > 0 {
                self.hit_stop = f32::from(hit.stop);
            }
            self.invuln = 2.0;
        }
        if self.hp >= 1 && guarding && !datsu && hit.f8c & 0x2000 == 0 && (self.guard_rank == 2 || hit.level < 6) {
            self.yaw = wrap(dir + std::f32::consts::PI);
            let limit = if self.guard_rank == 2 { 1 } else { 2 };
            // DEVIATION: Raiden's busy tests (`0x00A8E2B0` / `0x00AC82F0`
            // with `0x00AC8350`: guard broken `0xA000B`, or always the
            // block) are taken as false.
            if self.guards < limit {
                self.request(action::GUARD_BLOCK);
            } else {
                self.request(action::GUARD_TURN);
            }
            self.guards += 1;
            // The block's hit stop: battle parameter `0x56` (`HitStopTime`).
            self.hit_stop = param_int(&self.params, 0x56, 3) as f32;
            return HitOutcome::Blocked;
        }
        self.hit_dir = wrap(dir - self.yaw);
        // The guard roll: kinds 0x4A..0x4C always at rank 2, 1 in 2 at
        // rank 1; kinds 0x10 / 0x30 / 0x32..0x35 1 in 2 at rank 2, 1 in 4
        // at rank 1. Not with a gun in hand, legless, or in `0xA000D` /
        // `0xA0015`. A rolled guard takes no damage.
        let mut guard = false;
        if matches!(hit.kind, 0x4A..=0x4C) && (self.guard_rank == 2 || (self.guard_rank == 1 && self.rng.int(1, 1000) & 1 != 0)) {
            guard = true;
        }
        if matches!(hit.kind, 0x10 | 0x30 | 0x32..=0x35) {
            match self.guard_rank {
                2 if self.rng.int(1, 1000) & 1 != 0 => guard = true,
                1 if self.rng.int(1, 1000) & 3 == 2 => guard = true,
                _ => {}
            }
        }
        if matches!(self.weapons[0], 2 | 3) || self.legless() || cur == action::DOWN_UP {
            guard = false;
        }
        if guard {
            damage = 0;
        }
        self.hp -= damage;
        // `+0x90` bit 0x1000: killed outright.
        if hit.f90 & 0x1000 != 0 {
            self.hp = 0;
        }
        if self.hp < 1 {
            self.hp = 0;
            self.dying = true;
            self.word |= 0x80;
            if !datsu {
                self.kill();
                return HitOutcome::Killed;
            }
            // Open to the Zandatsu: `0x00B345B0` — the death spark, and the
            // vanish 240..360 frames later.
            if self.vanish.is_none() {
                self.die_fx = true;
                self.vanish = Some(240.0 + self.rng.float(0.0, 120.0));
                self.ctl_stops.push((ctl::DEATH2, 9.0));
            }
        }
        // `0x00B2E880`: the motion's guard bits (`+0xDD4` 0x400 / 0x200 from
        // flags 5 / 6, `0x00B5F290`) keep the light reaction off.
        let light = !(self.flag(5) || self.flag(6));
        // `+0x174C` (30) loses levels above 4; nothing reads it.
        if hit.level > 4 {
            self.stagger -= i32::from(hit.level);
        }
        // The legless mode (`+0x1744` = 1) takes its own light hit and, after
        // the common requests below, the knock-backs (`knockback.rs`).
        let legless = self.limb.mode == 1;
        if !self.flag(0x10) && light && !(legless && cur == action::LEGLESS_STUN) {
            if legless {
                self.request(action::LEGLESS_HIT);
            } else {
                self.request(action::HIT_LIGHT);
                self.hits += 1;
                if self.hits & 1 == 1 {
                    self.request(action::HIT_LIGHT_2);
                }
            }
        }
        if matches!(hit.kind, 0x42 | 0x63 | 0x44) && !legless {
            self.request(action::HIT_LIGHT_2);
        }
        if hit.kind == 0x3B {
            self.request(action::HIT_A0017);
        }
        if hit.kind == 0x3E {
            self.request(action::HIT_A0018);
        }
        if hit.kind == 0x46 || hit.f90 & 0x800_0000 != 0 {
            self.request(action::LAUNCHED);
        }
        // Legless: only with the leg-kind 8 / 9 flag (`+0xDD4` 0x20000).
        if matches!(hit.kind, 0x34 | 0x40) && (!legless || self.limb.leg89) {
            self.request(action::HIT_LOW);
        }
        if hit.f90 & 0x200_0000 != 0 {
            self.request(action::KNOCKDOWN);
            self.stagger = crate::combat::STAGGER;
            // Turned toward Raiden (`vt+0x308(0.97, ..)`).
            let to = wrap(dir + std::f32::consts::PI - self.yaw);
            self.yaw = wrap(self.yaw + to * 0.97);
            self.hit_dir = wrap(dir - self.yaw);
        }
        if hit.f90 & 0x80_0000 != 0 {
            self.stagger = crate::combat::STAGGER;
            self.request(action::STUN);
        }
        if hit.f90 & 0x100_0000 != 0 {
            self.stagger = crate::combat::STAGGER;
            self.request(action::THROWN);
        }
        if matches!(hit.kind, 0x4B | 0x4C) {
            if guard {
                self.request(action::GUARD);
                self.word = 2;
            } else {
                self.stagger = 8;
                self.request(action::LIFTED);
                self.word |= if hit.f8c & 0x1_0000 != 0 && energy { 0x2_0040 } else { 0x2_0000 };
            }
        }
        // `+0x8C` bit 1 does the same, after `vt+0x358(0x18E, 0)` (that effect call is
        // not wired here).
        if cur != action::DOWN_UP && hit.f8c & 0x801 != 0 && !legless {
            self.request(action::DOWN_UP);
        }
        if hit.f90 & 0x8000_0000 != 0 {
            self.request(action::HIT_A0017);
        }
        if hit.f90 & 0x4000_0000 != 0 {
            self.request(action::HIT_A0018);
        }
        if hit.f90 & 0x2000_0000 != 0 {
            self.request(action::BLOWN);
        }
        if hit.f90 & 0x8_0000 != 0 && !legless {
            self.request(action::HIT_HEAVY);
        }
        if guard && matches!(hit.kind, 0x4A | 0x10 | 0x30 | 0x32..=0x35) {
            self.request(action::GUARD);
            self.word = 2;
        }
        // Open to the Zandatsu: reeling again, unless the record throws it.
        // (Legless: the block below.)
        if datsu && !legless {
            self.request(action::STUN_HIT);
            if hit.f90 & 0x200_0000 != 0 {
                self.request(action::KNOCKDOWN);
            }
            if hit.f90 & 0x4000_0000 != 0 {
                self.request(action::HIT_A0018);
            }
            if hit.f90 & 0x2000_0000 != 0 {
                self.request(action::BLOWN);
            }
            if hit.f90 & 0x8000_0000 != 0 {
                self.request(action::HIT_A0017);
            }
        }
        if legless {
            self.legless_hit_block(hit.kind, hit.f8c, hit.f90, datsu, cur);
        }
        HitOutcome::Hit
    }

    /// `0x00B3AF80`: the guard chance of the light hits' thinks — a blade
    /// soldier (types 1 / 5 / 6 / 7) without `SetFlag` 0x800, faced
    /// (`+0x13C8`), not after a big hit at rank 0: every `guard_every`-th
    /// time (parameters `0x69` + rand(`0x6A`) again). DEVIATION: Raiden is
    /// taken as not busy (`0x00AC82F0`, his vt+0x32C; busy: a 1-in-
    /// parameter-`0x62` roll); `+0xFA4`, `+0xDD8` 0x400 / 0x2000000 and the
    /// global 0x20000 are not modelled.
    pub(super) fn guard_chance(&mut self, t: &TargetInfo) -> bool {
        if !matches!(self.weapons[0], 1 | 5 | 6 | 7) || self.set_flag & 0x800 != 0 || !self.faced(t) || (self.guard_rank == 0 && self.big_hit) {
            return false;
        }
        self.guard_count += 1;
        if self.guard_count == self.guard_every {
            self.guard_count = 0;
            let d = self.difficulty;
            self.guard_every = super::super::assets::param_hp(&self.params, 0x69, d) + self.rng.int(0, super::super::assets::param_hp(&self.params, 0x6A, d));
            return true;
        }
        false
    }

    /// The guard stance `0x110001` (`0x00B29E20`), the block `0x110002`
    /// (`0x00B42D20`) and the counter `0x110003` (`0x00B42E90`).
    /// The stance also arms `+0x924` with 3.0 (`DAT_0163B75C`) and counts it
    /// down, and its tail runs `timer -= dt` again while the timer is
    /// positive, so the stance timer drains at twice the frame rate.
    /// The counter's phase 0 also starts the gun motion `0x00B34FD0(0x01646524, 1)`.
    /// DEVIATION: the `+0xDD8` 0x2000 flag that the stance and the block set
    /// when their timer runs out is not ported; neither is the counter's gun motion.
    pub(super) fn guard(&mut self, input: &TickIn) {
        if self.step == 0 {
            // All three stop the stun effect (`+0x15D0`, fade 1).
            self.ctl_stops.push((ctl::STUN, 1.0));
            match self.action {
                action::GUARD => {
                    self.play(table::GUARD, 10.0 / 60.0, 1.0);
                    self.timer = 60.0 + self.rng.float(0.0, 0.5) * 60.0;
                    self.timer2 = 3.0;
                }
                action::GUARD_BLOCK => {
                    self.play(table::GUARD_BLOCK, 10.0 / 60.0, 1.0);
                    self.timer = 60.0;
                    // `+0x15A0` = (0, 0, −0.2) turned by the yaw.
                    self.push = Quat::from_rotation_y(self.yaw) * Vec3::new(0.0, 0.0, -0.2);
                    self.invuln = 5.0;
                }
                _ => {
                    self.play(table::GUARD_TURN, 10.0 / 60.0, 1.0);
                    // vt+0x308(1, 0.01°, 180°): faced at once.
                    if input.target.present {
                        self.face = Some(input.target.pos);
                    }
                    self.turn(1.0, 0.01f32.to_radians(), std::f32::consts::PI);
                    self.invuln = 5.0;
                }
            }
            self.step = 1;
        }
        match self.action {
            action::GUARD | action::GUARD_BLOCK => {
                // Both drain `+0x924` (the block too, `0x00B42D20` phase 1).
                self.timer2 -= input.time;
                self.timer -= input.time;
                if self.timer < 0.0 {
                    if self.action == action::GUARD {
                        self.set_wait();
                    } else {
                        self.request(action::GUARD);
                    }
                }
            }
            _ => {
                if self.finished() {
                    self.set_wait();
                }
                if self.flag(10) {
                    self.set_wait();
                    self.request(action::COUNTER_SLASH);
                }
            }
        }
        // Original: the tails of 0x00B29E20, 0x00B42D20 and 0x00B42E90 all run
        // `+0x920 -= dt` again while it is positive.
        if self.timer > 0.0 {
            self.timer -= input.time;
        }
    }
}
