use super::*;

impl Controller {
    /// `0x00B86B00(light_ok, fresh, strong_ok)` (`fresh` = `!again`), through
    /// [`super::air_request::air_attack_request`] on the sub-weapon kind, the
    /// skill `0x2000` gate (`0x00B86A90`) and the stick. The first action
    /// is returned; `start_air_attack` clears the buffers and `+0x2620` as
    /// the request says (strong: both; light: `+0x2620` only when fresh).
    // DEVIATION: the directional `0x5E` (behaviour `0x00B99D60`,
    // `aerial_attack_5e.rs`) is not started: it has no Controller host yet.
    // Its Raiden vtable callees are identified (`Pl0000::vftable`
    // `0x0169C8EC`: `+0x314` `0x00AC0C90` / `+0x318` `0x00AC0CC0` the proxy
    // `+0x884` / `+0x764`.`+0x104` switch, `+0x324` `0x00B7AD80` = `+0x8A0`
    // (the landing test), `+0x388` `0x00B87BD0` = `blade_in_out::back_to_idle`),
    // but its motion host (`0x00B94790` partial, the `+0x890..+0x898`
    // velocity and `+0x1024` fall on the Controller's body) is not mapped;
    // the choice is made again without it (skill `0x2000` is not owned on a
    // new save, so R-00 free play never reaches it). The sub-weapon actions
    // (handlers listed in docs/re/functions.md, batch 15) have no `Act`:
    // only the 0x5B..0x5D they come with are started.
    pub(super) fn air_attack_choice(&self, pad: &PadState, light_ok: bool, again: bool, strong_ok: bool) -> Option<u32> {
        let w = self.air_attack;
        let kind = self.manager.sub_weapon_kind();
        let skills = self.skills;
        let gate = crate::player::gates_b86::Gate { mode: kind, v1400: self.work.f1400 != 0 }.skill_2000(|m| skills & m != 0);
        let mut i = super::air_request::AirReqIn {
            strong: pad.pressed(action::STRONG_ATTACK) || self.work.pad.counters.strong_press > 0,
            light: pad.pressed(action::LIGHT_ATTACK) || self.work.pad.counters.light_press > 0,
            light_ok,
            fresh: !again,
            strong_ok,
            flags: w.flags,
            light_done: w.light_done,
            gate_2000: gate,
            stick_sq: pad.stick_len2(),
            kind,
            b80980: crate::player::weapons_targeting::manager_mode5_active(kind, self.work.f1400),
            // `0x00B7B200` (the linked object) is not modelled.
            linked_near: false,
        };
        let mut r = super::air_request::air_attack_request(&i)?;
        if r.actions[0] == 0x5E {
            i.gate_2000 = false;
            r = super::air_request::air_attack_request(&i)?;
        }
        r.actions.into_iter().find(|a| (0x5B..=0x5D).contains(a))
    }

    /// Starts the aerial attack `a` the choice gave (the buffers taken; a
    /// strong, or a light from the jump / fall, starts the string over).
    pub(super) fn start_air_attack(&mut self, a: u32, again: bool, pad: &PadState, cam_yaw: f32) {
        if a == 0x5C || a == 0x5D {
            self.work.pad.counters.strong_press = 0;
            self.air_attack.light_next = 0;
        } else {
            self.work.pad.counters.light_press = 0;
            if !again {
                self.air_attack.light_next = 0;
            }
        }
        self.enter(Act::AirAttack { action: a }, pad, cam_yaw);
    }

    /// Original: 0x00B8CED0 (attack homing, `reach, stop, vrate, vmax`) --
    /// toward the aim point (the `+0x1370` part through `0x00C15010`; turn
    /// 0.2, 0.1°..30°); with motion flag 5 up and the target's `vtable
    /// +0x228` true (`0x00AC4B90`: its flag 0x1D clear), toward that point a
    /// metre lower (turn 0.1, 0.01°..5°), and when it is between the lowest
    /// and the highest (`+0x26CC` / `+0x26D0`) above Raiden's waist (+0.5 m)
    /// and within `reach · +0x26C4` horizontally: the displacement toward
    /// it, (horizontal distance − `stop`) · 0.15 · `+0x26C4` long, its
    /// vertical part the height difference · `vrate · +0x26C8` within
    /// ±`vmax · +0x26C8`. Raiden's own `+0x1380` / `+0x1384` widen both
    /// tests; they are only ever zeroed (constructor `0x00AB3590`; the one
    /// other writer, `0x00AF6E90`, is RAY's startup on itself), so they are
    /// left out here.
    pub(super) fn attack_homing(&mut self, target: Vec3, reach: f32, stop: f32, vrate: f32, vmax: f32) {
        let [r198, r199, hi, lo] = self.blade_params.homing;
        self.homing = Vec3::ZERO;
        let me = self.body.pos + Vec3::Y * 0.5;
        let d0 = target - self.body.pos;
        self.yaw = turn_toward(self.yaw, d0.x.atan2(d0.z), 0.2, 0.523_598_8, 0.001_745_329_2);
        let (f0, _) = self.player.flags();
        if f0 & FLAG_HOMING == 0 || self.combat.aim_flag_1d {
            return;
        }
        let p = target - Vec3::Y;
        let d = p - me;
        self.yaw = turn_toward(self.yaw, d.x.atan2(d.z), 0.1, 0.087_266_46, 0.000_174_532_92);
        self.homing = homing_step(d, [r198, r199, hi, lo], reach, stop, vrate, vmax);
    }

    /// The aerial attacks' turn: the homing on the target when there is one
    /// in front of the stick (`0x00B86410`: within ±60° of the stick's
    /// direction, or the stick at rest), else toward the stick past 300
    /// (0.3, 0.1°, 16°).
    pub(super) fn air_attack_turn(&mut self, pad: &PadState, target_yaw: Option<f32>, h: (f32, f32, f32, f32)) {
        let target = self.combat.target.filter(|t| {
            let d = *t - self.body.pos;
            let a = wrap_angle(d.x.atan2(d.z) - self.last_stick_yaw.unwrap_or(self.yaw));
            !(a.abs() > 1.047_197_6 && pad.stick_len2() > 90000.0)
        });
        if let Some(t) = target {
            // The part point when the aim has one; the lock fallback's feet
            // otherwise.
            let p = self.combat.aim.unwrap_or(t);
            self.attack_homing(p, h.0, h.1, h.2, h.3);
        } else if pad.stick_len2() > 90000.0 {
            if let Some(t) = target_yaw {
                self.yaw = turn_toward(self.yaw, t, 0.3, 0.279_252_68, 0.001_745_329_2);
            }
        }
    }

    /// `0x00B94ED0` (the ground actions' and the jump's enter): the
    /// aerial-attack flags and the string cleared.
    pub(super) fn reset_air_attacks(&mut self) {
        // (*Inferred*: the homing displacement, decayed by the object update
        // in every state, is dropped on the ground; the port applies it in
        // the air only.)
        self.homing = Vec3::ZERO;
        self.air_attack.flags = 0;
        self.air_attack.light_done = false;
        self.air_attack.light_next = 0;
    }
}

/// The displacement part of `0x00B8CED0`: `d` is the lowered aim point
/// minus Raiden's waist, `p` the Blade Mode parameter block's homing words
/// (`+0x26C4`, `+0x26C8`, `+0x26D0`, `+0x26CC`).
pub(super) fn homing_step(d: Vec3, p: [f32; 4], reach: f32, stop: f32, vrate: f32, vmax: f32) -> Vec3 {
    let [r198, r199, hi, lo] = p;
    let reach = reach * r198;
    if !(d.y <= hi && d.y > lo) || d.x * d.x + d.z * d.z > reach * reach {
        return Vec3::ZERO;
    }
    let vy = (d.y * vrate * r199).clamp(-vmax * r199, vmax * r199);
    let s = Vec2::new(d.x, d.z).length() - stop;
    if s <= 0.0 {
        return Vec3::ZERO;
    }
    // The exe normalises (dx, vy, dz) (a zero vector becomes (0, 1, 0)),
    // scales it and puts the clamped vertical part back.
    let n = Vec3::new(d.x, vy, d.z).normalize_or_zero() * (s * 0.15 * r198);
    Vec3::new(n.x, vy, n.z)
}

#[cfg(test)]
mod homing_tests {
    use super::*;

    #[test]
    fn homing_step_window_and_clamp() {
        let p = [1.0, 1.0, 3.0, -2.0];
        // Out of reach (4 m), above the window, at the stop distance.
        assert_eq!(homing_step(Vec3::new(5.0, 0.0, 0.0), p, 4.0, 0.8, 0.08, 0.08), Vec3::ZERO);
        assert_eq!(homing_step(Vec3::new(1.0, 3.5, 0.0), p, 4.0, 0.8, 0.08, 0.08), Vec3::ZERO);
        assert_eq!(homing_step(Vec3::new(0.8, 0.0, 0.0), p, 4.0, 0.8, 0.08, 0.08), Vec3::ZERO);
        // 2 m ahead, 1 m up: vertical 0.08 (clamped at vmax), forward
        // (2 − 0.8) · 0.15 along the normalised (2, 0.08, 0).
        let h = homing_step(Vec3::new(2.0, 1.0, 0.0), p, 4.0, 0.8, 0.08, 0.08);
        assert!((h.y - 0.08).abs() < 1e-6);
        let k = 1.2 * 0.15 / (4.0f32 + 0.0064).sqrt();
        assert!((h.x - 2.0 * k).abs() < 1e-6 && h.z == 0.0);
    }
}
