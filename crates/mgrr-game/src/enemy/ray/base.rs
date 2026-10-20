use super::*;

impl Ray {
    /// `0x00AF6E90` (`Em0200` startup) / `0x0054D190` (`Em020a`): hit points
    /// param `0x22` (3000) with `SetType` 0, else `0x23`; the roof body
    /// `0x24` (1500, *inferred*); part pools `0x26` / `0x27` / `0x28`.
    pub fn new(lib: MotionLib, params: Arc<BattleParams>, info: &super::super::set::SetInfo, seed: u64, difficulty: u32) -> Ray {
        let kind = if info.id == RAY01 { RayBody::Ray01 } else { RayBody::Ray02 };
        let mut rng = Rng(seed | 1);
        for _ in 0..4 {
            rng.next_u32();
        }
        let hp_id = match (kind, info.set_type) {
            (RayBody::Ray02, _) => 0x24,
            (_, 0) => 0x22,
            _ => 0x23,
        };
        let hp = if info.hp > 0 { info.hp } else { super::super::assets::param_hp(&params, hp_id, difficulty).max(1) };
        let pools_max = [pool(&params, 0x28, difficulty), pool(&params, 0x26, difficulty), pool(&params, 0x27, difficulty)];
        let mut r = Ray {
            look: look_controllers(kind),
            look_on: false,
            look_hold: 0.0,
            look_front: false,
            look_freeze: false,
            lib,
            motion: MotionPlayer::default(),
            body: Body::new(info.trans),
            yaw: info.rotation,
            action: action::WAIT,
            step: 0,
            boss_flag: true,
            kind,
            set_type: info.set_type,
            difficulty,
            caution: Caution::Normal,
            hp,
            max_hp: hp,
            weak: false,
            timer: 0.0,
            timer2: 0.0,
            count: 0,
            count2: 0,
            count3: 0,
            cooldown: 0.0,
            roar_cooldown: 0.0,
            pattern: [0; 4],
            part_hits: [0; 3],
            hit_now: [false; 3],
            pools: pools_max,
            pools_max,
            legs_half: [false; 2],
            hit_flag: false,
            reactions: 0,
            laser2_used: false,
            eye_fx: false,
            posture: 0.0,
            posture_near: false,
            rng,
            params,
            face: None,
            hit_done: Vec::new(),
            speed: 1.0,
            stunned: 0.0,
            saved: info.trans,
            path: None,
            aim: info.trans,
            aim_vel: Vec3::ZERO,
            marks: Vec::new(),
            world: Vec::new(),
            pose: Pose::default(),
            last_step: (0.0, 0.0),
            missiles: Vec::new(),
            pods: Vec::new(),
            gun_pitch: 0.0,
            side: 0,
            timer3: 0.0,
            action_x: 0.0,
            beam: None,
            slow: None,
            event: None,
            partner_step: 0,
            partner_weight: 0.0,
            hidden: Vec::new(),
            tower: Default::default(),
            cycle: 0,
            stream: false,
            stream_moved: false,
            lane_y: info.trans.y,
            roof_stream: stream::Stream::default(),
            roof: roof_pool::RoofWork::default(),
            newtower: None,
            stream_shots: Vec::new(),
            age: 0,
            flags: Vec::new(),
            fight_time: 0.0,
            lasered: false,
            qte_kind: None,
            qte_delay: 0.0,
            qte_time: 0.0,
            cut_parts: 0,
            cut_region: 0,
            shown: Vec::new(),
            debris: None,
            broke_once: [false; 3],
            effects_out: Vec::new(),
            ctl_fx_out: Vec::new(),
            ctl_stops_out: Vec::new(),
            props_out: Vec::new(),
            raiden_stagger: false,
            body_breaks: 0,
            fx_owned: Vec::new(),
            run: false,
            parried_flag: false,
            hit_target: false,
            blocked_ahead: 0,
            blocked_hold: 0,
            stomp_chain: 0,
            // `0x00AF6E90`: `+0x21DC` = 1 (its clock 0).
            walk_mode: 1,
            walk_mode_time: 0.0,
            walk_time: 0.0,
            leap_from: -1,
            leap_from_prev: -1,
            blend_w: 0.0,
            root_scale: 1.0,
            hop_yaw: 0.0,
            leap_curve: None,
            leap_t: 0.0,
            leap_frames: 60.0,
            leap_prev_t: 0.0,
            blade_area: None,
            fx_stop: Vec::new(),
        };
        // The fight starts with RAY's roar (the entrance cutscene's end,
        // *inferred*: the exe's startup requests the wait `0x05`).
        match kind {
            RayBody::Ray01 if info.set_type == 4 => r.request(action::ARMLESS, 0),
            RayBody::Ray01 => r.request(action::ROAR, 0),
            RayBody::Ray02 => r.request(action::R2_WAIT, 0),
        }
        r.pose_now();
        r
    }

    pub fn alive(&self) -> bool {
        self.action != action::CUT
    }

    /// In an attack (the "attack coming" cue, the BGM's battle state).
    pub fn attacking(&self) -> bool {
        matches!(
            self.action,
            action::CHARGE
                | action::MISSILES
                | action::LASER
                | action::STOMP_R
                | action::STOMP_L
                | action::BARRAGE
                | action::ARM_SLAM
                | action::BLADE_SLAM
                | action::LASER2
                | action::ARM_MISSILES
                | action::TAIL
                | action::TAIL2
                | action::JUMP
                | action::R2_MISSILES
                | action::R2_LASER
                | action::R2_STREAM
                | action::R2_SALVO
                | action::R2_ARM_SHOTS
        )
    }

    /// In a scripted event with Raiden (no hits either way).
    pub fn scripted(&self) -> bool {
        matches!(
            self.action,
            action::QTE
                | action::ARMLESS
                | action::R2_ARM_QTE
                | action::R2_FINAL
                | action::CUT
                | action::EVENT
                | action::PART_HEAD
                | action::PART_TAIL
                | action::PART_LFOOT
                | action::PART_RFOOT
        )
    }

    /// `FUN_00A8CAF0(action, step)`.
    pub fn request(&mut self, a: u32, step: u32) {
        if !self.alive() {
            return;
        }
        self.action = a;
        self.step = step;
    }

    pub(super) fn set_wait(&mut self) {
        let w = if self.kind == RayBody::Ray02 { action::R2_WAIT } else { action::WAIT };
        self.request(w, 0);
    }

    pub(super) fn play(&mut self, id: u32, blend: f32, speed: f32) -> bool {
        let Some(u) = self.lib.map.get(id).cloned() else {
            warn!("Em0200 animation map id {id:#x} missing");
            return false;
        };
        let Some(m) = self.lib.motion(&u.motion) else { return false };
        let seq = self.lib.seq(&u.motion);
        let track = Track { name: u.motion.clone(), motion: m, seq, frame: u.start_frame.unwrap_or(0.0), looping: u.looping, loops: 0, root_scale: Vec3::ONE, mirror: u.mirror };
        self.motion.play(track, blend * 60.0);
        self.speed = speed;
        self.hit_done.clear();
        self.last_step = (0.0, 0.0);
        true
    }

    /// Plays an animation-map unit from a scripted event (`crate::boss`).
    pub fn script_play(&mut self, id: u32, blend: f32, speed: f32) -> bool {
        self.play(id, blend, speed)
    }

    /// An in-engine event plays motion `name` (`Em0200_4f20`): RAY waits in
    /// `action::EVENT` while the motion carries it.
    pub fn script_motion(&mut self, name: &str, blend: f32, speed: f32) -> bool {
        let Some(m) = self.lib.motion(name) else { return false };
        let seq = self.lib.seq(name);
        let track = Track { name: name.to_string(), motion: m, seq, frame: 0.0, looping: false, loops: 0, root_scale: Vec3::ONE, mirror: false };
        self.motion.play(track, blend * 60.0);
        self.speed = speed;
        // A cut RAY stays cut (its halves are pieces): the motion still moves
        // its bones (the partner's locator, RAY's end).
        if self.action != action::CUT {
            self.action = action::EVENT;
        }
        self.step = 0;
        true
    }

    /// The event is over: back to waiting.
    pub fn end_event(&mut self) {
        if self.action == action::EVENT {
            self.set_wait();
        }
    }

    /// The current motion's frame (`0x00A952E0` reads).
    pub fn motion_frame(&self) -> f32 {
        self.frame()
    }

    pub fn motion_finished(&self) -> bool {
        self.finished()
    }

    /// The posture pair (`00xx` far / `02xx` near): `FUN_00A9F4C0` + two
    /// children at positions 0 (far) and 1 (near), the parameter `+0x1D10`
    /// (`0x00AECFE0`). Built on `motion::Lean` with the far motion at its
    /// centre and the near one at +60.
    pub(super) fn play_pair(&mut self, far: u32, near: u32, blend: f32, speed: f32) {
        if !self.play(far, blend, speed) {
            return;
        }
        if let Some(n) = self.track_of(near) {
            let left = self.motion.cur.clone().expect("just played");
            self.motion.lean = Some(Lean::new(left, n, self.posture * LEAN_RANGE));
        }
    }

    /// The motion ended (`0x00A94CE0`): a one-shot at its end, a loop once
    /// it went round (most of RAY's map units loop).
    pub(super) fn finished(&self) -> bool {
        match &self.motion.cur {
            Some(t) if t.looping => t.loops > 0,
            Some(t) => t.frame >= t.last_frame(),
            None => true,
        }
    }

    /// The motion ended (`0x00A94CE0`): the end of a one-shot, a loop's wrap.
    pub(super) fn motion_end(&mut self) -> bool {
        match &mut self.motion.cur {
            Some(t) if t.looping => {
                if t.loops > 0 {
                    t.loops = 0;
                    true
                } else {
                    false
                }
            }
            Some(t) => t.frame >= t.last_frame(),
            None => true,
        }
    }

    pub fn flag(&self, bit: u32) -> bool {
        let (f0, f1) = self.motion.flags();
        if bit < 32 {
            f0 & (1 << bit) != 0
        } else {
            f1 & (1 << (bit - 32)) != 0
        }
    }

    /// The motion crossed `frame` in its last step (`0x00A952E0`).
    pub(super) fn crossed(&self, frame: f32) -> bool {
        let (a, b) = self.last_step;
        a < frame && frame <= b
    }

    pub(super) fn frame(&self) -> f32 {
        self.motion.frame()
    }

    /// vtable +0x308 toward the target.
    pub(super) fn turn(&mut self, rate: f32, threshold: f32, max: f32) {
        if let Some(p) = self.face {
            self.turn_to(p, rate, threshold, max);
        }
    }

    pub(super) fn turn_to(&mut self, p: Vec3, rate: f32, threshold: f32, max: f32) {
        let d = p - self.body.pos;
        if d.x * d.x + d.z * d.z > 1e-6 {
            self.yaw = turn_toward(self.yaw, d.x.atan2(d.z), rate, max, threshold);
        }
    }

    pub(super) fn root(&self) -> Mat4 {
        Mat4::from_rotation_translation(Quat::from_rotation_y(self.yaw), self.body.pos)
    }

    /// `0x00AC80A0(scale, 1)`: the root motion's translation scale this
    /// frame (the charge's speed, the stomps' 0.9).
    pub(super) fn set_root_scale(&mut self, scale: f32) {
        self.root_scale = scale;
        if let Some(t) = self.motion.cur.as_mut() {
            t.root_scale = Vec3::splat(scale);
        }
    }

    /// A bone's matrix in model space (the last pose).
    pub fn bone(&self, id: i16) -> Option<Mat4> {
        self.lib.skeleton.index_of(id).and_then(|i| self.world.get(i).copied())
    }

    /// A bone's world position.
    pub fn bone_pos(&self, id: i16) -> Option<Vec3> {
        self.bone(id).map(|m| self.root().transform_point3(m.w_axis.truncate()))
    }

    /// The bones' world frames for attached effects (`fx::attach_of`).
    pub fn attach(&self) -> std::sync::Arc<mgrr_fx::sim::Attach> {
        let root = self.root();
        let mut bones: Vec<(i16, Mat4)> = self.lib.skeleton.bones.iter().zip(&self.world).map(|(b, w)| (b.id, root * *w)).collect();
        bones.sort_by_key(|b| b.0);
        bones.dedup_by_key(|b| b.0);
        std::sync::Arc::new(mgrr_fx::sim::Attach { root, bones })
    }

    /// A bone's world matrix.
    pub fn bone_world(&self, id: i16) -> Option<Mat4> {
        self.bone(id).map(|m| self.root() * m)
    }

    pub(super) fn pose_now(&mut self) {
        let mut pose = std::mem::take(&mut self.pose);
        self.motion.pose(&self.lib.skeleton, &mut pose);
        // The pod gun's pitch on top of its motion (bone `0x12` `+0x90`).
        if self.gun_pitch != 0.0 {
            if let Some(b) = self.lib.skeleton.index_of(GUN_BONE).and_then(|i| pose.bones.get_mut(i)) {
                b.rotation *= Quat::from_rotation_x(self.gun_pitch);
            }
        }
        // `0x00A15310`: the look-at rotations in the bones' own frames.
        if self.look_on {
            for c in &self.look {
                if let Some(b) = self.lib.skeleton.index_of(c.bone).and_then(|i| pose.bones.get_mut(i)) {
                    b.rotation *= c.rotation();
                }
            }
        }
        self.lib.skeleton.world_matrices(&pose, &mut self.world);
        self.pose = pose;
    }

    /// Attack windows of the current motion: the `No`s vtable 76
    /// (`0x00AEBA00`) turns into hit kinds (4 → `0xAF`, 6 → `0xB0`, 8 →
    /// `0xB1`, 10 → `0xB2`, 0xC → `0xB3`, 0xE → `0xB4`, 0x10 → `0xB5`, 0x12
    /// → `0xB7`, 0x14 → `0xB8`, 0x16 → `0xB3`, 0x18 → `0x147`) and the
    /// "attack coming" areas (`No` 0). The shape-4 `No` 3 ground areas of
    /// the slams have no hit kind: skipped.
    pub fn active_attacks(&self) -> Vec<(AttackSeq, String)> {
        if self.scripted() {
            return Vec::new();
        }
        let Some(t) = &self.motion.cur else { return Vec::new() };
        let s = t.seconds();
        t.seq.attacks.iter().filter(|a| s >= a.start && s <= a.end && hit_kind(a.no).is_some()).map(|a| (*a, t.name.clone())).collect()
    }

    /// No room behind for a leap (`0x00AED900(-40)`: a probe 40 m back at
    /// 8 m height; *inferred* as a ray against the stage).
    pub(super) fn blocked_behind(&self, world: &crate::collision::CollisionWorld) -> bool {
        let back = -Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos());
        world.raycast_except(self.body.pos + Vec3::Y * 8.0, back, 40.0, crate::collision::CollisionWorld::invisible_wall).is_some()
    }
}
