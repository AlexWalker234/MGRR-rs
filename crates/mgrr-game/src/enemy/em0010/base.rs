use super::*;

impl Soldier {
    /// `Em0010_startup` (`0x00B53390`) for what R-00 uses: hit points from
    /// the battle parameters (ids 0x37 / 0x38, or 0x33 / 0x34 with `SetFlag`
    /// 0x2000: base + random up to the second), the weapons by `SetType`, the
    /// attack interval (id 0xB1, +2 s with `SetFlag` 0x40), the start routine.
    pub fn new(lib: MotionLib, params: std::sync::Arc<BattleParams>, info: &super::super::set::SetInfo, seed: u64, difficulty: u32) -> Soldier {
        let mut rng = Rng(seed | 1);
        for _ in 0..4 {
            rng.next_u32();
        }
        let (base_id, rand_id) = if info.set_flag & 0x2000 != 0 { (0x33, 0x34) } else { (0x37, 0x38) };
        // Column 4 of the int block holds these values (55 / 10 on Normal),
        // the per-difficulty floats the others.
        let hp = if info.hp > 0 {
            info.hp
        } else {
            super::super::assets::param_hp(&params, base_id, difficulty) + rng.int(0, super::super::assets::param_hp(&params, rand_id, difficulty))
        };
        let weapons = match info.set_type {
            1 => [2, 0],
            2 => [3, 0],
            3 => [1, 2],
            4 => [1, 3],
            6 | 10 | 0xE => [2, 1],
            7 | 0x10 => [3, 1],
            8 => [0, 0],
            0xF => [1, 4],
            0x11 => [6, 0],
            0x12 => [6, 2],
            0x13 => [2, 6],
            _ => [1, 0],
        };
        let mut attack_interval = param_float(&params, 0xB1);
        if info.set_flag & 0x40 != 0 {
            attack_interval += 2.0;
        }
        let d = |v: (f32, f32, f32)| (v.0.to_radians(), v.1.to_radians(), v.2);
        let mut s = Soldier {
            lib,
            motion: MotionPlayer::default(),
            body: Body::new(info.trans),
            yaw: info.rotation,
            action: 0,
            step: 0,
            prev_action: 0,
            timer: 0.0,
            timer2: 0.0,
            attack_cooldown: 0.0,
            attack_interval,
            speed: 1.0,
            face: None,
            caution: Caution::Normal,
            hp,
            max_hp: hp,
            weapons,
            drawn: false,
            set_flag: info.set_flag,
            set_rtn: info.set_rtn,
            initial_rtn: info.initial_rtn,
            reflex: d(info.reflex_view),
            scout: d(info.scout_view),
            caution_mgr: super::super::caution::CautionManager::new(Some(info.reflex_view), Some(info.scout_view)),
            variation: 0,
            hit_dir: 0.0,
            hits: 0,
            death_kind: 0,
            hit_done: Vec::new(),
            params,
            age: 0,
            stunned: 0.0,
            stagger: 30,
            rng,
            ammo: 0,
            fire_timer: 0.0,
            severed: Vec::new(),
            cut_kind: 0,
            cut_sub: 0,
            boxes: None,
            difficulty,
            // The exe draws from the game's generator; a stream of its own
            // here so the soldier's other draws stay as they were.
            datsu_bone: if Rng(seed.rotate_left(21) | 1).next_u32() & 1 == 0 { 0x002 } else { 0x003 },
            aim: 0.0,
            room: [false; 4],
            probe_step: 0,
            probe_timer: 0.0,
            probe_pending: false,
            wall_frames: 0.0,
            blocked: false,
            wait_left: 0.0,
            run_roll: 0,
            fire_state: 0,
            fire_delay: 0.0,
            walk_left: 0.0,
            line_blocked: false,
            guard_rank: match difficulty {
                2 => 1,
                3 | 4 => 2,
                _ => 0,
            },
            guards: 0,
            guard_count: 0,
            guard_every: 0,
            big_hit: false,
            dying: false,
            invuln: 0.0,
            hit_stop: 0.0,
            push: Vec3::ZERO,
            vanish: None,
            die_fx: false,
            ctl_stops: Vec::new(),
            word: 0,
            direct: true,
            limb: Default::default(),
            sheathed: false,
            set_type: info.set_type,
            post: info.trans,
            post_yaw: info.rotation,
            walk_to: info.trans,
            drop_lock: false,
            no_ground: false,
            floor: true,
            floor_point: None,
            wall_hit: false,
            ledge_point: Vec3::ZERO,
            queued: None,
            air_move: Vec3::ZERO,
            was_airborne: false,
            area_point: None,
            blade_cue: None,
            mark: 0,
            mark_frames: 0.0,
            notice_time: 0.0,
            alpha: 1.0,
            hang: Default::default(),
            retreat_pending: false,
            stun_hits: 0,
            stun_window: 0.0,
            stun_effect: 200,
            dead_launch: false,
            busy: false,
        };
        s.ammo = s.magazine();
        s.variation = s.rng.int(0, 2);
        s.guard_every = super::super::assets::param_hp(&s.params, 0x69, difficulty) + s.rng.int(0, super::super::assets::param_hp(&s.params, 0x6A, difficulty));
        // The start routine (`entry.rs`).
        s.start_routine();
        s
    }

    /// Rounds per magazine (battle parameter `0x9B`, `0x00B4D140`).
    pub fn magazine(&self) -> i32 {
        param_int(&self.params, 0x9B, 4).max(1)
    }

    /// The assault rifle (weapon type 2) or the RPG (3) in the main slot.
    pub fn gun(&self) -> Option<ShotKind> {
        match self.weapons[0] {
            2 => Some(ShotKind::Rifle),
            3 => Some(ShotKind::Rocket),
            _ => None,
        }
    }

    /// `Em0010_requestAction` (`0x00B39F00` → `0x00A8CAF0`): the new action
    /// starts at step 0 (the last request of a frame wins).
    pub fn request(&mut self, a: u32) {
        if self.action == action::CUT || (self.action == action::DEATH && a != action::DEATH) {
            return;
        }
        trace!("Em0010 request {:#x} -> {a:#x} (step {}, age {})", self.action, self.step, self.age);
        self.prev_action = self.action;
        self.action = a;
        self.step = 0;
        // `0x00B39F00` clears `+0xDD4` and sets the ground contact on.
        self.drop_lock = false;
        self.no_ground = false;
        // ... and ends the burst (`+0xFC0` = 0) with the gun's effect
        // (`+0xFD0`, fade 10).
        self.fire_state = 0;
        self.ctl_stops.push((ctl::GUN, 10.0));
        // The ledge jump's drift ends with its landing (`0x00B43870` step 3);
        // *inferred*: cleared on any new action so an interrupted jump does
        // not keep drifting.
        self.air_move = Vec3::ZERO;
    }

    /// The soldier's time rate: 0.01 during a hit stop (`0x00A97EF0`).
    pub fn time_scale(&self) -> f32 {
        if self.hit_stop > 0.0 {
            0.01
        } else {
            1.0
        }
    }

    /// `Em0010_requestAction` with a start step.
    pub(super) fn request_step(&mut self, a: u32, step: u32) {
        self.request(a);
        if self.action == a {
            self.step = step;
        }
    }

    pub fn alive(&self) -> bool {
        !matches!(self.action, action::DEATH | action::LEGLESS_DEATH | action::CUT)
    }

    pub fn attacking(&self) -> bool {
        self.action & 0xFFFF_0000 == 0x10000
    }

    /// Plays animation-map unit `id` (`Behavior_requestAnimationByMap`
    /// `0x00AA4080`: id, blend seconds, playback speed).
    pub(super) fn play(&mut self, id: u32, blend: f32, speed: f32) -> bool {
        self.play_flags(id, blend, speed, false)
    }

    /// `play` with the play flag `0x40` (mirrored).
    pub(super) fn play_flags(&mut self, id: u32, blend: f32, speed: f32, mirrored: bool) -> bool {
        let Some(u) = self.lib.map.get(id).cloned() else {
            warn!("Em0010 animation map id {id:#x} missing");
            return false;
        };
        let Some(m) = self.lib.motion(&u.motion) else { return false };
        let seq = self.lib.seq(&u.motion);
        let track = Track { name: u.motion.clone(), motion: m, seq, frame: u.start_frame.unwrap_or(0.0), looping: u.looping, loops: 0, root_scale: Vec3::ONE, mirror: u.mirror != mirrored };
        self.motion.play(track, blend * 60.0);
        self.speed = speed;
        self.hit_done.clear();
        true
    }

    pub(super) fn finished(&self) -> bool {
        self.motion.finished()
    }

    /// The motion's root-motion scale (`FUN_00AC80A0`'s first argument).
    pub(super) fn root_scale(&mut self, s: f32) {
        if let Some(c) = self.motion.cur.as_mut() {
            c.root_scale = Vec3::splat(s);
        }
    }

    /// `+0x18F0`: the target is in sight (the caution manager's suspicion
    /// bit, `+0x134` bit 25).
    pub(super) fn visible(&self) -> bool {
        self.caution_mgr.suspicious
    }

    /// `+0xBE8`: no jump slash (`SetFlag` 0x10).
    pub(super) fn no_jump(&self) -> bool {
        self.set_flag & 0x10 != 0
    }

    /// `0x00A82E80`: the caution state is 3 or 4.
    pub(super) fn searching(&self) -> bool {
        matches!(self.caution_mgr.level, 3 | 4)
    }

    /// `+0x13C8`: the target faces this soldier (its yaw more than 135° from
    /// ours; *inferred* from the field's readers).
    pub(super) fn faced(&self, t: &TargetInfo) -> bool {
        wrap(t.yaw - self.yaw).abs() > 135f32.to_radians()
    }

    /// `0x00B3FF10`'s `+0xDD4` bit 22. Set first; cleared when the target
    /// is out of sight and the navigation has not arrived at the target
    /// point (`0x00AA09C0` with radius 1.5, `0x00A8D380`), or in sight
    /// beyond 20 m (`+0xA8C` > 400) or with a navigation route in the way.
    /// DEVIATION: the port has no navigation mesh: the route is the straight
    /// line (arrived = within 1.5 m) and the route test (`0x00A8D3D0(6)`,
    /// `+0x1920`) is taken as false.
    pub(super) fn update_direct(&mut self, t: &TargetInfo) {
        if !t.present {
            return;
        }
        self.direct = if self.visible() { t.dist2 <= 400.0 } else { t.dist2 < 2.25 };
    }

    /// `0x00B37D40` (see `room`) and the wall check of `0x00B50E00`.
    pub(super) fn probe(&mut self, world: &crate::collision::CollisionWorld, dt: f32) {
        let hips = self.lib.skeleton.bones.iter().find(|b| b.id == 0).map_or(Vec3::Y, |b| b.bind_world);
        let rot = Quat::from_rotation_y(self.yaw);
        let from = self.body.pos + rot * hips;
        let free = |v: Vec3, r: f32| world.sweep_sphere_except(from, r, rot * v, crate::collision::CollisionWorld::invisible_wall).is_none();
        // DEVIATION: the wall check's cast is read as a 1 m forward sphere
        // of 0.1 m from bone 0 (its vectors were not fully decoded); the
        // `+0xDD4` bit 2 gate is not modelled.
        self.wall_hit = !free(Vec3::Z, 0.1);
        self.floor_check(world);
        if self.wall_hit && self.alive() {
            self.wall_frames += dt;
            if self.wall_frames >= 30.0 {
                self.blocked = true;
            }
        } else {
            self.wall_frames = 0.0;
            self.blocked = false;
        }
        self.probe_timer -= dt;
        if self.probe_timer > 0.0 {
            return;
        }
        let step = self.probe_step;
        if step > 0 {
            self.room[(step - 1) as usize] = self.probe_pending;
            self.probe_timer = 60.0;
        }
        let next = match step {
            0 => Some(Vec3::X * 3.0),
            1 => Some(Vec3::Z * -3.0),
            2 => Some(Vec3::X * -3.0),
            3 => Some(Vec3::X * 3.0),
            _ => None,
        };
        match next {
            Some(v) => {
                self.probe_pending = free(v, 0.5);
                self.probe_step += 1;
            }
            None => self.probe_step = 0,
        }
    }

    /// Plays `centre` as a blend node with `minus` / `plus` at −1 / +1
    /// (`FUN_00A9F4C0` + `FUN_00A9F600`), weighted by the aim.
    pub(super) fn play_aim(&mut self, centre: u32, minus: u32, plus: u32, blend: f32, speed: f32) {
        self.play_aim_mirrored(centre, minus, plus, blend, speed, false);
    }

    /// `play_aim` with the play flag `0x40` on the three units (the
    /// armless blends, `+0x1748` bit 1).
    pub(super) fn play_aim_mirrored(&mut self, centre: u32, minus: u32, plus: u32, blend: f32, speed: f32, mirrored: bool) {
        if !self.play_flags(centre, blend, speed, mirrored) {
            return;
        }
        let side = |s: &mut Self, id: u32| -> Option<Track> {
            let u = s.lib.map.get(id).cloned()?;
            let m = s.lib.motion(&u.motion)?;
            let seq = s.lib.seq(&u.motion);
            Some(Track { name: u.motion.clone(), motion: m, seq, frame: u.start_frame.unwrap_or(0.0), looping: u.looping, loops: 0, root_scale: Vec3::ONE, mirror: u.mirror != mirrored })
        };
        if let (Some(left), Some(right)) = (side(self, minus), side(self, plus)) {
            self.motion.lean = Some(Lean::new(left, right, self.aim * LEAN_RANGE));
        }
    }

    /// `0x00B295A0` (rifle) / `0x00B297B0` (RPG): the aim eases 0.1 a frame
    /// toward the pitch from bone 5 to the target × 4/π, clamped to ±1, and
    /// drives the blend node (`FUN_00A947E0`). DEVIATION: bone 5 is taken at
    /// its bind height above the root, the target point at Raiden's feet +
    /// 1.2 m (the exe's `+0x1ABC` / `+0x1AC0` target bone is not traced).
    pub(super) fn update_aim(&mut self, input: &TickIn) {
        let t = input.target;
        if !t.present {
            return;
        }
        let bone = self.lib.skeleton.bones.iter().find(|b| b.id == AIM_BONE).map_or(Vec3::Y * 1.2, |b| b.bind_world);
        let from = self.body.pos + Quat::from_rotation_y(self.yaw) * bone;
        let d = t.pos + Vec3::Y * 1.2 - from;
        let pitch = d.y.atan2(Vec2::new(d.x, d.z).length());
        let want = (pitch * AIM_SCALE).clamp(-1.0, 1.0);
        self.aim += (want - self.aim) * AIM_EASE;
        if let Some(lean) = self.motion.lean.as_mut() {
            lean.param = self.aim * LEAN_RANGE;
        }
    }

    /// The factor on this frame's gravity from the launches' hang time at
    /// the top (`hang.rs`, `0x00AC41B0`).
    pub(super) fn hang_scale(&mut self, dt: f32) -> f32 {
        let next = self.body.vel_y - GRAVITY * dt / 60.0;
        self.hang.step(self.body.vel_y, next, dt)
    }

    /// `FlagsTrack` bit test of the current motion (`0x00A8C760`).
    pub fn flag(&self, bit: u32) -> bool {
        let (f0, f1) = self.motion.flags();
        if bit < 32 {
            f0 & (1 << bit) != 0
        } else {
            f1 & (1 << (bit - 32)) != 0
        }
    }

    /// The vtable +0x308 turn (`0x00A984B0`, as Raiden's) toward `face`.
    pub(super) fn turn(&mut self, rate: f32, threshold: f32, max: f32) {
        if let Some(p) = self.face {
            let d = p - self.body.pos;
            if d.x * d.x + d.z * d.z > 1e-6 {
                self.yaw = turn_toward(self.yaw, d.x.atan2(d.z), rate, max, threshold);
            }
        }
    }

    /// Current attack windows (bones resolved by the caller).
    pub fn active_attacks(&self) -> Vec<(AttackSeq, String)> {
        let Some(t) = &self.motion.cur else { return Vec::new() };
        let s = t.seconds();
        t.seq.attacks.iter().filter(|a| s >= a.start && s <= a.end).map(|a| (*a, t.name.clone())).collect()
    }

    /// `SetWait` (vtable +0x34C, `0x00B45C60`): `+0x1824` = 30, the plain
    /// wait `0xB`, then (the weapon not lost, `+0xFA4`) the weapon's wait:
    /// `0xE` for types 1 / 5 / 6 / 7, `0x20000` rifle, `0x30000` RPG. The
    /// modes `+0x1744` 1 / 2 (`0x60000` / `0x50000`) and the `+0xDDC`
    /// 0x8000 branch (`0x70000`) are not R-00's.
    pub(super) fn set_wait(&mut self) {
        self.wait_left = 30.0;
        // `+0x1744`: the legless / armless waits (`limbless.rs`).
        match self.limb.mode {
            1 => return self.request(action::LEGLESS_WAIT),
            2 => return self.request(action::ARMLESS_WAIT),
            _ => {}
        }
        self.request(action::WAIT_NO_WEAPON);
        // `+0xFA4`: sheathed, the plain wait stays. *Inferred*: in battle
        // the plain wait's think draws (the weapon switch `0x00B3AD10`).
        if self.sheathed {
            if self.caution == Caution::Battle {
                self.request(action::DRAW);
            }
            return;
        }
        match self.weapons[0] {
            1 | 5 | 6 | 7 => self.request(action::COMBAT_WAIT),
            2 => self.request(action::RIFLE_WAIT),
            3 => self.request(action::RPG_WAIT),
            _ => {}
        }
    }

    /// A leg cut off above the foot (a lost foot alone, `R_leg_C`, keeps
    /// the soldier up: kinds 0x11 / 0x12).
    pub fn legless(&self) -> bool {
        self.severed.iter().any(|s| s.contains("_leg_") && !s.ends_with('C'))
    }

    /// Re-arms the soldier's own attack cooldown after an action
    /// (`+0x1088 = +0x18E4 · 60`).
    pub(super) fn arm_attack_cooldown(&mut self) {
        self.attack_cooldown = self.attack_interval * 60.0;
        // `SetFlag` 0x40: 120 frames more (`0x00B44640` and the others).
        if self.set_flag & 0x40 != 0 {
            self.attack_cooldown += 120.0;
        }
    }

    /// `Em0010_canAttack` (`0x00B52800`): own cooldown over and the target
    /// in sight (or within 1.5 m), the jump slash allowed (`+0xBE8`), no
    /// other enemy attacking or nearer. DEVIATION (*inferred*): the gate
    /// `+0xDAE` > 4 / `+0xDB0` is taken as "in battle", the on-screen test
    /// `+0x18E8` as true; the `+0x1B60` = 2 shortcut is not R-00's.
    pub(super) fn can_attack(&self, t: &TickIn) -> bool {
        if self.caution != Caution::Battle || self.no_jump() {
            return false;
        }
        let ok = (self.attack_cooldown <= 0.0 && self.visible()) || t.target.dist2 < 2.25;
        ok && !t.other_attacking
    }
}
