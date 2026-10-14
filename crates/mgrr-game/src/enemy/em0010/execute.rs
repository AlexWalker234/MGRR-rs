use super::*;

impl Soldier {
    pub(super) fn execute(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = input.target;
        if t.present {
            self.face = Some(t.pos);
        }
        let dt = input.time;
        match self.action {
            action::START_WALK => self.exec_start_walk(t.present),
            action::DROP_IN => self.exec_drop_in(),
            action::JUMP_DOWN => self.exec_jump_down(dt),
            action::LEDGE_JUMP => self.exec_ledge_jump(dt),
            action::DROP_ABOVE => self.exec_drop_above(dt),
            action::WAIT_NO_WEAPON => self.wait_no_weapon(dt),
            action::NOTICE => self.notice(&t, out),
            action::COMBAT_WAIT => {
                // `0x00B29FA0`: the stance; `+0x920` = 1..3 s (a 3..6 draw
                // first, overwritten), `+0x924` counts up. No turn here.
                if self.step == 0 {
                    self.play(table::STANCE, 0.3, 1.0);
                    self.guards = 0;
                    let _ = self.rng.int(3, 6);
                    self.step = 1;
                    self.timer = self.rng.int(1, 3) as f32 * 60.0;
                    self.timer2 = 0.0;
                } else {
                    self.timer -= dt;
                    self.timer2 += dt;
                }
            }
            action::START_ATTACK => {
                if self.step == 0 {
                    let id = match self.weapons[0] {
                        2 => 0x4D,
                        3 => 0x121,
                        _ => table::RUN[(self.variation % 3) as usize],
                    };
                    let sp = self.rng.float(0.8, 1.2);
                    self.play(id, 8.0 / 60.0, sp);
                    self.timer = self.rng.int(3, 6) as f32 * 60.0;
                    let _ = self.rng.int(0, 2);
                    self.step = 1;
                }
                self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
            }
            action::RUN => {
                // `0x00B37650`: the run of the variation, speed 0.8..1.2,
                // blend 8 frames, 3..6 s, `+0x924` = 0, `+0x940` = 0..2.
                if self.step == 0 {
                    let id = table::RUN[(self.variation % 3) as usize];
                    let sp = self.rng.float(0.8, 1.2);
                    self.play(id, 8.0 / 60.0, sp);
                    self.timer = self.rng.int(3, 6) as f32 * 60.0;
                    self.step = 1;
                    self.timer2 = 0.0;
                    self.run_roll = self.rng.int(0, 2);
                } else {
                    self.timer -= dt;
                    if self.timer < 0.0 {
                        self.set_wait();
                    }
                }
                self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
            }
            action::RUN_TO => {
                // `0x00B377E0`: until within 1.5 m of the point `+0x16C0`
                // (the target's position, `0x00B3FF10`) or the path's end
                // `+0x1718` (navigation not modelled).
                if self.step == 0 {
                    let id = table::RUN[(self.variation % 3) as usize];
                    let sp = self.rng.float(0.8, 1.2);
                    self.play(id, 1.0 / 6.0, sp);
                    self.step = 1;
                } else if t.dist2 < 2.25 {
                    self.set_wait();
                }
                self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
            }
            a if action::STRAFE.contains(&a) => {
                // `0x00B42FD0` / `0x00B43190`: 2..3 s; `0x00B2A210` (back):
                // 3..6 s. The side ones end with a 1-in-4 jump slash.
                let i = (a - action::STRAFE[0]) as usize;
                if self.step == 0 {
                    let sp = self.rng.float(0.8, 1.2);
                    self.play(table::STRAFE[i], 0.3, sp);
                    self.timer = if i == 2 { self.rng.int(3, 6) } else { self.rng.int(2, 3) } as f32 * 60.0;
                    if i != 2 {
                        self.timer2 = 0.0;
                    }
                    self.step = 1;
                } else {
                    self.timer -= dt;
                    if self.timer < 0.0 {
                        self.set_wait();
                        if i != 2 && self.rng.int(0, 3) == 0 && input.global_cooldown <= 0.0 && !self.no_jump() {
                            self.request(action::JUMP_SLASH);
                        }
                    }
                }
                self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
            }
            a if action::TURN.contains(&a) => {
                // `0x00B5D5A0` (around, root × 1.5, ≤ 4°) / `0x00B56AF0` /
                // `0x00B56C50` (sides, ≤ 2°): turn on flag 0; at the end
                // `SetWait`, the after-turn attack, a run or a run-to.
                let i = (a - action::TURN[0]) as usize;
                if self.step == 0 {
                    let sp = self.rng.float(0.8, 1.2);
                    self.play(table::TURN[i], 8.0 / 60.0, sp);
                    self.root_scale(if i == 0 { 1.5 } else { 1.0 });
                    self.step = 1;
                } else if self.finished() {
                    self.set_wait();
                    if self.turn_attack(input, out) {
                        return;
                    }
                    if i == 0 && t.dist2 > 64.0 && t.abs_rel_yaw < 30f32.to_radians() && self.rng.int(0, 1) != 0 {
                        self.request(action::RUN);
                        return;
                    }
                    if self.searching() && !self.visible() && t.dist2 > 12.25 {
                        self.request(action::RUN_TO);
                        return;
                    }
                }
                if self.flag(0) {
                    self.turn(0.2, 0.1f32.to_radians(), if i == 0 { 4f32 } else { 2f32 }.to_radians());
                }
            }
            a if action::STEP.contains(&a) || action::BACK_STEP.contains(&a) => {
                // Steps `0x00B5D750` (root × 1.5, speed 0.8..1.2),
                // `0x00B56FF0` / `0x00B57160`; back steps `0x00B572D0` /
                // `0x00B573E0` (≤ 1°). Flag 0: the step attack; flag 15 or
                // the end: `SetWait`; after the first step a run.
                let back = action::BACK_STEP.contains(&a);
                if self.step == 0 {
                    let (id, sp, rs) = if back {
                        (table::BACK_STEP[(a - action::BACK_STEP[0]) as usize], 1.0, 1.0)
                    } else if a == action::STEP[0] {
                        (table::STEP[0], self.rng.float(0.8, 1.2), 1.5)
                    } else {
                        (table::STEP[(a - action::STEP[0]) as usize], 1.0, 1.0)
                    };
                    self.play(id, 2.0 / 60.0, sp);
                    self.root_scale(rs);
                    self.step = 1;
                } else {
                    if !back && self.flag(0) {
                        self.step_attack(input, out);
                    }
                    if !back && self.flag(0xF) {
                        self.set_wait();
                    }
                    if self.finished() {
                        self.set_wait();
                        if self.step_attack(input, out) {
                            return;
                        }
                        if a == action::STEP[0] && t.dist2 > 64.0 && t.abs_rel_yaw < 30f32.to_radians() && self.rng.int(0, 1) != 0 {
                            self.request(action::RUN);
                            return;
                        }
                    }
                }
                if back {
                    self.turn(0.1, 0.1f32.to_radians(), 1f32.to_radians());
                } else {
                    self.turn(0.2, 0.1f32.to_radians(), 10f32.to_radians());
                }
            }
            action::RIFLE_WAIT | action::RPG_WAIT => {
                // "ASS WAIT" `0x00B2AB60` / "RPG WAIT" `0x00B2AFC0`: the
                // aim blend node, `+0x920` = (1..3 + 1) s; no turn (the
                // thinks turn by the turn actions).
                if self.step == 0 {
                    let [m, c, p] = if self.action == action::RIFLE_WAIT { gun::RIFLE_WAIT } else { gun::RPG_WAIT };
                    self.play_aim(c, m, p, 8.0 / 60.0, 1.0);
                    self.timer = (self.rng.int(1, 3) as f32 + 1.0) * 60.0;
                    self.timer2 = 0.0;
                    self.step = 1;
                }
            }
            a if a == action::RIFLE_WALK_FWD || a == action::RIFLE_WALK_BACK || action::RIFLE_WALK.contains(&a) || action::RPG_WALK.contains(&a) => {
                // "ASS WALK" `0x00B2AC70` / "RPG WALK" `0x00B2B0D0`: the
                // walk unit between the aim's −1 / +1 units, blend 16
                // frames, `+0x920` = 1..3 s (read by nothing here); turning
                // to the target in sight (rifle 0.1, 0.1°..5°; RPG 0.1,
                // 0.01°..0.5°). Their thinks end them.
                let rpg = action::RPG_WALK.contains(&a);
                if self.step == 0 {
                    let blend = 16.0 / 60.0;
                    if rpg {
                        let i = (a - action::RPG_WALK[0]) as usize;
                        self.play_aim(gun::RPG_WALK[i], gun::RPG_WALK_AIM[0], gun::RPG_WALK_AIM[1], blend, 1.0);
                    } else {
                        let i = (a - action::RIFLE_WALK_FWD) as usize;
                        if !rpg {
                            let _ = self.rng.int(3, 6);
                        }
                        self.play_aim(gun::RIFLE_WALK_ALL[i], gun::RIFLE_WALK_AIM[0], gun::RIFLE_WALK_AIM[1], blend, 1.0);
                    }
                    self.timer = self.rng.int(1, 3) as f32 * 60.0;
                    self.timer2 = 0.0;
                    self.step = 1;
                }
                if t.present {
                    if rpg {
                        self.turn(0.1, 0.01f32.to_radians(), 0.5f32.to_radians());
                    } else {
                        self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
                    }
                }
            }
            a if action::RIFLE_TURN.contains(&a) || action::RPG_TURN.contains(&a) => {
                // `0x00B46500` / `0x00B472D0`: the turn unit, the burst
                // reset, back to the wait at its end; on flag 0 turning
                // (0.1, 0.1°..1.5°).
                let rpg = action::RPG_TURN.contains(&a);
                if self.step == 0 {
                    let id = if rpg { gun::RPG_TURN[(a - action::RPG_TURN[0]) as usize] } else { gun::RIFLE_TURN[(a - action::RIFLE_TURN[0]) as usize] };
                    self.play(id, 8.0 / 60.0, 1.0);
                    self.aim = 0.0;
                    self.fire_state = 0;
                    self.step = 1;
                } else if self.finished() {
                    self.request(if rpg { action::RPG_WAIT } else { action::RIFLE_WAIT });
                }
                if t.present && self.flag(0) {
                    self.turn(0.1, 0.1f32.to_radians(), 1.5f32.to_radians());
                }
            }
            action::RIFLE_RUN | action::RPG_RUN => {
                // `0x00B2AE30` / `0x00B2B270`: the run (`0x4D` / `0x121`),
                // blend 10 frames; its think ends it.
                if self.step == 0 {
                    let id = if self.action == action::RIFLE_RUN { gun::RIFLE_RUN } else { gun::RPG_RUN };
                    self.play(id, 1.0 / 6.0, 1.0);
                    self.step = 1;
                }
                if t.present {
                    self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
                }
            }
            action::RIFLE_RELOAD | action::RPG_RELOAD => {
                // `0x00B46AB0` / `0x00B47AE0`: own cooldown 120 frames (240
                // with `SetFlag` 0x40), the fire delay `+0x19DC` = param
                // `0x92` + rand `0x93` s (in a ninja run `0x97` / `0x98`;
                // RPG `0x94` / `0x95`), every frame; the magazine refilled
                // (param `0x9B`, `0x9C` in a ninja run; the RPG its maximum)
                // and the reload motion; its end → the wait.
                let rpg = self.action == action::RPG_RELOAD;
                self.attack_cooldown = if self.set_flag & 0x40 != 0 { 240.0 } else { 120.0 };
                let (a_id, b_id) = match (rpg, t.ninja_run) {
                    (true, _) => (0x94, 0x95),
                    (false, true) => (0x97, 0x98),
                    (false, false) => (0x92, 0x93),
                };
                self.fire_delay = param_float(&self.params, a_id) * 60.0 + self.rng.float(0.0, param_float(&self.params, b_id)) * 60.0;
                if self.step == 0 {
                    self.play(if rpg { gun::RPG_RELOAD } else { gun::RIFLE_RELOAD }, 8.0 / 60.0, 1.0);
                    self.ammo = if rpg { 1 } else { self.magazine_for(t.ninja_run) };
                    self.fire_state = 0;
                    self.step = 1;
                } else if self.finished() {
                    self.request(if rpg { action::RPG_WAIT } else { action::RIFLE_WAIT });
                }
            }
            action::RPG_FIRE => self.rpg_fire(input, out),
            action::LIMB_CUT => self.limb_cut(),
            action::LEG_CUT | action::ARM_CUT | action::ARM_CUT_MIRRORED | action::LEGLESS_CUT | action::FOOT_CUT | action::BELT_CUT => self.cut_reaction(),
            action::SLASH | action::SLASH_2 | action::TURN_SLASH | action::JUMP_SLASH | action::COMBO | action::SLASH_3 | action::RUN_SLASH => self.attack(input, out),
            action::HIT_LIGHT | action::HIT_HEAVY | action::PARRIED => self.hit_reaction(input),
            action::HIT_LIGHT_2 => {
                // `0x00B3DDB0`: `0x1CD` / `0x1CE`, speed 0.6..1.2 (a 0.6..1
                // draw for its 4th argument); at the end the own cooldown and
                // `SetWait`. Its frame-10 counter `0x00B3CA50` is `em0150`'s.
                if self.step == 0 {
                    let id = if self.rng.int(0, 1) == 0 { 0x1CD } else { 0x1CE };
                    let sp = self.rng.float(0.6, 1.2);
                    let _ = self.rng.float(0.6, 1.0);
                    self.play(id, 0.0, sp);
                    self.step = 1;
                } else if self.finished() {
                    self.arm_attack_cooldown();
                    self.set_wait();
                }
            }
            action::STUN | action::STUN_HIT | action::STUN_AGAIN => self.stun(),
            action::KNOCKDOWN => self.knockdown(),
            action::GUARD | action::GUARD_BLOCK | action::GUARD_TURN => self.guard(input),
            action::COUNTER_SLASH => self.attack(input, out),
            action::GUARD_BROKEN | action::DOWN_UP => self.down_up(out),
            action::THROWN | action::HIT_LOW | action::LIFTED | action::HIT_A0017 | action::HIT_A0018 => self.one_reaction(),
            action::LAUNCHED | action::LANDING | action::BLOWN => self.launched(),
            action::STUN_HOLD => self.exec_stun_hold(input, out),
            action::VAULTED_OVER => self.exec_vaulted_over(out),
            action::GET_UP | action::GET_UP_HOLD => self.get_up(input),
            action::DEATH => self.death(out),
            action::DRAW | action::DRAW_GUN => self.exec_draw(),
            action::SHEATHE => self.exec_sheathe(),
            action::HOLD_LOST => self.exec_hold_lost(&t),
            action::HUNT => self.exec_hunt(),
            action::WALK_POST => self.exec_walk_post(),
            action::AREA_HOLD => self.exec_area_hold(),
            action::AREA_WALK => self.exec_area_walk(),
            action::CUT => {}
            _ => {
                if !self.execute_limbless(input, out) && !self.execute_knockback(input, out) {
                    self.set_wait();
                }
            }
        }
    }
}
