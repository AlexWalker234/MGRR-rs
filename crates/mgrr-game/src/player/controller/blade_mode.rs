use super::*;

/// Original: 0x00BF1210 (the pad vibration of the Zangeki enter: left,
/// right, frames).
pub const ZANGEKI_ENTER_RUMBLE: (f32, f32, u32) = (1.0, 0.8, 8);

impl Controller {
    /// Forces Blade Mode (the scripted free cut of a boss finish).
    pub fn force_blade(&mut self) {
        if self.act != Act::Blade {
            self.set(Act::Blade);
            self.blade = None;
        }
    }

    /// The work state 0x44's enter (`ZangekiStatePl0010` enter `0x00BF1210`
    /// and the child it picks): the slow mode, the ready motion, Raiden
    /// turned to the view. Run by `0x00B7E090` (`blade_mode_in`) through
    /// its `enter_work_state(0x44)`, or by the action-0x46 entries (event
    /// QTEs, the Zangeki jump / vault), which set the action themselves.
    pub(super) fn zangeki_enter(&mut self, cam_yaw: f32, out: &mut TickOut) {
        self.blade = Some(Blade::enter(&self.slow, &self.energy));
        // `0x00BF1210`'s child: no lock-on target and no flag-0x10 part in
        // the port's query (R-00 registers none), so Intercept stays out.
        if let Some(b) = self.blade.as_mut() {
            if b.pick_child(0, false) == 0x3E {
                if let blade::Child::Intercept { s } = &mut b.child {
                    // `+0x4C4` (the SP BGM) has no port home: a local.
                    let mut bgm_4c4 = 0;
                    let _ = crate::player::zangeki_writers::intercept_init(&mut self.zctx, s, &mut bgm_4c4);
                }
            }
        }
        // `ZangekiReady`'s enter (`0x00BE4C10`): context `+0x2F8` / `+0x300`.
        self.zctx.ready_enter();
        // Context `+0x528`: Blade Mode entered with a slow mode (`0x00BE5120`).
        self.zctx.f528[0] = self.blade.as_ref().is_some_and(|b| b.mode != blade::SlowMode::Off) as u32;
        info!("Blade Mode entered: {:?} (slow {:.0} frames left)", self.blade.as_ref().map(|b| b.mode), self.slow.timer);
        // `Zangeki` root enter (`0x00BE5120`, first entry): with a slow mode
        // (`+0x528`) `Et0006` takes mode 0 (core EST `0xF0`); Raiden's velocity
        // is cleared. Its context fields have no Rust home yet (local), and the
        // stick only feeds a flag the exe overwrites with 1, so it is passed as 0.
        let slow = self.blade.as_ref().is_some_and(|b| b.mode != blade::SlowMode::Off);
        // `0x00BF1210`: `+0x308..+0x314` = 0.
        crate::player::zangeki_ctx_fields::zangeki_enter_counters(&mut self.zctx);
        let mut node_f48 = 0.0;
        let root = crate::player::zangeki_root::zangeki_root_enter(true, (0.0, 0.0), slow, true, &mut node_f48, &mut self.zctx.root);
        if root.camera_mode0 {
            self.et0006.set_mode(0);
        }
        if root.clear_velocity {
            self.air.vel = Vec3::ZERO;
        }
        // `ZangekiChance` enter (`0x00BCD270`): the Blade Mode slow at once
        // (ease 0.1), its timer kept as the one to hold (`0x00BBC2A0`).
        if let Some(b) = self.blade.as_mut() {
            if matches!(b.child, blade::Child::Chance { .. }) {
                b.arm_slow(&self.blade_params, &mut self.slow, 0.1);
                b.child = blade::Child::Chance { held: self.slow.timer };
            }
        }
        self.drawn = true;
        self.work.pad.counters.light_press = 0;
        self.work.pad.counters.strong_press = 0;
        // DEVIATION (inferred): Raiden faces the camera's view so the aim
        // camera sits behind him, or the auto-target when one is within
        // reach (subsystem 13; the exe's aim at a target was not traced).
        self.yaw = self.target_yaw(BLADE_TARGET_RANGE).unwrap_or(cam_yaw);
        if let Some(b) = self.blade.as_mut() {
            b.aim_yaw = self.yaw;
        }
        // `0x00BE4C10` → `0x00BD6530`: the ready unit 0xED, or 0x141 off the
        // ground (`0x00BBC850`; the context's `+0xE4` is set only by events
        // none of R-00's reach), blend 0.1 s (0 under event kind 8 unless
        // `+0x330` is 3 / 4 / 0x13). The second argument (`0x00BBC780`:
        // kind 8 / 0x12) has no slot in the port's motion play.
        {
            let (event, on_parts, chance) = self.blade.as_ref().map_or((None, false, false), |b| (b.event, b.on_parts, matches!(b.child, blade::Child::Chance { .. })));
            let kind = crate::player::blade_states::kind_40c8(event.is_some(), on_parts, chance);
            let air = crate::player::zangeki_bbc::air_stance(kind, self.zangeki_jump.is_some(), self.body.grounded, event == Some(0x16));
            let (unit, blend) = crate::player::zangeki_event_rows::idle_unit(0, air, kind, self.zctx.f330);
            self.play_id_fade(unit, blend * 60.0);
        }
        // `0x00BE4C10`: the held `Et0006` (Raiden's `+0x4BC`) `+0x8D0` = 0.
        self.et0006.on = false;
        // `ZangekiReady` enter (`0x00BB8000`): off the ground the context's
        // `+0x188` = 1, its resume slot `+0x3EC` = the fall `0xB` (taken by
        // the leave `0x00B8A040`) and the vertical velocity `+0x894` = 0.
        if !self.body.grounded {
            if let Some(b) = self.blade.as_mut() {
                b.air = true;
            }
            self.zctx.block.w062 = 1;
            self.zctx.block.w0fb = super::blade_in_out::ACTION_FALL;
            self.air.vel.y = 0.0;
            self.air.step = 3;
            self.air.rising = false;
        }
        // `0x00BF1210` (Zangeki enter): pad 0 vibrates, left motor 1.0, right
        // 0.8 (`DAT_0163BAD8`), 8 frames (`0x00DDA360`), then the enter sound.
        self.rumble = Some(ZANGEKI_ENTER_RUMBLE);
        out.sounds.push((0.0, "core_se_btl_zangeki_in".into()));
        // `ZangekiChance` init (`0x00BCD120`): with the context's `+0x52C` /
        // `+0x530` the SP enter BGM (kind 1), else the plain one (kind 0),
        // each only when another kind plays (the previous one's exit BGM
        // first, `0x00B92D70`). `ZangekiNormal`'s init (`0x00BB7550`) plays
        // none: `bgm_Zangeki_Enter` is only named by Chance, the type 8 set-up
        // `0x00BCF000` and the kind switch `0x00BBC1E0`, which has no caller.
        let chance = self.blade.as_ref().is_some_and(|b| matches!(b.child, blade::Child::Chance { .. }));
        let special = chance && (self.zctx.f528[1] != 0 || self.zctx.f528[2] != 0);
        let mut kind = self.bgm_kind as i32;
        let bgm = chance.then(|| crate::player::zangeki_event_rows::chance_init(special, &mut kind).bgm).flatten();
        if let Some(name) = bgm {
            out.sounds.extend(self.bgm_exit());
            self.bgm_kind = kind as u8;
            out.sounds.push((0.0, name.into()));
        }
        debug!("blade mode: {:?}", self.blade.as_ref().map(|b| b.mode));
    }

    /// The exit BGM by the kind played (`0x00B92D70`): 0 `bgm_Zangeki_Exit`,
    /// 1 `_SP_Exit`, 2 `_SP_Ray1_Exit`, 3 `_SP_Ray2_Exit`, 4 `bgm_Datsu_Exit`;
    /// then the kind is 5 (none).
    /// Original: 0x00B92D70 (Zangeki exit BGM by `+0x4C4`)
    pub(super) fn bgm_exit(&mut self) -> Option<(f32, String)> {
        let name = match self.bgm_kind {
            0 => "bgm_Zangeki_Exit",
            1 => "bgm_Zangeki_SP_Exit",
            2 => "bgm_Zangeki_SP_Ray1_Exit",
            3 => "bgm_Zangeki_SP_Ray2_Exit",
            4 => "bgm_Datsu_Exit",
            _ => return None,
        };
        self.bgm_kind = 5;
        Some((0.0, name.into()))
    }

    /// The work state 0x44's exit (`0x00BD2F70`), run by the machine reset
    /// `0x00D82DE0` → `0x00D82D10` (every root node's exit, slot 8) that the
    /// leaves `0x00B8A040` / `0x00B8A140` make: the slow stops at once; the
    /// slash effect (EST `0x5F`) fades out over 10 frames
    /// (`0x00A8C9B0(0, 0x5F, 10, 0)`). The action Raiden resumes is the
    /// leave's (`blade_mode_out`), not the exit's.
    /// Original: 0x00BD2F70 (Zangeki exit)
    pub(super) fn zangeki_exit(&mut self, out: &mut TickOut) {
        self.fx_stops.push(FxStop { est: 0x5F, fade: 10.0, delay: 0.0, ctl: None });
        if self.slow.end() {
            out.sounds.push((0.0, "core_se_btl_slow_out".into()));
        }
        // The event QTE's exit (`0x00BCE980`): its flag block, `+0x330` =
        // 0x26, `+0x500` = 0.
        if self.blade.as_ref().is_some_and(|b| b.event.is_some()) {
            crate::player::event_qte_state::event_exit(&mut self.zctx);
        }
        // `ZangekiChance`'s exit (`0x00BCD2C0`): entered in the air
        // (`+0x188`), Raiden's velocity is cleared (the slow timer and the
        // kind are reset by the slow's end and the exit above).
        if self.blade.as_ref().is_some_and(|b| matches!(b.child, blade::Child::Chance { .. }) && crate::player::event_qte_state::chance_exit(b.air).clear_velocity) {
            self.air.vel = Vec3::ZERO;
        }
        // `ZangekiIntercept`'s exit (`0x00BB6B30`): kind 0, slow timer 0,
        // `+0x2FC` = 0.
        if let Some(blade::Child::Intercept { s }) = self.blade.as_ref().map(|b| b.child) {
            let mut kind = 0;
            let _ = crate::player::zangeki_writers::intercept_exit(&mut self.zctx, &s, &mut kind, &mut self.slow);
        }
        self.blade = None;
        // `0x00BD2F70`: the context's lists and fields, Raiden's fields.
        self.zctx.exit();
        self.zexit.exit();
        // `0x00BD2F70`: the left-hand IK out at once (`0x00E25500(0)`).
        self.hand_ik.fader.fade_out(0.0);
        // Left from `ZangekiHold`: its exit's fade (`0x00BB5E40`).
        self.player.fade_angle_pose(blade::HOLD_EXIT_FADE);
        self.player.rings.clear();
        self.player.slash = None;
        out.sounds.push((0.0, "core_se_btl_zangeki_out".into()));
        out.sounds.extend(self.bgm_exit());
    }

    /// Starts a slash along a screen line (the enter of `ZangekiYoko`
    /// `0x00BE5C40`, `ZangekiTate` `0x00BE5280`, `ZangekiCut` `0x00BE1500`):
    /// the motion of the line's direction (`0x00BD3AF0`), the held angle
    /// from the line (`+0x3F8` = the line's angle − 90°), the gates reset
    /// (`+0x3C` / `+0x8C` / `+0x90`).
    /// Original: 0x00BE5C40, 0x00BE5280, 0x00BE1500 (slash enters)
    pub(super) fn start_slash_line(&mut self, kind: SlashKind, line: (Vec2, Vec2)) {
        // `ZangekiCut` takes its line from the head of context `+0x178`
        // (an empty list leaves for `ZangekiIdle`, 0x3D at 100).
        // *inferred*: the requesters push it through `0x00BB98C0` (from
        // `0x00BBAD20` / `0x00BBB5E0` / `0x00BBBC20`); the port's request
        // carries the line, pushed here. The list is the enter's
        // `StaticArray<cVec4, 5>` (`0x00BF1210`): a full list drops its oldest.
        let line = if kind == SlashKind::Cut {
            crate::player::zangeki_helpers::ring_push_capped(&mut self.zctx.cut_lines, crate::player::blade_states::CUT_LINES_CAP, line);
            match self.zctx.cut_line() {
                Some(l) => l,
                None => return,
            }
        } else {
            line
        };
        let Some(b) = self.blade.as_mut() else { return };
        b.exec = Default::default();
        // `0x00BD3AF0`: the left-hand IK fades out over 1/30.
        self.hand_ik.fader.fade_out(crate::player::hand_ik::SLASH_FADE);
        b.phase = Phase::Slash { kind, line, cut_done: false };
        b.hit_wait = 0.0;
        b.hit_gate = true;
        b.next = None;
        b.first_hit = false;
        b.buf_light = false;
        b.buf_strong = false;
        b.angle = (blade::line_angle(line.0, line.1).to_degrees() - 90.0).rem_euclid(360.0);
        // `0x00BD3AF0`'s ground flag (`local_28` of the slash enters, e.g.
        // `0x00BE5C40`): ground with the context's `+0xE4` (set only by the
        // event enters of events 6 / 12 / 18 / 29 in `0x00BCDBC0`, none in
        // R-00), else unless `0x00BBC850`: Raiden's kind `+0x40C8` 9 / 0xC /
        // 0xD / 0xF, a live handle `+0x404`, not standing (`0x00BBB570`,
        // `vtable +0x320(1/60)`) or the context's `+0xE0` (of R-00's events
        // only 0x16 sets it). The `+0x188` test after it is moot (standing
        // holds there).
        // *inferred*: the `+0x404` handle is taken as the Zangeki jump's
        // target `Et000d` (its writer was not traced).
        let e0 = b.event == Some(0x16);
        // `ZangekiOnParts` keeps Raiden's kind `+0x40C8` at 0xF (its enter
        // `0x00BB75F0` and phase executes in `0x00BFFF20`), one of
        // `0x00BBC850`'s kinds: the part's Blade Mode slashes use the air set.
        let air = e0 || b.on_parts || self.zangeki_jump.is_some() || !self.body.grounded;
        // `+0x2C04` = 10: the deflect window (`cut_deflect`).
        self.arm_cut_deflect();
        // The set-up `0x00BB9F50` (called by every slash enter after the
        // motion) leaves the clipped line's middle / 900 in
        // `DAT_01D618B4` / `B8` for `Et0006`'s refresh.
        self.et0006.slash_offset = blade::setup_offset(line.0, line.1);
        // The shared tail (`+0x5C4`, the Intercept query `0x00C58E90`, the
        // cut sound `0x00B92F30(0)`, Cut's list head dropped `0x00BB9840`,
        // `+0x2F8`, the four listener slots; the deflect window above).
        // The event kind `+0x330` is the event QTE's enter's
        // (`event_qte_state::event_enter`).
        self.zctx.slash_enter(kind);
        // `0x00BB9F50`'s globals: the power is Raiden's vtable `+0x270`
        // (`+0x392C`, set to 3 by the set-up itself); the screen ray within
        // 200 of the centre (`0x00B83FB0`) that shifts the plane's origin is
        // in `blade::plane_frame`.
        let (pitch, kind_40c8) = self.blade.as_ref().map_or((0.0, 0), |b| (b.pitch, crate::player::blade_states::kind_40c8(b.event.is_some(), b.on_parts, matches!(b.child, blade::Child::Chance { .. }))));
        let power = crate::player::blade_states::cut_power(crate::player::blade_states::SETUP_CUT_MODE, kind_40c8, self.zctx.f528[0] != 0, self.zctx.f330);
        let frame = blade::plane_frame(self.body.pos, self.yaw, line.0, line.1, pitch);
        crate::player::blade_states::fill_cut_globals(&mut self.zctx.cut_globals, frame, blade::line_angle(line.0, line.1), power);
        // `0x00B93000`: the cutter's cut request (before the enter's cut
        // unit; the port's `slash_enter` above set the unit first: both
        // write the cutter alone, the unit's placement is redone here).
        crate::player::blade_states::cut_request(&mut self.zctx, frame, blade::line_angle(line.0, line.1), power, self.et0006.slash_offset);
        let unit = self.zctx.cutter.action;
        self.zctx.cutter.place_and_play(unit);
        let m = blade::slash_motion(line.0, line.1, !air);
        self.play_id(m.lead(), 2.0);
        let mut tracks = Vec::new();
        let mut weights = Vec::new();
        for &(id, w) in &m.units {
            if let Some(t) = self.unit_track(id) {
                tracks.push(t);
                weights.push(w);
            }
        }
        if !tracks.is_empty() {
            self.player.slash = Some(crate::player::motion::SlashBlend { tracks, weights, lead_weight: m.sector.map(|_| m.sector_weight) });
        }
    }

    /// `ZangekiIdle` enter (`0x00BE3E60`): the stance loop `8009`, the cut
    /// counters `+0x564` / `+0x570` cleared.
    /// Original: 0x00BE3E60 (ZangekiIdle enter)
    pub(super) fn blade_idle(&mut self) {
        let Some(b) = self.blade.as_mut() else { return };
        // `0x00BE3E60`: the state's `+0x2C` is the previous state (Hold 0x36).
        let from_hold = b.phase == Phase::Hold;
        b.phase = Phase::Idle;
        b.stroke_cuts = 0;
        b.cut_count = 0;
        let (event, on_parts, chance, ctx_188) = (b.event, b.on_parts, matches!(b.child, blade::Child::Chance { .. }), b.air);
        // `0x00BE3E60`: Raiden's `+0x40BC` = 1.
        self.zexit.f40bc = 1;
        // `0x00BD6370` with `0x00BBC850`: the Zangeki jump's event (kind 8
        // with `Et000d` the `+0x404` target, *inferred* as in the slash
        // enters) and the context's `+0xE0` (event 0x16) count as the air;
        // `+0xE4` is set by no event R-00 reaches (0).
        let kind = crate::player::blade_states::kind_40c8(event.is_some(), on_parts, chance);
        let standing = self.body.grounded;
        let air = crate::player::zangeki_bbc::air_stance(kind, self.zangeki_jump.is_some(), standing, event == Some(0x16));
        let u = crate::player::zangeki_event_rows::stance_unit(0, air, standing, ctx_188, kind, self.zctx.f330, if from_hold { 0x36 } else { 0 });
        // The `+0x330` = 1 speed (0.01) and the sound node's speed reset
        // (`0x00E36AC0(0, 1)`) belong to an event R-00 does not reach.
        if let Some(blend) = u.blend {
            self.play_id_fade(u.unit, blend * 60.0);
        }
    }

    /// Blade Mode before the motion step (`ZangekiStatePl0010` `0x00BD2570`
    /// and its child of the moment): drain, exit, and the child's state
    /// requests. Requests carry a priority (`0x00D82510`: a request
    /// replaces the pending one when its priority is not lower), applied at
    /// the end of the frame.
    /// Original: 0x00BD2570 (Zangeki execute), 0x00BE4D00 (Ready), 0x00BE3F10
    /// (Idle), 0x00BE2560 (Hold), 0x00BE6000 (Yoko), 0x00BE5640 (Tate),
    /// 0x00BE18E0 (Cut); slot 5: 0x00BB8110, 0x00BB85C0, 0x00BB8850,
    /// 0x00BB2B40; Ready exit 0x00BD2460.
    pub(super) fn blade_pre(&mut self, pad: &PadState, cam_yaw: f32, out: &mut TickOut) {
        let Some(b) = self.blade.as_mut() else { return };
        b.ticks += 1;
        // `0x00BD2570` (the root's execute): the context's counters
        // (`+0x5CC`, `+0x5D8`).
        crate::player::zangeki_tick::ctx_tick(&mut self.zctx);
        // The same execute's `+0x3F4`, `+0x30C` / `+0x314`, `+0x504` /
        // `+0x508` and Raiden's `+0x40C4` (world delta `0x00A93060`;
        // *inferred*: Raiden's group runs at the player rate).
        crate::player::zangeki_ctx_fields::root_counters(&mut self.zctx);
        // The same execute's lock-on part: the lock-on target within 45° of
        // Raiden's facing goes to the target manager's slot B (state
        // `+0x30` = 1). The root state's `+0x34` (the clear of slots A / B /
        // C) has no writer in the exe (batch 15: not in the ctor `0x00B838B0`
        // or any of the root's slots, nodes have no parent link, and the
        // `+0x34` store sweep of 0x00B70000..0x00C20000 hits only other
        // objects), so it stays 0. The calls
        // go to `Combat::target_mgr` in the battle pass (`combat.rs`).
        let rel = self.combat.lock.map(|p| (p.x - self.body.pos.x, p.z - self.body.pos.z));
        let lk = crate::player::zangeki_ctx_fields::root_lock(rel, self.yaw, false);
        if lk.set_b {
            self.zctx.lock_30 = true;
            self.zctx.lock_b = self.combat.lock;
        }
        if lk.clear {
            self.zctx.lock_b = None;
        }
        if lk.set_b || lk.clear {
            self.zctx.tm_root = Some((lk, self.combat.lock_entity));
        }
        let world_dt = self.slow.player_rate() * self.speed.factor() / 60.0;
        crate::player::zangeki_ctx_fields::raiden_40c4_tick(&mut self.zctx.raiden_40c4, world_dt);
        // `0x00BF24F0`: the energy drains every frame (not in the prologue),
        // `+0x338C` × `0x00BC4C20` (0.24 while cell 0 is not full on
        // Normal; `player::energy`).
        self.energy_clock.blade_drain(&mut self.energy, &self.energy_params);
        // `ZangekiChance` (`0x00BF89B0`): left, forced, whatever runs, when
        // the energy is gone (not in the prologue: `0x00BDA020` = 0) or the
        // slow's timer `+0x341C` is out; else the timer is held at its start
        // value (`0x00BBC310`).
        // `ZangekiIntercept`'s execute (`0x00BFF980`): with no target (the
        // port has none) its timer runs on Raiden's frame time `+0x910`
        // (*inferred*: the player rate) and clears `+0x2FC` once out.
        if let blade::Child::Intercept { s } = &mut b.child {
            crate::player::zangeki_writers::intercept_no_target(&mut self.zctx, s, false, self.slow.player_rate() * self.speed.factor());
        }
        // `DeadStatePl0010` as the root's child (`0x00B90EA0`): the hold.
        if b.child == blade::Child::Dead {
            super::work_dead::dead_execute(&mut self.zctx);
        }
        if let (blade::Child::Chance { held }, None) = (b.child, b.event) {
            let empty = !self.energy.prologue && self.energy.total() <= 0.0;
            if empty || self.slow.timer <= 0.0 {
                // `0x00B92BE0(ctx, this, 100, 1)`: the Chance node becomes
                // the work's `Dead` (0xB) under the root; its hold `+0x2F0`
                // makes action 0x45's input leave on the next frame
                // (`work_dead.rs`).
                self.zangeki_child_to_dead();
                return;
            }
            if held > 0.0 {
                self.slow.timer = held;
            }
        }
        // The event QTE's execute (`0x00C05F10`): the prelude (Raiden's
        // `+0x3E24..+0x3E5C`; `+0x500` from the target's `+0x878`, which the
        // port's event targets `Et000d` do not have: false), then the
        // handler's shared flags; event 0x14 (`0x00BFCA80`) holds `+0x500`
        // while `+0x334` is set. The end paths run in `end_event_blade`.
        if b.event.is_some() {
            use crate::player::event_qte_state as eqs;
            eqs::exec_prelude(&mut self.zctx, &mut self.zexit, false);
            if self.zctx.f330 == 0x14 {
                if let Some(burst) = eqs::bfca80_frame(&mut self.zctx, false) {
                    debug!("event 0x14 burst {burst:?} (0x00B85350 not wired)");
                }
            } else {
                eqs::exec_flags(&mut self.zctx, false);
            }
        }
        // `0x00BD2570`: no life left (`+0x870` < 1) ends Blade Mode, forced,
        // except in an event QTE.
        // `0x00B92BE0(ctx, root, 100, 1)`: the root becomes the work's
        // `Dead` (0xB); action 0x45's input then leaves to idle
        // (`work_dead.rs`).
        if self.life <= 0.0 && b.event.is_none() {
            self.zangeki_root_to_dead(out);
            return;
        }
        // Action 0x45's input (`0x00B95270`): `+0x26D8` = 1 and the leave
        // check `0x00B89F80`; when it fires `+0x3188` = 180, vtable `+0x388(0)`
        // and `0x00B8A040(0, 0, 0)`. An event QTE / the Zangeki jump / vault
        // run under action 0x46 (`0x00B89C20`), whose input is not this one:
        // they are ended by their events (`end_event_blade`).
        if b.event.is_none() {
            let kind = crate::player::blade_states::kind_40c8(false, b.on_parts, matches!(b.child, blade::Child::Chance { .. }));
            if self.action_45_input(kind, pad, cam_yaw, out) {
                return;
            }
        }
        // Zandatsu (`ZangekiDatsu*`, B / F): an exposed spine in reach.
        if pad.pressed(action::INTERACT) {
            out.zandatsu = true;
            if let Some(at) = self.combat.zandatsu {
                // In the Zangeki jump: its execute's placement first.
                self.zangeki_jump_zandatsu_place();
                self.enter_zandatsu(at, out);
                return;
            }
        }
        let frame = self.player.frame();
        let (f0, _) = self.player.flags();
        let finished = self.player.finished();
        let step = self.player_rate();
        let light = pad.pressed(action::LIGHT_ATTACK);
        let strong = pad.pressed(action::STRONG_ATTACK);
        let stick = blade::cut_stick(pad.right);
        let stick_out = stick.x.abs() + stick.y.abs() > blade::HOLD_STICK;
        let Some(b) = self.blade.as_mut() else { return };
        // `ZangekiNormal` (`0x00BF1190` → `0x00BD5F40`): the aim, and
        // Raiden facing it (`0x00BD2570`).
        // RAY's left-arm event (`0x00BFDBD0`) and the vault's (event 9,
        // `0x00BFA4F0`): not `ZangekiNormal`; the aim pitch 0
        // (`0x00B8BB40(0)`) and their own aim / placement (`0x00BCF3E0`,
        // `event_arm` / `zangeki_vault`).
        let event_arm = b.event.is_some() && self.event_aim.is_some();
        let vault = b.event == Some(super::zangeki_vault::EVENT) && self.zangeki_jump.is_some();
        if event_arm || vault {
            b.pitch = 0.0;
        } else if !pad.held(crate::input::pad::L3) {
            b.aim(pad.left);
        }
        let aim_yaw = b.aim_yaw;
        let face_kind = crate::player::blade_states::kind_40c8(b.event.is_some(), b.on_parts, matches!(b.child, blade::Child::Chance { .. }));
        // `0x00BD2570` (gate `0x00BBC8F0`: 1 outside the event Blade Mode):
        // the spine controllers follow the aim pitch.
        let lean_dt = self.slow.player_rate() * self.speed.factor();
        b.spine.update(b.pitch, lean_dt);
        let (pitch, angle, slow_mode, last_stroke) = (b.pitch, b.angle, b.mode != blade::SlowMode::Off, b.last_stroke);
        if event_arm {
            self.event_arm_frame(pad.left);
        } else if vault {
            self.zangeki_vault_aim(pad.left);
        } else if crate::player::zangeki_ctx_fields::faces_aim(self.zctx.f2f4, face_kind) {
            // `0x00BD2570`: the aim yaw `+0x378` unless a Zandatsu started
            // or Raiden's kind is one of `FACE_KEEP_KINDS`.
            self.yaw = aim_yaw;
        }
        // `0x00BBB050` (`ZangekiNormal` `0x00BF1190` / `ZangekiChance`
        // `0x00BF89B0` / the event executes via `0x00BD7600`, unless context
        // `+0x2F4`): `Et0006` follows Raiden this frame. After a stroke
        // (context `+0x568`) its offset is the last slash set-up's
        // `DAT_01D618B4` / `B8` (`0x00BB9F50`, `blade::setup_offset`).
        let root = Mat4::from_rotation_translation(self.body_rotation(), self.body.pos);
        let stroke = last_stroke.then_some(self.et0006.slash_offset);
        if crate::player::zangeki_event_rows::places_et0006(self.zctx.f2f4 as i32) {
            self.et0006.refresh(root, pitch, angle, slow_mode, stroke);
        }
        let Some(b) = self.blade.as_mut() else { return };
        // The pending request: (priority, what).
        #[derive(Clone, Copy)]
        enum Req {
            Idle,
            Hold,
            Move,
            Forbid,
            /// `ZangekiLanding` (0x3F).
            Landing,
            Cut((Vec2, Vec2)),
            /// The stance's button cut along the held angle (`0x00BBAD20`),
            /// its line taken when asked.
            CutHeld((Vec2, Vec2)),
            Yoko,
            Tate,
        }
        let mut req: Option<(u32, Req)> = None;
        let mut hold_pose: Option<(f32, f32)> = None;
        let mut move_pose: Option<(Vec<f32>, Vec<f32>, f32)> = None;
        // `0x00BD6CA0`: Idle (25) / Hold (50) enter the move with L3 held,
        // the aim stick's |x + y| above 100 and no lock-on target.
        // Its other test: standing (`0x00BBB570`) or not entered in the air
        // (the context's `+0x188`).
        // Not for Raiden's kinds 8 / 9 / 0xF (event QTE, on parts).
        let kind_40c8 = crate::player::blade_states::kind_40c8(b.event.is_some(), b.on_parts, matches!(b.child, blade::Child::Chance { .. }));
        let move_ok = !matches!(kind_40c8, 8 | 9 | 0xF) && pad.held(crate::input::pad::L3) && !self.combat.locked && (pad.left.x + pad.left.y).abs() > blade::moving::STICK_MIN && (b.landed || !b.air);
        let mut ask = |p: u32, r: Req| {
            if req.is_none_or(|(q, _)| p >= q) {
                req = Some((p, r));
            }
        };
        // Idle / Hold / Cut / Tate / Yoko (`0x00BE3F10`, `0x00BE2560`,
        // `0x00BE18E0`, `0x00BE5640`, `0x00BE6000`): the forbid request
        // `+0x56C` → `ZangekiForbid` at priority 100.
        if b.forbid && matches!(b.phase, Phase::Idle | Phase::Hold | Phase::Slash { .. }) {
            ask(100, Req::Forbid);
        }
        // `0x00BBB430` (Ready / Idle / Hold / Cut / Tate / Yoko, priority
        // 100): entered in the air and touched down (`+0x3C4`), the context's
        // `+0x2F4` / `+0x2F8` / `+0x300` clear, `+0x5D8` ≤ 0 and Raiden's kind
        // not 8 / 0xF → the landing; `+0x2FC` / `+0x304` from the context
        // (`zangeki_writers`).
        let mut gate = crate::player::event_qte_state::LandingGate {
            f2f4: self.zctx.f2f4,
            f2f8: self.zctx.f2f8,
            f2fc: self.zctx.f2fc,
            f300: self.zctx.f300,
            f304: self.zctx.f304,
            f5d8: self.zctx.f5d8,
            kind_40c8,
            landed_3c4: b.air && b.landed,
            ..Default::default()
        };
        if !matches!(b.phase, Phase::Landing | Phase::Forbid | Phase::Move) && crate::player::event_qte_state::landing_request(&mut gate) {
            ask(100, Req::Landing);
        }
        // The machine's state ids (`+0x24` keeps the one before): Cut 0x31,
        // Tate 0x45, Yoko 0x46, Idle 0x3D, Landing 0x3F. *inferred*: the
        // others get ids of their own here (only "a slash or not" is read).
        let sid = match b.phase {
            Phase::Slash { kind: SlashKind::Cut, .. } => 0x31,
            Phase::Slash { kind: SlashKind::Tate, .. } => 0x45,
            Phase::Slash { kind: SlashKind::Yoko, .. } => 0x46,
            Phase::Idle => 0x3D,
            Phase::Landing => 0x3F,
            Phase::Ready => 0x1001,
            Phase::Hold => 0x1002,
            Phase::Move => 0x1003,
            Phase::Forbid => 0x1004,
        };
        self.zctx.track_state(sid);
        // `0x00B8C400` (Idle / Hold / Ready after a slash, with Raiden's
        // `+0xBFC`): the port spawns none of the objects 0xD0800..0xD0802,
        // so it only clears the flag.
        if matches!(b.phase, Phase::Idle | Phase::Hold | Phase::Ready) && self.zctx.prev_slash {
            let fwd = Quat::from_rotation_y(self.yaw) * Vec3::Z;
            crate::player::blade_states::face_check(&mut self.zctx.raiden_bfc, self.body.pos, fwd, [None; 3]);
        }
        match b.phase {
            Phase::Landing => {
                // `0x00BB6D20`: at the motion's end the stance (0x3D,
                // priority 0x19).
                if finished {
                    ask(0x19, Req::Idle);
                }
            }
            Phase::Ready => {
                // `0x00BE4D00`: cuts from frame 12 (with a slow, the ready
                // slow's end; without, `+0x40` = 12 or `Flag0` bit 1).
                // Its tick counter (`+0x30`): on the first tick nothing but
                // the landing is asked.
                b.ready_ticks += 1;
                let first = b.ready_ticks <= 1;
                // `+0x34`: the Blade Mode button pressed during Ready
                // (no reader found in Ready's execute).
                if pad.pressed(action::BLADE_MODE) {
                    b.ready_press = true;
                }
                // `+0x44` / Raiden `+0x40BC`: the motion passed frame 12
                // with the context's slow mode (`+0x528`).
                if !first && !b.ready_past12 && frame >= blade::READY_GATE {
                    b.ready_past12 = true;
                    self.zctx.f2f8 = false;
                    if b.mode != blade::SlowMode::Off {
                        self.zexit.f40bc = 1;
                    }
                }
                // The Blade Mode button release timer (`+0x84` → `+0x300`).
                if crate::player::blade_hold::ready_release(&mut b.ready_release, pad.held(action::BLADE_MODE), self.slow.world_rate()) {
                    self.zctx.f300 = false;
                }
                // `0x00BE4D00`: until `+0x44` the held `Et0006`'s `+0x8D0` = 0
                // each frame (after the parent's `0x00BBB050` refresh), so its
                // effect starts once the ready motion passed frame 12.
                if !b.ready_past12 {
                    self.et0006.on = false;
                }
                let open = frame >= self.blade_params.ready_to || (b.mode == blade::SlowMode::Off && f0 & flag0::COMBO != 0);
                if !first && open {
                    b.push_stick(pad.right);
                    if let Some((line, _)) = b.stroke_cut() {
                        ask(50, Req::Cut(line));
                    }
                    if strong {
                        ask(50, Req::Tate);
                    }
                    if light {
                        ask(50, Req::Yoko);
                    }
                    if stick_out {
                        ask(25, Req::Hold);
                    }
                } else if !first && b.mode == blade::SlowMode::Off && f0 & flag0::MOVE_CANCEL != 0 && stick_out {
                    // `0x00BE4D00` without a slow: `Flag0` bit 0 alone lets
                    // the hold in (25).
                    ask(25, Req::Hold);
                }
                // `0x00BB8110` (Ready's slot 5): the motion's end -> the stance.
                if finished {
                    ask(25, Req::Idle);
                }
            }
            Phase::Idle | Phase::Hold => {
                // `0x00BE3F10` / `0x00BE2560`: the stick sample, the hold,
                // the free cut, the button cut along the held angle.
                b.push_stick(pad.right);
                let held = b.held_line();
                if b.phase == Phase::Hold {
                    // `0x00BE2560`: the countdown, then the IK fades in.
                    b.hold_fade.tick(step, &mut self.hand_ik.fader);
                    let hin = crate::player::blade_hold::HoldInputs {
                        kind_40c8: crate::player::blade_states::kind_40c8(b.event.is_some(), b.on_parts, matches!(b.child, blade::Child::Chance { .. })),
                        f330: self.zctx.f330,
                        motion_frame: frame,
                        ..Default::default()
                    };
                    match b.hold_tick(pad.right, self.blade_params.hold_snap, &hin) {
                        None => ask(25, Req::Idle),
                        Some(a) => hold_pose = Some((a, b.hold)),
                    }
                    if move_ok {
                        ask(50, Req::Move);
                    }
                    // `0x00BE2560`'s tail: the guide plane, as `ZangekiMove`'s.
                    b.guide_plane = Some((blade::move_plane(root, b.pitch, b.angle), blade::PLANE_LIFE));
                } else {
                    if move_ok {
                        ask(25, Req::Move);
                    }
                    if stick_out {
                        ask(25, Req::Hold);
                    }
                }
                if let Some((line, _)) = b.stroke_cut() {
                    ask(50, Req::Cut(line));
                }
                if light || strong {
                    ask(50, Req::CutHeld(held));
                }
            }
            // `ZangekiForbid`: nothing until Blade Mode ends.
            Phase::Forbid => {}
            Phase::Move => {
                // `0x00BE4030`: the stick sample and the free cut, back to
                // the stance without L3 or with the aim stick near the
                // centre, the step, the held angle, the node's parameters,
                // then the button cut along the held angle.
                b.push_stick(pad.right);
                if let Some((line, _)) = b.stroke_cut() {
                    ask(50, Req::Cut(line));
                }
                let a = pad.left;
                if !pad.held(crate::input::pad::L3) || (a.x + a.y).abs() < blade::moving::STICK_MIN {
                    ask(25, Req::Idle);
                }
                let near = (1.0 - ((a * 0.001).length() - blade::moving::NEAR_START) * blade::moving::NEAR_SCALE).clamp(0.0, 1.0);
                // Raiden's local +Z / +X (`0x00A925A0` / `0x00A92640`).
                let rot = Quat::from_rotation_y(aim_yaw);
                let k = blade::moving::SPEED * (1.0 + near);
                b.move_delta = (rot * Vec3::Z * -a.y + rot * Vec3::X * -a.x) * k * step;
                let c = blade::cut_stick(pad.right);
                if c != Vec2::ZERO {
                    b.angle = c.x.atan2(-c.y).to_degrees();
                }
                let mut dir = if a != Vec2::ZERO { a.x.atan2(-a.y).to_degrees() } else { 0.0 };
                match blade::moving::SNAP.iter().find(|z| dir > z.0 && dir < z.1) {
                    Some(z) => {
                        let latch = b.move_frame > blade::moving::LATCH_FRAMES.0 && b.move_frame <= blade::moving::LATCH_FRAMES.1;
                        dir = match (latch, b.move_latch) {
                            (true, Some(l)) => l,
                            (true, None) => {
                                b.move_latch = Some(z.2);
                                z.2
                            }
                            (false, _) => z.2,
                        };
                    }
                    None => b.move_latch = None,
                }
                let row = (c.x * 0.001).clamp(-1.0, 1.0);
                b.move_frame += (blade::moving::RATE_BASE - blade::moving::RATE_NEAR * near) * step;
                let held = (180.0 - c.x.atan2(c.y - 1.0).to_degrees()).abs();
                let mut m = (c * 0.001).length().min(1.0);
                if m < blade::moving::CIRCLE_MIN {
                    m = 0.0;
                }
                let circle: Vec<(f32, f32, f32)> = blade::moving::CIRCLE.iter().map(|u| (u.0, u.1, 0.0)).collect();
                let legs: Vec<(f32, f32, f32)> = blade::moving::UNITS.iter().map(|u| (0.0, u.0, u.1)).collect();
                move_pose = Some((
                    crate::player::motion::ring_blend_weights(&circle, 1.0 - m, held, 0.0),
                    crate::player::motion::ring_blend_weights(&legs, near, dir, row),
                    b.move_frame,
                ));
                if light || strong {
                    ask(50, Req::CutHeld(b.held_line()));
                }
                // The state's tail: the guide plane for this frame.
                b.guide_plane = Some((blade::move_plane(root, b.pitch, b.angle), blade::PLANE_LIFE));
            }
            Phase::Slash { kind, .. } => {
                // `0x00BE6000` (Yoko) / `0x00BE5640` (Tate) / `0x00BE18E0` (Cut).
                if !b.hit_gate && b.hit_wait > 0.0 {
                    b.hit_wait -= step;
                    if b.hit_wait < 0.0 {
                        b.hit_gate = true;
                    }
                }
                // The Zandatsu window (Raiden's kind `+0x40C8` 8 for an
                // event QTE, 0xF on parts; its other kinds are not modelled)
                // and the `+0x2F4` clear (Raiden's hit stop `+0x343C` < 0).
                let kind_40c8 = crate::player::blade_states::kind_40c8(b.event.is_some(), b.on_parts, matches!(b.child, blade::Child::Chance { .. }));
                // The per-cut speed set (Raiden's `[0x1023]` / `[0x1024]`,
                // vtable `+0x214` = `0x00B87120` with `[0x1025..0x1027]`;
                // battle-parameter record 0x100: on, once per slash).
                if let Some((a, sp, frames)) = b.exec.cut_stop(&self.zctx.cut_stop) {
                    if let Some((b, a)) = self.zctx.raiden_730.set(a as u32, sp.to_bits(), frames) {
                        self.speed.apply(b, a);
                    }
                }
                // `+0x3E0` (the first hit) → the frame-60 flag (Yoko / Tate
                // `+0x88`, Cut `+0x1DC`).
                if self.zctx.work.flag_f8 {
                    self.zctx.work.flag_f8 = false;
                    b.first_hit = true;
                }
                let w = b.exec.window(&mut self.zctx, kind_40c8, 0, frame);
                if w.start {
                    out.sounds.push((0.0, crate::player::zangeki_tick::datsu_in(&mut self.zctx).into()));
                    info!("Zandatsu window opened");
                }
                if w.bbbef0 {
                    crate::player::zangeki_tick::zandatsu_slow(&mut self.zctx, &mut self.slow, false, b.event == Some(0x16), b.air);
                }
                self.zctx.clear_2f4(self.slow.hit_frames);
                // The late re-arm (`+0xB8` / Cut `+0x210`): the work's
                // `+0x5D8` = 10, then the Blade Mode slow once `+0x5CC` < 0.
                let (work, late) = b.exec.late_tick(self.zctx.f5cc, kind);
                if let Some(v) = work {
                    self.zctx.f5d8 = v;
                }
                if let Some(r) = late {
                    b.slow_for(&self.blade_params, &mut self.slow, r.0, r.1);
                }
                let cut = kind == SlashKind::Cut;
                // Cut samples the stick in its window (frames 5..30,
                // `+0x1E0` / `+0x1E4`) or all along after a stroke (`+0x568`).
                let in_window = !cut || (frame >= blade::CUT_STROKE_WINDOW.0 && frame <= blade::CUT_STROKE_WINDOW.1);
                if in_window || b.last_stroke {
                    b.push_stick(pad.right);
                }
                let gate = frame >= blade::NEXT_CUT_FRAME && b.hit_gate;
                if cut {
                    // `+0x54`, decided once inside the window: a stroke (0),
                    // a flick (1), strong (2), light (3).
                    // Gated by `+0x500` = 0.
                    if in_window && !self.zctx.f500 && b.next.is_none() {
                        if let Some((line, stroke)) = b.stroke_cut() {
                            b.next = Some(Next::Cut(line, stroke));
                        } else if strong {
                            b.next = Some(Next::Tate);
                        } else if light {
                            b.next = Some(Next::Yoko);
                        }
                    }
                    // A decided move calls an opened Zandatsu off: the hit
                    // stop restored and ended, the Blade Mode slow again.
                    if in_window && !self.zctx.f500 && b.next.is_some() {
                        if let Some(r) = b.exec.cut_cancel() {
                            crate::player::zangeki_tick::restore(&mut self.zctx, &mut self.slow);
                            self.slow.hit_stop(0.0, 1.0);
                            b.slow_for(&self.blade_params, &mut self.slow, r.0, r.1);
                        }
                    }
                    if gate {
                        match b.next {
                            Some(Next::Cut(line, stroke)) => {
                                if stroke {
                                    b.stroke_cuts += 1;
                                }
                                b.cut_count += 1;
                                b.last_stroke = stroke;
                                ask(60, Req::Cut(line));
                            }
                            Some(Next::Tate) => {
                                b.cut_count += 1;
                                ask(80, Req::Tate);
                            }
                            Some(Next::Yoko) => {
                                b.cut_count += 1;
                                ask(80, Req::Yoko);
                            }
                            // Nothing decided: a free cut, or a press of this
                            // frame, at 50.
                            None => {
                                if let Some((line, _)) = b.stroke_cut() {
                                    ask(50, Req::Cut(line));
                                }
                                if strong {
                                    ask(50, Req::Tate);
                                }
                                if light {
                                    ask(50, Req::Yoko);
                                }
                            }
                        }
                    }
                    // The hold from frame 35 (`+0x48`), or on `Flag0` bit 0
                    // once two strokes were cut (`+0x3F4` clear), with
                    // the stick off centre at all (|x| + |y| > 0.1).
                    // `+0x3F4` is `stroke_cuts < 2` (`0x00BD2570`) and the
                    // exe tests it clear: `Flag0` bit 0 lets the hold in only
                    // after two stroke cuts.
                    let off = stick.x.abs() + stick.y.abs() > 0.1;
                    if ((b.stroke_cuts >= 2 && f0 & flag0::MOVE_CANCEL != 0) || frame >= blade::CUT_HOLD_FRAME) && off {
                        ask(25, Req::Hold);
                    }
                    // `0x00BB2B40` (Cut's slot 5): the motion's end -> the
                    // stance at priority 100.
                    if finished {
                        ask(100, Req::Idle);
                    }
                } else {
                    // Presses are kept (`+0x4C` light / `+0x48` strong) until
                    // the gate opens; then both ask at 80 (Tate, asked last,
                    // wins a tie), then the free cut at 50.
                    if !gate {
                        b.buf_light |= light;
                        b.buf_strong |= strong;
                    } else {
                        // The gate clears `+0x2F8`; with `+0x500` set no
                        // button chain.
                        self.zctx.f2f8 = false;
                        if !self.zctx.f500 && (light || b.buf_light) {
                            ask(80, Req::Yoko);
                        }
                        if !self.zctx.f500 && (strong || b.buf_strong) {
                            ask(80, Req::Tate);
                        }
                        if let Some((line, _)) = b.stroke_cut() {
                            ask(50, Req::Cut(line));
                        }
                    }
                    if (frame >= blade::NEXT_CUT_FRAME || f0 & flag0::MOVE_CANCEL != 0) && stick_out {
                        ask(25, Req::Hold);
                    }
                    // `0x00BB85C0` / `0x00BB8850` (slot 5): the motion's end ->
                    // the stance at 25.
                    if finished {
                        ask(25, Req::Idle);
                    }
                }
            }
        }
        // `ZangekiMove`: "ZangekiMoveCircle" (`8200`..`820A`, the whole
        // body) and "ZangekiMove" (`8300`..`8325`, hips and legs only) at one
        // frame. *Inferred*: the leg node (flags `0xC0200`) is laid over the
        // circle by its weight sum (`1 − near`); the engine's layer code was
        // not traced.
        match move_pose {
            Some((circle, legs, frame)) => {
                if self.player.rings.is_empty() {
                    let c: Option<Vec<_>> = blade::moving::CIRCLE.iter().map(|u| self.unit_track(u.2)).collect();
                    let l: Option<Vec<_>> = blade::moving::UNITS.iter().map(|u| self.unit_track(u.2)).collect();
                    if let (Some(c), Some(l)) = (c, l) {
                        self.player.rings = vec![
                            crate::player::motion::RingPose { tracks: c, weights: Vec::new(), frame: 0.0 },
                            crate::player::motion::RingPose { tracks: l, weights: Vec::new(), frame: 0.0 },
                        ];
                    }
                }
                if let [c, l] = &mut self.player.rings[..] {
                    c.weights = circle;
                    c.frame = frame;
                    l.weights = legs;
                    l.frame = frame;
                }
            }
            None => self.player.rings.clear(),
        }
        // `0x00BD6860`: the held blade's pose by angle while holding.
        match hold_pose {
            Some((angle, amount)) => {
                // `0x00BD6860`: the air poses (`0x528` / `0x119`) when the
                // context's `+0xE4` is clear (no event R-00 reaches sets it)
                // and `0x00BBC850` holds, or not standing (`0x00BBB570`)
                // with `+0x188`; the latter is inside `0x00BBC850`'s own
                // not-standing term. Inputs as `0x00BD6370` above.
                let (kind, ev) = self.blade.as_ref().map_or((0, None), |b| {
                    (crate::player::blade_states::kind_40c8(b.event.is_some(), b.on_parts, matches!(b.child, blade::Child::Chance { .. })), b.event)
                });
                let air = crate::player::zangeki_bbc::air_stance(kind, self.zangeki_jump.is_some(), self.body.grounded, ev == Some(0x16));
                let (near_id, far_id) = if air { (blade::anim::AIR_HOLD_NEAR, blade::anim::AIR_HOLD_FAR) } else { (blade::anim::HOLD_NEAR, blade::anim::HOLD_FAR) };
                let want = self.lib.map.get(near_id).map(|u| u.motion.clone()).unwrap_or_default();
                // A pose still easing out of the last Hold is replaced: the
                // Hold's enter (`0x00BE2410`) starts its slots again.
                if self.player.angle_pose.as_ref().is_some_and(|p| p.near.name != want || p.fade.is_some()) {
                    self.player.angle_pose = None;
                }
                if self.player.angle_pose.is_none() {
                    if let (Some(near), Some(far)) = (self.unit_track(near_id), self.unit_track(far_id)) {
                        self.player.angle_pose = Some(crate::player::motion::AnglePose { near, far, angle, amount, fade: None });
                    }
                }
                if let Some(h) = self.player.angle_pose.as_mut() {
                    h.angle = angle;
                    h.amount = amount;
                }
            }
            // `ZangekiHold`'s exit (`0x00BB5E40`): its slots fade out over 10.
            None => self.player.fade_angle_pose(blade::HOLD_EXIT_FADE),
        }
        // `0x00BD2460` (Ready's exit): left before the ready slow's end, the
        // Blade Mode slow starts there (180 frames, ease 0.1).
        // It also clears the context's `+0x2F8` / `+0x300`.
        if req.is_some() {
            if let Some(b) = self.blade.as_mut() {
                if b.phase == Phase::Ready {
                    self.zctx.f2f8 = false;
                    self.zctx.f300 = false;
                }
                if b.phase == Phase::Ready && b.ready_slow_due {
                    b.ready_slow_due = false;
                    b.arm_slow(&self.blade_params, &mut self.slow, 0.1);
                }
            }
        }
        match req.map(|(_, r)| r) {
            None => {}
            Some(Req::Idle) => self.blade_idle(),
            Some(Req::Forbid) => {
                if let Some(b) = self.blade.as_mut() {
                    b.phase = Phase::Forbid;
                }
            }
            Some(Req::Move) => {
                if let Some(b) = self.blade.as_mut() {
                    b.phase = Phase::Move;
                    // `0x00BB6E70`: the left-hand IK in at once.
                    self.hand_ik.fader.fade_in(0.0);
                    b.move_frame = 0.0;
                    b.move_latch = None;
                }
            }
            Some(Req::Hold) => {
                if let Some(b) = self.blade.as_mut() {
                    // `0x00BE2410`: the hand-IK countdown, 5 frames after a
                    // slash state (0x31 / 0x45 / 0x46).
                    b.hold_fade = crate::player::hand_ik::HoldFade::enter(matches!(b.phase, Phase::Slash { .. }));
                    b.phase = Phase::Hold;
                    b.hold_enter(pad.right);
                }
                // The stance loop stays under the held blade's pose by
                // angle (`hold_pose` below, `0x00BD6860`).
                let idle = self.lib.map.get(blade::anim::IDLE).map(|u| u.motion.clone()).unwrap_or_default();
                if !self.player.is(&idle) {
                    self.play_id(blade::anim::IDLE, 5.0);
                }
            }
            Some(Req::Landing) => {
                // `0x00BB6C40`: `0x13F` over a frame, the velocity cleared;
                // the exit (`0x00BB6DA0`) clears `+0x188`.
                if let Some(b) = self.blade.as_mut() {
                    b.phase = Phase::Landing;
                    b.air = false;
                    b.landed = false;
                }
                // The exit's `+0x188` / `+0x3EC` = 0 (no fall to resume).
                self.zctx.block.w062 = 0;
                self.zctx.block.w0fb = 0;
                self.air.vel = Vec3::ZERO;
                self.play_id_fade(blade::anim::AIR_LANDING, 1.0);
            }
            Some(Req::Cut(line)) => self.start_slash_line(SlashKind::Cut, line),
            Some(Req::CutHeld(line)) => {
                if let Some(b) = self.blade.as_mut() {
                    b.last_stroke = false;
                }
                self.start_slash_line(SlashKind::Cut, line);
            }
            Some(Req::Yoko) => {
                let line = self.blade.as_mut().map(|b| {
                    let chained = matches!(b.phase, Phase::Slash { kind: SlashKind::Yoko, .. });
                    b.next_yoko(chained).1
                });
                if let Some(line) = line {
                    self.start_slash_line(SlashKind::Yoko, line);
                }
            }
            Some(Req::Tate) => {
                let line = self.blade.as_mut().map(|b| {
                    let chained = matches!(b.phase, Phase::Slash { kind: SlashKind::Tate, .. });
                    b.next_tate(chained).1
                });
                if let Some(line) = line {
                    self.start_slash_line(SlashKind::Tate, line);
                }
            }
        }
    }

    /// A Blade Mode cut entered a target this frame (`EntryCutTarget` slot
    /// → `DAT_01D61AC4`): the current slash's next cut waits 5 frames
    /// (`+0x8C`, `0x00BE6000`).
    pub fn blade_cut_entered(&mut self) {
        if let Some(b) = self.blade.as_mut() {
            if let Phase::Slash { kind, .. } = b.phase {
                // `DAT_01D61AC4`: a rumble is due (`+0xB4` / Cut `+0x20C`).
                b.exec.cut_entered();
                // The cutter's hit callback (`Pl001c` `+0x1A4`, `0x005EFA10`):
                // its first 0x100 hit of the current cut request sends
                // `SlashFirstHit` (0x13), whose slot sets context `+0x3E0`.
                // *inferred*: a Blade Mode cut entering a target is taken as
                // a 0x100 hit; the hit-part count / Zandatsu target
                // (`0x00C5F540`, signal 0x14) stay with the Datsu code.
                let signals = self.zctx.cutter.on_hit(crate::blade::cutter_object::HIT_FLAG_CUT, false, false);
                if signals.contains(&crate::blade::cutter_object::SIGNAL_FIRST_HIT) {
                    crate::player::controller::blade_work::set_flag_f8(&mut self.zctx.work);
                }
                // Yoko's `EntryCutTarget` handling (`0x00BE6000`) clears its
                // frame-45 flag `+0x44` instead of its gate `+0x90` (Tate's
                // layout), so Yoko never waits: an exe quirk kept as is.
                if kind != SlashKind::Yoko {
                    b.hit_wait = blade::HIT_WAIT;
                    b.hit_gate = false;
                }
            }
        }
    }

    /// Blade Mode after the motion step: the ready slows, the cut at the end
    /// of the slash's cut window (`Flag0` 0x100).
    pub(super) fn blade_post(&mut self, frame_before: f32, out: &mut TickOut) {
        let frame = self.player.frame();
        let (pos, yaw) = (self.body.pos, self.yaw);
        let Some(b) = self.blade.as_mut() else { return };
        match b.phase {
            Phase::Ready => b.ready_slows(&self.blade_params, &mut self.slow, frame_before, frame),
            Phase::Slash { kind, line, cut_done: false } if frame >= blade::CUT_FRAME => {
                // The request radius: 5 m in the event QTE (`0x00BFDBD0`),
                // else Zangeki enter's 3 m (`0x00BF1210`).
                let reach = if b.event.is_some() { crate::blade::pieces::CUTTER_REACH_WIDE } else { crate::blade::pieces::CUTTER_REACH };
                out.cuts.push(blade::cut_command_line(pos, yaw, line, b.pitch, reach));
                out.blade_slash = Some(line);
                b.phase = Phase::Slash { kind, line, cut_done: true };
            }
            // `0x00BE6000` / `0x00BE5640` / `0x00BE18E0`: at slash frame 60,
            // once, after the slash hit something: a running slow whose world
            // target is below 0.1 (strong / chance) is re-armed for 5x its
            // time left, ease 0.3. The Zandatsu branch (`+0x78`: kinds 2 / 0xE
            // / 8 outside the prologue, `0x00BBBEF0`) is not reached in R-00.
            // With the Zandatsu opened the parked hit stop is restored
            // instead (`0x00B8BD70`, context `+0x3C8`). Cut's second restore
            // (`0x00C1C880()+0xC` = 0) is not ported.
            Phase::Slash { .. } if b.first_hit && frame >= blade::REARM_FRAME => {
                b.first_hit = false;
                let (slow, restore) = b.exec.frame60(self.slow.timer, self.slow.target_world, self.zctx.work.parked);
                if let Some(r) = slow {
                    b.slow_for(&self.blade_params, &mut self.slow, r.0, r.1);
                }
                if restore {
                    crate::player::zangeki_tick::restore(&mut self.zctx, &mut self.slow);
                }
            }
            _ => {}
        }
    }
}

impl Controller {
    /// `0x00A83330` x3: the Blade Mode spine lean on this frame's pose.
    ///
    /// Original: 0x00A83330 (aim controller), 0x00BD2570 (feed).
    pub fn lean_pose(&self, skeleton: &mgrr_anim::Skeleton, pose: &mut mgrr_anim::Pose) {
        if let Some(b) = self.blade.as_ref() {
            b.spine.apply(skeleton, pose);
        }
    }

    /// The left-hand IK's fade step and solve on this frame's pose, after
    /// the lean (*inferred* order: both are post-motion controls on the
    /// model; the list order was not traced).
    ///
    /// Original: 0x00E2CDC0 (HandIk update), 0x00E32520 (HandIk solve)
    pub fn hand_ik_pose(&mut self, skeleton: &mgrr_anim::Skeleton, pose: &mut mgrr_anim::Pose) {
        let dt = self.player_rate() / 60.0;
        self.hand_ik.apply(skeleton, pose, dt);
    }
}
