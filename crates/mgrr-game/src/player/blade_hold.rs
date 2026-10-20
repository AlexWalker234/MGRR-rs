//! `ZangekiHold` / `ZangekiReady` execute details (`0x00BE2560`,
//! `0x00BE4D00`) kept out of `blade.rs` (size): the event QTE's stick
//! substitute while the cut stick is centred, and Ready's Blade Mode
//! button release timer.

use bevy::prelude::Vec2;

/// What `ZangekiHold`'s execute reads besides the stick (`0x00BE2560`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HoldInputs {
    /// Raiden's kind `+0x40C8` (`[0x1032]`).
    pub kind_40c8: i32,
    /// The context's event kind `+0x330`.
    pub f330: i32,
    /// The context's `+0x324` / `+0x328` (kind 4's sweep: the angle eases
    /// 45° → −45° as `+0x324` runs 0..150 while `+0x328` > 0).
    /// *unresolved*: no writer traced, the port passes 0.
    pub f324: f32,
    pub f328: f32,
    /// Raiden's chance slow frames left `+0x341C` and `DAT_01D61AB0`
    /// (kind 0xC: the angle is `+0x341C / DAT_01D61AB0 × 145°`).
    /// *unresolved*: `DAT_01D61AB0`'s writers are event set-ups
    /// (`0x00864DD0`, `0x008A91A0`, `0x00BE8F50`, `0x00BFFF20`, ...) the
    /// port does not run, so it passes 0 (no turn).
    pub chance_left: f32,
    pub chance_total: f32,
    /// Raiden's motion frame, rounded (`0x00A959F0(0)`): the default
    /// angle in degrees.
    pub motion_frame: f32,
}

/// `0x00BE2560`'s base vector, turned about Z by the event angle
/// (`D3DXMatrixRotationZ` + `D3DXVec3TransformNormal`, row vectors).
const BASE_Y: f32 = -1000.0;

/// `0x00BE2560`: the stick is centred when `|cut stick| × 0.001 < 0.1`.
pub const CENTRED: f32 = 0.1;

/// Original: 0x00BE2560 (ZangekiHold execute, event QTE branch with the
/// cut stick centred): the stick the hold uses instead, and whether the
/// pose angle is taken from it this frame (`true`) or, as with a pushed
/// stick, from the previous frame's stick (`+0x60` / `+0x68`).
///
/// Raiden's kind 0xF (on parts): (1000, −1000), previous-frame angle.
/// Kind 0xC: (0, −1000) turned by `+0x341C / DAT_01D61AB0 × 145°` (unturned
/// when `DAT_01D61AB0` ≤ 0). Otherwise by the context's `+0x330`: 3 / 0x1C
/// 90°; 4 the sweep (unturned while `+0x328` ≤ 0); 0xB / 0xD / 0x10 / 0x1B
/// −90°; 0xE / 0x11 / 0x14 45°; 0xA / 0x15 −45°; 0x16 −30°; 0x12 0°; any
/// other the rounded motion frame in degrees. Returns None for a pushed
/// stick (no substitute).
pub fn event_centre_stick(s: Vec2, h: &HoldInputs) -> Option<(Vec2, bool)> {
    if (s * 0.001).length() >= CENTRED {
        return None;
    }
    if h.kind_40c8 == 0xF {
        return Some((Vec2::new(1000.0, -1000.0), false));
    }
    let deg = if h.kind_40c8 == 0xC {
        (h.chance_total > 0.0).then(|| h.chance_left / h.chance_total * 145.0)
    } else {
        match h.f330 {
            3 | 0x1C => Some(90.0),
            4 => (h.f328 > 0.0).then(|| {
                let t = h.f324 * (1.0 / 150.0);
                (1.0 - t) * 45.0 - 45.0 * t
            }),
            0xB | 0xD | 0x10 | 0x1B => Some(-90.0),
            0xE | 0x11 | 0x14 => Some(45.0),
            0xA | 0x15 => Some(-45.0),
            0x16 => Some(-30.0),
            0x12 => Some(0.0),
            _ => Some(h.motion_frame.round()),
        }
    };
    let v = match deg {
        // Row vector (0, −1000, 0) times RotationZ(a).
        Some(d) => {
            let (sn, cs) = d.to_radians().sin_cos();
            Vec2::new(-BASE_Y * sn, BASE_Y * cs)
        }
        None => Vec2::new(0.0, BASE_Y),
    };
    Some((v, true))
}

/// `0x00BE2560` / `0x00BB5FA0`: the event kind 0xF (`+0x330`) mirrors the
/// cut stick before the hold reads it.
pub fn hold_stick_in(s: Vec2, f330: i32) -> Vec2 {
    if f330 == 0xF { -s } else { s }
}

/// Ready's Blade Mode button release timer (`0x00BE4D00`, context `+0x84`).
pub const READY_RELEASE: f32 = 5.0;

/// Original: 0x00BE4D00 (ZangekiReady execute, the release timer): while
/// the Blade Mode button (`+0xE50`) is not held the timer counts up by the
/// rate `0x00E049B0` gives (the world rate, as the ready slow's own call),
/// capped at 5; reaching the cap clears the context's `+0x300`. Holding the
/// button resets it. Returns true when `+0x300` is cleared this frame.
pub fn ready_release(timer: &mut f32, held: bool, rate: f32) -> bool {
    if held {
        *timer = 0.0;
        return false;
    }
    *timer += rate;
    if *timer > READY_RELEASE {
        *timer = READY_RELEASE;
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn angle(v: Vec2) -> f32 {
        crate::player::blade::hold_angle(v)
    }

    #[test]
    fn pushed_stick_has_no_substitute() {
        assert!(event_centre_stick(Vec2::new(0.0, 100.0), &HoldInputs::default()).is_none());
    }

    #[test]
    fn centred_event_kinds() {
        let h = |f330| HoldInputs { f330, ..Default::default() };
        let (v, now) = event_centre_stick(Vec2::ZERO, &h(0x12)).unwrap();
        assert!(now);
        assert!((v - Vec2::new(0.0, -1000.0)).length() < 1e-3);
        let (v, _) = event_centre_stick(Vec2::ZERO, &h(3)).unwrap();
        assert!((v - Vec2::new(1000.0, 0.0)).length() < 1e-2);
        let (v, _) = event_centre_stick(Vec2::ZERO, &h(0xD)).unwrap();
        assert!((v - Vec2::new(-1000.0, 0.0)).length() < 1e-2);
        // Kind 4 with +0x328 = 0: unturned.
        let (v, _) = event_centre_stick(Vec2::ZERO, &h(4)).unwrap();
        assert_eq!(v, Vec2::new(0.0, -1000.0));
        let k4 = HoldInputs { f330: 4, f324: 75.0, f328: 1.0, ..Default::default() };
        assert!((event_centre_stick(Vec2::ZERO, &k4).unwrap().0 - Vec2::new(0.0, -1000.0)).length() < 1e-2);
        // Default: the motion frame in degrees.
        let d = HoldInputs { f330: 0x26, motion_frame: 30.2, ..Default::default() };
        let (v, _) = event_centre_stick(Vec2::ZERO, &d).unwrap();
        assert!((v - Vec2::new(500.0, -866.025)).length() < 1e-1);
        // The angles they give: 0x12 → 0°, 3 → about 90°.
        assert!(angle(Vec2::new(0.0, -1000.0)).abs() < 1e-3);
    }

    #[test]
    fn on_parts_and_chance() {
        let p = HoldInputs { kind_40c8: 0xF, ..Default::default() };
        assert_eq!(event_centre_stick(Vec2::ZERO, &p), Some((Vec2::new(1000.0, -1000.0), false)));
        let c = HoldInputs { kind_40c8: 0xC, chance_left: 0.0, chance_total: 0.0, ..Default::default() };
        assert_eq!(event_centre_stick(Vec2::ZERO, &c), Some((Vec2::new(0.0, -1000.0), true)));
        assert_eq!(hold_stick_in(Vec2::new(1.0, 2.0), 0xF), Vec2::new(-1.0, -2.0));
    }

    #[test]
    fn ready_release_clears_after_five() {
        let mut t = 0.0;
        for _ in 0..5 {
            assert!(!ready_release(&mut t, false, 1.0));
        }
        assert!(ready_release(&mut t, false, 1.0));
        assert_eq!(t, READY_RELEASE);
        assert!(!ready_release(&mut t, true, 1.0));
        assert_eq!(t, 0.0);
    }
}
