use super::*;

impl Ray {
    /// Raiden's blow on a hit body `part` (`0x00AFC7E0`, vtable `+0x32C`):
    /// hit points (none while weak); at 0 RAY turns weak (`+0x2F90`: hint
    /// `0x14` once, the stagger). Else the part's pool (not in the down
    /// actions 0x1F..0x21): the body's breaks into the stagger (every second
    /// break its effect `0x33` once) and the head's part-QTE window; a leg's
    /// half and its emptying into the leg reaction (`0x28` left, `0x29`
    /// right), the foot's blast `0x36` and `em0200_se_dmg_exp_foot`, its
    /// effect `0x35` / `0x34` the first time, and the leg's window. The
    /// requests are unconditional.
    /// Whether a blow gets past `take_hit`'s gates: the exe then relays it
    /// to the attacker (`vtable +0x198` = `0x00A8CDE0`) with the result word
    /// 1 (`0x00AFC7E0` and `Em020a`'s `0x0054F6A0` alike).
    pub fn relays_hit(&self) -> bool {
        !(!self.alive() || self.scripted() || self.run || self.set_type == 2)
    }

    /// The roof body's hit handler `0x0054F6A0`, before its gates: of the
    /// records gathered this frame (sets 0 / 1 / 6 / 8 / 0xE), the strongest
    /// so far sets `+0x2260` when it carries a cut plane (`+0x94`: Raiden's
    /// slash-record feed `0x00BBE290`, or the Blade Mode cutter); the head-down
    /// action reads it (`roof.camera_ready`). The exe clears it at the
    /// handler's start each frame; the port clears it at the action's start
    /// (its only reader).
    /// Original: 0x0054F6A0 (the `+0x2260` part)
    pub fn slash_record_hit(&mut self, plane: bool) {
        if self.kind == RayBody::Ray02 && plane {
            self.roof.camera_ready = true;
        }
    }

    pub fn take_hit(&mut self, damage: i32, part: &str) -> Vec<String> {
        let mut sounds = Vec::new();
        if !self.relays_hit() {
            return sounds;
        }
        self.caution = Caution::Battle;
        // 00AFCA49..00AFCA87 scales the hit by the contacted armor body:
        // body=2A, core=2B, both armored legs=2C (00AF70A0..B8). Exposed leg bodies
        // (ids 9/10) use 1.0. The previous port skipped these x87 multiplies.
        let p = part.to_ascii_lowercase();
        let left = p.contains("lreg") || p.contains("lfoot");
        let right = p.contains("rreg") || p.contains("rfoot");
        let param = if left && self.cut_parts & 0x10 == 0 { Some(0x2C) }
            else if right && self.cut_parts & 0x40 == 0 { Some(0x2C) }
            else if p.contains("core") { Some(0x2B) }
            else if !left && !right && p.contains("body") { Some(0x2A) }
            else { None };
        let scale = param.and_then(|id| self.params.float_for_difficulty(id, self.difficulty)).unwrap_or(1.0);
        let damage = if self.weak { 0 } else { (damage as f32 * scale) as i32 };
        self.hp = (self.hp - damage).max(if self.kind == RayBody::Ray01 { 0 } else { 1 });
        if self.kind == RayBody::Ray02 && self.hp < RUN_HP {
            self.start_run();
            return sounds;
        }
        if self.hp < 1 {
            self.hp = 1;
            self.request(action::STAGGER, 0);
            if !self.weak {
                self.weak = true;
                self.set_flag(flag::WEAK);
            }
            return sounds;
        }
        // Part by the hit body's name (`_lreg` → left leg, `_rreg` → right,
        // the rest the body; *inferred* mapping of the exe's part ids 1 / 8
        // body, 3 / 10 left, 2 / 9 right).
        let idx = if right {
            2
        } else if left {
            1
        } else {
            0
        };
        if matches!(self.action, 0x1F..=0x21) {
            return sounds;
        }
        match idx {
            0 => {
                self.part_hits[0] += 1;
                self.hit_now[0] = true;
                self.pools[0] -= damage;
                if self.pools[0] < 0 {
                    self.pools[0] = self.pools_max[0];
                    self.request(action::STAGGER, 0);
                    self.body_breaks += 1;
                    if self.body_breaks > 1 {
                        self.body_breaks = 0;
                        if !self.broke_once[0] {
                            self.fx_owned.push(0x33);
                        }
                        self.broke_once[0] = true;
                    }
                    self.open_qte(0xC, true, true);
                }
            }
            1 | 2 => {
                let (pool, hits_i, act) = if idx == 1 { (1, 2, action::LEG_L) } else { (2, 1, action::LEG_R) };
                // The leg's foot bone (`0x20` left, `0x2B` right), its first
                // break effect (`0x35` / `0x34`) and its QTE window (`0xE` /
                // `0x10`).
                let (foot, first_fx, window) = if idx == 1 { (LEFT_FOOT, 0x35, 0xE) } else { (RIGHT_FOOT, 0x34, 0x10) };
                let foot_pos = self.bone_pos(foot).unwrap_or(self.body.pos);
                self.part_hits[hits_i] += 1;
                self.hit_now[hits_i] = true;
                self.pools[pool] -= damage;
                let half = &mut self.legs_half[pool - 1];
                if !*half && (self.pools[pool] as f32) < self.pools_max[pool] as f32 * 0.5 {
                    *half = true;
                    self.effects_out.push((0x36, foot_pos));
                    sounds.push("em0200_se_dmg_exp_foot".into());
                    self.request(act, 0);
                    self.open_qte(window, true, true);
                }
                if self.pools[pool] < 0 {
                    if !self.broke_once[pool] {
                        self.fx_owned.push(first_fx);
                    }
                    self.broke_once[pool] = true;
                    self.effects_out.push((0x36, foot_pos));
                    self.pools[pool] = self.pools_max[pool];
                    self.request(act, 0);
                    sounds.push("em0200_se_dmg_exp_foot".into());
                    self.open_qte(window, true, true);
                }
            }
            _ => {}
        }
        sounds
    }

    /// `0x0054F6A0` (the roof body's hit handler) with its hit points below
    /// 11: they stay at 10, action 0xB is requested and then `0x00547EB0`
    /// (action 0xE, `+0x4A0` = 1 so that 0xF follows) in the same frame —
    /// the last request wins —, RAY is put at (310, 17.45, 212.5) (vtable
    /// `+0x6C`), phase event 2 (`FUN_00C81E40(2)`: `btl_ray02_2_start`) and
    /// `+0x4E4` = 1 (no more hits).
    pub fn start_run(&mut self) {
        self.hp = RUN_HP - 1;
        self.run = true;
        self.beam = None;
        self.path = None;
        self.request(action::R2_RUN, 0);
        self.body.pos = RUN_RAY;
        self.event = Some(RayEvent::Run);
    }

    /// Opens the part-QTE window (`0x00AE9BD0` head `0xC`, `0x00AE9CA0`
    /// right leg `0x10`, `0x00AE9D70` left leg `0xE`): skipped once both of
    /// the part's cuts are done; `now` (the pool broke this hit) skips the
    /// 10-frame delay and slows the world (`FUN_00B7AB80(60, 0.01)`).
    /// Phase flag 0x2D ("Use Blade Mode to damage its armor!").
    pub(super) fn open_qte(&mut self, kind: u32, now: bool, target: bool) {
        self.qte_kind = None;
        let all = match kind {
            0xC => 7,
            0x10 => 0xC0,
            0xD => 8,
            _ => 0x30,
        };
        if self.cut_parts & all == all {
            return;
        }
        if now && target {
            self.slow = Some((60.0, 0.01));
        }
        self.qte_delay = if now { 0.0 } else { QTE_DELAY };
        self.qte_kind = Some(kind);
        self.qte_time = QTE_FRAMES;
        info!("RAY part QTE window {kind:#x} (now {now}, cut parts {:#x})", self.cut_parts);
        self.set_flag(flag::LEG_ATTACK);
    }

    /// Dev (`--boss-start part[-head|-r]`): opens a part-QTE window now.
    pub fn force_part_qte(&mut self, kind: u32) {
        // The area exists only during the matching hit reaction. Opening
        // its timer while still idle makes this capture entry unreachable.
        if kind == 0xF { self.cut_parts |= 0x10; }
        if kind == 0x11 { self.cut_parts |= 0x40; }
        self.request(match kind {
            0xC => action::STAGGER,
            0x10 | 0x11 => action::LEG_R,
            0xD => action::TAIL_HIT,
            _ => action::LEG_L,
        }, 0);
        self.open_qte(kind, true, true);
    }

    /// The QTE area RAY carries while its window is open (`0x00AEDAA0`):
    /// its kind by the part's cuts so far (`+0xDC4`), else none.
    pub fn qte_area(&self) -> Option<u32> {
        let kind = self.qte_kind?;
        // Registered by the reactions 0x26..0x29 only (and the down actions
        // 0x1F..0x21, which nothing in R-00 requests).
        if !matches!(self.action, action::TAIL_HIT | action::STAGGER | action::LEG_L | action::LEG_R | 0x1F..=0x21) {
            return None;
        }
        if self.qte_delay >= 0.0 || self.qte_time <= 0.0 {
            return None;
        }
        available_part(kind, self.cut_parts)
    }

    /// RAY's cut callback (vtable `+0x150`, `0x00AE8F30`): Raiden started
    /// the part QTE of `event` (0x12–0x19).
    pub fn part_cut(&mut self, event: u32) {
        self.cut_region = event;
        self.qte_kind = None;
        let a = match event {
            0x12..=0x14 => action::PART_HEAD,
            0x15 => action::PART_TAIL,
            0x16 | 0x17 => action::PART_LFOOT,
            _ => action::PART_RFOOT,
        };
        self.beam = None;
        self.path = None;
        self.request(a, 0);
    }

    /// `0x00AFB7A0`: RAY held in its reaction while Raiden cuts: units
    /// `0xC2` (head) / `0xC3` (tail) / `0xC5` (left foot) / `0xC4` (right
    /// foot); the armour comes off as its own object (`RayArmorDebris`:
    /// head `em0209`, tail `em0202`, left foot `em0207`, right foot
    /// `em0206`) and the inner meshes show.
    pub(super) fn sever(&mut self) {
        if self.step != 0 {
            return;
        }
        self.step = 1;
        let unit = match self.action {
            action::PART_TAIL => 0xC3,
            action::PART_LFOOT => 0xC5,
            action::PART_RFOOT => 0xC4,
            _ => 0xC2,
        };
        self.play(unit, 10.0 / 60.0, 1.0);
        let (debris, outer, inner) = part_meshes(self.cut_region);
        for m in outer {
            if !self.hidden.contains(m) {
                self.hidden.push(m);
            }
        }
        for m in inner {
            if !self.shown.contains(m) {
                self.shown.push(m);
            }
        }
        self.debris = debris;
    }

    /// RAY's think when Raiden's part QTE ends (`0x00AFFFF0`, actions
    /// 0x32–0x35): cut → the part's blast (effect `0x36` at its bone), the
    /// scar mesh (`sc` / `srl` / `srr`) and the part marked cut (`+0xDC4`);
    /// not cut → the armour back on. Then the wait.
    pub fn part_done(&mut self, cut: bool) {
        let region = self.cut_region;
        let (_, outer, inner) = part_meshes(region);
        if cut {
            let (bit, bone, scar): (u16, Option<i16>, Option<&'static str>) = match region {
                0x12 => (1, Some(6), Some("sc")),
                0x13 => (4, None, None),
                0x14 => (2, None, None),
                0x15 => (8, None, None),
                0x16 => (0x10, Some(0x20), Some("srl")),
                0x17 => (0x20, None, None),
                0x18 => (0x40, Some(0x2B), Some("srr")),
                0x19 => (0x80, None, None),
                _ => (0, None, None),
            };
            if self.cut_parts & bit == 0 {
                // `0x00A8EE30(damage, 0)`, followed by the completion
                // handler's <2 HP clamp and weakened flag.
                self.hp = (self.hp - part_cut_damage(&self.params, region, self.difficulty)).max(1);
                if self.hp == 1 {
                    self.weak = true;
                    self.set_flag(flag::WEAK);
                }
            }
            self.cut_parts |= bit;
            // `0x00AFFFF0` for the tail (`+0xDC0 == 0x15`): phase flag 0x56
            // (`0x00C81B30`). Not ported: `0x009C6540(9)`, `+0x1D04 = 1`,
            // `DAT_01B77CD4 |= 1`, the tail meshes / effects it switches.
            if region == 0x15 {
                self.set_flag(super::flag::TAIL_CUT);
            }
            if let Some(p) = bone.and_then(|b| self.bone_pos(b)) {
                self.effects_out.push((0x36, p));
            }
            if let Some(s) = scar {
                self.shown.push(s);
            }
        } else {
            self.hidden.retain(|h| !outer.contains(h));
            self.shown.retain(|h| !inner.contains(h));
        }
        self.debris = None;
        self.set_wait();
    }

    /// Parried by Raiden (`Pl0000_enemyHitCheck` `0x00BE9590`): the parry of
    /// hit kind `0xB5` (`No` 0x10, the blade slam) returns 3 from vtable
    /// `+0x184` (`0x00AE9080`) and RAY accepts event 0x10 in any action
    /// (`0x00AE8ED0`): the QTE starts — at any hit points.
    pub fn parried(&mut self, no: u32) -> bool {
        self.attack_result(no, false, true);
        if self.kind == RayBody::Ray01 && no == 0x10 && !self.scripted() {
            self.start_qte1();
            return true;
        }
        false
    }
}
