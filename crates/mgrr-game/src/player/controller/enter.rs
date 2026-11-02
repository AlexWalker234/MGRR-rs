use super::*;

impl Controller {
    /// Enters `act` and starts its motion.
    pub(super) fn enter(&mut self, act: Act, pad: &PadState, cam_yaw: f32) {
        // Every stance request is `0x00B8CD60`'s: with `Flag1` bit 1 it only
        // arms the parry counter.
        if act == Act::Guard && self.parry_arm() {
            return;
        }
        let prev = self.act;
        // The ninja-run variant only lives through jump 5, fall `0xD` and
        // landing `0xE`.
        if !matches!(act, Act::Jump | Act::Fall { ninja: false } | Act::Land) {
            self.air.run = false;
        }
        // `+0x507C` = 0 in Landing's enter (`0x00BABD30`) and the free-run
        // state's (`0x00BAAAD0`).
        if act == Act::Land || (act.freerun() && !prev.freerun()) {
            self.wall_popped = false;
        }
        // `GlobalStatePl0010` enter (`0x00BAAAD0`, from `0x00B8A510`): context `+0x40`
        // (the gear) = 2, `+0x38` / `+0x3C` = 0. (Out of `Act::NinjaStop` the exe also
        // passes it again: the Idle's `+0x5080` ends the free run first.)
        if act.freerun() && !prev.freerun() {
            self.gear = 2;
        }
        // `GlobalStatePl0010` exit (`0x00BAAF90`, the machine reset of `0x00B8A620`):
        // the gear-up's EST 8 stops over 0.2 s (Idle / Run stop it in their enters);
        // layers 4 / 3 / 2 off below (the run's layers); the gravity by `freerun`.
        let machine = |a: Act| a.freerun() || a == Act::NinjaStop;
        if machine(prev) && !machine(act) && !matches!(act, Act::Idle | Act::Run) {
            self.fx_stops.push(FxStop { est: 8, fade: 0.2, delay: 0.0, ctl: None });
        }
        // The free-run entry of the jump input (`0x00B94500`) clears the
        // press; a buffered press does not jump out of the run's first frame.
        if act == Act::NinjaRun && !prev.freerun() {
            self.jump_buffer = 0;
        }
        // `0x00BAC460`: leaving the long cliff flips its unit pair.
        if prev == (Act::Cliff { long: true }) {
            self.cliff.long_pair = !self.cliff.long_pair;
        }
        if matches!(act, Act::Idle | Act::Walk | Act::Run | Act::Land | Act::Jump) {
            self.reset_air_attacks();
        }
        // *Inferred*: a new action clears the hit flag `+0x27C0` (cleared by
        // `0x00AA2060` / `0x00BF2740`, not traced).
        self.attack_hit = false;
        if !matches!(act, Act::Attack { .. }) {
            // DEVIATION (inferred): a string ends when Raiden leaves the
            // attacks (the exe clears `+0x2644` / `+0x263C` in the attack
            // chooser `0x00C070A0`; the idle reset was not traced).
            self.combo_node = None;
            self.strong_state = -1;
            self.strong_x_link = false;
            self.strong_x_first = false;
        }
        if !matches!(act, Act::NinjaRun | Act::NinjaStop) && !(act == Act::Idle && self.dash_sheathing) {
            // The ninja run's layers belong to its state: its exit
            // (`0x00BAA250`) stops layers 2..5, and a sheathe still playing
            // ends at once (`+0x78` → `+0xB74` = 1). Into Idle the sheathe
            // goes on: Idle ends it when it has played (`0x00BAB570`).
            if self.dash_sheathing {
                self.finish_sheathe();
            }
            self.player.overlay = None;
            self.player.fade_all_aux(0.0);
            self.dash_slashing = false;
            self.sheath_in_hand = false;
            self.deflecting = false;
        }
        if act != Act::Blade && self.blade.take().is_some() {
            // Left Blade Mode without its exit (a fall): stop the slow.
            self.slow.end();
            // *inferred*: the resume slot is cleared as the traced leaves do.
            let b = &mut self.zctx.block;
            (b.w0fb, b.w0fc, b.w062) = (0, 0, 0);
        }
        self.set(act);
        match act {
            Act::Idle => {
                // `IdleStatePl0010_enter` (`0x00BAB440`): context `+0x40` = 2;
                // the gear-up's EST 8 stops (`0x00A8C9B0(0, 8, 0.2, 0)`).
                self.fx_stops.push(FxStop { est: 8, fade: 0.2, delay: 0.0, ctl: None });
                self.gear = 2;
                self.moving_ctx = false;
                // Out of a ninja-run stop Idle plays unit 5 `0200` whatever
                // the blade (`0x00BAB570`: `FUN_00AA9280(5)` when the stops
                // `8`..`11` end); else 5 drawn / 4 sheathed (`0x00BAB440`).
                // The state's `+0x2C` is the id of the state it was switched
                // from (`0x00D82410` writes the new node's `+0x2C` from the old
                // one's `+4`): out of `ZangekiState` (0x44, Blade Mode) unit 6
                // and `+0x30` = 1.
                if prev == Act::Blade {
                    self.idle_from_zangeki = 1;
                    self.play_id(anim::IDLE_FROM_ZANGEKI[0], 5.0);
                } else {
                    self.idle_from_zangeki = 0;
                    let id = if self.drawn || prev == Act::NinjaStop { anim::IDLE_DRAWN } else { anim::IDLE };
                    self.play_id(id, 5.0);
                }
            }
            Act::Walk => {
                // `Pl0000` action 2 (`0x00BBEF10` step 0): the start, `0x1C`
                // drawn / `0x1D` sheathed, over 10 frames.
                self.moving_ctx = false;
                let id = if self.drawn { anim::WALK_START_DRAWN } else { anim::WALK_START };
                self.play_id_fade(id, MOVE_START_BLEND);
            }
            Act::Run => {
                // `RunStatePl0010_enter` (`0x00BB0D60`): context `+0x40` = 2;
                // the gear-up's EST 8 stops (`0x00A8C9B0(0, 8, 0.5, 0)`).
                self.fx_stops.push(FxStop { est: 8, fade: 0.5, delay: 0.0, ctl: None });
                self.gear = 2;
                self.moving_ctx = true;
                let id = match prev {
                    Act::NinjaRun | Act::NinjaStop | Act::Land | Act::Vault => {
                        if self.drawn {
                            anim::RUN_LOOP_DRAWN
                        } else {
                            anim::RUN_LOOP
                        }
                    }
                    _ => {
                        // `Pl0000` action 3 (`0x00BD9660` step 0): `0x11`
                        // drawn / `0x12` sheathed over 10 frames.
                        let id = if self.drawn { anim::RUN_START_DRAWN } else { anim::RUN_START };
                        self.play_id_fade(id, MOVE_START_BLEND);
                        return;
                    }
                };
                // `0x00BC0630`'s end sets `+0x9A4`: the loop starts with no
                // blend (`0x00BD9660` step 2).
                let landed_end = prev == Act::Land && self.player.finished();
                self.play_id(id, if landed_end { 0.0 } else { 5.0 });
            }
            Act::Stop => {
                // Step 4 of the walk / run actions: the stop by the blade and
                // the foot phase (`0x00B8AFD0`; *inferred* reading: the pair
                // member whose first pose has the same foot ahead).
                let (pair, fade) = match (prev, self.drawn) {
                    (Act::Walk, false) => (anim::WALK_STOPS, MOVE_START_BLEND),
                    (Act::Walk, true) => (anim::WALK_STOPS_DRAWN, MOVE_START_BLEND),
                    (_, false) => (anim::RUN_STOPS, 5.0),
                    (_, true) => (anim::RUN_STOPS_DRAWN, 5.0),
                };
                let id = self.by_foot_phase(pair);
                self.play_id_fade(id, fade);
            }
            Act::NinjaRun => {
                // `DashStatePl0010_enter` (`0x00BC9C70`): the blade sheathes;
                // out of a landing / vault (the map units it lists) or moving
                // (context `+0x34`) the gear's loop starts at once with a
                // 5-frame blend (`FUN_00BA9ED0(.., 5)`), from a standstill
                // the start motion `0x36` with EST 9 (the kick-off: sparks and
                // the ground dust call `0x7101`).
                // Drawn, the sheathe (`0x00BA9BF0` with 1); the blade goes
                // in when it ends. `DashStatePl0010` slot 8 (`0x00B90D00`)
                // clears the post-slash timer `+0x90`.
                self.dash_sheathe_timer = -1.0;
                self.dash_slashing = false;
                self.dash_rel = Default::default();
                self.dash_slash = None;
                self.lean = 0.0;
                // The motion and the sheathe in the exe's form
                // (`controller/body_wire.rs`): a listed landing / vault / cliff
                // unit on the base layer or out of the short cliff → the loop
                // (blend 5, `+0x50` set); from a standstill the start `0x36`
                // with EST 9; moving (context `+0x34`) the loop at blend 0.
                self.body_dash_enter(prev);
            }
            Act::NinjaStop => {
                // The run's exit to Idle (`0x00BAA250`): layers 5..2 stop,
                // the prologue's sheath goes back on the hip, and drawn, the
                // sheathe starts (`0x00BA9BF0` with 0) and runs on in Idle.
                if !self.dash_sheathing {
                    self.player.overlay = None;
                    self.player.fade_all_aux(0.0);
                    self.sheath_in_hand = false;
                    self.dash_slashing = false;
                    if self.drawn {
                        self.start_dash_sheathe(false);
                    }
                }
                // The free-run Idle's stop unit (`0x00BAB310`, `raiden_body_states::
                // idle_stop_pair`): `GearMax` slides to a stop (`6014` / `6015` with the
                // dust EST `0x20` / `0x21`), `GearMin` stops short (`603C` / `603D`), on
                // the foot phase. Its `+0x2C`: 10 out of the Dash, 0x25 out of the short
                // cliff.
                use crate::player::raiden_body_states::{idle_stop_pair, StopPair, IDLE_STOP_LANDING_UNITS};
                let from = match prev {
                    Act::NinjaRun => 10,
                    Act::Cliff { long: false } => 0x25,
                    _ => -1,
                };
                let landing = self.unit_id.is_some_and(|u| IDLE_STOP_LANDING_UNITS.contains(&u));
                let id = match idle_stop_pair(from, self.gear as i32, landing) {
                    Some(StopPair::Max) => {
                        let id = self.by_foot_phase(anim::NINJA_STOP_MAX);
                        self.play_id(id, 0.0);
                        self.fx.push(FxEvent { est: if id == anim::NINJA_STOP_MAX[0] { 0x20 } else { 0x21 }, at: FxAt::Root, ctl: None });
                        id as i32
                    }
                    Some(StopPair::Min) => {
                        let id = self.by_foot_phase(anim::NINJA_STOP_MIN);
                        self.play_id(id, 0.0);
                        id as i32
                    }
                    None => -1,
                };
                // `0x00BAB440`: `+0x34` = the stop unit's handle, `+0x30` = 0 (not
                // out of Blade Mode), the state time from 0.
                self.idle_w.f34 = id;
                self.idle_w.f30 = false;
                self.idle_w.time = 0.0;
                self.gear = 2;
                // In the free run `+0x5080` is 0 (`0x00B8A510`); the Idle's enter
                // sets it only without a stop unit (`0x00BAB440`), never here.
                self.idle_5080 = 0;
            }
            Act::Jump => {
                // `Pl0000` action 4 (`0x00BBF670` step 0): the take-off
                // `0x5C` over 2 frames; the blade goes into the sheath
                // (`+0xB74` = 1), layers 2..8 fade, the prologue's sheath
                // back on the hip. Out of the free run (`0x00C07A90`: the
                // jump input requests 4, the input then changes it to 5)
                // it is action 5, the same handler with the take-off
                // `0xCF` (`6025`).
                // (The short cliff's jump, `0x00BCC5F0` + `0x00C07A90`, is
                // the same free-run jump.)
                let run = matches!(prev, Act::NinjaRun | Act::NinjaStop | Act::Cliff { long: false });
                // The jump input (`0x00B94500`) sets `+0x2C5C` = -1: the
                // normal rise (the long-fall re-jump overrides it after).
                self.jump_force = -1.0;
                self.moving_ctx = true;
                self.jump_buffer = 0;
                self.drawn = false;
                self.sheath_in_hand = false;
                self.player.overlay = None;
                self.player.fade_all_aux(1.0);
                self.air = ActionAir { step: 1, vel: Vec3::new(0.0, self.air.vel.y.min(0.0), 0.0), rising: true, off_ground: self.air.off_ground, run, ..Default::default() };
                self.play_id_fade(if run { anim::RUN_JUMP } else { anim::JUMP }, 2.0);
                self.air_vel = Vec3::ZERO;
                self.fall_from = self.body.pos.y;
            }
            Act::AirAttack { action: 0x5B } => {
                // `0x00B99330` step 0: the string's next unit (the string
                // ends after the fifth), 0.1 s blend, vertical velocity 0.03,
                // lift 0.06, flag bit 1, the air time −1.
                if self.air_attack.light_next > 4 {
                    self.air_attack.light_next = 0;
                    self.air_attack.light_done = true;
                }
                let i = self.air_attack.light_next;
                if i == 4 {
                    self.air_attack.light_done = true;
                }
                self.air_attack.light_next = i + 1;
                self.play_id_fade(AIR_LIGHT_UNITS[i as usize], 6.0);
                self.air.vel.y = AIR_LIGHT_RISE;
                self.air_attack.lift = AIR_LIGHT_LIFT;
                self.air_attack.flags |= 2;
                self.air.air_time = -1.0;
                self.drawn = true;
            }
            Act::AirAttack { action: 0x5D } => {
                // `0x00B99960` step 0: facing the target, `2420` (10
                // frames), vertical velocity 0.2, the homing's vertical part
                // 0, the light string's index + 1 (0 past 5), flag bit 3.
                if let Some(t) = self.combat.target {
                    let d = t - self.body.pos;
                    self.yaw = d.x.atan2(d.z);
                }
                self.play_id_fade(AIR_DIVE_UNITS[0], 10.0);
                self.air.vel.y = 0.2;
                self.homing.y = 0.0;
                self.air_attack.light_next += 1;
                if self.air_attack.light_next > 5 {
                    self.air_attack.light_next = 0;
                }
                self.air_attack.flags |= 8;
                self.air_attack.step = 1;
                self.drawn = true;
            }
            Act::AirAttack { action: 0x5E } => {
                // `0x00B99D60` runs its phase 0 on the first tick
                // (`controller/aerial_5e.rs`).
                self.air_attack.step = 0;
            }
            Act::AirAttack { .. } => {
                // `0x00B99680` step 0: `2410` (0.1 s), vertical velocity
                // 0.15, flag bit 2.
                self.play_id_fade(AIR_STRONG_UNIT, 6.0);
                self.air.vel.y = AIR_STRONG_RISE;
                self.air_attack.flags |= 4;
                self.drawn = true;
            }
            Act::Fall { ninja: false } => {
                // `Pl0000` action `0xB` (`0x00BC03D0` step 0): `0x75` `0032`
                // over 12 frames (`DAT_0163B7D4` 0.2 s).
                if !prev.airborne() {
                    self.fall_from = self.body.pos.y;
                }
                // Out of action 5 it is `0xD` (`0x7E`, otherwise the same);
                // from any other state (a ledge, an air attack) plain `0xB`.
                self.air.run = self.air.run && prev == Act::Jump;
                self.air.step = 1;
                self.air.rising = false;
                self.play_id_fade(if self.air.run { anim::RUN_FALL } else { anim::FALL }, 12.0);
            }
            Act::Fall { ninja } => {
                // `FreeFallStatePl0010_enter` sets context `+0x34`.
                self.moving_ctx = true;
                if !prev.airborne() {
                    self.air_vel = self.ground_vel;
                    self.fall_from = self.body.pos.y;
                }
                let _ = ninja;
                // `FreeFallStatePl0010_enter` (`0x00BAA6C0`): `0x75` `0032`,
                // with the stick and the ninja-run button `0x73` `6022`,
                // blended over 7 frames (`DAT_016A2400` 0.1167 s); a motion
                // whose `cancelToFreeFall` is 0 plays on and the fall's unit
                // follows when it ends (`0x00BAA8A0`, also at once out of a
                // ninja-run blend node).
                let id = if self.moving(pad) && pad.held(action::NINJA_RUN) { anim::NINJA_FALL } else { anim::FALL };
                let cur = self.player.name().to_string();
                let keep = self.lib.map.units.values().any(|u| u.motion == cur && !u.cancel_to_free_fall) && self.player.lean.is_none();
                if keep {
                    self.fall_pending = Some(id);
                } else {
                    self.fall_pending = None;
                    self.play_id_fade(id, FALL_BLEND);
                }
            }
            Act::Land if matches!(prev, Act::Jump | Act::Fall { ninja: false } | Act::AirAttack { .. }) => {
                // `Pl0000` action `0xC` (`0x00BC0630` step 0): the unit by
                // the landing speed / the stick / the blade, EST 15, the
                // velocity cleared.
                let speed = self.air.land_speed;
                let mut id = 0x67;
                self.air.land_run = false;
                if speed <= LAND_LONG_SPEED {
                    id = 0x6D;
                }
                if pad.stick_len2() > RUN_THRESHOLD * RUN_THRESHOLD {
                    id = 0x66;
                    self.air.land_run = true;
                }
                if speed <= LAND_HARD_SPEED {
                    id = 0x6F;
                }
                if self.drawn {
                    id = match id {
                        0x67 => 0x77,
                        0x6D => 0x78,
                        0x66 => 0x79,
                        _ => 0x7A,
                    };
                }
                // Out of action 5 / `0xD` it is `0xE`: the run landings
                // (`0x66`, the drawn `0x79`) become `0x64` `6023`; the run
                // flag `+0x944` stays set for the run on.
                if self.air.run && matches!(id, 0x66 | 0x79) {
                    id = anim::NINJA_LAND;
                }
                self.air.run = false;
                self.air.action_land = true;
                self.air.vel = Vec3::ZERO;
                self.play_id_fade(id, 3.0);
                self.land_unit = Some(id);
                self.fx.push(FxEvent { est: 15, at: FxAt::Root, ctl: None });
            }
            Act::Land => {
                self.air.run = false;
                self.air.action_land = false;
                // `LandingStatePl0010_enter` (`0x00BABD30`): `0x67` `0033`;
                // stick and ninja-run button → `0x64` `6023`, else out of the
                // ninja air units (`0x73` / `0x5E`) `0x65` `0034`; a drop of
                // more than 1.5 m below the last ground → `0x6E` `6024`; out
                // of the parkour units: LowOverJump `0xA6`, `0x33` / `0x34`,
                // `0xA0` / `0xA1`, MiddleOverJump's `0xAB` / `0xAC` → `0x64`,
                // `0xC7` / `0x74` → `0x70`, `0xB0` → `0x6A`, `0xA2` → `0x6C`.
                // The hard landing with a wall within 3.5 m ahead (record 12)
                // → `0x6F` `0035`, without the stick → `0x65`. A unit whose
                // `cancelToLanding` is 0 keeps playing; `0x64` without the
                // stick and the button, or with the ledge edge within the
                // radius → `0x6D`; the ledge edge within 3.5 m also gives
                // `0x6F`; out of the long cliff `0x69`. Not ported: the other
                // previous states' cases (`0x2F` / `0x10` → `0x64`, `0xD` →
                // `0x6E`: their states are not), the context flag `+0x30` →
                // `0x6B`.
                let run_held = self.moving(pad) && pad.held(action::NINJA_RUN);
                let cur = self.player.name().to_string();
                let unit_of = |c: &Self, ids: &[u32]| ids.iter().any(|&u| c.lib.map.get(u).is_some_and(|m| m.motion == cur));
                let mut id = anim::LAND;
                if run_held {
                    id = anim::NINJA_LAND;
                } else if unit_of(self, &[0x73, 0x5E]) {
                    id = anim::LAND_HIGH;
                }
                // Out of the long cliff (state 0x14) `0x69`.
                if prev == (Act::Cliff { long: true }) {
                    id = 0x69;
                }
                if self.ground_drop < HARD_LANDING_DROP {
                    id = anim::LAND_HARD;
                }
                if prev == Act::Vault {
                    // (The map's motions are shared by several units: the
                    // over jump's own unit decides.)
                    id = match self.vault.unit {
                        anim::LOW_OVER_JUMP | anim::MIDDLE_JUMP_DOWN | anim::MIDDLE_JUMP_ONTO => anim::NINJA_LAND,
                        anim::MIDDLE_JUMP_RUN => 0x6A,
                        _ => id,
                    };
                } else if unit_of(self, &[0x33, 0x34, 0xA0, 0xA1]) {
                    id = anim::NINJA_LAND;
                } else if unit_of(self, &[0xC7, 0x74]) {
                    id = 0x70;
                } else if unit_of(self, &[0xA2]) {
                    id = 0x6C;
                }
                if id == anim::LAND_HARD {
                    let w = &self.analysis.wall;
                    if w.valid && w.dist <= 3.5 {
                        id = 0x6F;
                    }
                    // The ledge edge within 3.5 m too (`+0x4254` / `+0x4250`).
                    if self.analysis.edge.is_some_and(|d| d <= 3.5) {
                        id = 0x6F;
                    }
                    if !self.moving(pad) {
                        id = anim::LAND_HIGH;
                    }
                }
                let keep = self.lib.map.units.values().any(|u| u.motion == cur && !u.cancel_to_landing);
                if !keep {
                    if id == anim::NINJA_LAND && (!run_held || self.analysis.edge.is_some_and(|d| d <= freerun::RADIUS)) {
                        id = 0x6D;
                    }
                    self.play_id(id, 2.0);
                    // At the ledge edge (within the radius): the landing
                    // does not move Raiden on.
                    if self.analysis.edge.is_some_and(|d| d <= freerun::RADIUS) {
                        self.root_off = true;
                    }
                }
                // The landing's dust by its unit (`FUN_00AA92C0`): `0x67` →
                // 15, `0x6F` → 5, `0x6D` / `0x6B` → 6, `0x6E` → 8 (9 with the
                // stick and the button), the others 7.
                if !keep {
                    let est = match id {
                        anim::LAND => 15,
                        0x6F => 5,
                        0x6D | 0x6B => 6,
                        anim::LAND_HARD => if run_held { 9 } else { 8 },
                        _ => 7,
                    };
                    self.fx.push(FxEvent { est, at: FxAt::Root, ctl: None });
                }
                self.land_unit = if keep { None } else { Some(id) };
            }
            Act::Vault | Act::Cliff { .. } | Act::HighJump { .. } | Act::DiveRoll | Act::Sliding | Act::WallPop | Act::WallGrab { .. } | Act::MiddleCatLeap | Act::UnevenCliff | Act::CatLeap => {}
            Act::Attack { chain, step } => {
                let (chain, unit, fade) = self.resolve_attack(chain, step as u32);
                self.begin_attack(chain, unit, fade, pad, cam_yaw);
            }
            Act::FreeStrong { second } => self.begin_free_strong(second),
            Act::Guard => {
                self.drawn = true;
                self.work.pad.counters.light_press = 0;
                self.work.pad.counters.strong_press = 0;
                self.guard_frames = 0.0;
                self.work.pad.counters.dodge = 0;
                // The stance (`0x00B96BD0` state 0): with the stick pushed, a
                // snap to the parry direction (`vtable +0x308(1, 0.1°, π)`).
                if self.moving(pad) {
                    self.yaw = self.work.pad.dodge_yaw;
                }
                self.play_id_fade(anim::GUARD, 0.0);
            }
            Act::EventUnit => self.event_unit_enter(),
            Act::QuickTurn => {
                // `0x00BB0C10`: `0x48` by the foot phase, else `0x49`.
                let id = self.by_foot_phase(QUICK_TURN_UNITS);
                self.play_id(id, 3.0);
            }
            Act::Blade | Act::Parry { .. } | Act::Damage | Act::Zandatsu | Act::Event | Act::MissileRun | Act::TowerRun | Act::TowerBrake | Act::TowerJump => {}
        }
    }
}
