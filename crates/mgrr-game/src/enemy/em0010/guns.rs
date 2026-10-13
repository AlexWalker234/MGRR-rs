use super::*;

/// The gun's effect at the start of a burst / RPG fire (`0x00B46C90(1,
/// +0xFD0)`: EST 1 of the weapon's pack on the weapon, the request id
/// tagged 1 by `0x004039A0`, controller `+0xFD0` by `0x00DFFB20`).
const GUN_FX: CtlFx = CtlFx { id: 1, ctl: ctl::GUN, weapon: true, bone: None };

impl Soldier {
    /// `+0x196C` (`0x00B34080`, the update's line-of-fire cast toward the
    /// target): another enemy in the way. DEVIATION (*inferred*): the cast's
    /// shape is taken as a 0.5 m sphere from 1.2 m up to the target's 1.2 m,
    /// against the other enemies' feet-to-1.8 m bodies.
    pub(super) fn line_of_fire_blocked(&self, input: &TickIn) -> bool {
        let t = &input.target;
        if !t.present {
            return false;
        }
        let a = self.body.pos + Vec3::Y * 1.2;
        let b = t.pos + Vec3::Y * 1.2;
        input.others.iter().any(|&o| crate::combat::segment_distance2(a, b, o, o + Vec3::Y * 1.8) < 0.5 * 0.5)
    }

    /// May fire (`0x00B30D00`): the target in sight, the fire delay
    /// `+0x19DC` over, `+0xBE8` clear, no enemy in the line of fire; when
    /// not, the burst resets (`+0xFC0` = 0). The global flags
    /// (`DAT_01BEA060`) and the player test `0x00AC8410` (Raiden's
    /// `+2000` object) are not modelled.
    pub(super) fn can_shoot(&mut self) -> bool {
        let ok = self.visible() && self.fire_delay <= 0.0 && !self.no_jump() && !self.line_blocked;
        if !ok {
            self.fire_state = 0;
            self.ctl_stops.push((ctl::GUN, 10.0));
        }
        ok
    }

    /// The magazine (`0x9B`, or `0x9C` while the target is in a ninja run).
    pub(super) fn magazine_for(&self, ninja_run: bool) -> i32 {
        if ninja_run {
            param_int(&self.params, 0x9C, 4).max(1)
        } else {
            self.magazine()
        }
    }

    /// The gun thinks by action (`0x00B5D990` rifle / `0x00B5DD90` RPG):
    /// the waits `0x00B57760` / `0x00B57F20`, the walks `0x00B51D50` /
    /// `0x00B47100`, the runs `0x00B57C10` / `0x00B583C0`, the RPG's fire
    /// `0x00B47610`. Not modelled: patrol paths (`+0xB08`, caution 1), the
    /// lost weapon `0x23`, navigation links, the comrade slot `0x1000C`, the
    /// blade switch `0x2000A` (`SetType` 6 / 7) and the weapon switch
    /// `0x00B3AD10`; `+0xDD8` flags taken as clear; `+0xDD4` bit 22 = `direct`.
    pub(super) fn think_gun(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = input.target;
        let rpg = self.gun() == Some(ShotKind::Rocket);
        let (wait, walk, run, turn) = if rpg { (action::RPG_WAIT, &action::RPG_WALK, action::RPG_RUN, &action::RPG_TURN) } else { (action::RIFLE_WAIT, &[action::RIFLE_WALK_FWD, action::RIFLE_WALK_BACK, action::RIFLE_WALK[0], action::RIFLE_WALK[1]], action::RIFLE_RUN, &action::RIFLE_TURN) };
        let deg = |d: f32| d.to_radians();
        let a = self.action;
        if a == wait {
            if self.step == 0 || !t.present {
                return;
            }
            if self.can_shoot() {
                if rpg {
                    return self.request(action::RPG_FIRE);
                }
                if self.burst(input, out) {
                    return;
                }
            }
            if (t.dist2 <= 64.0 && t.abs_rel_yaw < deg(80.0)) || self.line_blocked {
                if !self.line_blocked {
                    if self.room[ROOM_BACK] && self.rng.int(0, 2) == 0 {
                        return self.request(walk[1]);
                    }
                } else {
                    self.walk_left = self.rng.float(1.0, 2.0) * 60.0;
                }
                if self.room[ROOM_NX] && self.rng.int(0, 2) == 0 {
                    return self.request(walk[3]);
                }
                if self.room[ROOM_PX] && self.rng.int(0, 2) == 0 {
                    return self.request(walk[2]);
                }
            }
            // `+0x20008` / `+0x30008` are tested after ±60° and never
            // reached (the exe's order); only with `+0xDD4` bit 22.
            if self.direct && t.rel_yaw > deg(60.0) {
                return self.request(turn[0]);
            }
            if self.direct && t.rel_yaw < deg(-60.0) {
                return self.request(turn[1]);
            }
            if rpg {
                if !self.visible() && t.dist2 <= 2500.0 {
                    self.request(run);
                }
            } else if t.dist2 > 36.0 && ((!self.visible() && t.dist2 <= 2500.0) || (self.visible() && t.dist2 > 900.0)) {
                self.request(run);
            }
        } else if walk.contains(&a) {
            if self.step == 0 {
                return;
            }
            if self.can_shoot() {
                if rpg {
                    return self.request(action::RPG_FIRE);
                }
                if self.burst(input, out) {
                    return;
                }
            }
            if !rpg && t.dist2 > 49.0 && !self.blocked && ((!self.visible() && t.dist2 <= 1600.0) || (self.visible() && t.dist2 > 900.0)) {
                self.request(run);
            }
            if self.walk_left > 0.0 {
                self.walk_left -= input.time;
            }
            let no_room = (a == walk[1] && !self.room[ROOM_BACK]) || (a == walk[3] && !self.room[ROOM_NX]) || (a == walk[2] && !self.room[ROOM_PX]);
            if (self.walk_left <= 0.0 && t.dist2 > 100.0) || no_room {
                self.request(wait);
            }
        } else if a == run {
            if self.caution_mgr.search.top() == Some(2) {
                return;
            }
            if self.step != 0 && self.blocked {
                self.blocked = false;
                let s = if self.rng.int(0, 1) == 0 { walk[2] } else { walk[3] };
                return self.request(s);
            }
            if (rpg || self.visible()) && t.dist2 <= 36.0 && t.abs_rel_yaw < deg(80.0) {
                self.set_wait();
            }
        } else if a == action::RPG_FIRE && self.step != 0 && self.ammo <= 0 {
            // `0x00B47610`: out of rockets → the reload.
            self.attack_cooldown = (self.rng.int(0, 2) + 1) as f32 * 60.0 + if self.set_flag & 0x40 != 0 { 120.0 } else { 0.0 };
            self.request(action::RPG_RELOAD);
        }
    }

    /// The rifle's burst (`0x00B46D20`, states `+0xFC0`): the first round
    /// after param `0x8E` + rand `0x8F` frames, then one every 6 frames
    /// (8 after the target's vtable `+0x1FC`, not modelled), facing the
    /// target; empty → own cooldown 60..180 (+120 with `SetFlag` 0x40),
    /// the reload `0x2000E` and true. Each round plays `0x325` on layer 2.
    pub(super) fn burst(&mut self, input: &TickIn, out: &mut TickOut) -> bool {
        let dt = input.time;
        let mut shared = true;
        match self.fire_state {
            0 => {
                self.fire_timer = param_float(&self.params, 0x8E) + self.rng.float(0.0, param_float(&self.params, 0x8F));
                // `0x00B46C90(1, +0xFD0)`: the gun's EST 1 until the shot.
                out.ctl_fx.push(GUN_FX);
                self.fire_state = 1;
            }
            2 | 3 => {
                self.fire_state = 3;
                shared = false;
                self.fire_timer -= dt;
                if self.fire_timer <= 0.0 && self.ammo > 0 {
                    out.ctl_stops.push((ctl::GUN, 10.0));
                    self.shot_layer(gun::RIFLE_SHOT);
                    out.shots.push(ShotKind::Rifle);
                    self.ammo -= 1;
                    self.fire_timer = 8.0;
                }
            }
            _ => {}
        }
        if shared {
            self.fire_timer -= dt;
            if self.fire_timer <= 0.0 && self.ammo > 0 {
                out.ctl_stops.push((ctl::GUN, 10.0));
                self.shot_layer(gun::RIFLE_SHOT);
                out.shots.push(ShotKind::Rifle);
                self.ammo -= 1;
                self.fire_timer = 6.0;
            }
        }
        if input.target.present {
            self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
        }
        if self.ammo <= 0 && self.fire_timer <= 0.0 {
            self.attack_cooldown = (self.rng.int(0, 2) + 1) as f32 * 60.0 + if self.set_flag & 0x40 != 0 { 120.0 } else { 0.0 };
            self.request(action::RIFLE_RELOAD);
            self.ammo = self.magazine_for(input.target.ninja_run);
            self.fire_state = 0;
            return true;
        }
        false
    }

    /// "RPG FIRE" (`0x00B477B0`): the aim blend node, the warning line, the
    /// rocket after param `0x8E` + rand `0x8F` frames (`0x00B38500` at the
    /// target), then 60 frames (the think's reload comes first, the
    /// magazine being empty). The rocket plays `0x327` on layer 2.
    pub(super) fn rpg_fire(&mut self, input: &TickIn, out: &mut TickOut) {
        match self.step {
            0 => {
                let [m, c, p] = gun::RPG_WAIT;
                self.play_aim(c, m, p, 8.0 / 60.0, 1.0);
                let _ = self.rng.int(3, 6);
                self.timer2 = self.rng.int(1, 3) as f32 * 60.0;
                self.timer = param_float(&self.params, 0x8E) + self.rng.float(0.0, param_float(&self.params, 0x8F));
                out.sounds.push((0.0, "em0010_vo_line_caution_rpg".into()));
                out.ctl_fx.push(GUN_FX);
                self.step = 1;
                self.rpg_fire_step(input, out);
            }
            1 => self.rpg_fire_step(input, out),
            2 => {
                self.step = 3;
                self.timer = 60.0;
                self.rpg_fire_wait(input);
            }
            _ => self.rpg_fire_wait(input),
        }
        if input.target.present {
            self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
        }
    }

    /// A shot's arm motion on layer 2: the layer cleared
    /// (`0x00A94BC0(2, 0)`) and the unit started on it with no blend
    /// (`0x00AA4080(unit, 2, 0, 1, 0x8000010, ..)`). *Inferred*: the
    /// layer ends with its motion (`tick`; the flag 0x10 was not decoded).
    pub(super) fn shot_layer(&mut self, id: u32) {
        self.shot_layer_mirrored(id, false);
    }

    /// `shot_layer` with the play flag `0x40` (the armless shots).
    pub(super) fn shot_layer_mirrored(&mut self, id: u32, mirrored: bool) {
        let Some(u) = self.lib.map.get(id).cloned() else {
            warn!("Em0010 animation map id {id:#x} missing");
            return;
        };
        let Some(m) = self.lib.motion(&u.motion) else { return };
        let seq = self.lib.seq(&u.motion);
        let track = Track { name: u.motion.clone(), motion: m, seq, frame: u.start_frame.unwrap_or(0.0), looping: false, loops: 0, root_scale: Vec3::ONE, mirror: u.mirror != mirrored };
        self.motion.fade_aux(2, 0.0);
        self.motion.play_aux(2, track, 0.0);
    }

    pub(super) fn rpg_fire_step(&mut self, input: &TickIn, out: &mut TickOut) {
        self.timer -= input.time;
        if self.timer <= 0.0 && input.target.present {
            out.ctl_stops.push((ctl::GUN, 10.0));
            self.shot_layer(gun::RPG_SHOT);
            out.shots.push(ShotKind::Rocket);
            self.ammo -= 1;
            self.step = 2;
        }
    }

    pub(super) fn rpg_fire_wait(&mut self, input: &TickIn) {
        self.timer -= input.time;
        if self.timer <= 0.0 {
            self.request(action::RPG_RELOAD);
        }
    }
}
