use super::*;

impl Controller {
    /// `0x00BB8D00(25)`: the ninja run with the stick and button, else Idle
    /// (`BodyStatePl0010` enter's choice: Dash 10 when `+0xD28` is past
    /// `kLowerLimitOfWalk`² and the held word `+0xCF8` has the run bit `+0xE48`,
    /// else Idle 0x11).
    ///
    /// Original: 0x00BA95E0
    pub(super) fn dash_or_idle(&mut self, pad: &PadState, cam_yaw: f32) {
        let next = if self.moving(pad) && pad.held(action::NINJA_RUN) { Act::NinjaRun } else { Act::Idle };
        self.enter(next, pad, cam_yaw);
    }

    /// `DiveRollStatePl0010_enter` (`0x00BAA3F0`): `0x30`, the proxy's
    /// collision off (`+0x764` `+0x104` = 1), the turn parameters saved.
    pub(super) fn start_dive_roll(&mut self) {
        self.set(Act::DiveRoll);
        self.surf = SurfaceWork { unit: DIVE_ROLL_UNITS[0], decay: 1.0, ..Default::default() };
        self.vault.collide = false;
        self.play_id(DIVE_ROLL_UNITS[0], 2.0);
    }

    /// `SlidingStatePl0010_enter` (`0x00BB17C0`): `0x2C`, the turn
    /// parameters saved (the collision stays on).
    pub(super) fn start_sliding(&mut self) {
        self.set(Act::Sliding);
        self.surf = SurfaceWork { unit: SLIDING_UNITS[0], decay: 1.0, ..Default::default() };
        self.vault.collide = true;
        self.play_id(SLIDING_UNITS[0], 2.0);
    }

    /// One 60 Hz tick.
    pub fn tick(&mut self, pad: &PadState, cam_yaw: f32, world: &CollisionWorld) -> TickOut {
        let dt = 1.0 / FRAMES_PER_SECOND;
        self.tick += 1;
        self.act_time += dt;
        // The speed manager's per-object fade (`0x00E087F0`, from
        // `0x00A4B210`) on Raiden's speed object. Order relative to Raiden's
        // update not traced: stepped at the start of his frame.
        self.speed.step();
        self.cam_yaw = cam_yaw;
        // `0x00B93700` clears `+0x265C` every frame; the walk action sets it again.
        self.walk_flag = false;
        if self.invincible > 0.0 {
            self.invincible -= 1.0;
        }
        // `0x00BF2740`: the parry counter `+0xB90` runs down in every action.
        if self.guard_frames <= GUARD_FRAMES {
            self.guard_frames += 1.0;
        }
        // `0x00B8CD60`: in a hit stop the parry buffer `+0x2570` (below 3)
        // is held at 2 while the test would pass.
        let (f0_now, _) = self.player.flags();
        let c = &mut self.work.pad.counters;
        if self.slow.hit_frames > 0.0 && (c.dodge == 1 || c.dodge == 2) && f0_now & (1 << 31) == 0 {
            c.dodge = 2;
        }
        // `+0x27E0` goes when the `+0x27E4` timer runs out (`pl_pre_post`).
        if self.flinch_timer >= 0.0 {
            self.flinch_timer -= 1.0;
            if self.flinch_timer < 0.0 {
                self.flinch_repeat = 0;
            }
        }
        // The damage handler's per-frame window (`+0x2848`).
        self.damage.tick();
        // The Sai's own update (`0x00BEC5A0`); its action handlers are host
        // calls the port has no flight / carry objects for yet.
        if let Some(s) = self.sai.as_mut() {
            let _ = s.tick(dt * FRAMES_PER_SECOND);
        }
        let mut out = TickOut::default();
        // The exe pad update `0x00B93790`, then `0x00B93700` (`player::raiden_pad`).
        self.pad_work_tick(pad, cam_yaw, dt * FRAMES_PER_SECOND);
        // The light / strong presses (`+0x2568` / `+0x256C`), the parry buffer
        // (`+0x2570`, yaw `+0x1070`) and the light hold (`+0xE84`) are the pad
        // update's (`work.pad`); the jump keeps the controller's buffer.
        self.jump_buffer = self.jump_buffer.saturating_sub(1);
        // `0x00B7A500`: Blade Mode is wanted while LT is held; inside a QTE
        // area only once LT has been held for 15 frames (the area's own LT
        // press goes first). Not read: the `+0x3860` block.
        let lt = pad.held(action::BLADE_MODE);
        if std::mem::take(&mut self.qte_area) {
            self.lt_frames = if lt { self.lt_frames + 1 } else { 0 };
            self.blade_wanted = self.lt_frames > 14;
        } else {
            self.lt_frames = 0;
            self.blade_wanted = lt;
        }
        if self.moving(pad) {
            self.stick_frames += 1;
        } else {
            self.stick_frames = 0;
        }
        // `+0xD30` and the stick commands (`0x00B84E50`).
        if let Some(d) = Self::stick_dir(pad, cam_yaw) {
            self.last_stick_yaw = Some(d.x.atan2(d.z));
        }
        self.stick_cmd.update(pad.stick_len2(), pad.left.x.atan2(-pad.left.y), self.last_stick_yaw.unwrap_or(self.yaw));
        if pad.pressed(action::JUMP) {
            self.jump_buffer = BUFFER_TICKS;
        }
        // Hit-stop: the pose holds (inputs keep buffering).
        if self.hit_stop > 0.0 {
            self.hit_stop -= 1.0;
            return out;
        }
        // Authored hit stops (`0x00ABB5E8`): `Flag0` bits 14 / 15 / 16 hold
        // every time group at 0.01 / 0.05 / 0.1 (2 frames, renewed while
        // the window lasts). Raiden's ordinary slashes carry none.
        let (f0_now, _) = self.player.flags();
        for (bit, rate) in [(0x4000u32, 0.01f32), (0x8000, 0.05), (0x10000, 0.1)] {
            if f0_now & bit != 0 {
                self.slow.hit_stop(2.0, rate);
            }
        }
        // `Pl0010::GroundTest` (`0x00B95720`): a hit within 0.5 m below
        // the feet keeps its point; without one the signed distance to the
        // last point (negative below it) — the landing reads it.
        match physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH) {
            Some(d) => self.last_ground = self.body.pos - Vec3::Y * d,
            None => {
                let v = self.body.pos - self.last_ground;
                self.ground_drop = if v.y < 0.0 { -v.length() } else { v.length() };
            }
        }
        // `0x00B95B30` (`Pl0000` +0x54): the free-run analysis
        // (DEVIATION: every frame, not only in free-run mode — only the
        // free-run states read it).
        self.analysis = freerun::Query { world, k: &self.lib.constants, pos: self.body.pos, fwd: Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos()) }.analyze();
        // `0x00BC4200`: the deflect timer `+0x2BFC` runs down every frame.
        if self.deflect_hit > 0.0 {
            self.deflect_hit -= dt * FRAMES_PER_SECOND;
        }
        self.free_run_window_tick(dt * FRAMES_PER_SECOND);
        // `0x00BC44D0` (slot 245, the same pre-update): the slash's deflect
        // window.
        self.cut_deflect_tick(dt * FRAMES_PER_SECOND);
        // `0x00BC3DC0` (the same pre-update): the glow sphere.
        self.glow_tick(dt * FRAMES_PER_SECOND);
        // `0x00C064C0`'s duel arm.
        self.duel_arm_tick();
        // `0x00BE8330` (`+0x910` frames): the regen delay / clock and the
        // gauge state (`player::energy`; the state has no consumer yet).
        let _ = self.energy_clock.tick(&mut self.energy, &self.energy_params, dt * FRAMES_PER_SECOND);
        // `0x00ABB300` opens with Raiden's vtable `+0x218` = `0x00B87260`:
        // the delayed speed sets (`+0x73C` / `+0x748` / `+0x734`) count
        // down one per frame and apply on reaching zero.
        for (b, a) in self.zctx.raiden_730.tick() {
            self.speed.apply(b, a);
        }
        // Then `+0x730` counts down while no deferred set is pending.
        self.zctx.raiden_730.count_in();
        // `0x00ABB300`: the jump's forced-rise timer `+0x2C5C` runs down
        // while it is >= 0.
        if self.jump_force >= 0.0 {
            self.jump_force -= dt * FRAMES_PER_SECOND;
        }
        let k = self.lib.constants.clone();
        let moving = self.moving(pad);
        let dir = Self::stick_dir(pad, cam_yaw).filter(|_| moving);
        let target_yaw = dir.map(|d| d.x.atan2(d.z));
        // States the jump requests (`StateMachineContext_requestState`):
        // they take over after this frame's movement.
        let mut jump_request: Option<Act> = None;
        // The long-fall re-jump's `+0x2C5C` value, set once the jump starts.
        let mut rejump: Option<f32> = None;

        // The work machine's root `DeadStatePl0010` (`0x00B90EA0`).
        self.work_dead_tick();

        // --- State logic (before the motion step) ---
        match { self.act } {
            Act::Idle => {
                // `IdleStatePl0010` (`0x00BCA750` / `0x00BAB570`): the exe
                // never sheathes here by itself (no timer); a sheathe the
                // ninja run started ends when its motion has played.
                if self.dash_sheathing && self.player.overlay.is_none() {
                    self.finish_sheathe();
                }
                // `0x00BCA750`'s tail: out of Blade Mode (`+0x30`) and the
                // state's time `+0x8` (frames, added after this test by the
                // base update `0x00D82260`) past 1 → unit 7
                // (`0x00AA9280(7)`). inferred: the exe repeats the call each
                // frame while `+0x30` stays set; its re-request is taken as a
                // no-op (the play path `0x00A9F2F0` not traced), so it starts once.
                if self.idle_from_zangeki == 1 && (self.act_time - dt) * 60.0 > 1.0 {
                    self.idle_from_zangeki = 2;
                    self.play_id(anim::IDLE_FROM_ZANGEKI[1], 5.0);
                }
                // The free-run Idle's turn request (`0x00BB8DD0`, priority
                // 75 over the ninja run's 25): with the stick and RT and the
                // stick 45° or more off the facing, `TurnStatePl0010` (0x29:
                // `0x00BB1EB0` / `0x00BCCAD0`) snaps the facing to the stick
                // for a frame (no motion); the run starts the frame after.
                let turn = match (self.ground_choice(pad), target_yaw) {
                    (Some(Act::NinjaRun), Some(t)) if self.idle_turned != Some(self.tick) => wrap_angle(t - self.yaw).abs() >= std::f32::consts::FRAC_PI_4,
                    _ => false,
                };
                if turn {
                    self.yaw = target_yaw.unwrap_or(self.yaw);
                    self.idle_turned = Some(self.tick + 1);
                } else if let Some(next) = self.ground_choice(pad) {
                    self.enter(next, pad, cam_yaw);
                }
            }
            Act::Walk | Act::Run => {
                // `0x00BBEF10` (and its `0x00BA6960` branch): `+0x265C` = 1 on entry.
                self.walk_flag |= self.act == Act::Walk;
                // The walk / run input handlers (`0x00C0ED60` / `0x00C0EEF0`):
                // jumps, attacks, the ninja run and Blade Mode take over at
                // once; a walk goes on past 250 and turns into a run past
                // 900; a run goes on past 850, else both stop.
                let len2 = pad.stick_len2();
                match self.ground_choice(pad) {
                    Some(next) if !matches!(next, Act::Walk | Act::Run) => self.enter(next, pad, cam_yaw),
                    _ => {
                        if self.act == Act::Walk && self.run_allowed() && len2 > RUN_THRESHOLD * RUN_THRESHOLD {
                            self.enter(Act::Run, pad, cam_yaw);
                        } else if len2 <= if self.act == Act::Walk { WALK_KEEP2 } else { RUN_KEEP2 } {
                            self.enter(Act::Stop, pad, cam_yaw);
                        }
                    }
                }
                // Start motion → loop (steps 1 → 2: under 2 frames left).
                if matches!(self.act, Act::Walk | Act::Run) && self.player.cur.as_ref().is_some_and(|t| !t.looping && t.last_frame() - t.frame < 2.0) {
                    let id = match (self.act, self.drawn) {
                        (Act::Walk, false) => anim::WALK_LOOP,
                        (Act::Walk, true) => anim::WALK_LOOP_DRAWN,
                        (_, false) => anim::RUN_LOOP,
                        (_, true) => anim::RUN_LOOP_DRAWN,
                    };
                    self.play_id_fade(id, MOVE_LOOP_BLEND);
                }
                if let Some(t) = target_yaw {
                    self.yaw = turn_toward(self.yaw, t, TURN_RATE, TURN_MAX, MOVE_TURN_THRESHOLD);
                }
            }
            Act::Stop => {
                // The stop (step 4..5): jumps / attacks / the ninja run take
                // over; past 900 the run starts again; at its end the action
                // ends (back to idle, `vtable +0x388`).
                match self.ground_choice(pad) {
                    Some(next) if !matches!(next, Act::Walk | Act::Run) => self.enter(next, pad, cam_yaw),
                    _ if self.run_allowed() && pad.stick_len2() > RUN_THRESHOLD * RUN_THRESHOLD => self.enter(Act::Run, pad, cam_yaw),
                    _ if self.player.finished() => self.enter(Act::Idle, pad, cam_yaw),
                    _ => {}
                }
            }
            Act::Land if !self.air.action_land => {
                // `LandingStatePl0010` (`0x00BDF1A0` / `0x00BCAA10`): with the
                // stick and the ninja-run button the run starts at once out
                // of `0x67` / `0x65` (not `0x64` / `0x6E`: at their end);
                // `0x64` without them goes to idle at once. Without the
                // button (Raiden is back in the actions: the landing action's
                // input `0x00C0F180`) attacks / jumps / Blade Mode take over
                // any time, movement at the move-cancel window or the unit's
                // cancel frame.
                let run_held = moving && pad.held(action::NINJA_RUN);
                let ended = self.player.finished() || self.land_unit.is_none();
                // `0x00BCAA10`: the run and a parkour may start at once out of
                // every unit but `0x64` / `0x66` / `0x68` / `0x69` / `0x6E`
                // (at their end); a parkour out of those at the unit's
                // cancel frame too.
                let quick = !matches!(self.land_unit, Some(0x64) | Some(0x66) | Some(0x68) | Some(0x69) | Some(0x6E));
                let (f0, _) = self.player.flags();
                let move_ok = f0 & flag0::MOVE_CANCEL != 0 || self.cancel_frame_reached();
                let parkour = (quick || ended || self.cancel_frame_reached()).then(|| self.parkour_kind(pad)).flatten();
                // `0x00BDF1A0` (`controller/body_wire.rs`): units 100 / 0x66
                // ask for Idle (0x32) with the stick or the button off, 0x66
                // for the Dash (0x32) with both.
                let landing = self.body_landing_requests(pad).top().map(|(id, _)| id);
                if let Some(kind) = parkour {
                    self.start_over_jump(kind);
                } else if landing == Some(crate::player::raiden_body_states::state::DASH) || (run_held && (quick || ended)) {
                    self.enter(Act::NinjaRun, pad, cam_yaw);
                } else if landing == Some(crate::player::raiden_body_states::state::IDLE) {
                    self.enter(Act::Idle, pad, cam_yaw);
                } else if let Some(next) = self.ground_choice(pad).filter(|n| *n != Act::NinjaRun && (!matches!(n, Act::Walk | Act::Run) || move_ok)) {
                    self.enter(next, pad, cam_yaw);
                } else if ended {
                    self.enter(Act::Idle, pad, cam_yaw);
                }
            }
            Act::NinjaStop => {
                // `IdleStatePl0010_execute` (`0x00BCA750`) out of the dash, with
                // its stop unit 8..11 on the base layer (`controller/body_wire.rs`):
                // the free-run requests only once the stop has played with the
                // blade in (`+0xB74`), or in the stop's cancel window with the
                // stick past `kLowerLimitOfWalk`; the height requests 0x16 / 0x15
                // (100) with the run button up. Priorities: 100, the turn 0x4B,
                // the parkour 0x32, the dash 0x19.
                // The free-run input `0x00C07A90` runs first (the action's input in
                // the main update; the machine's states in the post-update
                // `0x00BBDEC0` → `0x00D82A20`): the jump, the strong with the run,
                // the attack chooser on a released run button, Blade Mode, and with
                // the Idle's `+0x5080` of the last frame it leaves the free run
                // (`0x00B8A620`, `vtable +0x388(0)`): `Pl0000`'s idle, whose input
                // starts the walk / run (`Act::Idle`).
                let left = self.exe_action_input(super::exe_inputs::ExeInput::FreeRun, 0, pad, cam_yaw);
                if !left {
                    let req = self.body_idle_execute(pad);
                    let run_held = moving && pad.held(action::NINJA_RUN);
                    let parkour = req.parkour.then(|| self.parkour_kind(pad)).flatten();
                    let turn = req.turn && run_held && self.idle_turned != Some(self.tick) && target_yaw.is_some_and(|t| wrap_angle(t - self.yaw).abs() >= std::f32::consts::FRAC_PI_4);
                    let height = req.top().and_then(|(id, _)| super::body_wire::height_kind(id));
                    if let Some(kind) = height {
                        self.start_over_jump(kind);
                    } else if turn {
                        self.yaw = target_yaw.unwrap_or(self.yaw);
                        self.idle_turned = Some(self.tick + 1);
                    } else if let Some(kind) = parkour {
                        self.start_over_jump(kind);
                    } else if req.dash_or_idle && run_held {
                        self.enter(Act::NinjaRun, pad, cam_yaw);
                    }
                }
            }
            Act::NinjaRun => {
                use crate::player::raiden_dash_execute as dx;
                let held = moving && pad.held(action::NINJA_RUN);
                // `DashStatePl0010_execute` (`0x00BDD4E0`, `raiden_dash_execute`):
                // a release starts the 1/6 s timer `+0x38`; at its end
                // `0x00BB8D00(0x19, 0, 1)` asks for Idle with the run still off
                // (the Dash is this state); at once with the activity's ledge edge
                // within the radius (`+0x4254` / `+0x4250`, `ledge_hip`).
                let hip = self.ledge_hip();
                let leave = dx::release(&mut self.dash_rel, held, dt, hip) && !held;
                // The post-slash timer `+0x90` (`0x00BDD4E0`): counting down
                // (frozen while the deflect state `+0x1078` is 5: not in the
                // port), at 0 the blade sheathes (`0x00BA9BF0` with 0). The
                // deflect's end `+0x2C00` sheathes at once too (no deflect
                // stance in the port).
                let mut sheathe_now = false;
                // The deflect machine (`0x00B7D1B0`), only while a loop of
                // either gear plays (`0x3B` / `0x3C` / `0x40` / `0x41`).
                let frames = dt * FRAMES_PER_SECOND;
                let in_loop = self.dash_loop && !self.player.name().ends_with("_6010") && !self.player.name().ends_with("_6018");
                if self.deflecting {
                    // The hip layer follows the run's frame.
                    let f = self.player.frame() + frames;
                    if let Some(a) = self.player.aux.iter_mut().find(|a| a.layer == 2) {
                        a.track.frame = f.min(a.track.last_frame());
                    }
                    self.deflect_timer -= frames;
                    if self.deflect_now {
                        self.deflect_timer = DEFLECT_FRAMES;
                    }
                    if self.deflect_timer < 0.0 || !in_loop {
                        // Back in phase 0, whose entry stops the controller
                        // `+0x3730` over 10 frames (`DAT_0163B618`).
                        // DEVIATION: on the ending frame, not the next one.
                        self.stop_ctl(ar_mode::DEFLECT_CTL, 10.0);
                        self.deflecting = false;
                        self.player.fade_aux(1, 4.0);
                        self.player.fade_aux(2, 4.0);
                        sheathe_now = true;
                    }
                } else if in_loop && self.deflect_hit > 0.0 {
                    // State 4 → 5: the pose (blend 2 frames, flags
                    // `0x40200`), the hips (blend 8 frames, the run's frame
                    // + 1), the prologue's sheath back on the hip.
                    // DEVIATION: the exe swaps `0x4A5` / `0x4A6` (two
                    // near-equal constant hip poses) on layer 2 every frame
                    // through `+0x10A0`; `0x4A5` is held. The rumble on a
                    // renewal (`0x00DDA360`) is not ported.
                    // Phase 1 → 4: effect `0x2B` in the controller
                    // `+0x3730` (`vtable +0x3E0(0x2B, +0x3730)`).
                    self.effect_at_raiden_ctl(0x2B, ar_mode::DEFLECT_CTL);
                    self.deflecting = true;
                    self.deflect_timer = DEFLECT_FRAMES;
                    if let Some(t) = self.unit_track(0x49F) {
                        self.player.play_aux(1, t, 2.0);
                    }
                    let f = self.player.frame() + frames;
                    if let Some(mut h) = self.unit_track(0x4A5) {
                        h.frame = f.min(h.last_frame());
                        self.player.play_aux(2, h, 8.0);
                    }
                    self.sheath_in_hand = false;
                }
                self.deflect_now = false;
                // The post-slash timer `+0x90` (frozen in the deflect pose; the
                // deflect's end `+0x2C00` sheathes at once).
                let sheathe_now = dx::post_slash(&mut self.dash_sheathe_timer, self.deflecting, dt, sheathe_now);
                if sheathe_now {
                    // inferred: the sheathe takes the slash layers over.
                    self.dash_slash = None;
                    if self.drawn && !self.dash_sheathing {
                        self.start_dash_sheathe(false);
                    }
                } else {
                    // The X slashes (`0x00BDD4E0`, `raiden_dash_execute::slash_step`):
                    // `0x29A` / `0x29B` on layer 4 (blend 4 frames) alternating,
                    // `0x146` on layer 3 for a fresh one, the gear's hips on 5
                    // (`0x00BA9A40`); an ended slash without a press starts the
                    // 2 s timer. The window is the slash's `Flag0` bit 1
                    // (`0x00A8C760(1)`); the press is the light press counter (the
                    // `+0xCFC` X bit), not in the start units, not in manager mode 5
                    // with `+0x1400`. `DAT_01BEA094 & 0x80` and the `0x444` query
                    // (`0x00E678D0`) are not live.
                    let motion_of = |c: &Self, u: u32| c.lib.map.get(u).map(|m| m.motion.clone());
                    let plays = |c: &Self, u: u32| {
                        c.dash_slash == Some(u) && c.player.overlay.as_ref().is_some_and(|t| Some(&t.name) == motion_of(c, u).as_ref() && !t.finished())
                    };
                    let (a_plays, b_plays) = (plays(self, dx::SLASH_A), plays(self, dx::SLASH_B));
                    let ended = self.dash_slash.filter(|&u| !plays(self, u));
                    if ended.is_some() {
                        self.dash_slash = None;
                    }
                    let window = self.player.overlay.as_ref().is_some_and(|t| (a_plays || b_plays) && t.seq.flags_at(t.seconds()).0 & flag0::COMBO != 0);
                    let mode5 = crate::player::weapons_targeting::manager_mode5_active(self.manager.sub_weapon_kind(), self.work.f1400);
                    // `DAT_01BEA094 & 0x80`: set only by phase p740's `0x00D68EE0` (with
                    // 0x40), never in R-00. The `0x444` query is the event key (kind 2,
                    // id 0x444, phase `0x00932720` = 0) playing (`0x00E7A6E0`): no event
                    // slot runs while the player has control in the port (inferred:
                    // the event slots are not modelled for the player).
                    let press = dx::slash_press(self.work.pad.counters.light_press > 0, self.ninja_starting(), mode5, false, false);
                    let step = dx::slash_step(dx::SlashIn {
                        press,
                        a_ended: ended == Some(dx::SLASH_A),
                        b_ended: ended == Some(dx::SLASH_B),
                        a_plays,
                        b_plays,
                        window,
                    });
                    match step {
                        dx::SlashStep::Slash { unit, helper } => {
                            self.work.pad.counters.light_press = 0;
                            if let Some(t) = self.unit_track(unit) {
                                self.player.play_overlay(t, 4.0);
                                self.player.overlay_layer = 4;
                                if helper {
                                    if let Some(h) = self.unit_track(anim::DASH_HELPER) {
                                        self.player.play_aux(3, h, 0.0);
                                    }
                                }
                                self.play_dash_hips();
                                self.dash_slash = Some(unit);
                                self.drawn = true;
                                self.dash_sheathing = false;
                                self.dash_slashing = true;
                                self.sheath_in_hand = false;
                                self.dash_sheathe_timer = -1.0;
                            }
                        }
                        dx::SlashStep::Timer => {
                            self.dash_slashing = false;
                            self.sheath_in_hand = false;
                            self.dash_sheathe_timer = dx::POST_SLASH;
                            self.player.fade_aux(5, 5.0);
                        }
                        dx::SlashStep::SheatheCheck => {
                            // `0x482` / `0x483` ended: the blade is in.
                            if self.dash_sheathing && self.player.overlay.is_none() {
                                self.finish_sheathe();
                            }
                        }
                    }
                }
                // The free-run input `0x00C07A90` (input `0x47`): the jump (5), the
                // strong press with the run held (`0x7A`), the chooser on a released
                // run button, Blade Mode (`controller/exe_inputs.rs`).
                if self.exe_action_input(super::exe_inputs::ExeInput::FreeRun, 0, pad, cam_yaw) {
                } else if leave {
                    // `0x00BB8D00(0x19, 0, 1)` with the run off asks for Idle
                    // (0x11) whatever the stick; its enter (`0x00BAB310`) plays
                    // the dash's stop units 8..11 (`Act::NinjaStop`).
                    self.enter(Act::NinjaStop, pad, cam_yaw);
                } else {
                    // Gear-up: `+0x44` counts the held run while the loop
                    // plays; at 100 frames the gear goes to 3 through
                    // `0x3D` / `0x3E` (EST 9 and 8 with it), `+0x48` waits 1 s.
                    // (`+0x50` from `DashStatePl0010` init / enter / update;
                    // `**(+0x5070)` taken as 0: not traced.)
                    if dx::gear_up(&mut self.dash_w, true, held, dt) {
                        self.gear = self.dash_w.f4c.clamp(0, 3) as u8;
                        self.dash_loop = false;
                        let id = self.by_foot_phase(anim::NINJA_GEAR_UP);
                        self.play_id(id, 0.0);
                        self.fx.push(FxEvent { est: 9, at: FxAt::Root, ctl: None });
                        self.fx.push(FxEvent { est: 8, at: FxAt::Root, ctl: None });
                    }
                    // `0x00BAA0F0`: the start `0x36` or the gear-up `0x3D` /
                    // `0x3E` ended → the gear's loop (blend 5), `+0x50` set.
                    self.body_dash_update();
                    // The lean (`+0x58`): the remaining turn angle (`+0x9F0`,
                    // degrees) less `kThresholdAngleOfRotation` outside it,
                    // clamped to ±60, eased 0.2 a frame into the blend node.
                    // (`raiden_dash_execute::lean`; the time rate `+0x910` is 1:
                    // the controller's slow motion runs through `dt`.)
                    let remaining = target_yaw.map_or(0.0, |t| wrap_angle(t - self.yaw).to_degrees());
                    self.lean = dx::lean(remaining, k.threshold_angle_of_rotation, super::super::motion::LEAN_RANGE, self.lean, 1.0);
                    let lean = self.lean * LEAN_SIGN;
                    if let Some(l) = self.player.lean.as_mut() {
                        l.param = lean;
                    }
                    if let Some(t) = target_yaw {
                        // `DashStatePl0010_execute` (`0x00BDD4E0`): during the
                        // start motions (map 0x36 / 0x37) rate 0.3, max π, no
                        // threshold; then constant +0x168 / +0x16C° /
                        // threshold +0x154°.
                        let starting = self.ninja_starting();
                        let (rate, max, thr) = if starting {
                            avoid_vault::START_TURN
                        } else {
                            (k.ninja_run_turn_rate, k.ninja_run_turn_max_angle.to_radians(), k.threshold_angle_of_rotation.to_radians())
                        };
                        // Reversals by a stick flick are the QuickTurn below;
                        // a slow swing turns at the run's rate.
                        self.yaw = turn_toward(self.yaw, t, rate, max, thr);
                    }
                    // `0x00BDE458`: no slash (`0x29A` / `0x29B`) playing →
                    // the parkour request (`0x00BB8AE0`, priority 100).
                    // Before it, with no quick turn requested and the start
                    // unit `0x36` / `0x37` playing, the vault search
                    // (`avoid_vault.rs`): AvoidMiddleOverJump (6, 100); the
                    // parkour request (100, later) replaces it.
                    let slashing = self.dash_slash.is_some();
                    if let Some(kind) = self.parkour_kind(pad).filter(|_| !slashing) {
                        self.start_over_jump(kind);
                    } else if self.quick_turn_wanted(pad, dt) {
                        self.enter(Act::QuickTurn, pad, cam_yaw);
                    } else if let Some(t) = self.ninja_starting().then(|| avoid_vault::request(&self.combat.vault_targets, self.body.pos, self.yaw)).flatten() {
                        self.start_avoid_vault(t.index);
                    }
                }
            }
            Act::QuickTurn => {
                // `0x00BCC570`: at the unit's end `Pl0010_requestDashOrIdle`.
                if self.player.finished() {
                    let next = if moving && pad.held(action::NINJA_RUN) { Act::NinjaRun } else { Act::Idle };
                    self.enter(next, pad, cam_yaw);
                }
            }
            Act::HighJump { anyway } => {
                // `0x00BC9690` / `0x00BCA620` then `0x00BDCC40` / `0x00BDEB40`
                // (`raiden_high_jump` through `high_jump_wire`).
                let run_held = moving && pad.held(action::NINJA_RUN);
                if let Some(next) = self.high_jump_frame(anyway, pad, world, target_yaw, run_held, dt) {
                    self.enter(next, pad, cam_yaw);
                }
            }
            Act::Cliff { long } => {
                // The executes (`0x00BDF390` / `0x00BE0C60`): the parkour
                // turn; the short cliff stops turning in `Flag0` bit 28 and
                // notes a released stick / button (`0x00BB9020`).
                let (f0, _) = self.player.flags();
                let turning = long || f0 & (1 << 28) == 0;
                if let (true, Some(t)) = (turning, target_yaw) {
                    self.yaw = turn_toward(self.yaw, t, k.parkour_turn_rate, k.parkour_turn_max_angle.to_radians(), 0.0);
                }
                let run_held = moving && pad.held(action::NINJA_RUN);
                if !long {
                    // `0x00BB9020`: the context's `+0x7C`.
                    self.cliff.released = crate::player::raiden_short_cliff::released(pad.held(action::NINJA_RUN), pad.stick_len2(), k.lower_limit_of_walk);
                    // `0x00BCC5F0`: motion flag 0x1C (`0x00A8C760`, `Flag0`
                    // bit 28) clears `+0x4170`, which the enter set.
                    if f0 & (1 << 28) != 0 {
                        self.cliff.lock_4170 = false;
                    }
                }
                if !long && !self.cliff.lock_4170 && self.jump_buffer > 0 {
                    // The free-run input `0x00C07A90` (action `0x47` runs it
                    // under every parkour state): a jump press without
                    // `+0x4170` leaves the free run for the jump (4 → 5).
                    // The exit `0x00BB16F0`: the proxy's gravity back
                    // (`+0x764` `+0x104` = 0), `+0x4170` = 0, the turn
                    // parameters restored (the cliff turns with the parkour
                    // constants directly), the hop's motion handle stopped
                    // (the jump's own unit replaces it).
                    self.vault.collide = true;
                    self.cliff.lock_4170 = false;
                    self.enter(Act::Jump, pad, cam_yaw);
                } else if long {
                    // `0x00BCAC70`: the first unit's end → the second (rate,
                    // root scale, collision off); its end → FreeFall /
                    // Landing (`0x00BB90C0`).
                    if !self.cliff.second && self.player.finished() {
                        self.cliff.second = true;
                        let s = self.cliff.scale;
                        let unit = self.cliff.second_unit;
                        self.cliff.rate = if 1.0 / s < 1.0 { 1.0 } else { 1.0 / s };
                        self.play_vault_unit(unit, Vec3::new(s, 1.0, s), 0.0);
                        self.vault.collide = false;
                    } else if self.cliff.second && self.player.finished() {
                        // (The proxy resolves its penetration when it is
                        // back: `depenetrate` stands in.)
                        self.vault.collide = true;
                        self.body.pos = physics::depenetrate(world, self.body.pos);
                        let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
                        let free_fall = ground.is_none_or(|d| d >= k.need_height_free_fall);
                        if free_fall {
                            self.enter(Act::Fall { ninja: run_held }, pad, cam_yaw);
                        } else if ground.is_some_and(|d| d <= JUMP_LAND_PROBE) || self.body.grounded {
                            self.enter(Act::Land, pad, cam_yaw);
                        }
                    }
                } else if self.player.finished() {
                    // `0x00BCC5F0` at the unit's end: another hop while the
                    // second-hop record holds and the stick and button do;
                    // else the collision back, FreeFall without ground in
                    // reach, the ninja run / Idle (50) and a parkour (100).
                    let rec = self.analysis.second_cliff;
                    if rec.valid && !self.cliff.released {
                        self.play_cliff_hop(rec, false);
                    } else {
                        use crate::player::raiden_short_cliff::{end, End};
                        self.vault.collide = true;
                        self.body.pos = physics::depenetrate(world, self.body.pos);
                        let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
                        let kind = self.parkour_kind(pad);
                        match (end(kind.is_some(), self.body.grounded, ground, k.need_height_free_fall), kind) {
                            (End::Parkour, Some(kind)) => self.start_over_jump(kind),
                            (End::Fall, _) => self.enter(Act::Fall { ninja: run_held }, pad, cam_yaw),
                            _ if run_held => self.enter(Act::NinjaRun, pad, cam_yaw),
                            // Idle 0x11: the free-run Idle (its stop unit `GearMin`
                            // out of the short cliff, `0x00BAB310`).
                            _ => self.enter(Act::NinjaStop, pad, cam_yaw),
                        }
                    }
                }
            }
            Act::DiveRoll => {
                // `DiveRollStatePl0010` execute (`0x00BDE500`): when `0x30`
                // passes frame 6, the dive-roll turn (`kTurnRateForDiveRoll`,
                // `kTurnMaxAngleForDiveRoll` taken as radians, unconverted
                // like the exe) and the stick yaw, once. (Before it the
                // saved parameters and the stale yaw: no turn here,
                // *inferred*. The foot effects: `foot_effects`.)
                if self.surf.unit == DIVE_ROLL_UNITS[0] && !self.surf.turned && self.player.frame() >= 6.0 {
                    self.surf.turned = true;
                    if target_yaw.is_some() {
                        self.surf.target = target_yaw;
                    }
                }
                if let (true, Some(t)) = (self.surf.turned, self.surf.target) {
                    self.yaw = turn_toward(self.yaw, t, k.freerun("kTurnRateForDiveRoll", 0.1), k.freerun("kTurnMaxAngleForDiveRoll", 0.05), 0.0);
                }
                // The post (`0x00BCA190`).
                let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
                let near = self.body.grounded || ground.is_some_and(|d| d < k.need_height_free_fall);
                let mut step_done = false;
                let mut next: Option<Act> = None;
                if self.surf.unit == DIVE_ROLL_UNITS[0] && self.player.finished() {
                    // The roll's end: the collision back; on (or near) the
                    // ground the landing, else the fall with the velocity
                    // of the moment (`+0x560`; here the roll's last
                    // displacement / dt, *inferred*).
                    self.vault.collide = true;
                    self.body.pos = physics::depenetrate(world, self.body.pos);
                    if near {
                        self.surf.unit = DIVE_ROLL_UNITS[2];
                    } else {
                        self.surf.vel = self.surf.last_vel;
                        self.air_vel = Vec3::new(self.surf.vel.x, 0.0, self.surf.vel.z);
                        self.surf.unit = DIVE_ROLL_UNITS[1];
                    }
                    let u = self.surf.unit;
                    self.play_id(u, 2.0);
                    step_done = true;
                }
                if self.surf.unit == DIVE_ROLL_UNITS[2] && self.player.finished() {
                    // Dash / idle (25); FreeFall (100) without ground near.
                    next = Some(if near { Act::Idle } else { Act::Fall { ninja: moving && pad.held(action::NINJA_RUN) } });
                    step_done = true;
                }
                if step_done {
                    if let Some(kind) = self.parkour_after(pad, freerun::kind::DIVE_ROLL) {
                        if !matches!(next, Some(Act::Fall { .. })) {
                            self.start_over_jump(kind);
                            next = None;
                        }
                    }
                }
                match next {
                    Some(Act::Idle) => self.dash_or_idle(pad, cam_yaw),
                    Some(a) => self.enter(a, pad, cam_yaw),
                    None => {}
                }
                if self.act == Act::DiveRoll && self.surf.unit == DIVE_ROLL_UNITS[1] {
                    // In the air: the stored horizontal speed along the
                    // facing (`0x00B8AD30`), decaying by
                    // `kDeclineRateForFreeFall` a frame; near the ground the
                    // landing.
                    if near {
                        self.surf.unit = DIVE_ROLL_UNITS[2];
                        self.play_id(DIVE_ROLL_UNITS[2], 2.0);
                        self.air_vel = Vec3::ZERO;
                    } else {
                        self.surf.decay *= k.decline_rate_for_free_fall;
                        let speed = Vec2::new(self.surf.vel.x, self.surf.vel.z).length();
                        let fwd = Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos());
                        self.air_vel = fwd * speed * self.surf.decay;
                    }
                }
            }
            Act::MiddleCatLeap => {
                // Execute (`0x00BDF590`): `0xAD`'s end → `0xAE` scaled by
                // (distance, height, distance); `0xAE`'s end → the last unit;
                // outside `0xAE` the wall request (100).
                self.air_vel = Vec3::ZERO;
                let ended = self.player.finished();
                let mut done = false;
                if self.leap.unit == MIDDLE_CAT_LEAP_UNITS[0] && ended {
                    self.leap.unit = MIDDLE_CAT_LEAP_UNITS[1];
                    let s = Vec3::new(self.leap.dist, self.leap.height, self.leap.dist);
                    self.play_vault_unit(MIDDLE_CAT_LEAP_UNITS[1], s, 0.0);
                } else if self.leap.unit == MIDDLE_CAT_LEAP_UNITS[1] && ended {
                    self.leap.last = true;
                    self.leap.unit = self.leap.next;
                    let u = self.leap.unit;
                    self.play_vault_unit(u, Vec3::ONE, 0.0);
                }
                if self.leap.unit != MIDDLE_CAT_LEAP_UNITS[1] && self.wall_request(pad, world) {
                    done = true;
                }
                // Post (`0x00BCAEE0`, slot 6 `0x00BCB030`): the last unit's end:
                // off the ground the end check, on it a parkour (100) then
                // the ninja run / Idle (100, later: it wins); in its cancel
                // window the parkour turn, a parkour (100) and the ninja run
                // only (100, later).
                if !done && self.leap.last {
                    let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
                    let on = ground.is_some_and(|d| d <= JUMP_LAND_PROBE) || self.body.grounded;
                    if self.player.finished() || self.leap.ended {
                        self.leap.ended = true;
                        if on {
                            self.dash_or_idle(pad, cam_yaw);
                        } else if let Some(a) = self.parkour_end_check(world) {
                            let a = if let Act::Fall { .. } = a { Act::Fall { ninja: moving && pad.held(action::NINJA_RUN) } } else { a };
                            self.enter(a, pad, cam_yaw);
                        }
                    } else if self.cancel_frame_reached() {
                        if let Some(t) = target_yaw {
                            self.yaw = turn_toward(self.yaw, t, k.parkour_turn_rate, k.parkour_turn_max_angle.to_radians(), 0.0);
                        }
                        if moving && pad.held(action::NINJA_RUN) {
                            self.enter(Act::NinjaRun, pad, cam_yaw);
                        } else if let Some(kind) = self.parkour_kind(pad) {
                            self.start_over_jump(kind);
                        }
                    }
                }
            }
            Act::UnevenCliff => {
                // Execute (`0x00BE0E30`).
                self.air_vel = Vec3::ZERO;
                let ended = self.player.finished();
                let frame = self.player.frame();
                let mut next: Option<Act> = None;
                if self.leap.unit == UNEVEN_CLIFF_UNITS[0] && ended {
                    // The run-up's end: the jump at the rate, scaled, the
                    // collision off.
                    self.leap.unit = UNEVEN_CLIFF_UNITS[1];
                    self.vault.collide = false;
                    let s = self.leap.scale;
                    self.play_vault_unit(UNEVEN_CLIFF_UNITS[1], s, 0.0);
                } else if self.leap.unit == UNEVEN_CLIFF_UNITS[1] && ended {
                    // The jump's end: the landing, or `0xA2` running on.
                    if self.leap.run_on {
                        self.leap.next = UNEVEN_CLIFF_UNITS[4];
                    }
                    self.leap.unit = self.leap.next;
                    let u = self.leap.unit;
                    self.play_vault_unit(u, Vec3::ONE, 0.0);
                } else if self.leap.unit == self.leap.next && ended {
                    next = self.parkour_end_check(world);
                }
                let unit = self.leap.unit;
                let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
                if unit == UNEVEN_CLIFF_UNITS[2] && frame >= 20.0 && next.is_none() && super::super::vitals::on_ground(self.body.grounded, ground) {
                    // From `0xA0`'s frame 20: Landing (50; slot 6 `0x00BB23E0` the same).
                    if !self.vault.collide {
                        self.vault.collide = true;
                        self.body.pos = physics::depenetrate(world, self.body.pos);
                    }
                    next = Some(Act::Land);
                }
                if unit == UNEVEN_CLIFF_UNITS[2] && frame <= 5.0 && self.leap.thickness > 0.35 {
                    // A parkour ahead in `0xA0`'s first 5 frames: run on from here.
                    if let Some(kind) = self.parkour_kind(pad) {
                        if kind != 0xC {
                            self.leap.at = frame;
                            self.leap.run_on = true;
                            self.leap.found = true;
                        }
                    }
                }
                if matches!(unit, 0xA0 | 0xA1) {
                    if let Some(t) = target_yaw {
                        self.yaw = turn_toward(self.yaw, t, k.parkour_turn_rate, k.parkour_turn_max_angle.to_radians(), 0.0);
                    }
                    if self.leap.run_on && next.is_none() {
                        self.leap.unit = UNEVEN_CLIFF_UNITS[4];
                        self.leap.next = UNEVEN_CLIFF_UNITS[4];
                        let at = self.leap.at;
                        self.play_vault_unit(UNEVEN_CLIFF_UNITS[4], Vec3::ONE, at);
                    }
                }
                let unit = self.leap.unit;
                let frame = self.player.frame();
                let early = matches!(unit, 0x9E | 0x9F) || (matches!(unit, 0xA0 | 0xA1) && frame <= 5.0);
                if early {
                    // `+0x38`: the stick released, or a parkour ahead.
                    self.leap.run_on = !moving || self.leap.found;
                }
                if next.is_none() && (!matches!(unit, 0x9E | 0x9F) || frame <= 5.0) && self.wall_request(pad, world) {
                    // The wall state took over.
                } else if let Some(a) = next {
                    let a = if let Act::Fall { .. } = a { Act::Fall { ninja: moving && pad.held(action::NINJA_RUN) } } else { a };
                    self.enter(a, pad, cam_yaw);
                }
            }
            Act::CatLeap => {
                // Execute (`0x00BDD2F0`): the wall request (100) every frame;
                // in the air unit the turn (ninja-run rate / angle, the
                // rotation threshold), the flight (cos, sin)(50°) · 17 · t in
                // Raiden's frame under the proxy's gravity; may land once
                // descending after 1/30 s. (Its FreeFall below the start
                // height is tied to `0x5E`'s end, a jump unit, so never here.)
                if self.wall_request(pad, world) {
                    // The wall state took over.
                } else {
                    self.air_vel = Vec3::ZERO;
                    if self.leap.air {
                        if let Some(t) = target_yaw {
                            self.yaw = turn_toward(self.yaw, t, k.ninja_run_turn_rate, k.ninja_run_turn_max_angle.to_radians(), k.threshold_angle_of_rotation.to_radians());
                        }
                        let t = self.leap.t;
                        let x = self.leap.angle.cos() * self.leap.speed * t;
                        let y = self.leap.angle.sin() * self.leap.speed * t;
                        self.leap.step = Vec3::new(0.0, y - self.leap.y, x - self.leap.x);
                        self.leap.x = x;
                        self.leap.y = y;
                        if t > 1.0 / 30.0 && self.body.vel_y < 0.0 {
                            self.leap.may_land = true;
                        }
                        self.leap.t += dt;
                    }
                    // Post (`0x00BA97C0`): `0xCA` → `0xCB` → the air unit `0xCC`
                    // (root flag 0x80); may land: the stick yaw, ground within
                    // 0.36 m or grounded → Landing (100).
                    let ended = self.player.finished();
                    if self.leap.unit == CAT_LEAP_UNITS[0] && ended {
                        self.leap.unit = CAT_LEAP_UNITS[1];
                        self.play_vault_unit(CAT_LEAP_UNITS[1], Vec3::ONE, 0.0);
                    } else if self.leap.unit == CAT_LEAP_UNITS[1] && ended && !self.leap.air {
                        self.leap.air = true;
                        self.leap.unit = CAT_LEAP_UNITS[2];
                        self.play_vault_unit(CAT_LEAP_UNITS[2], Vec3::ONE, 0.0);
                        self.root_off = true;
                    }
                    if self.leap.may_land {
                        let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
                        if ground.is_some_and(|d| d <= JUMP_LAND_PROBE) || self.body.grounded {
                            self.enter(Act::Land, pad, cam_yaw);
                        }
                    }
                }
            }
            Act::WallPop => {
                // Execute (`0x00BE1450`): velocities 0, the stick yaw
                // (`0x00B8AF00` writes only the target `+0x41B4`; the
                // controller's `target_yaw`), the foot effects (`foot_effects`). Post
                // (`0x00BCD000`): the unit's end → the end check; past
                // frame 35 ground within 0.36 m or grounded → Landing (100,
                // after it).
                self.air_vel = Vec3::ZERO;
                let mut next = None;
                if self.player.finished() {
                    next = self.parkour_end_check(world);
                }
                if self.player.frame() >= 35.0 {
                    let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
                    if ground.is_some_and(|d| d <= JUMP_LAND_PROBE) || self.body.grounded {
                        if !self.vault.collide {
                            self.vault.collide = true;
                            self.body.pos = physics::depenetrate(world, self.body.pos);
                        }
                        next = Some(Act::Land);
                    }
                }
                if let Some(a) = next {
                    let a = if let Act::Fall { .. } = a { Act::Fall { ninja: moving && pad.held(action::NINJA_RUN) } } else { a };
                    self.enter(a, pad, cam_yaw);
                }
            }
            Act::WallGrab { over } => {
                // Execute (`0x00BE1300` / `0x00BE11B0`): velocities 0; a gap
                // jump in range marks `+0x3C`; during the first unit and
                // `0xC6`'s frames 0..21 `+0x34` = stick released or `+0x3C`.
                self.air_vel = Vec3::ZERO;
                if self.analysis.short_cliff.in_range || self.analysis.long_cliff.in_range {
                    self.wall.gap = true;
                }
                let first = if over { WALL_GRAB_UNITS[0] } else { WALL_GRAB_UNITS[1] };
                let frame = self.player.frame();
                if self.wall.unit == first || (self.wall.unit == WALL_GRAB_UNITS[2] && frame <= 21.0) {
                    // The stick within the walk limit (`+0xD28` ≤ `+0x14C`²).
                    let walk = k.lower_limit_of_walk;
                    self.wall.let_go = pad.stick_len2() <= walk * walk || self.wall.gap;
                }
                // Post (`0x00BCCEE0` / `0x00BCCDC0`): the first unit's end →
                // `0xC6` when not let go and `+0x38` (never set: `0xC7` in
                // practice), else `0xC7`.
                let ended = self.player.finished();
                if self.wall.unit == first && ended {
                    self.wall.unit = WALL_GRAB_UNITS[3];
                    self.play_id(WALL_GRAB_UNITS[3], 0.0);
                } else if matches!(self.wall.unit, 0xC6 | 0xC7) && ended {
                    // The execute's wall request (100), then the post's end
                    // check (100, later: it wins when it asks).
                    let wall = self.wall_candidate(pad, world);
                    if let Some(kind) = wall {
                        self.wall_pre_move(kind, world);
                    }
                    match self.parkour_end_check(world) {
                        Some(a) => {
                            let a = if let Act::Fall { .. } = a { Act::Fall { ninja: moving && pad.held(action::NINJA_RUN) } } else { a };
                            self.enter(a, pad, cam_yaw);
                        }
                        None => {
                            if let Some(kind) = wall {
                                self.start_wall(kind);
                            }
                        }
                    }
                }
            }
            Act::Sliding => {
                // `SlidingStatePl0010` execute (`0x00BB1870`): the stick yaw
                // every frame, the turn at `kTurnRateForSliding` /
                // `kTurnMaxAngleForSliding` degrees.
                if target_yaw.is_some() {
                    self.surf.target = target_yaw;
                }
                if let Some(t) = self.surf.target {
                    self.yaw = turn_toward(self.yaw, t, k.freerun("kTurnRateForSliding", 0.1), k.freerun("kTurnMaxAngleForSliding", 0.04).to_radians(), 0.0);
                }
                // The post (`0x00BCC900`).
                let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
                let near = !super::super::vitals::airborne(self.body.grounded, ground, k.need_height_free_fall);
                let mut left = false;
                if self.surf.unit == SLIDING_UNITS[0] && self.player.finished() {
                    self.surf.unit = SLIDING_UNITS[1];
                    self.play_id(SLIDING_UNITS[1], 2.0);
                    self.surf.sliding = true;
                }
                if matches!(self.surf.unit, 0x2E | 0x2F) && self.player.finished() {
                    if near {
                        self.dash_or_idle(pad, cam_yaw);
                    } else {
                        self.enter(Act::Fall { ninja: moving && pad.held(action::NINJA_RUN) }, pad, cam_yaw);
                    }
                    left = true;
                }
                if !left && self.surf.sliding && self.analysis.slide_room {
                    // Out from under: the end, `0x2F` airborne (`0x00B7E4F0`),
                    // else `0x2E` (a request of the unit already playing
                    // does not restart it, *inferred*), and a parkour ahead
                    // (100).
                    let end = if near { SLIDING_UNITS[2] } else { SLIDING_UNITS[3] };
                    if self.surf.unit != end {
                        self.surf.unit = end;
                        self.play_id(end, 2.0);
                    }
                    if let Some(kind) = self.parkour_after(pad, freerun::kind::SLIDING) {
                        self.start_over_jump(kind);
                    }
                }
            }
            Act::Vault => {
                // Both execute: the turn toward the stick at
                // `kParkourInterpolateTurnRate` / `MaxAngle` (`+0x4180` /
                // `+0x417C`, no threshold; `0x00B8AF00` only with the stick
                // past `kLowerLimitOfWalk`).
                // AvoidMiddleOverJump (`0x00BDD120`) turns only in `0xAB` /
                // `0xAC`.
                let turns = !self.vault.avoid || matches!(self.vault.unit, anim::MIDDLE_JUMP_DOWN | anim::MIDDLE_JUMP_ONTO);
                if let Some(t) = target_yaw.filter(|_| turns) {
                    self.yaw = turn_toward(self.yaw, t, k.parkour_turn_rate, k.parkour_turn_max_angle.to_radians(), 0.0);
                }
                let frame = self.player.cur.as_ref().map_or(0.0, |t| t.frame);
                let run_held = moving && pad.held(action::NINJA_RUN);
                let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
                let free_fall = !self.body.grounded && ground.is_none_or(|d| d >= k.need_height_free_fall);
                // `0x00BDF6E0`: the wall request (100) every frame with no
                // request pending (and at `0xAB` frame 20).
                let walled = self.vault.middle && !self.vault.avoid && self.wall_request(pad, world);
                if self.vault.avoid {
                    let land_near = ground.is_some_and(|d| d <= JUMP_LAND_PROBE) || self.body.grounded;
                    self.avoid_vault_tick(pad, cam_yaw, free_fall, land_near, run_held);
                } else if walled {
                    // The wall state took over.
                } else if !self.vault.middle {
                    // `0x00BDF470`: the proxy collides again from frame 10;
                    // `0x00BCADE0` at the unit's end: FreeFall (100) without
                    // ground within `kNeedHeightFreeFall`, else the ninja run
                    // or Idle (`0x00BB8D00`, 50).
                    if frame >= 10.0 && !self.vault.collide {
                        // (The proxy resolves its penetration when it is
                        // back: `depenetrate` stands in.)
                        self.vault.collide = true;
                        self.body.pos = physics::depenetrate(world, self.body.pos);
                    }
                    if self.player.finished() {
                        if free_fall {
                            self.enter(Act::Fall { ninja: run_held }, pad, cam_yaw);
                        } else if run_held {
                            self.enter(Act::NinjaRun, pad, cam_yaw);
                        } else {
                            self.enter(Act::Idle, pad, cam_yaw);
                        }
                    }
                } else {
                    // `0x00BDF6E0`.
                    let v = self.vault;
                    if v.unit == anim::MIDDLE_JUMP_OFF && self.player.finished() {
                        self.vault.unit = anim::MIDDLE_JUMP_OVER;
                        self.play_vault_unit(anim::MIDDLE_JUMP_OVER, Vec3::new(1.0, v.height_scale, 1.0), 0.0);
                    } else if v.unit == anim::MIDDLE_JUMP_OVER && self.player.finished() {
                        self.vault.last = true;
                        let next = if v.run_on { anim::MIDDLE_JUMP_RUN } else { v.next_unit() };
                        self.vault.unit = next;
                        self.play_vault_unit(next, Vec3::ONE, 0.0);
                    }
                    let v = self.vault;
                    let down = v.last && v.unit == anim::MIDDLE_JUMP_DOWN;
                    // The free-run input `0x00C07A90` in `0xAB`: event QTE 9
                    // (`zangeki_vault.rs`).
                    if down && self.zangeki_vault_allowed(pad) {
                        self.zangeki_vault_due = true;
                    }
                    if down && frame <= 5.0 && v.thickness > 0.35 {
                        // A parkour ahead within its first 5 frames: run on
                        // at this frame (`0x00B8B610` ≠ 0 / `0xC`).
                        if self.moving(pad) && pad.held(action::NINJA_RUN) && !matches!(self.analysis.kind(), freerun::kind::NONE) {
                            self.vault.switch_frame = frame;
                            self.vault.run_on = true;
                            self.vault.found = true;
                        }
                    }
                    if v.last && matches!(v.unit, anim::MIDDLE_JUMP_DOWN | anim::MIDDLE_JUMP_ONTO) && self.vault.run_on {
                        self.vault.unit = anim::MIDDLE_JUMP_RUN;
                        let at = self.vault.switch_frame;
                        self.play_vault_unit(anim::MIDDLE_JUMP_RUN, Vec3::ONE, at);
                    }
                    let early = !v.last || frame <= 5.0;
                    if early && self.vault.unit != anim::MIDDLE_JUMP_RUN {
                        self.vault.run_on = self.moving(pad) || self.vault.found;
                    }
                    // `0x00BCB0F0` / `0x00BACA50`: the last unit's end →
                    // FreeFall as above, else Landing when the ground is
                    // within 0.36 m or the proxy stands.
                    if self.vault.last && self.player.finished() {
                        self.vault.ended = true;
                        self.vault.collide = true;
                        if free_fall {
                            self.enter(Act::Fall { ninja: run_held }, pad, cam_yaw);
                        } else if ground.is_some_and(|d| d <= JUMP_LAND_PROBE) || self.body.grounded {
                            self.enter(Act::Land, pad, cam_yaw);
                        }
                    }
                }
            }
            Act::Jump | Act::Fall { .. } if (self.act != Act::Jump || self.air.step != 0) && self.blade_allowed_exe(pad, cam_yaw) => {
                // The jump input (`0x00BBF3B0`, actions 4 / 5) past phase 0
                // and the fall input (`0x00BC02D0`, actions 0xB / 0xD):
                // `0x00B89E20` → `0x00B7E090(0)`, no ground test.
                self.enter(Act::Blade, pad, cam_yaw);
            }
            // The aerial attacks (`0x00B86B00(1, 1, 1)`): from the jump past
            // step 2 when not rising and more than 7 frames in the air
            // (`+0x940` / `+0x928`), from the fall any time.
            Act::Jump | Act::Fall { ninja: false }
                if (self.act == (Act::Fall { ninja: false }) || (!self.no_air_attacks && self.air.step >= 3 && !self.air.rising && self.air.air_time > 7.0))
                    && self.air_attack_choice(pad, true, false, true).is_some() =>
            {
                if let Some(a) = self.air_attack_choice(pad, true, false, true) {
                    self.start_air_attack(a, false, pad, cam_yaw);
                }
            }
            Act::AirAttack { action: 0x5E } => self.aerial_5e_tick(pad, cam_yaw),
            Act::AirAttack { action: a } => {
                // The behaviours `0x00B99330` / `0x00B99680` and their inputs
                // `0x00B8D240` / `0x00B8D2F0`.
                let r = self.player_rate();
                let (f0, _) = self.player.flags();
                let frame = self.player.cur.as_ref().map_or(0.0, |t| t.frame);
                if a == 0x5B {
                    let dxz = AIR_LIGHT_DAMP_XZ.powf(r as f64) as f32;
                    let dy = AIR_LIGHT_DAMP_Y.powf(r as f64) as f32;
                    self.air.vel.x *= dxz;
                    self.air.vel.z *= dxz;
                    self.air.vel.y *= dy;
                    if f0 & FLAG0_AIR_SINK != 0 {
                        self.air.vel.y -= AIR_ATTACK_SINK * r;
                    }
                    self.air.lift_step = self.air_attack.lift * r;
                    self.air_attack.lift = self.air_attack.lift * dy - AIR_LIGHT_LIFT_FALL * r;
                } else {
                    if frame < AIR_STRONG_HOLD_FRAMES {
                        self.air.vel.y += AIR_STRONG_HOLD * r;
                    }
                    if f0 & FLAG0_AIR_SINK != 0 {
                        self.air.vel.y -= AIR_ATTACK_SINK;
                    }
                }
                // The turn: homing `0x00B8CED0(4, 0.8, 0.08, 0.08)` for the
                // light, `(4, 1.5, 0.1, 0.3)` for the strong.
                let h = if a == 0x5B { (4.0, 0.8, 0.08, 0.08) } else { (4.0, 1.5, 0.1, 0.3) };
                if a != 0x5D {
                    self.air_attack_turn(pad, target_yaw, h);
                }
                if a == 0x5D {
                    // `0x00B99960`: the dive. Rising (steps 0 / 1) and its
                    // loop (3): horizontal × 0.97, vertical × 0.994; outside
                    // `Flag0` bit 18 the homing's vertical part − 0.1 r;
                    // inside it vertical − 0.005 and the homing
                    // `(4, 1.5, 0.1, 0.3)`; the start's end → the loop
                    // `2421`; the loop's landing → `2422`, its end → idle.
                    let st = self.air_attack.step;
                    // The input `0x00C09520`: in the loop (step 3) with the
                    // proxy more than 60 frames without support, the jump
                    // (action 4) with `+0x2C5C` = 20.
                    if st == 3 && self.proxy_air > LONG_FALL_DIVE_FRAMES {
                        jump_request = Some(Act::Jump);
                        rejump = Some(LONG_FALL_DIVE_FORCE);
                    }
                    if st <= 3 {
                        self.air.vel.x *= 0.97;
                        self.air.vel.z *= 0.97;
                        self.air.vel.y *= 0.994;
                        if f0 & FLAG0_AIR_SINK == 0 || st == 3 {
                            self.homing.y -= 0.1 * r;
                        } else {
                            self.air.vel.y -= 0.005;
                            self.air_attack_turn(pad, target_yaw, (4.0, 1.5, 0.1, 0.3));
                        }
                    }
                    if st <= 1 && self.player.finished() {
                        self.air_attack.step = 3;
                        self.play_id_fade(AIR_DIVE_UNITS[1], 2.0);
                    } else if st == 5 && self.player.finished() {
                        self.enter(Act::Idle, pad, cam_yaw);
                    }
                    if st == 5 {
                        // The landing's input (`0x00C09520`): ground moves
                        // at its move-cancel window.
                        let (f0b, _) = self.player.flags();
                        if let Some(next) = self.ground_moves(pad).filter(|n| !matches!(n, Act::Walk | Act::Run) || f0b & flag0::MOVE_CANCEL != 0) {
                            self.enter(next, pad, cam_yaw);
                        }
                    }
                }
                if a == 0x5B || a == 0x5C {
                    // The inputs `0x00B8D240` / `0x00B8D2F0`, typed: parry, Blade Mode
                    // (`0x00B89F30`), the combo window's `0x00B86B00`, the strong's
                    // bounce on a landed blow (`+0x27C0` → `+0x894` = 0.3). inferred:
                    // phase 1 (step 0 ran when the attack was entered).
                    use super::exe_inputs::ExeInput;
                    let which = if a == 0x5B { ExeInput::AerialLight } else { ExeInput::AerialStrong };
                    self.exe_action_input(which, 1, pad, cam_yaw);
                } else if self.blade_wanted_exe(f0, pad, cam_yaw) {
                    // The inputs `0x00C09520` (0x5D), `0x00C096E0` (0x5E),
                    // `0x00B8D3B0` (0x60): `0x00B89F30` → `0x00B7E090(0)`.
                    self.enter(Act::Blade, pad, cam_yaw);
                }
                if matches!(self.act, Act::AirAttack { action: 0x5B | 0x5C }) && self.player.finished() {
                    // The unit's end: the fall `0xB`.
                    self.enter(Act::Fall { ninja: false }, pad, cam_yaw);
                }
            }
            Act::Jump => {
                // `0x00BBF670`: the take-off ends → the air unit `0x5F` and
                // the rise; then every frame the rise and the steering.
                if self.air.step == 1 && self.player.finished() {
                    self.play_id_fade(if self.air.run { anim::RUN_JUMP_AIR } else { anim::JUMP_AIR }, 2.0);
                    self.air.vel = Vec3::new(0.0, JUMP_RISE, 0.0);
                    if let Some(d) = dir {
                        self.air.vel += d * AIR_SPEED;
                    }
                    self.air.rise_left = JUMP_RISE_FRAMES;
                    self.air.rising = true;
                    self.air.step = 3;
                    self.drawn = false;
                    self.body.grounded = false;
                }
                if self.air.step >= 3 {
                    self.air.air_time += 1.0;
                    if self.jump_force >= 0.0 {
                        // `+0x2C5C` >= 0 (`0x00BBF670`): the rise 0.03 a
                        // frame whatever the button does, `+0x940` clear.
                        self.air.rising = false;
                        self.air.vel.y += JUMP_RISE;
                    } else {
                    // The rise: the button released with fewer than 3 frames
                    // left, or the frames used up, ends it.
                    if !pad.held(action::JUMP) && self.air.rise_left < JUMP_RISE_MIN_LEFT {
                        self.air.rising = false;
                    }
                    if self.air.rise_left <= 0.0 {
                        self.air.rising = false;
                    } else {
                        self.air.rise_left -= 1.0;
                        if self.air.rising && self.air.rise_left < 0.0 {
                            self.air.rising = false;
                            self.air.vel.y += (self.air.rise_left + 1.0) * JUMP_RISE;
                        }
                    }
                    if self.air.rising {
                        self.air.vel.y += JUMP_RISE;
                    }
                    }
                }
                self.action_air_steer(dir, target_yaw, pad.held(action::NINJA_RUN));
                // Step 3 (`0x00BBF670`): the air unit played out → the fall
                // `0xB` (`0xD` out of action 5); a landing this frame wins.
                if self.air.step >= 3 && self.player.finished() {
                    jump_request = Some(Act::Fall { ninja: false });
                }
            }
            Act::Fall { ninja: false } => {
                // `0x00BC03D0` steps 0 / 1: more than 120 frames without
                // support -> the jump (action 4) with `+0x2C5C` = 7 (a forced
                // rise).
                if self.proxy_air > LONG_FALL_FRAMES {
                    jump_request = Some(Act::Jump);
                    rejump = Some(LONG_FALL_FORCE);
                }
                self.action_air_steer(dir, target_yaw, false);
                if self.air.vel.y <= AIR_MAX_DESCENT {
                    self.air.vel.y = AIR_MAX_DESCENT;
                }
            }
            Act::Land => {
                // `0x00BC0630` step 1 / input `0x00C0F180`: jumps, attacks
                // and Blade Mode any time; past the move-cancel window the
                // stick walks (≤ 900) or runs; the run landing `0x66` runs on
                // at its end (`+0x9A4`: the run without its start), stops
                // when the stick drops to 250; else idle at the end. Turning
                // toward the stick outside `Flag0` bit 11.
                let (f0, _) = self.player.flags();
                let len2 = pad.stick_len2();
                if f0 & (1 << 11) == 0 {
                    if let Some(t) = target_yaw {
                        self.yaw = turn_toward(self.yaw, t, TURN_RATE, TURN_MAX, MOVE_TURN_THRESHOLD);
                    }
                }
                // `0x00C0F180`: Blade Mode by `0x00B89F30` (not `0x00B89E20`).
                let blade = self.blade_wanted_exe(f0, pad, cam_yaw);
                match if blade { Some(Act::Blade) } else { self.ground_moves(pad) } {
                    Some(next) if !matches!(next, Act::Walk | Act::Run) => self.enter(next, pad, cam_yaw),
                    Some(next) if f0 & flag0::MOVE_CANCEL != 0 => self.enter(next, pad, cam_yaw),
                    _ if self.air.land_run && len2 <= WALK_KEEP2 => self.enter(Act::Idle, pad, cam_yaw),
                    _ if self.player.finished() => {
                        if self.air.land_run && len2 > WALK_KEEP2 {
                            self.enter(Act::Run, pad, cam_yaw);
                        } else {
                            self.enter(Act::Idle, pad, cam_yaw);
                        }
                    }
                    _ => {}
                }
            }
            Act::Fall { ninja } => {
                if let Some(id) = self.fall_pending {
                    if self.player.finished() {
                        self.fall_pending = None;
                        self.play_id_fade(id, FALL_BLEND);
                    }
                }
                self.steer_air(dir, pad, ninja, &k, target_yaw);
            }
            Act::FreeStrong { second } => self.free_strong_tick(second, pad, cam_yaw, target_yaw),
            Act::Attack { chain, step } => 'attack: {
                let (f0, _) = self.player.flags();
                let (w1, w25) = (f0 & flag0::COMBO != 0, f0 & FLAG_SPECIAL != 0);
                let (x, y) = (self.work.pad.counters.light_press > 0, self.work.pad.counters.strong_press > 0);
                // Homing in the bit-5 window (the behaviours' state 1): toward
                // the target (`0x00B7B270(0.3, .., 8°)`), else the stick
                // (`vtable +0x308(0.3, 0.1°, 16°)`).
                if f0 & FLAG_HOMING != 0 && chain == Chain::Duel {
                    // `0x00B9BFD0` step 1: toward the target (`0x00B7B270(0.05,
                    // 0.01°, 2°)`), else the stick past 300 (`vtable +0x308(0.05,
                    // 0.1°, 2°)`).
                    if let Some(t) = self.target_yaw(f32::MAX) {
                        self.yaw = turn_toward(self.yaw, t, 0.05, 0.034_906_585, 0.000_174_532_92);
                    } else if let Some(t) = target_yaw {
                        self.yaw = turn_toward(self.yaw, t, 0.05, 0.034_906_585, 0.001_745_329_2);
                    }
                } else if f0 & FLAG_HOMING != 0 && chain == Chain::Directional {
                    // `0x00B9A3D0`: `vtable +0x308(0.3, 0.01°, 10°, offset)`
                    // toward the target with the side's offset; in the
                    // follow-up (phase 3) `0x00B7B270(0.3, 0.01°, 10°, 0)`.
                    if let Some(t) = self.target_yaw(f32::MAX) {
                        let offset = if self.dir_follow { 0.0 } else { super::super::combo::DIRECTIONAL_OFFSET[self.dir_side] };
                        let goal = wrap_angle(t + offset);
                        self.yaw = turn_toward(self.yaw, goal, 0.3, 0.174_533, 0.000_174_533);
                    }
                } else if f0 & FLAG_HOMING != 0 {
                    if let Some(t) = self.target_yaw(6.0) {
                        self.yaw = turn_toward(self.yaw, t, 0.3, 0.139_626, 0.0);
                    } else if let Some(t) = target_yaw {
                        self.yaw = turn_toward(self.yaw, t, 0.3, 0.279_253, 0.001_745_33);
                    }
                }
                // `0x61`, `0x69`..`0x6C`, `0x6E`: their own inputs
                // (`controller/action_inputs.rs`).
                if Self::has_action_input(chain, step as u32) {
                    self.action_input_tick(chain, step as u32, pad, cam_yaw);
                    break 'attack;
                }
                let parry = self.work.pad.counters.light_press > 0 && f0 & (flag0::COMBO | flag0::ACTION_CANCEL | flag0::MOVE_CANCEL) != 0 && self.parry_wanted(pad);
                // The inputs of 0x4F / 0x50 / 0x51 / 0x52 (`0x00C088E0`,
                // `0x00C08B10`, `0x00C0FFA0`, `0x00C09080`) and 0x7B
                // (`0x00C0AD40`): no parry (`0x00B8CD60`), then `0x00B89F30`
                // (inferred: phase 1, the attack's step 0 ran when it was
                // entered).
                let blade = !parry && self.blade_wanted_exe(f0, pad, cam_yaw);
                let next = if parry || blade {
                    None
                } else {
                    self.attack_transition(chain, w1, w25, x, y)
                };
                if chain == Chain::Rush {
                    self.rush_tick(pad);
                }
                if parry {
                    // Parry out of an attack (`0x00B8CD60` from the attack steps).
                    self.enter(Act::Guard, pad, cam_yaw);
                } else if blade {
                    self.enter(Act::Blade, pad, cam_yaw);
                } else if let Some(n) = next {
                    self.enter(n, pad, cam_yaw);
                } else if chain == Chain::Link && self.player.finished() {
                    // `0x00B97F00` end: the pending node through `0x4F`
                    // (blend `DAT_0163B71C`, 4 frames).
                    if let Some(n) = self.combo_pending.take() {
                        self.combo_node = Some(n);
                        self.begin_attack(Chain::Light, super::super::combo::NODES[n].map, 4.0, pad, cam_yaw);
                    } else {
                        self.enter(Act::Idle, pad, cam_yaw);
                    }
                } else if chain == Chain::Rush && self.rush.0 < 2 {
                    // The rush runs its own phases (`rush_tick`).
                } else if self.jump_buffer > 0 && f0 & (flag0::ACTION_CANCEL | flag0::MOVE_CANCEL) != 0 {
                    self.enter(Act::Jump, pad, cam_yaw);
                } else if f0 & flag0::MOVE_CANCEL != 0 && moving {
                    let next = self.ground_moves(pad).unwrap_or(Act::Idle);
                    self.enter(next, pad, cam_yaw);
                } else if self.player.finished() {
                    self.enter(Act::Idle, pad, cam_yaw);
                }
            }
            Act::Blade => {
                // The free-run strong's Zangeki jump (`Et000d`, event 8)
                // before the Blade Mode states.
                let ended = self.zangeki_jump.is_some() && self.zangeki_jump_tick(pad, cam_yaw, &mut out);
                if !ended && self.blade.is_some() {
                    self.blade_pre(pad, cam_yaw, &mut out);
                } else if !ended && self.work_dead {
                    // The root is `Dead` (`work_dead.rs`): only action
                    // 0x45's input `0x00B95270` runs.
                    let kind = self.blade_fields.f40c8;
                    self.action_45_input(kind, pad, cam_yaw, &mut out);
                }
            }
            Act::Guard => {
                let (f0, _) = self.player.flags();
                if self.player.finished() {
                    self.enter(Act::Idle, pad, cam_yaw);
                } else if self.guard_frames > GUARD_FRAMES * 0.5 && f0 & (flag0::MOVE_CANCEL | flag0::ACTION_CANCEL) != 0 {
                    if let Some(next) = self.ground_choice(pad) {
                        self.enter(next, pad, cam_yaw);
                    }
                }
            }
            Act::Damage => {
                let (f0, _) = self.player.flags();
                // `0x00B94140` (inputs `0xC9` / `0xCA`): lying (step 1) in the
                // motion's `Flag0` bit-0 window, a run-button (`+0xE48`) or
                // jump (`+0xE18`) press gets up at once (`0xCC`).
                if matches!(self.damage_action, 0xC9 | 0xCA) && self.damage_phase == 1 && f0 & flag0::MOVE_CANCEL != 0 && pad.pressed(action::NINJA_RUN | action::JUMP) {
                    self.start_reaction(0xCC, self.yaw + std::f32::consts::PI);
                }
                // `0xC6`'s input `0x00C0FBA0` (after its phase 0: not on the
                // tick it starts) takes no walk / run or Blade Mode.
                if self.damage_action == 0xC6 {
                    let started = self.damage_phase != 0;
                    self.damage_phase = 1;
                    if started && self.heavy_reaction_input(pad, cam_yaw) {
                        // (taken)
                    } else if self.reaction_tick() {
                        self.enter(Act::Idle, pad, cam_yaw);
                    }
                } else if self.reaction_tick() {
                    self.enter(Act::Idle, pad, cam_yaw);
                } else if matches!(self.damage_action, 0xC5 | 0xCD | 0xCE)
                    && (f0 & (flag0::MOVE_CANCEL | flag0::ACTION_CANCEL) != 0 || self.cancel_frame_reached())
                {
                    // The units' own cancel windows (motion data).
                    if let Some(next) = self.ground_choice(pad) {
                        self.enter(next, pad, cam_yaw);
                    }
                }
            }
            Act::Parry { .. } => {
                let (f0, _) = self.player.flags();
                // The parry behaviour (`0x00B96FA0`): in its bit-11 window
                // the slow `Pl0000_startSlow(45, 1, 0.1)`.
                if matches!(self.act, Act::Parry { .. }) && f0 & GUARD_WINDOW_FLAG0 != 0 {
                    self.slow.start(45.0, 1.0, 0.1, false, 0.1);
                }
                if self.player.finished() {
                    self.enter(Act::Idle, pad, cam_yaw);
                } else if (f0 & (flag0::MOVE_CANCEL | flag0::ACTION_CANCEL) != 0 || self.cancel_frame_reached()) && self.act_time > 0.2 {
                    if let Some(next) = self.ground_choice(pad) {
                        self.enter(next, pad, cam_yaw);
                    }
                }
            }
            Act::Zandatsu => {
                // The motion's camera track (`0x00E22F10(0)`, `crate::motion_cam`):
                // the short state every frame (`0x00BF0530`), the jump in its
                // phases 1 / 3 (`8580` / `8582`; the port's 0 / 2, `0x00BEF4C0`).
                if self.zandatsu_short || matches!(self.datsu_jump.phase, 0 | 2) {
                    self.motion_cam.enable();
                }
                // The crush: hit points and energy back to full. Both
                // states crush in their unit's `Flag0` bit-11 window
                // (`0x00A8C760(0xB)`): the short one's (`0x00BF0530`), the
                // jump's in phase 2 (`8582` frame 40, `0x00BEF4C0`).
                let bit11 = self.player.flags().0 & datsu_jump::DATSU_CRUSH_FLAG0 != 0;
                let crush = bit11 && (self.zandatsu_short || self.datsu_jump.phase == 2);
                if !self.zandatsu_done && crush {
                    self.zandatsu_done = true;
                    out.zandatsu_crush = true;
                    self.hp = MAX_HP;
                    self.life = 1.0;
                    self.energy.refill();
                    out.sounds.push((0.0, "core_se_btl_char_zandatsu".into()));
                    self.datsu_crush_slow(&mut out);
                }
                // Bit 22, the chain window, the slow hold (`controller/datsu_chain.rs`).
                let chained = self.datsu_states_tick(pad, &mut out).inspect(|&at| {
                    // `0x00BE6620` → state 0x32 / 0x33: this one's exit, the next's enter.
                    self.zandatsu_exit(&mut out);
                    self.enter_zandatsu(at, &mut out);
                });
                let ended = chained.is_none() && if self.zandatsu_short { self.player.finished() } else { self.datsu_jump_tick(world) };
                if ended {
                    // Ended on its own: the chain count `+0x370` = 0.
                    self.datsu_chain = 0;
                    self.zandatsu_exit(&mut out);
                    if self.slow.end() {
                        out.sounds.push((0.0, "core_se_btl_slow_out".into()));
                    }
                    out.sounds.push((0.0, "core_se_btl_char_datsu_out".into()));
                    out.sounds.push((0.0, "bgm_Datsu_Exit".into()));
                    // The Datsu states' exits (`0x00BCD390` / `0x00BCD870`)
                    // level Raiden: rotation (0, yaw, 0) (`0x00BBC960`).
                    self.level_rotation();
                    self.enter(Act::Idle, pad, cam_yaw);
                }
            }
            Act::Event | Act::MissileRun => {}
            Act::TowerRun => self.tower_run(pad, world, dt * FRAMES_PER_SECOND),
            Act::TowerBrake => self.tower_brake(pad, world, dt * FRAMES_PER_SECOND),
            Act::TowerJump => self.tower_jump(pad, world, dt * FRAMES_PER_SECOND),
            Act::EventUnit => self.event_unit_frame(pad, cam_yaw),
        }
        // The Zangeki jump asked for by `0x7A`'s input this tick.
        if std::mem::take(&mut self.zangeki_jump_due) {
            self.start_zangeki_jump(&mut out);
        }
        // The vault's Zangeki (event 9) asked for in `0xAB` this tick.
        if std::mem::take(&mut self.zangeki_vault_due) {
            self.start_zangeki_vault(&mut out);
        }
        // The action inputs' Blade Mode (`0x00B89E20` → `0x00B7E090(0)`),
        // asked for this tick: action 0x45 and the work's state 0x44.
        if self.act == Act::Blade && self.blade.is_none() {
            self.blade_mode_in(0, pad, cam_yaw, &mut out);
        }

        // --- Motion step: root motion, sounds ---
        // Raiden's motions run at the player's rate during a slow.
        let rate = match self.act {
            Act::Blade => self.player_rate(),
            Act::Event | Act::MissileRun => self.player_rate() * self.event_rate,
            // The cliff units' playback rate (`0x00A96030`).
            Act::Cliff { .. } => self.cliff.rate,
            // `0x00BA5250`: the tower run's `0x4B2` / `0x4B4` at speed 1.2.
            Act::TowerRun => 1.2,
            // `0x00BC14E0`: the unit at speed 1.5.
            Act::EventUnit => event_unit::SPEED,
            // `0x00B986A0` step 3: `0x00E36720(0, +0x924)`.
            Act::Attack { chain: Chain::Rush, .. } if self.rush.0 == 1 => self.rush_speed,
            // `0x00A96030` on the uneven cliff's jump.
            Act::UnevenCliff if self.leap.unit == UNEVEN_CLIFF_UNITS[1] => self.leap.rate,
            _ => 1.0,
        };
        let frame_before = self.player.frame();
        // *Inferred*: the parkour units' root motion is scaled to land on
        // the analysed spot, so a cross-fade must not eat into it: their
        // root follows the incoming unit alone.
        self.player.blend_root = !matches!(self.act, Act::Vault | Act::Cliff { .. } | Act::HighJump { .. } | Act::MiddleCatLeap | Act::UnevenCliff | Act::CatLeap);
        let root: RootDelta = self.player.step(rate, &mut out.sounds);
        if self.act == Act::Blade {
            self.blade_post(frame_before, &mut out);
        }
        self.foot_effects(pad, frame_before);
        out.sword_active = self.player.sword_active();
        self.yaw = wrap_angle(self.yaw + root.yaw);
        let rot = Quat::from_rotation_y(self.yaw);
        let mut delta = rot * root.translation;
        if self.root_off {
            delta = Vec3::ZERO;
        }
        if self.act == Act::Blade {
            if let Some(b) = self.blade.as_mut() {
                delta += std::mem::take(&mut b.move_delta);
            }
        }

        // --- Physics ---
        // `GlobalStatePl0010` (`0x00BAAAD0` / `0x00BAAF90`): the proxy's gravity is the
        // world's × 5 while the machine runs (the free-run Idle `Act::NinjaStop` too),
        // × 0.75 again on its exit.
        let gravity = if self.act.freerun() || self.act == Act::NinjaStop { physics::FREERUN_GRAVITY } else { physics::GRAVITY };
        let before = self.body.pos;
        match self.act {
            // Placed by the boss module (the partner's locator / the missile).
            Act::Event | Act::MissileRun => {}
            // Moved by its own step (`tower_run`).
            Act::TowerRun | Act::TowerBrake | Act::TowerJump => {}
            // `0x00BC14E0` turns the proxy's gravity off (`vtable +0x314` =
            // `0x00AC0C90`): the unit's root motion only.
            Act::EventUnit => {
                physics::move_free(world, &mut self.body, delta);
                self.body.vel_y = 0.0;
            }
            // The jump Zandatsu places Raiden itself (`datsu_jump.rs`).
            Act::Zandatsu if !self.zandatsu_short => self.datsu_jump_move(delta, world, dt, gravity),
            Act::Damage if matches!(self.damage_action, 0xD1 | 0xD2 | 0xD3) => {
                // The integrator `0x00B7ADE0` (`knock_air`): the rise less 0.01 a
                // frame, the apex hang armed by `0xD1`, the damped fall; descending
                // and standing stops it; the proxy takes the speed plus its own
                // gravity for the frame (as the jump); standing, x / z × 0.7.
                let rate = dt * FRAMES_PER_SECOND;
                self.knock_vel.y = crate::player::knock_air::integrate_vy(self.knock_vel.y, &mut self.knock_hang, rate);
                if self.knock_vel.y < 0.0 && self.body.grounded {
                    self.knock_vel.y = 0.0;
                }
                self.body.vel_y = self.knock_vel.y * FRAMES_PER_SECOND;
                let step = Vec3::new(self.knock_vel.x, 0.0, self.knock_vel.z) * rate;
                physics::move_body(world, &mut self.body, step, dt, gravity);
                if self.body.grounded {
                    self.knock_vel.x *= crate::player::knock_air::GROUND_KEEP;
                    self.knock_vel.z *= crate::player::knock_air::GROUND_KEEP;
                }
            }
            // Held on a boss part by the boss module (`ZangekiOnParts`'s
            // free cut): no physics.
            _ if self.pinned => {
                self.body.vel_y = 0.0;
                self.body.grounded = true;
            }
            Act::HighJump { .. } if !self.vault.collide => {
                // The take-off's root motion and the flight (`vtable +0x70`)
                // through the proxy with its gravity off (`+0x104` = 1: no
                // `g·dt²`, still colliding, `0x008E9360`).
                let step = std::mem::take(&mut self.high.step);
                physics::move_free(world, &mut self.body, delta + rot * step);
                self.body.vel_y = step.y / dt;
                self.body.grounded = false;
                self.high.step = step;
            }
            Act::CatLeap => {
                // The proxy with the flight's displacement and its gravity.
                let step = std::mem::take(&mut self.leap.step);
                if step.y > 0.0 {
                    self.body.grounded = false;
                }
                physics::move_body(world, &mut self.body, delta + rot * step, dt, gravity);
            }
            Act::Vault | Act::Cliff { .. } | Act::DiveRoll | Act::WallPop | Act::WallGrab { .. } | Act::MiddleCatLeap | Act::UnevenCliff if !self.vault.collide => {
                // The motion carries the body over the obstacle through the
                // proxy with its gravity off (`+0x764` `+0x104` = 1, which the
                // update `0x008E9360` reads as "no gravity"; it still
                // collides).
                physics::move_free(world, &mut self.body, delta);
                if self.act == Act::DiveRoll {
                    self.surf.last_vel = delta / dt;
                }
            }
            Act::DiveRoll if self.surf.unit == DIVE_ROLL_UNITS[1] => {
                // The fall: the proxy with the state's horizontal velocity.
                delta.y = 0.0;
                let r = physics::move_body(world, &mut self.body, delta + self.air_vel * dt, dt, gravity);
                if r.wall != Vec3::ZERO {
                    self.air_vel -= r.wall * self.air_vel.dot(r.wall).min(0.0);
                }
            }
            Act::Vault | Act::Cliff { .. } | Act::HighJump { .. } | Act::DiveRoll | Act::Sliding | Act::WallPop | Act::WallGrab { .. } | Act::MiddleCatLeap | Act::UnevenCliff => {
                // The proxy again: the root motion (its lift included) and
                // the proxy's gravity (*inferred*: how the exe's proxy
                // integrates a root motion's vertical part was not traced).
                physics::move_body(world, &mut self.body, delta, dt, gravity);
            }
            Act::Blade if self.blade.as_ref().is_some_and(|b| b.air) => {
                // Aerial Blade Mode: `Pl0000`'s integrator at Raiden's time
                // rate (`+0x910`), the proxy, the landing test (`0x00BBB500`).
                let rate = self.player_rate();
                let v = &mut self.air.vel;
                if v.y > 0.0 {
                    v.y = (v.y - AIR_FALL * rate).max(0.0);
                } else {
                    v.y = (v.y - AIR_FALL * rate) * AIR_DAMP.powf(rate);
                }
                self.body.grounded = false;
                self.body.vel_y = self.air.vel.y / dt;
                let mv = delta + Vec3::new(self.air.vel.x, 0.0, self.air.vel.z) * rate;
                let r = physics::move_body(world, &mut self.body, mv, dt * rate, gravity);
                let landed = self.air.vel.y <= 0.0 && (r.landed || self.body.grounded);
                if let Some(b) = self.blade.as_mut() {
                    b.landed = landed;
                }
                if landed {
                    self.air.vel = Vec3::new(0.0, -0.01, 0.0);
                }
            }
            Act::Jump | Act::Fall { ninja: false } | Act::AirAttack { .. } => {
                // The aerial attacks add the light's lift to the position
                // (`+0x54`) first.
                self.body.pos.y += std::mem::take(&mut self.air.lift_step);
                // The aerial `0x5E` dive's push (`+0xBE0` on the swept
                // position `+0x50`), moved with the proxy.
                delta += std::mem::take(&mut self.air.push_step);
                // `0x00ABB300`: the homing displacement, then × 0.7^r.
                let hr = self.player_rate();
                delta += self.homing * hr;
                self.homing *= 0.7f32.powf(hr);
                // The integrator `0x00B7ADE0` (rising: −0.01 a frame, the
                // apex at 0; falling: −0.01 then × 0.999) and the proxy:
                // its velocity is the work's, plus its own gravity this
                // frame (`0x008E9360`), plus the motion's root displacement.
                let v = &mut self.air.vel;
                if v.y > 0.0 {
                    v.y -= AIR_FALL;
                    if v.y < 0.0 {
                        v.y = 0.0;
                    }
                } else {
                    v.y = (v.y - AIR_FALL) * AIR_DAMP;
                }
                if self.air.step <= 1 && self.act == (Act::Jump) {
                    // The take-off stands.
                    self.air.vel.y = 0.0;
                    delta.y = 0.0;
                    let mv = delta + Vec3::new(self.air.vel.x, 0.0, self.air.vel.z);
                    physics::move_body(world, &mut self.body, mv, dt, gravity);
                } else {
                    if self.air.vel.y > 0.0 {
                        self.body.grounded = false;
                    }
                    self.body.vel_y = self.air.vel.y / dt;
                    let mv = delta + Vec3::new(self.air.vel.x, 0.0, self.air.vel.z);
                    let r = physics::move_body(world, &mut self.body, mv, dt, gravity);
                    if r.wall != Vec3::ZERO {
                        let w = r.wall;
                        self.air.vel -= w * self.air.vel.dot(w).min(0.0);
                    }
                    // The landing test (`0x00B86EA0`, the inputs `0x00BBF3B0`
                    // past step 2 when not rising / `0x00BC02D0`).
                    let can = if self.act == (Act::Jump) { self.air.step > 2 && !self.air.rising } else { true };
                    let dive = self.act == (Act::AirAttack { action: 0x5D });
                    // `+0x8A0` (`0x00B7ADE0` / `0x00B86EA0`): on the ground, not rising.
                    self.air.landed = self.air.vel.y <= 0.0 && (r.landed || self.body.grounded);
                    if self.act == (Act::AirAttack { action: 0x5E }) {
                        // `0x00C096E0` / `0x00B99D60` read the landing
                        // themselves (phase 3 → 4, `vtable +0x324`).
                    } else if dive && self.air_attack.step == 3 && (r.landed || self.body.grounded) {
                        // `0x00C09520` step 3: the landing test → `2422`.
                        self.air.vel = Vec3::ZERO;
                        self.homing = Vec3::ZERO;
                        self.air_attack.step = 5;
                        self.play_id_fade(AIR_DIVE_UNITS[2], 2.0);
                    } else if !dive && can && self.air.vel.y <= 0.0 && (r.landed || self.body.grounded) {
                        self.air.land_speed = self.air.vel.y;
                        self.air.vel = Vec3::new(0.0, -0.01, 0.0);
                        jump_request = Some(Act::Land);
                    }
                }
                if self.body.grounded {
                    self.air.vel.x *= GROUND_FRICTION;
                    self.air.vel.z *= GROUND_FRICTION;
                }
            }
            Act::Fall { .. } => {
                delta.y = 0.0;
                let air = Vec3::new(delta.x, 0.0, delta.z) + self.air_vel * dt;
                let r = physics::move_body(world, &mut self.body, air, dt, gravity);
                if r.wall != Vec3::ZERO {
                    self.air_vel -= r.wall * self.air_vel.dot(r.wall).min(0.0);
                }
                if r.landed || self.body.grounded {
                    self.enter(Act::Land, pad, cam_yaw);
                }
            }
            _ => {
                delta.y = 0.0;
                physics::move_body(world, &mut self.body, delta, dt, gravity);
                if self.body.grounded {
                    self.air.off_ground = 0.0;
                } else {
                    self.air.off_ground += 1.0;
                }
                if !self.body.grounded && self.act != Act::Damage {
                    if self.act.freerun() {
                        // The free-run states (`0x00BCC... ground checks`):
                        // FreeFall when the ground is far enough.
                        let near = physics::ground_distance(world, self.body.pos, k.need_height_free_fall).is_some();
                        if !near {
                            self.enter(Act::Fall { ninja: true }, pad, cam_yaw);
                        }
                    } else if self.air.off_ground > OFF_GROUND_FALL_FRAMES {
                        // The actions' input handlers: the fall action `0xB`
                        // after 20 frames off the ground.
                        self.air.vel.y = self.body.vel_y * dt;
                        self.enter(Act::Fall { ninja: false }, pad, cam_yaw);
                    }
                }
            }
        }
        // The short Zandatsu's walk onto the gut (`controller/datsu_short.rs`).
        if self.act == Act::Zandatsu && self.zandatsu_short {
            self.datsu_short_walk(world);
        }
        if let (Some(next), Act::Jump | Act::Fall { ninja: false } | Act::AirAttack { .. }) = (jump_request, self.act) {
            self.enter(next, pad, cam_yaw);
            if let (Some(force), Act::Jump) = (rejump, self.act) {
                self.jump_force = force;
            }
        }
        self.proxy_air = if self.body.grounded { 0.0 } else { self.proxy_air + dt * FRAMES_PER_SECOND };
        let moved = self.body.pos - before;
        self.ground_vel = Vec3::new(moved.x, 0.0, moved.z) / dt;
        // `Pl0000_updateSlow` (`0x00BC27A0`), after the states (which re-arm
        // the slow before it runs out).
        match self.slow.tick(1.0) {
            Some(true) => out.sounds.push((1.0, "core_se_btl_slow_in".into())),
            Some(false) => out.sounds.push((1.0, "core_se_btl_slow_out".into())),
            None => {}
        }
        // The action input's `vtable +0x3F0` (AR allowed next frame).
        self.ar_allow();
        out.fx = std::mem::take(&mut self.fx);
        out.fx_stops = std::mem::take(&mut self.fx_stops);
        out.camera_reset |= std::mem::take(&mut self.camera_reset_due);
        if std::mem::take(&mut self.qte_out_cue) {
            out.sounds.push((0.0, "core_se_btl_qte_out".into()));
        }
        out
    }
}
