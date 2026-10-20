use super::*;

impl Controller {
    /// `0x00B86B00` (Raiden's weapon kind 0, no Ripper Mode): the strong
    /// button (or its buffer) with `strong_ok` → `0x5C`, or `0x5D` after a
    /// strong this jump (flag bit 2, not bit 3) — not ported, nothing then;
    /// with the stick past 300 and skill `0x2000` the directional `0x5E` (the
    /// skill is not owned on a new save: not ported). Then the light button
    /// (or buffer) with `light_ok`, the string not ended, and no light this
    /// jump unless `again` → `0x5B`; a light from the jump / fall (`again`
    /// false) starts the string over.
    pub(super) fn air_attack_choice(&self, pad: &PadState, light_ok: bool, again: bool, strong_ok: bool) -> Option<u32> {
        let w = self.air_attack;
        let strong = pad.pressed(action::STRONG_ATTACK) || self.work.pad.counters.strong_press > 0;
        let light = pad.pressed(action::LIGHT_ATTACK) || self.work.pad.counters.light_press > 0;
        if strong && strong_ok {
            if w.flags & 4 == 0 {
                return Some(0x5C);
            }
            if w.flags & 8 == 0 {
                return Some(0x5D);
            }
        }
        if light && light_ok && !w.light_done && (w.flags & 2 == 0 || again) {
            return Some(0x5B);
        }
        None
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

    /// `0x00B8CED0(reach, stop, vrate, vmax)`: toward the attack target's
    /// point (turn 0.2 / 0.1° / 30°); in the `Flag0` bit-5 window, a metre
    /// lower (turn 0.1 / 0.01° / 5°), and when it is between the lowest and
    /// the highest (`+0x26CC` / `+0x26D0`) above Raiden's waist (+0.5 m) and
    /// within `reach · +0x26C4` horizontally: the displacement toward it,
    /// (horizontal distance − `stop`) · 0.15 · `+0x26C4` long, its vertical
    /// part the height difference · `vrate · +0x26C8` within ±`vmax ·
    /// +0x26C8`. *Inferred*: the target's `+0x1380` / `+0x1384` (radius and
    /// reach of its part) taken as 0; the target is the auto / lock-on
    /// target's point.
    pub(super) fn attack_homing(&mut self, target: Vec3, reach: f32, stop: f32, vrate: f32, vmax: f32) {
        let [r198, r199, hi, lo] = self.blade_params.homing;
        self.homing = Vec3::ZERO;
        let me = self.body.pos + Vec3::Y * 0.5;
        let d0 = target - self.body.pos;
        self.yaw = turn_toward(self.yaw, d0.x.atan2(d0.z), 0.2, 0.523_598_8, 0.001_745_329_2);
        let (f0, _) = self.player.flags();
        if f0 & FLAG_HOMING == 0 {
            return;
        }
        let p = target - Vec3::Y;
        let d = p - me;
        self.yaw = turn_toward(self.yaw, d.x.atan2(d.z), 0.1, 0.087_266_46, 0.000_174_532_92);
        let reach = reach * r198;
        if !(d.y <= hi && d.y > lo) || d.x * d.x + d.z * d.z > reach * reach {
            return;
        }
        let vy = (d.y * vrate * r199).clamp(-vmax * r199, vmax * r199);
        let s = Vec2::new(d.x, d.z).length() - stop;
        if s <= 0.0 {
            return;
        }
        let n = Vec3::new(d.x, vy, d.z).normalize_or_zero() * (s * 0.15 * r198);
        self.homing = Vec3::new(n.x, vy, n.z);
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
            self.attack_homing(t, h.0, h.1, h.2, h.3);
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
