use super::*;

impl Soldier {
    /// One 60 Hz tick: sight, the action, motion + root motion, the capsule.
    pub fn tick(&mut self, input: &TickIn) -> TickOut {
        let mut out = TickOut::default();
        let dt = input.time;
        self.age += 1;
        self.busy = input.blade_mode;
        // `0x00B50E00`: the stun hit window (`knockback.rs`).
        let mut stun = knockback::StunCount { hits: self.stun_hits, window: self.stun_window, effect: self.stun_effect };
        stun.tick(dt);
        self.stun_hits = stun.hits;
        self.stun_window = stun.window;
        // Real frames (the time scale only slows the soldier).
        let frame = dt / self.time_scale();
        if self.hit_stop > 0.0 {
            self.hit_stop -= frame;
        }
        if self.invuln > 0.0 {
            self.invuln -= dt;
        }
        if self.die_fx {
            self.die_fx = false;
            out.sounds.push((0.0, "em0010_se_dmg_spark_death".into()));
            out.ctl_fx.push(CtlFx::new(2, ctl::DEATH));
        }
        // `0x00B346D0`: the vanish when the dying timer runs out.
        if let Some(v) = self.vanish.as_mut() {
            *v -= dt;
            if *v <= 0.0 && self.action != action::CUT {
                self.vanish_now(&mut out);
            }
        }
        self.tick_blade_cue(dt);
        if self.attack_cooldown > 0.0 {
            self.attack_cooldown -= dt;
        }
        if self.stunned > 0.0 {
            self.stunned -= dt;
        }
        self.wait_left -= dt;
        if self.fire_delay > 0.0 {
            self.fire_delay -= dt;
        }
        if self.alive() && !self.drop_lock {
            self.perceive(input, &mut out);
            self.probe(input.world, dt);
            self.update_direct(&input.target);
        }
        // The blade's thinks (`0x00B5F130` → `0x00B5D0A0`, by the action)
        // run before the action (they test step 0 = the action's first
        // frame).
        // The limbless modes have their own thinks (`limbless.rs`).
        let limbless = self.limb.mode != 0;
        if self.alive() && limbless {
            self.think_limbless(input);
        }
        // The walks' thinks `0x00B41BB0` / `0x00B45AA0` sit in every weapon's
        // think table (`ledge.rs`).
        if self.alive() && !limbless && matches!(self.action, action::WALK_POST | action::HUNT) {
            self.think_walk_ledge();
        }
        if self.alive() && !limbless && self.weapons[0] == 1 {
            self.think(input, &mut out);
        }
        if self.alive() && !limbless && self.gun().is_some() {
            self.line_blocked = self.line_of_fire_blocked(input);
            self.think_gun(input, &mut out);
        }
        self.execute(input, &mut out);
        if self.alive() && self.gun().is_some() {
            self.update_aim(input);
        }
        // Motion step (root motion moves and turns the body).
        let mut sounds = Vec::new();
        let root = self.motion.step(self.speed * dt, &mut sounds);
        out.sounds.extend(sounds);
        if self.motion.aux.iter().any(|a| a.layer == 2 && a.track.finished()) {
            self.motion.fade_aux(2, 0.0);
        }
        self.yaw = wrap(self.yaw + root.yaw);
        let delta = Quat::from_rotation_y(self.yaw) * root.translation;
        if self.action != action::CUT {
            let push = self.push * dt + self.air_move * dt;
            self.push *= 0.7f32.powf(dt);
            if self.no_ground {
                // Ground contact off (`vt+0x314`): the animation's height
                // moves the body, no gravity.
                physics::move_shape(input.world, &CAPSULE, &mut self.body, Vec3::new(delta.x + push.x, 0.0, delta.z + push.z), dt / 60.0, 0.0);
                self.body.pos.y += delta.y;
                self.body.vel_y = 0.0;
                self.body.grounded = false;
            } else {
                let gravity = GRAVITY * self.hang_scale(dt);
                physics::move_shape(input.world, &CAPSULE, &mut self.body, Vec3::new(delta.x + push.x, 0.0, delta.z + push.z), dt / 60.0, gravity);
            }
        }
        out.retreat = std::mem::take(&mut self.retreat_pending);
        // Dead and gone, or cut (its halves are pieces now).
        if (self.action == action::DEATH && self.step >= 4) || self.action == action::CUT {
            out.remove = true;
            // A body cut apart: the cut message → `0xB0002` (`0x00B3B110`),
            // whose first step (`0x00B3F940`) vanishes and drops at once.
            if self.action == action::CUT {
                out.drop_item = true;
            }
        }
        out.ctl_stops.append(&mut self.ctl_stops);
        out
    }

    /// Original: 0x00B346D0 (Em0010_vanish)
    ///
    /// `0x00B346D0` (from `0x00B3F940` when the dying timer runs out, or the
    /// death's step 2): the vanish sounds and effect 3, the item drop, the body
    /// gone (`0x00B2AA90` hides it; the exe deletes it 180 frames later). Once.
    pub(super) fn vanish_now(&mut self, out: &mut TickOut) {
        if self.action == action::DEATH && self.step >= 4 {
            return;
        }
        self.vanish = None;
        // The death effects end first (`+0x1170` fade 9, `+0x10C0` fade 10);
        // the vanish EST 3 goes on no controller; then `+0xE90` (fade 1).
        out.ctl_stops.push((ctl::DEATH2, 9.0));
        out.ctl_stops.push((ctl::DEATH, 10.0));
        out.sounds.push((0.0, "em0010_se_dmg_vanish".into()));
        out.sounds.push((0.0, "em0010_se_dmg_spark_explosion".into()));
        out.ctl_fx.push(CtlFx::new(3, 0));
        out.drop_item = true;
        out.remove = true;
        out.ctl_stops.push((ctl::HIT, 1.0));
        self.request(action::DEATH);
        self.step = 4;
    }

    /// Sight → caution state and the callbacks (`0x00B48ED0` notice,
    /// `0x00B48F90` found).
    pub(super) fn perceive(&mut self, input: &TickIn, out: &mut TickOut) {
        use super::super::caution::{CautionEvent, Sight, TARGET_HEIGHT};
        let t = &input.target;
        if !t.present || self.age < 2 {
            return;
        }
        // The eye (*inferred*: 1.6 m above the feet at the body's yaw; the
        // exe uses its head bone `+0x44` and that bone's yaw) and the line of
        // sight to the middle of the target's body.
        let eye = self.body.pos + Vec3::Y * 1.6;
        let mid = t.pos + Vec3::Y * (TARGET_HEIGHT * 0.5);
        let d = mid - eye;
        let len = d.length();
        let visible = len < 0.01 || input.world.raycast_except(eye, d / len, len, crate::collision::CollisionWorld::invisible_wall).is_none();
        let sight = Sight { eye, yaw: self.yaw, pitch: 0.0, target: t.pos, visible };
        if self.caution == Caution::Battle {
            // In battle only the sight bit changes (`0x00A89560` at level 4).
            self.caution_mgr.update(&sight, input.time);
            return;
        }
        // `0x00A88C40` (sight sharing, owner `SetFlag` 0x8000): a flagged
        // comrade inside a cone (its feet to 1.7 m up, line of sight) →
        // battle (`0x00A88080(1)`).
        if self.set_flag & 0x8000 != 0 && self.caution_mgr.level < 4 {
            for &c in input.comrades {
                let m = c + Vec3::Y * 0.85;
                let d = m - eye;
                let len = d.length();
                let vis = len < 0.01 || input.world.raycast_except(eye, d / len, len, crate::collision::CollisionWorld::invisible_wall).is_none();
                let s = Sight { eye, yaw: self.yaw, pitch: 0.0, target: c, visible: vis };
                if self.caution_mgr.sees(&s, super::super::caution::COMRADE_HEIGHT) {
                    out.shared_sight = true;
                    self.caution_mgr.battle();
                    self.found(out);
                    return;
                }
            }
        }
        match self.caution_mgr.update(&sight, input.time) {
            Some(CautionEvent::Notice) => {
                // `Em0010_onNotice` (`0x00B48ED0`): action 4; the level-2
                // entry (`0x00A87430`) tells the corps (message 1).
                self.caution = Caution::Notice;
                self.face = Some(t.pos);
                self.request(action::NOTICE);
                out.group_msg = Some(1);
            }
            Some(CautionEvent::Alert) => self.caution = Caution::Notice,
            Some(CautionEvent::Battle) => self.found(out),
            None => {}
        }
    }

    /// The found / battle callback (`0x00B48F90`): `SetWait` into the combat
    /// wait, the "found" voice.
    pub fn found(&mut self, out: &mut TickOut) {
        if self.caution == Caution::Battle || !self.alive() {
            return;
        }
        self.caution = Caution::Battle;
        self.caution_mgr.set_level(4);
        if self.action & 0xFFFF_0000 != 0xA0000 {
            // `+0xFA4` set (sheathed): the draw `0x1F`, else `SetWait`.
            if self.sheathed {
                self.request(action::DRAW);
            } else {
                self.set_wait();
            }
        }
        self.note_area_point();
        out.sounds.push((0.0, "em0010_vo_line_found_1st".into()));
        // The level-4 entry (`0x00A87550` with its send flag) tells the
        // corps (message 2, `0x00A85670` + `0x00A85780`).
        out.group_msg = Some(2);
    }

    /// The group message 1 (`0x00B403F0` → `0x00A883F0(2)` →
    /// `0x00A88180`): a soldier below notice goes to level 2 and looks at
    /// the sender's point (`Em0010_onNotice`); no message is passed on.
    /// `MSG_START_ATTACK` (0xA) in the message handler `0x00B403F0`: by
    /// `InitialRtn` the caution stack gets (4, 600) for 1 / 3 or (3, 600)
    /// for 2, then (5, forever); the soldier runs at the target (action
    /// 0xA). Dead soldiers ignore it (the gate on `+0x4E4`). The `em0150` /
    /// `em0152` branch (`InitialRtn` 6 → `0xD0001`) is not R-00's; the
    /// effect reset `0x00B30B70` is not needed (no effects run then).
    pub fn start_attack(&mut self) {
        if !self.alive() {
            return;
        }
        match self.initial_rtn {
            1 | 3 => self.caution_mgr.search.push(4, 600.0),
            2 => self.caution_mgr.search.push(3, 600.0),
            _ => {}
        }
        self.caution_mgr.search.push(5, -1.0);
        self.request(action::START_ATTACK);
    }

    pub fn notice_from(&mut self, at: Vec3) {
        if !self.alive() || self.caution != Caution::Normal || self.caution_mgr.level >= 2 {
            return;
        }
        self.caution_mgr.set_level(2);
        self.caution = Caution::Notice;
        self.face = Some(at);
        self.request(action::NOTICE);
    }
}
