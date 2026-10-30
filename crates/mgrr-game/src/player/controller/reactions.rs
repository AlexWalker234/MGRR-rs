use super::*;

/// `0x00BC34F0`: effect `0x82` at Raiden (`0x004039A0(0x82)` →
/// `0x00A8C930`), the hit he takes.
/// Original: 0x00BC34F0 (Pl0000_hitEffect)
pub const HIT_EFFECT: u32 = 0x82;
/// The hit record's instant-death flag (`+0x8C` bit 2, `0x00BBDC50`).
pub const INSTANT_DEATH_F8C: u32 = 4;

impl Controller {
    /// An enemy attack reached Raiden (`Pl0000` hit check `0x00BE9840`):
    /// parried in the stance's window, else damage and a hit reaction.
    /// `from` = the attacker's position, `damage` in hit points.
    pub fn on_enemy_hit(&mut self, from: Vec3, damage: i32, spec: impl Into<super::super::damage::HitSpec>) -> (HitResult, Vec<(f32, String)>) {
        let spec = spec.into();
        let level = spec.level;
        let mut sounds = Vec::new();
        // Dead (`0xDA` playing): nothing more lands (*inferred*).
        if matches!(self.act, Act::Zandatsu | Act::Parry { .. }) || self.act.scripted() || self.invincible > 0.0 || self.hp <= 0 {
            if self.instant_death(spec.f8c) {
                self.leave_blade(&mut sounds);
                self.start_reaction(0xDA, self.yaw);
                return (HitResult::Damaged, sounds);
            }
            return (HitResult::Ignored, sounds);
        }
        let to = Vec3::new(from.x - self.body.pos.x, 0.0, from.z - self.body.pos.z);
        let yaw_to = to.x.atan2(to.z);
        let (f0, f1) = self.player.flags();
        if self.act == Act::Guard && self.guard_frames <= GUARD_FRAMES && f0 & GUARD_WINDOW_FLAG0 != 0 {
            let perfect = f1 & perfect_parry_flag1(self.difficulty) != 0;
            self.set(Act::Parry { perfect });
            self.yaw = yaw_to;
            self.drawn = true;
            self.invincible = HIT_INVINCIBLE;
            // The parry's hit stop (`0x00B7AB80(15, 0.1)` in the hit check).
            self.slow.hit_stop(15.0, 0.1);
            // The parried behaviour's first frame (`0x00B96FA0`, entry pass
            // falls through to its per-frame tail): the bit-11 test reads
            // the flags still of the stance, inside its bit-11 window here,
            // so the 45-frame 0.1 slow starts at once (*inferred*: the new
            // motion's flags reach `+0x790` only on the next update).
            self.slow.start(45.0, 1.0, 0.1, false, 0.1);
            if perfect {
                self.play_id(anim::PARRY_COUNTER, 2.0);
            } else {
                self.parry_side += 1;
                self.play_id(anim::PARRY[self.parry_side % 2], 2.0);
            }
            sounds.push((0.0, "core_se_grd_sword".into()));
            return (if perfect { HitResult::PerfectParry } else { HitResult::Parried }, sounds);
        }
        // `0x00C04430` after relaying the hit (`vtable +0x198`, word 1):
        // effect `0x82` at Raiden (`0x00BC34F0`) unless the record's `+0x8C`
        // has `0x10000000` (`0x400000` ends the handler there: not ported).
        if spec.f8c & (0x40_0000 | 0x1000_0000) == 0 {
            self.fx.push(FxEvent { est: HIT_EFFECT, at: FxAt::Root, ctl: None });
        }
        // The damage handler (`0x00C04430`, `player::damage`): hit points
        // (`vtable +0x30C`), then the reaction from the hit level.
        use super::super::damage::{self as dmg, HitIn};
        let forced = std::mem::take(&mut self.forced_knockback);
        // `0x00B94640` (`controller/pad_work.rs`).
        self.take_damage(damage, if forced { 1 } else { 0 });
        if self.undying && self.hp == 0 {
            self.hp = 1;
            self.lethal_hit = true;
        }
        self.life = self.hp as f32 / MAX_HP as f32;
        sounds.push((0.0, "core_se_dmg_slash".into()));
        // `+0x30`: the attack's direction, from the attacker to Raiden.
        let dir = wrap_angle(yaw_to + std::f32::consts::PI);
        let armor = f0 & (1 << 8) != 0;
        let airborne = self.act.airborne() || (self.act == Act::Damage && matches!(self.damage_action, 0xD1 | 0xD2 | 0xD3 | 0xD5 | 0xD6));
        let mut r = self.damage.react(HitIn { level, dir, damage, f8c: spec.f8c, f90: spec.f90 }, armor, airborne, &mut self.rng);
        if forced {
            // `0x004213B0` → `FUN_00BF54E0(0xC9)`: the knock-back.
            r.action = Some(0xC9);
        }
        debug!("Raiden hit: level {level}, damage {damage}, reaction {:?}", r.action);
        self.rumble = r.rumble;
        if self.hp <= 0 {
            // Out of life: the hit stop (45 frames at 0.1) and death `0xDA`.
            self.slow.hit_stop(dmg::LOW_LIFE_STOP.0, dmg::LOW_LIFE_STOP.1);
            self.leave_blade(&mut sounds);
            self.start_reaction(0xDA, dir);
            return (HitResult::Damaged, sounds);
        }
        // Under 30 % the first time (`0x00B7CC20`, latch `+0x3924`): the
        // same hit stop.
        if (super::super::vitals::Life { current: self.hp, base_max: MAX_HP, per_item: 0, items: None, prologue: true }).below_third() {
            if !self.damage.low_life {
                self.damage.low_life = true;
                self.slow.hit_stop(dmg::LOW_LIFE_STOP.0, dmg::LOW_LIFE_STOP.1);
            }
        } else {
            self.damage.low_life = false;
        }
        if let Some(action) = r.action {
            self.leave_blade(&mut sounds);
            self.start_reaction(action, dir);
        }
        (HitResult::Damaged, sounds)
    }

    /// A hit reaction ends Blade Mode (*inferred*: the exe's Zangeki states
    /// leave on the action change).
    pub(super) fn leave_blade(&mut self, sounds: &mut Vec<(f32, String)>) {
        if self.act == Act::Blade {
            self.slow.end();
            self.blade = None;
            // *inferred*: the resume slot `+0x3EC` / `+0x3F0` / `+0x188` is
            // cleared as every traced leave does (`0x00B8A040`, `0x00B8C170`).
            let b = &mut self.zctx.block;
            (b.w0fb, b.w0fc, b.w062) = (0, 0, 0);
            sounds.push((0.0, "core_se_btl_zangeki_out".into()));
            sounds.extend(self.bgm_exit());
        }
    }

    /// Starts reaction action `action` (behaviours `0x00BF33A0`..): its first
    /// unit, the invincibility it sets, the yaw toward the attacker for the
    /// knock-backs.
    pub(super) fn start_reaction(&mut self, action: u32, dir: f32) {
        use super::super::damage as dmg;
        // `+0xB74`: the sheathed variants of the side units.
        let sheathed = !self.drawn;
        self.set(Act::Damage);
        self.damage_action = action;
        self.damage_phase = 0;
        // Every reaction behaviour but the quick get-up `0xCC` (`0x00BC1640`)
        // calls the return to neutral `0x00BE86F0` on its first frame, which
        // calls `0x00B96B30`: the camera's state blend over 30 frames.
        if action != 0xCC {
            self.neutral_camera();
        }
        let rel = dmg::relative(dir, self.yaw);
        let face = |c: &mut Self| c.yaw = wrap_angle(dir + std::f32::consts::PI);
        match action {
            0xC5 | 0xC6 => {
                let base = if action == 0xC5 { 0x414 } else { 0x41E };
                self.play_id_fade(dmg::side_unit(base, rel, sheathed), 0.0);
                self.invincible = dmg::REACTION_INVINCIBLE;
            }
            0xC9 | 0xCA => {
                face(self);
                self.damage_pick = self.rng.range(0, 1) as usize;
                self.play_id_fade(dmg::KNOCK_BACK[self.damage_pick][0], 0.0);
                self.invincible = dmg::REACTION_INVINCIBLE;
            }
            0xCB => {
                face(self);
                self.damage_pick = 0;
                self.play_id_fade(dmg::KNOCK_DOWN[0], 0.0);
                self.invincible = dmg::REACTION_INVINCIBLE;
            }
            0xD0 => {
                self.damage.weight = 0;
                self.damage.weight_timer = 0;
                self.play_id_fade(dmg::STAGGER[0], 0.0);
                self.invincible = 15.0;
            }
            0xD5 => {
                face(self);
                self.play_id_fade(dmg::AIR_DOWN[0], 0.0);
                self.invincible = dmg::REACTION_INVINCIBLE;
            }
            0xD1 => {
                // `0x00BF4070`: `0x448`, invincible 10, turned to the attack
                // + π, velocity (0, 0.432, 0) a frame (0.54 after a launch,
                // `+0x3BC0`), up vector +Y.
                face(self);
                self.play_id_fade(dmg::KNOCK_FLY[0], 0.0);
                self.invincible = dmg::REACTION_INVINCIBLE;
                let launched = self.damage.launched;
                self.knock_vel = Vec3::new(0.0, dmg::KNOCK_FLY_UP[launched as usize], 0.0);
                // The apex hang: 15 frames (22 after a launch); the flag clears.
                self.knock_hang.arm(launched);
                self.damage.launched = false;
                self.set_up(Vec3::Y);
                self.body.grounded = false;
            }
            0xD3 => {
                // `0x00BF4480`: `0x44B`, invincible 10, velocity (0, −0.3, 0),
                // then −0.05 more a frame.
                self.play_id_fade(dmg::KNOCK_FLY[2], 0.0);
                self.invincible = dmg::REACTION_INVINCIBLE;
                self.knock_vel = Vec3::new(0.0, dmg::KNOCK_DOWN_FALL.0, 0.0);
                self.body.grounded = false;
            }
            0xD4 => {
                // `0x00BF4570`: `0x44C` (blend 1/6 s), invincible 2, upright
                // (`0x00B895D0`).
                self.play_id_fade(dmg::KNOCK_FLY[3], 10.0);
                self.invincible = 2.0;
                self.reset_up();
            }
            0xD7 => {
                // `0x00BF4A00`: `0x44F` (blend 1/30 s), invincible 10, up +Y.
                self.play_id_fade(dmg::AIR_DOWN_LAND, 2.0);
                self.invincible = dmg::REACTION_INVINCIBLE;
                self.set_up(Vec3::Y);
            }
            0xCC => {
                // `0x00BC1640`: the quick get-up `0x434` (`0x435` sheathed,
                // blend 0.1 s), invincible 15, up +Y; its end → the action.
                let unit = if sheathed { dmg::QUICK_GET_UP[1] } else { dmg::QUICK_GET_UP[0] };
                self.play_id_fade(unit, 6.0);
                self.invincible = 15.0;
                self.set_up(Vec3::Y);
            }
            _ => {
                // 0xDA: death.
                self.damage_action = 0xDA;
                self.play_id_fade(dmg::DEATH, 2.0);
            }
        }
    }

    /// `0x00B96B30` (the QTE end, run by every return to neutral
    /// `0x00BE86F0`): the camera's state blend `0x00DA8810(30)` and the cue
    /// `core_se_btl_qte_out` on Raiden (`0x00E5E0C0(.., -1, 0)`, posted at
    /// the tick's end). The rest has nothing to act on in the port: four
    /// handle releases (`0x00A7C950`), `+0x654` = −1, `+0x380C` / `+0x3814`
    /// = 0 (fields not identified), `DAT_01BEA060 &= ~0x2000000` (set only
    /// by action `0x60`, not ported) and `0x00B90990` (the attach request
    /// `+0x111C`, not modelled).
    /// Original: 0x00B96B30 (QTE end), 0x00BE86F0 (its call)
    pub(super) fn neutral_camera(&mut self) {
        self.cam_req.state_blend = Some(crate::camera_blend::NEUTRAL_BLEND);
        self.qte_out_cue = true;
    }

    /// The damage handler's invincible branch (`0x00C04430`: invincible
    /// `0x00A8EF10` or the motion's `Flag0` bit 6, and `DAT_01BEA094` bit
    /// 0x20 clear) checks the frame's hit records for the instant-death flag
    /// (`+0x8C` bit 2): unless already dead (`+0x4E4`) life goes to 0 and
    /// the death `0xDA` starts. With `+0x3EE0` (set by the tower's action
    /// `0xF9` `0x00B7FC20`, cleared by action `0x3D`'s enter) the exe plays
    /// action `0x3C` instead: not identified, so the tower acts take no
    /// instant death here (*not ported*). No R-00 enemy attack known to the
    /// port sets the flag (`enemy::hits` writes `+0x8C` = 0).
    /// Original: 0x00BBDC50 (Pl0010_instantDeathHits)
    pub(super) fn instant_death(&mut self, f8c: u32) -> bool {
        let invincible = self.invincible > 0.0 || self.player.flags().0 & (1 << 6) != 0;
        let tower = matches!(self.act, Act::TowerRun | Act::TowerBrake | Act::TowerJump);
        if f8c & INSTANT_DEATH_F8C == 0 || !invincible || self.hp <= 0 || tower {
            return false;
        }
        self.hp = 0;
        self.life = 0.0;
        true
    }

    /// The duel's repel `0xF3` (`0x0041B990`): Sam's blow within the
    /// duel's first 700 frames (`0x004213B0`) does no damage; Raiden turns
    /// to Sam's yaw + π and plays unit `0x19F`, then idles (`+0x388`).
    pub fn duel_repel(&mut self, sam_yaw: f32) {
        self.set(Act::Damage);
        self.damage_action = 0xF3;
        self.damage_phase = 0;
        self.yaw = wrap_angle(sam_yaw + std::f32::consts::PI);
        self.play_id_fade(0x19F, 0.0);
        self.invincible = super::super::damage::REACTION_INVINCIBLE;
    }

    /// Whether an enemy's grab can take Raiden now (the same states the
    /// hit test ignores).
    pub fn can_be_grabbed(&self) -> bool {
        !(matches!(self.act, Act::Zandatsu | Act::Parry { .. }) || self.act.scripted() || self.invincible > 0.0)
    }

    /// The end of a grab by an enemy (Sam's `0x00419ED0` / `0x0041A0D0` /
    /// `0x0041C230`): the get-up `0xCD` / `0xCE` with life left, else the
    /// death (the exe's `0xDB`; the port's death reaction).
    pub fn end_grab(&mut self, get_up: u32) {
        use super::super::damage as dmg;
        self.event_rate = 1.0;
        if self.hp <= 0 {
            self.start_reaction(0xDA, self.yaw);
            return;
        }
        self.set(Act::Damage);
        self.damage_action = get_up;
        self.damage_phase = 0;
        let sheathed = usize::from(!self.drawn);
        self.play_id_fade(dmg::GET_UP[(get_up - 0xCD) as usize & 1][sheathed], 2.0);
        self.invincible = dmg::REACTION_INVINCIBLE;
    }

    /// The reaction behaviours' steps: the next unit when one ends, the
    /// get-ups, back to the normal action (`vtable +0x388(0)`) at the end.
    /// Returns true when the reaction is over.
    pub(super) fn reaction_tick(&mut self) -> bool {
        use super::super::damage as dmg;
        let sheathed = usize::from(!self.drawn);
        let done = self.player.finished();
        match self.damage_action {
            0xC5 | 0xC6 | 0xCD | 0xCE | 0xF3 => done,
            0xC9..=0xCB => {
                if !done {
                    return false;
                }
                let pick = self.damage_pick;
                match self.damage_phase {
                    0 => {
                        let unit = if self.damage_action == 0xCB { dmg::KNOCK_DOWN[1] } else { dmg::KNOCK_BACK[pick][1] };
                        self.play_id_fade(unit, 2.0);
                        self.damage_phase = 1;
                    }
                    _ => {
                        // Get-up `0xCD` (even pick) / `0xCE` (odd), blend 1/30 s.
                        let up = if self.damage_action == 0xCB { 0 } else { pick & 1 };
                        self.damage_action = 0xCD + up as u32;
                        self.damage_phase = 0;
                        self.play_id_fade(dmg::GET_UP[up][sheathed], 2.0);
                        self.invincible = dmg::REACTION_INVINCIBLE;
                    }
                }
                false
            }
            0xD0 => {
                match self.damage_phase {
                    0 if done => {
                        // `0x444`, blend 0.1333 s, held 300 frames.
                        self.play_id_fade(dmg::STAGGER[1], 8.0);
                        self.damage_hold = dmg::STAGGER_HOLD;
                        self.damage_phase = 1;
                    }
                    1 => {
                        self.damage_hold -= 1.0;
                        if self.damage_hold < 0.0 {
                            self.play_id_fade(dmg::STAGGER[2 + sheathed], 8.0);
                            self.damage_phase = 2;
                        }
                    }
                    2 => return done,
                    _ => {}
                }
                false
            }
            0xD5 => {
                // `0x00BF46D0`: `0x44D`'s end (its first wrap) → `0xD6`; its
                // input `0x00B94400`: the landing (the step `vtable +0x320`)
                // → the quick get-up `0xCC`.
                if self.body.grounded {
                    self.damage.landed();
                    self.start_reaction(0xCC, self.yaw + std::f32::consts::PI);
                } else if self.player.cur.as_ref().is_some_and(|t| t.loops > 0 || t.finished()) {
                    self.damage_action = 0xD6;
                    self.neutral_camera();
                    self.play_id_fade(dmg::AIR_DOWN[1], 10.0);
                    self.invincible = dmg::REACTION_INVINCIBLE;
                }
                false
            }
            0xD6 => {
                // `0x00BF4950` (`0x44E`); its input `0x00B94460`: the landing
                // → `0xD7`.
                if self.body.grounded {
                    self.damage.landed();
                    self.start_reaction(0xD7, self.yaw + std::f32::consts::PI);
                }
                false
            }
            0xD7 => {
                // `0x00BF4A00`: `0x44F` to its end (first wrap) → the get-up `0xCD`.
                if self.player.cur.as_ref().is_some_and(|t| t.loops > 0 || t.finished()) {
                    let sheathed = usize::from(!self.drawn);
                    self.damage_action = 0xCD;
                    self.damage_phase = 0;
                    self.play_id_fade(dmg::GET_UP[0][sheathed], 2.0);
                    self.invincible = dmg::REACTION_INVINCIBLE;
                }
                false
            }
            0xCC => done,
            0xD1 => {
                // `0x448`'s end → `0xD2` (`0x00BF4280`): the fall `0x449`
                // (blend 1/6 s). Its enter adds the push `+0x2800` (the hit
                // entry's `+0x20` vector, stored by `0x00C04430`), but
                // `0x00BF4070` clears it on entry and again right after it
                // requests `0xD2`, so only a hit in that one frame could leave
                // one: the port keeps none (zero).
                if done {
                    self.damage_action = 0xD2;
                    self.neutral_camera();
                    self.play_id_fade(dmg::KNOCK_FLY[1], 10.0);
                }
                false
            }
            0xD2 | 0xD3 => {
                // `0xD3` lowers its velocity by 0.05 a frame. Their inputs
                // (`0x00B94320` / `0x00B94380`) end them on landing (the
                // step `vtable +0x320`): `0xD2` → the quick get-up `0xCC`,
                // `0xD3` → `0xD4`.
                if self.damage_action == 0xD3 {
                    self.knock_vel.y += dmg::KNOCK_DOWN_FALL.1;
                }
                if self.body.grounded {
                    self.knock_vel = Vec3::ZERO;
                    self.damage.landed();
                    let next = if self.damage_action == 0xD3 { 0xD4 } else { 0xCC };
                    self.start_reaction(next, self.yaw + std::f32::consts::PI);
                }
                false
            }
            0xD4 => {
                // `0x44C` to its end (a looping unit: its first wrap, as the
                // exe's motion-end test `0x00A92F90`), 15 frames, then the
                // get-up `0xCD`.
                let wrapped = self.player.cur.as_ref().is_some_and(|t| t.loops > 0);
                match self.damage_phase {
                    0 if done || wrapped => {
                        self.damage_phase = 1;
                        self.damage_hold = dmg::KNOCK_LAND_WAIT;
                    }
                    1 => {
                        self.damage_hold -= 1.0;
                        if self.damage_hold < 0.0 {
                            let sheathed = usize::from(!self.drawn);
                            self.damage_action = 0xCD;
                            self.damage_phase = 0;
                            self.play_id_fade(dmg::GET_UP[0][sheathed], 2.0);
                            self.invincible = dmg::REACTION_INVINCIBLE;
                        }
                    }
                    _ => {}
                }
                false
            }
            _ => false,
        }
    }

    /// Zandatsu (`ZangekiDatsu*`, enter `0x00BCD390`): from Blade Mode, the
    /// grab-and-crush motion; the world nearly stops (`Pl0000_startSlow(180,
    /// 1, 0.01)`); life and energy refill at the crush.
    pub(super) fn enter_zandatsu(&mut self, at: Vec3, out: &mut TickOut) {
        if self.slow.end() {
            out.sounds.push((0.0, "core_se_btl_slow_out".into()));
        }
        self.blade = None;
        // The Datsu inits (`0x00BCD390` / `0x00BCD870`): the left-hand IK
        // out at once (`0x00E25500(0)`).
        self.hand_ik.fader.fade_out(0.0);
        // Both inits end with the 16-bit `+0x10A8` = −1 (`OR reg, -1`
        // stored at `0x00BCD817` / `0x00BCDBA5`): no event unit after.
        self.unit_10a8 = -1;
        self.set(Act::Zandatsu);
        self.zandatsu_done = false;
        self.chain = Default::default();
        // Both inits (`0x00BCD870` / `0x00BCD390`): `0x00DB3E80(80, 0)`;
        // the states' first frames below replace it.
        self.cam_req.direct_blend = Some((80.0, false));
        let chained = self.datsu_chain > 0;
        let d = Vec3::new(at.x - self.body.pos.x, 0.0, at.z - self.body.pos.z);
        if d.length() > 0.05 {
            self.yaw = d.x.atan2(d.z);
        }
        // `0x00BE6620`: on the ground with the spine at most 1.8 m above
        // the feet (`DAT_0163D2C8`) the short Zandatsu (state 0x33), else the
        // jump (0x32, `controller/datsu_jump.rs`).
        let h = at.y - self.body.pos.y;
        if self.body.grounded && h <= ZANDATSU_SHORT_HEIGHT {
            // `0x00BB2F50`: the "Datsu_Blend" node over `0x509` / `0x508`
            // / `0x507` by the height (0 below 0.6 m, ×1.25 up to 1.6 m,
            // else 2), or above 1.6 m in three of five the `0x525` grab.
            let p = if h < 0.6 {
                0.0
            } else if h <= 1.6 {
                h * 1.25
            } else {
                2.0
            };
            let r = self.rng.range(0, 0x7FFF) as f32 / 32767.0;
            self.zandatsu_short = true;
            self.start_datsu_short(at);
            // `0x00BB2F50`: blend 1/6 s (1/3 s on a chain Zandatsu), the
            // camera 20 frames (40), the direct view's start taken now.
            let fade = if chained { 20.0 } else { 10.0 };
            self.cam_req.both(if chained { 40.0 } else { 20.0 }, true);
            if p <= 1.6 || r <= 0.4 {
                // The node's children sit at 0 (`0x509`), 1 (`0x508`) and 2
                // (`0x507`), the parameter `p` (`0x00A947E0`): played as the
                // 1-D node around `0x508` with the others at ∓60.
                self.play_id_fade(0x508, fade);
                if let (Some(left), Some(right)) = (self.unit_track(0x509), self.unit_track(0x507)) {
                    self.player.lean = Some(super::super::motion::Lean::new(left, right, (p - 1.0) * super::super::motion::LEAN_RANGE));
                }
            } else {
                self.play_id_fade(0x525, fade);
            }
        } else {
            // `0x00BEF020` / `0x00BEF4C0`: `8580` → `8581` → `8582`.
            self.zandatsu_short = false;
            self.start_datsu_jump(at);
        }
        self.slow.start(180.0, 1.0, 0.01, false, 0.1);
        self.datsu_hold_slow();
        out.sounds.push((0.0, "core_se_btl_char_datsu_in".into()));
        out.sounds.push((0.0, "bgm_Datsu_Enter".into()));
    }

    /// Effect `id` at Raiden (`Pl0000` slot 247 `0x00BC33F0`): registered
    /// on his model (`+0x4F0`) and the handle's, kind `0x10010`.
    /// Original: 0x00BC33F0 (effect at Raiden)
    pub fn effect_at_raiden(&mut self, id: u32) {
        self.fx.push(FxEvent { est: id, at: FxAt::Root, ctl: None });
    }

    /// Slot 248 `0x00BC3470`: the same start registered in Raiden's
    /// `cEspControler` at `+ctl` (`0x00DFFB20` → request `+0x94`; the
    /// callers pass a controller of his or 0, never a colour), so that
    /// controller's stop (`0x00EAA6E0`) ends it.
    /// Original: 0x00BC3470 (effect at Raiden, bound)
    pub fn effect_at_raiden_ctl(&mut self, id: u32, ctl: u16) {
        self.fx.push(FxEvent { est: id, at: FxAt::Root, ctl: (ctl != 0).then_some(ctl) });
    }

    /// `0x00EAA6E0(fade, 0)` on Raiden's controller `+ctl`.
    /// Original: 0x00EAA6E0 (on a Pl0000 controller)
    pub fn stop_ctl(&mut self, ctl: u16, fade: f32) {
        self.fx_stops.push(FxStop { est: 0, fade, delay: 0.0, ctl: Some(ctl) });
    }

    /// A round deflected in the ninja run (`0x00BC4200`): `+0x2BFC` = 30,
    /// `+0x2BB4` = 1; the run draws the blade (`0x00C104B0`: `+0xB74` = 0
    /// while the deflect window is open in the Dash state).
    pub fn ninja_deflect(&mut self) {
        self.deflect_hit = DEFLECT_FRAMES;
        self.deflect_now = true;
        if self.act == Act::NinjaRun {
            self.drawn = true;
        }
    }
}
