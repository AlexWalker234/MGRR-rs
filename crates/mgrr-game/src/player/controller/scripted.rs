use super::*;

impl Controller {
    /// Hands Raiden to a scripted event (`Act::Event` / `Act::MissileRun`):
    /// Blade Mode and slows end, the blade is drawn.
    pub fn start_scripted(&mut self, act: Act) -> Vec<(f32, String)> {
        let mut sounds = Vec::new();
        if self.blade.take().is_some() {
            sounds.push((0.0, "core_se_btl_zangeki_out".into()));
        }
        if self.slow.end() {
            sounds.push((0.0, "core_se_btl_slow_out".into()));
        }
        self.work.pad.counters.light_press = 0;
        self.work.pad.counters.strong_press = 0;
        self.jump_buffer = 0;
        self.hit_stop = 0.0;
        self.event_rate = 1.0;
        self.drawn = act == Act::Event;
        self.set(act);
        sounds
    }

    /// Plays a motion by name during a scripted act (the partner's paired
    /// motions, e.g. `Pl0010_9060` from RAY's DAT added to the library).
    pub fn script_motion(&mut self, name: &str, fade: f32, looping: bool) -> bool {
        self.play_motion(name, looping, fade, 0.0, Vec3::ONE)
    }

    /// A 1-D blend node around the motion now playing (`0x00A9F4C0` +
    /// `0x00A9F650`: RAY's `RUNSLASH` node, children at positions 0 and 1):
    /// the playing motion is the first child (position 0), `other` sits at
    /// position 1; [`script_blend_param`](Self::script_blend_param) sets the
    /// node parameter. Returns false when the motion is missing.
    /// Original: 0x00A9F4C0, 0x00AEDDA0 (step 0xE: child flags 0x8080000)
    pub fn script_blend(&mut self, other: &str) -> bool {
        let Some(right) = self.track(other, false, 0.0, Vec3::ONE, false) else { return false };
        // The parameter stays in 0..1, so the left child is never weighed.
        // Both children are played with flags 0x8080000 (`0x00AEDDA0`), so
        // `Pl0010_9069` (no hips translation) leaves the hips to `9067`.
        self.player.lean = Some(super::super::motion::Lean::new(right.clone(), right, 0.0).with_per_channel());
        true
    }

    /// The node parameter (`0x00A947E0`): 0 = the first child, 1 = `other`.
    /// Original: 0x00A947E0
    pub fn script_blend_param(&mut self, param: f32) {
        if let Some(l) = self.player.lean.as_mut() {
            l.param = param.clamp(0.0, 1.0) * super::super::motion::LEAN_RANGE;
        }
    }

    /// Plays an animation map unit of Raiden's map during a scripted act.
    pub fn script_id(&mut self, id: u32, fade: f32) -> bool {
        self.play_id(id, fade)
    }

    /// Back to the player: on the ground (idle) or falling (`vel` horizontal
    /// m/s, `vel_y` up).
    pub fn end_scripted(&mut self, vel: Vec3, world: &CollisionWorld) {
        self.event_rate = 1.0;
        self.body.vel_y = vel.y;
        self.air_vel = Vec3::new(vel.x, 0.0, vel.z);
        self.fall_from = self.body.pos.y;
        let near = physics::ground_distance(world, self.body.pos, 0.3).is_some() && vel.y <= 0.0;
        self.body.grounded = near;
        self.act_time = 0.0;
        if near {
            self.act = Act::Idle;
            self.play_id(if self.drawn { anim::IDLE_DRAWN } else { anim::IDLE }, 5.0);
        } else {
            self.act = Act::Fall { ninja: true };
            self.play_id(anim::NINJA_FALL, 5.0);
        }
    }

    /// Blade Mode on a boss part (`ZangekiOnParts` phase 6): the ordinary
    /// Blade Mode entry, Raiden keeping his facing.
    ///
    /// The exe's phase 6 asks for `ZangekiIdle` (0x3D) at once, not the
    /// ready motion and its slow ramp (`0x00BFFF20`), and the music is the
    /// RAY part's (`0x00BCFF40`: target `0x20200` → kind 2,
    /// `bgm_Zangeki_SP_Ray1_Enter`; the exit posts `_SP_Ray1_Exit`).
    /// Original: 0x00BFFF20 (ZangekiOnParts execute, phase 6), 0x00BCFF40
    pub fn start_part_blade(&mut self) -> Vec<(f32, String)> {
        let mut out = TickOut::default();
        let yaw = self.yaw;
        // The part's forced Blade Mode (`0x00BF5600` → `0x00BE8F50`): without
        // a kind `+0x40C8`, `0x00B7E090(0)`.
        self.blade_mode_in(0, &PadState::default(), yaw, &mut out);
        self.yaw = yaw;
        if let Some(b) = self.blade.as_mut() {
            b.aim_yaw = yaw;
            b.on_parts = true;
        }
        self.blade_idle();
        // The part's music replaces the plain Blade Mode enter.
        out.sounds.retain(|(_, s)| s != "bgm_Zangeki_Enter");
        self.bgm_kind = 2;
        out.sounds.push((0.0, "bgm_Zangeki_SP_Ray1_Enter".into()));
        out.sounds
    }

    /// `ZangekiOnParts`' enter, the context part: context `+0x2FC` = 1
    /// (cleared only by `ZangekiIntercept`), the slow started at rate 1 and
    /// stopped at once. `DAT_01BEA060 |= 0x400` and the kind 0xF have no
    /// port home here (the kind follows `Blade::on_parts`). Returns whether
    /// the slow's end asks for its sound (not posted: *unresolved* which).
    /// Original: 0x00BB75F0
    pub fn on_parts_ctx(&mut self) -> bool {
        let (mut kind, mut bea060) = (0, 0);
        crate::player::zangeki_writers::on_parts_enter(&mut self.zctx, &mut kind, &mut bea060, &mut self.slow)
    }

    /// `ZangekiOnParts`' exit, the context part: the slow stops
    /// (`0x00B7AA80`; phase 0xC already called it, so it is idle here and
    /// the slow-out sound, gated by `+0x3438`, does not play), the 斬
    /// display `DAT_01DC08D4` with it, `+0x2FC` / `+0x300` = 0. The other
    /// resets of `zangeki_event_rows::on_parts_exit` (kind `+0x40C8`,
    /// `DAT_01BEA060` bits 0x400 / 0x2000000, the cut quaternion
    /// `DAT_01D61A90`, `DAT_01D61384` / `DAT_01D61A88`, context `+0x4A0`)
    /// have no port reader; proxy layer 6 / `0x008E6C60(1)` / gravity
    /// `0x008E0B70(1)` are done by `end_scripted`'s caller.
    /// Original: 0x00BD0590
    pub fn on_parts_exit_ctx(&mut self) -> bool {
        let sound = self.slow.end();
        self.zctx.f2fc = false;
        self.zctx.f300 = false;
        sound
    }

    /// The landing's slow (`0x00BFFF20` phase 4, at the motion's flag 0x20 =
    /// `Flag1` bit 0): 250 frames at the strong rates (`+0x4068` / `+0x406C`),
    /// ease 0.1, no 斬 display; Blade Mode then keeps its timer
    /// (`0x00BBC2A0` / `0x00BBC310`).
    /// Original: 0x00BFFF20 (phase 4), 0x00B85350
    pub fn start_part_slow(&mut self) {
        let (player, world) = self.blade_params.rates[1];
        self.slow.start(250.0, player, world, false, 0.1);
    }

    /// An event action's Blade Mode press (`0x00548800` for RAY's left arm):
    /// `0x00B7DBE0` resets the slow (timer 5, every rate 1, the 斬 display
    /// off; the chance flag stays), `0x00B89C20` keeps the return action and
    /// sets action 0x46, whose handler (`0x00B896F0`) sets the kind
    /// `+0x40C8` = 8 and asks for `Zangeki`; the entry (`0x00BF1210`) picks
    /// `ZangekiEventQte` (0x34), whose enter (`0x00BCDBC0`, event `0x24`)
    /// starts the Blade Mode slow (`0x00BBC0E0`, ease 0.3) and asks for the
    /// stance: `0x00B93090` reads the context's `+0xDC`, which event `0x24`
    /// sets, so `ZangekiIdle` (0x3D), not the ready motion and its slows.
    /// Raiden keeps his facing; `Et000d` is placed at him (`0x00B7DBE0`)
    /// and the event's aim swings him around it (`event_arm`).
    pub fn start_event_blade(&mut self, event: u32) -> Vec<(f32, String)> {
        self.event_arm_start(event);
        // `0x00B7DBE0`: `+0x10A8` = −1.
        self.unit_10a8 = -1;
        self.slow.timer = blade::event_qte::WINDOW_KEEP;
        self.slow.target_world = 1.0;
        self.slow.target_player = 1.0;
        self.slow.world = 1.0;
        self.slow.player = 1.0;
        self.slow.zan_disp = false;
        let mut out = TickOut::default();
        let yaw = self.yaw;
        // Action 0x46 (`0x00B89C20`), then `Zangeki` (0x44).
        self.set(Act::Blade);
        self.zangeki_enter(yaw, &mut out);
        self.yaw = yaw;
        if let Some(b) = self.blade.as_mut() {
            b.aim_yaw = yaw;
            b.event = Some(event);
            // `0x00BCDBC0`: the slow by the event kind (Blade Mode's, or the
            // fixed `0x00B85350` ones of events 9 / 0x12 / 0x1E..0x20).
            let kind = crate::player::event_qte_state::enter_slow(crate::player::blade_states::event_kind_330(true, event));
            crate::player::zangeki_writers::apply_enter_slow(kind, b, &self.blade_params, &mut self.slow, blade::event_qte::ENTER_EASE);
        }
        // `0x00BCDBC0`: the context's event fields, kind `+0x330` and the
        // child request (event `0x24`: `ZangekiIdle` via `+0xDC`).
        let _ = crate::player::event_qte_state::event_enter(&mut self.zctx, true, event);
        // The exe's event QTE never enters `ZangekiReady` (its enter asks for
        // the child itself), so the Ready enter flags `zangeki_enter` set are
        // not there (`0x00BF1210` itself writes `+0x300` = 0).
        self.zctx.f2f8 = false;
        self.zctx.f300 = false;
        self.blade_idle();
        out.sounds
    }

    /// The event QTE's end (`0x00BFDBD0` once its target `Et000d` sets
    /// `+0x87C`): the slow stops (`0x00B7AA80`, then `0x00B85350(0, 1, 1)`),
    /// Blade Mode is left (`0x00D82510(0xB, 100)`; exit `0x00BCE980`: kind
    /// `+0x40C8` = 0) and `0x00B95140` puts Raiden back in the return action
    /// — the caller's scripted event. Raiden takes `Et000d`'s rotation at his
    /// own position and the R3 camera reset is asked (`event_arm`).
    pub fn end_event_blade(&mut self) -> Vec<(f32, String)> {
        let mut sounds = Vec::new();
        self.event_arm_end();
        // The execute's end path (`+0x500` = 0, `DAT_01BEA9A0` = 0, `+0x32C`
        // = 1) and the exit `0x00BCE980` (kind `+0x330` = 0x26).
        if self.blade.as_ref().is_some_and(|b| b.event.is_some()) {
            crate::player::event_qte_state::exec_flags(&mut self.zctx, true);
            crate::player::event_qte_state::event_exit(&mut self.zctx);
        }
        // `0x00DA8810(0)`, `0x00DB3E80(0, 1)` (`crate::camera_blend`).
        self.cam_req.both(0.0, true);
        if self.blade.is_some() {
            self.fx_stops.push(FxStop { est: 0x5F, fade: 10.0, delay: 0.0, ctl: None });
            self.player.angle_pose = None;
            self.player.rings.clear();
            sounds.extend(self.bgm_exit());
        }
        sounds.extend(self.start_scripted(Act::Event));
        sounds
    }
}
