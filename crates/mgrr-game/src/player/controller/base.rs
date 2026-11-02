use super::*;

impl Controller {
    pub fn new(lib: MotionLib, pos: Vec3, yaw: f32) -> Controller {
        let blade_params = BladeParams::default();
        let mut c = Controller {
            blade: None,
            slow: Slow::default(),
            speed: Default::default(),
            energy: Energy::new(false, &blade_params, 0),
            blade_params,
            energy_params: Default::default(),
            energy_clock: Default::default(),
            lib,
            player: MotionPlayer::default(),
            act: Act::Idle,
            act_time: 0.0,
            yaw,
            body: Body::new(pos),
            drawn: false,
            prologue: false,
            sheath_in_hand: false,
            dash_sheathe_timer: -1.0,
            dash_slashing: false,
            deflect_hit: 0.0,
            deflect_now: false,
            deflecting: false,
            deflect_timer: 0.0,
            cut_deflect: 0.0,
            cut_deflect_on: false,
            jump_buffer: 0,
            dash_sheathing: false,
            pinned: false,
            zangeki_jump: None,
            zangeki_jump_due: false,
            // `0x00C02660`: `+0x10A8` = −1.
            unit_10a8: -1,
            et000d_jump: None,
            zangeki_vault_due: false,
            vault_message: None,
            et000d_vault: None,
            sai: None,
            et0006: Default::default(),
            zctx: crate::player::blade_states::ZangekiCtx::new(),
            blade_fields: Default::default(),
            work_dead: false,
            zexit: Default::default(),
            hand_ik: Default::default(),
            air_vel: Vec3::ZERO,
            ground_vel: Vec3::ZERO,
            fall_from: pos.y,
            last_ground: pos,
            land_unit: None,
            fall_pending: None,
            air: ActionAir::default(),
            idle_turned: None,
            idle_from_zangeki: 0,
            ground_drop: 0.0,
            vault: VaultWork::default(),
            air_attack: AirAttackWork::default(),
            cliff: CliffWork::default(),
            high: HighJumpWork::default(),
            surf: SurfaceWork::default(),
            wall: WallWork::default(),
            leap: LeapWork::default(),
            tower: TowerWork::default(),
            jump_force: -1.0,
            proxy_air: 0.0,
            up: Vec3::Y,
            roll: 0.0,
            pitch: 0.0,
            hit_word: 0,
            knock_vel: Vec3::ZERO,
            knock_hang: Default::default(),
            duel: false,
            duel_count: 0,
            wall_popped: false,
            root_off: false,
            homing: Vec3::ZERO,
            attack_hit: false,
            no_air_attacks: false,
            analysis: freerun::Analysis::default(),
            life: 1.0,
            tick: 0,
            qte_area: false,
            bgm_kind: 5,
            lt_frames: 0,
            blade_wanted: false,
            hp: MAX_HP,
            undying: false,
            lethal_hit: false,
            forced_knockback: false,
            combat: CombatIn::default(),
            guard_frames: GUARD_FRAMES + 1.0,
            parry_broken: false,
            flinch_repeat: 0,
            flinch_timer: -1.0,
            invincible: 0.0,
            zandatsu_done: false,
            zandatsu_short: false,
            datsu_jump: Default::default(),
            datsu_short: Default::default(),
            datsu_chain: 0,
            chain: Default::default(),
            datsu_slow_hold: 0.0,
            cam_req: Default::default(),
            motion_cam: Default::default(),
            qte_out_cue: false,
            cam_yaw: 0.0,
            hit_stop: 0.0,
            event_rate: 1.0,
            gear: 2,
            dash_loop: false,
            dash_rel: Default::default(),
            dash_slash: None,
            lean: 0.0,
            moving_ctx: false,
            walk_flag: false,
            work: Default::default(),
            game_flags: Default::default(),
            fx: Vec::new(),
            fx_stops: Vec::new(),
            event_aim: None,
            camera_reset_due: false,
            ar_on: false,
            free_run_window: -1.0,
            glow: Default::default(),
            duel_arm: false,
            combo_node: None,
            combo_pending: None,
            strong_state: -1,
            strong_x_link: false,
            strong_x_first: false,
            rush: (0, 0.0, 0.0, 0),
            rush_speed: 1.0,
            rng: super::super::combo::Lcg(0),
            difficulty: 1,
            stick_frames: 0,
            damage: super::super::damage::DamageWork::default(),
            damage_action: 0,
            damage_phase: 0,
            damage_pick: 0,
            damage_hold: 0.0,
            rumble: None,
            stick_cmd: super::super::combo::StickCommands::default(),
            skills: 0,
            manager: Default::default(),
            costume_id: 0,
            dir_side: 0,
            dir_alt: 0,
            dir_pair: 0,
            dir_follow: false,
            last_stick_yaw: None,
            qt_prev: Vec2::ZERO,
            qt_latched: None,
            qt_time: 0.0,
            unit_id: None,
            dash_w: Default::default(),
            idle_w: crate::player::raiden_body_states::IdleWork { f24: -1, f34: -1, ..Default::default() },
            idle_5080: 0,
        };
        c.player.blend_root = true;
        c.player.mirror_pairs = &MIRROR_PAIRS;
        c.play_id(anim::IDLE, 0.0);
        c
    }

    /// Plays animation map unit `id` (its loop flag, start frame, blend and
    /// mirror).
    pub(super) fn play_id(&mut self, id: u32, default_fade: f32) -> bool {
        let Some(u) = self.lib.map.get(id).cloned() else {
            warn!("animation map id {id} missing");
            return false;
        };
        let fade = u.interpolate.unwrap_or(default_fade);
        let ok = self.play_motion_m(&u.motion, u.looping, fade, u.start_frame.unwrap_or(0.0), Vec3::ONE, u.mirror);
        if ok {
            self.unit_id = Some(id);
        }
        ok
    }

    pub(super) fn play_motion(&mut self, name: &str, looping: bool, fade: f32, start: f32, root_scale: Vec3) -> bool {
        self.play_motion_m(name, looping, fade, start, root_scale, false)
    }

    pub(super) fn play_motion_m(&mut self, name: &str, looping: bool, fade: f32, start: f32, root_scale: Vec3, mirror: bool) -> bool {
        let Some(track) = self.track(name, looping, start, root_scale, mirror) else { return false };
        self.player.play(track, fade);
        self.root_off = false;
        self.unit_id = None;
        true
    }

    pub(super) fn track(&mut self, name: &str, looping: bool, start: f32, root_scale: Vec3, mirror: bool) -> Option<Track> {
        let motion = self.lib.motion(name)?;
        let seq = self.lib.seq(name);
        Some(Track { name: name.to_string(), motion, seq, frame: start.max(0.0), looping, loops: 0, root_scale, mirror })
    }

    /// A unit's track at its start frame (for the foot-phase choice).
    pub(super) fn unit_track(&mut self, id: u32) -> Option<Track> {
        let u = self.lib.map.get(id).cloned()?;
        self.track(&u.motion, u.looping, u.start_frame.unwrap_or(0.0), Vec3::ONE, u.mirror)
    }

    /// Of two animation-map units, the one whose first pose leads with the
    /// same foot as Raiden now. The exe's foot phase (`0x00B8AFD0`, feet
    /// `0x012` / `0x016` in the character frame) picks between the members of
    /// these pairs (ninja run loops `0x3B` / `0x3C`, gear-up `0x3D` / `0x3E`,
    /// stops `8` / `9`, `10` / `11`), so the next motion continues the stride.
    pub(super) fn by_foot_phase(&mut self, pair: [u32; 2]) -> u32 {
        let now = foot_lead(&self.lib.skeleton, &mut self.player);
        let lead = |c: &mut Self, id: u32| -> f32 {
            c.unit_track(id).map_or(0.0, |t| {
                let mut p = MotionPlayer::default();
                p.play(t, 0.0);
                foot_lead(&c.lib.skeleton, &mut p)
            })
        };
        let (a, b) = (lead(self, pair[0]), lead(self, pair[1]));
        if (a - now).abs() <= (b - now).abs() {
            pair[0]
        } else {
            pair[1]
        }
    }

    /// Original: 0x00BA9E10 (slide / dash foot pick, via `by_foot_phase`) and
    /// 0x00BA9ED0 (dash gear change, the blend node).
    ///
    /// The ninja run's loop for the gear, on the foot phase, as the exe's
    /// blend node (`0x00BA9E10` picks the unit, `0x00BA9ED0` plays it: the
    /// loop at 0 with the lean motions at ±60 — `GearMin` `6001` with
    /// `6002` / `6003`, `GearMax` `6011` with `6012` / `6013` — blended in
    /// over `fade` frames).
    pub(super) fn play_dash_loop(&mut self, fade: f32) {
        let (pair, leans) = if self.gear >= 3 { (anim::NINJA_GEAR_MAX, anim::NINJA_LEAN_MAX) } else { (anim::NINJA_GEAR_MIN, anim::NINJA_LEAN_MIN) };
        let id = self.by_foot_phase(pair);
        self.play_id(id, fade);
        let mirror = self.player.mirrored();
        let side = |c: &mut Self, id: u32| -> Option<Track> {
            let mut t = c.unit_track(id)?;
            t.mirror ^= mirror;
            t.looping = true;
            Some(t)
        };
        if let (Some(l), Some(r)) = (side(self, leans[0]), side(self, leans[1])) {
            // A mirrored node leans the other way with each side motion.
            let (left, right) = if mirror { (r, l) } else { (l, r) };
            self.player.lean = Some(super::super::motion::Lean::new(left, right, self.lean * LEAN_SIGN));
        }
        self.dash_loop = true;
    }

    pub(super) fn set(&mut self, act: Act) {
        if self.act != act {
            debug!("player {} -> {} at tick {}", self.act.name(), act.name(), self.tick);
        }
        self.act = act;
        self.act_time = 0.0;
    }

    pub(super) fn stick_dir(pad: &PadState, cam_yaw: f32) -> Option<Vec3> {
        if pad.left.length_squared() < 1e-6 {
            return None;
        }
        // Camera-relative: stick up (-y) = away from the camera.
        let fwd = Vec3::new(cam_yaw.sin(), 0.0, cam_yaw.cos());
        let right = Vec3::new(-fwd.z, 0.0, fwd.x);
        let d = right * pad.left.x + fwd * -pad.left.y;
        Some(d.normalize_or_zero())
    }

    pub(super) fn moving(&self, pad: &PadState) -> bool {
        pad.stick_len2() > self.lib.constants.lower_limit_of_walk.powi(2)
    }

    /// Parry (`Pl0000_tryParry` `0x00B8CD60`): the parry buffer (`+0x2570`,
    /// set by `Pl0000_updatePadInput` `0x00A9A4C0` when the light attack is
    /// pressed while the stick has been past `kLowerLimitOfWalk` for 1–14
    /// frames, i.e. freshly pushed) and the target within 60°
    /// (`0x00B87DF0(π/3)`) of the stick's direction at the press; not during
    /// a hit stop (`+0x343C`).
    pub(super) fn parry_wanted(&self, _pad: &PadState) -> bool {
        if self.work.pad.counters.dodge == 0 || self.slow.hit_frames > 0.0 {
            return false;
        }
        let Some(p) = self.combat.target else { return false };
        let to = Vec3::new(p.x - self.body.pos.x, 0.0, p.z - self.body.pos.z);
        if to.length_squared() < 1e-6 {
            return false;
        }
        // `0x00B8CD60`: in the air only with skill 0x1000.
        if self.act.airborne() && !self.manager.has_skill(0x1000) {
            return false;
        }
        // `0x00B8CD60`: π against class 0x20600 (Sam: the duel controller).
        let angle = if self.duel { std::f32::consts::PI } else { PARRY_ANGLE };
        crate::player::gates_b86::within_yaw(to.x, to.z, self.work.pad.dodge_yaw, angle)
    }

    /// Yaw toward the auto-target if it is near (attacks home in on it).
    pub(super) fn target_yaw(&self, max_dist: f32) -> Option<f32> {
        let p = self.combat.target?;
        let d = Vec3::new(p.x - self.body.pos.x, 0.0, p.z - self.body.pos.z);
        (d.length() <= max_dist && d.length() > 0.05).then(|| d.x.atan2(d.z))
    }
}
