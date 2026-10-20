//! The Gekko's two leg objects (`+0xE54` / `+0xE58`, class `0x01BE9D70`,
//! created by `0x00B70070`) as far as the Gekko's own bodies touch them:
//! the attack permit `+0xBB0` and the flag `+0xBAC`, the corps gate
//! `0x00C158C0` and the second corps cooldown (`EnemyQueries +0x48`,
//! `0x00C272A0`). The leg objects' own update (`0x00B76A90`) is not ported.

use bevy::math::Vec3;

/// The second corps cooldown the legs' permits arm (`0x00C272A0(5.0)`),
/// seconds.
pub const LEG_COOLDOWN_S: f32 = 5.0;

/// Original: 0x00C158C0 (the legs' corps gate): none of the game state bits
/// 0x400 / 0x40000000 / 0x8000000 / 0x20000000 of `DAT_01BEA060` set, and
/// the second cooldown (`+0x48`, frames) run out.
pub fn gate(state_flags: u32, cooldown: f32) -> bool {
    state_flags & 0x6800_0400 == 0 && cooldown <= 0.0
}

/// The legs' state on the Gekko's side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Legs {
    /// The slots `+0xE54` / `+0xE58` hold a leg (*inferred*: both are
    /// created at startup and never cleared; the slot's removal was not
    /// traced).
    pub present: [bool; 2],
    /// `+0xBB0`: the leg may attack.
    pub attack: [bool; 2],
    /// `+0xBAC`.
    pub bac: [bool; 2],
}

impl Default for Legs {
    fn default() -> Self {
        Self { present: [true; 2], attack: [false; 2], bac: [false; 2] }
    }
}

impl Legs {
    /// Original: 0x00B66B20 (the request's part): each leg's permit
    /// cleared, `+0xBAC` set.
    pub fn on_request(&mut self) {
        for i in 0..2 {
            if self.present[i] {
                self.attack[i] = false;
                self.bac[i] = true;
            }
        }
    }

    /// Original: 0x00B60AB0 (vt+0xFC, pause): both flags cleared.
    pub fn pause(&mut self) {
        for i in 0..2 {
            if self.present[i] {
                self.attack[i] = false;
                self.bac[i] = false;
            }
        }
    }

    /// Original: 0x00B60B10 (vt+0x100, resume): `+0xBAC` set again.
    pub fn resume(&mut self) {
        for i in 0..2 {
            if self.present[i] {
                self.bac[i] = true;
            }
        }
    }

    /// Original: 0x00B621D0 / 0x00B62330 / 0x00B6D6D0 (the legless bodies'
    /// tail): through the gate both legs may attack and the cooldown is
    /// armed once. Returns whether it was armed.
    pub fn permit_both(&mut self, gate_open: bool) -> bool {
        if !gate_open {
            return false;
        }
        for i in 0..2 {
            if self.present[i] {
                self.attack[i] = true;
            }
        }
        true
    }

    /// Original: 0x00B60BC0 (the idle wait's part, unless `+0xE6C` bit
    /// 0x4000): each leg tests the gate in turn, so after the first one
    /// arms the cooldown the second finds it running. Returns whether it
    /// was armed.
    pub fn permit_each(&mut self, state_flags: u32, cooldown: f32) -> bool {
        let mut cd = cooldown;
        let mut armed = false;
        for i in 0..2 {
            if self.present[i] && gate(state_flags, cd) {
                self.attack[i] = true;
                cd = LEG_COOLDOWN_S * 60.0;
                armed = true;
            }
        }
        armed
    }
}

/// Original: 0x00B67D50 (the walk goal `+0x1890` and `+0x18D0`): the
/// radius is 4 m while walking (`0x40002`), else 1.5 m. *Inferred*: the
/// navigation arrival (`0x00AA09C0` + `0x00A8D380`, the route's arrived
/// flag) is taken as the horizontal distance to the goal under the radius
/// (the rewrite has no navigation work for the Gekko).
pub fn goal_reached(pos: Vec3, goal: Vec3, walking: bool) -> bool {
    let r = if walking { 4.0 } else { 1.5 };
    let (dx, dz) = (goal.x - pos.x, goal.z - pos.z);
    dx * dx + dz * dz < r * r
}

/// Original: 0x00B61730 (vt slot: the aim point): the Gekko's position
/// 1.5 m up.
pub fn aim_point(pos: Vec3) -> Vec3 {
    pos + Vec3::Y * 1.5
}

/// Original: 0x00B62EB0 (exec 0x10001, the nudge): within
/// (4 + √`DAT_01646208`)² = 49 m² of the target and with time left, the
/// look-at yaws `+0x8F0..+0x8FC` move by −90° on the first loop and +90°
/// on the second (the yaw offset of the turn), else 0.
pub fn alert_nudge(dist2: f32, timer: f32, loops: u32) -> f32 {
    // `DAT_01646208` = 9.0 (f64).
    let reach = (9.0f64.sqrt() + 4.0) * (9.0f64.sqrt() + 4.0);
    if f64::from(dist2) > reach || timer <= 0.0 {
        return 0.0;
    }
    match loops {
        1 => -std::f32::consts::FRAC_PI_2,
        2 => std::f32::consts::FRAC_PI_2,
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_flags_and_cooldown() {
        assert!(gate(0, 0.0));
        assert!(!gate(0, 1.0));
        for f in [0x400, 0x4000_0000, 0x0800_0000, 0x2000_0000] {
            assert!(!gate(f, 0.0));
        }
        assert!(gate(0x1, -3.0));
    }

    #[test]
    fn permits() {
        let mut l = Legs::default();
        assert!(l.permit_each(0, 0.0));
        assert_eq!(l.attack, [true, false]);
        l.on_request();
        assert_eq!((l.attack, l.bac), ([false; 2], [true; 2]));
        assert!(l.permit_both(true));
        assert_eq!(l.attack, [true; 2]);
        l.pause();
        assert_eq!((l.attack, l.bac), ([false; 2], [false; 2]));
        l.resume();
        assert_eq!(l.bac, [true; 2]);
        assert!(!l.permit_both(false));
    }

    #[test]
    fn goal_and_nudge() {
        assert!(goal_reached(Vec3::ZERO, Vec3::new(1.0, 5.0, 1.0), false));
        assert!(!goal_reached(Vec3::ZERO, Vec3::new(2.0, 0.0, 0.0), false));
        assert!(goal_reached(Vec3::ZERO, Vec3::new(3.0, 0.0, 0.0), true));
        assert_eq!(aim_point(Vec3::ZERO), Vec3::new(0.0, 1.5, 0.0));
        assert_eq!(alert_nudge(48.0, 1.0, 1), -std::f32::consts::FRAC_PI_2);
        assert_eq!(alert_nudge(48.0, 1.0, 2), std::f32::consts::FRAC_PI_2);
        assert_eq!(alert_nudge(50.0, 1.0, 1), 0.0);
        assert_eq!(alert_nudge(1.0, 0.0, 1), 0.0);
        assert_eq!(alert_nudge(1.0, 5.0, 0), 0.0);
    }
}
