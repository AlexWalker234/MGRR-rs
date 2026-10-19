//! The event QTE's aim around its target (`0x00BCF3E0`, called by RAY's
//! left-arm event `0x24`, `0x00BFDBD0`, as `(1, 1, 30, 30)`).
//!
//! The event state keeps two angles, `+0x60` and `+0x64` (0 on the enter,
//! `0x00BCDBC0`). Each frame the aim stick (`0x00BBCB90`: `+0x3BD4` /
//! `+0x3BD8`, the cut stick for control types 1 / 3; both negated in event
//! 0xF) turns them: `+0x60 −= x · 0x00DA7570() · 2e-5`, `+0x64 −= y ·
//! 0x00DA7500() · 2e-5` (the camera sensitivity factors, 1 at sensitivity 5
//! without inversion). `+0x64` is held within ± the context's `+0x108`, `+0x60`
//! within ± `+0x104` (degrees; a limit argument of 30 means "the context's";
//! `0x00B89C20` stored 30 / 30 there); an axis argument of 0 zeroes its
//! angle; an angle of exactly 0 becomes 1e-4.
//!
//! Then Raiden (`Pl0000`, the context's `+0xC`) is placed from the
//! target's bone 0 (`0x00A12210(0)`). For event 0x24 the target is
//! `Et000d`: `0x00B7DBE0` put it at Raiden's position with rotation
//! (0, Raiden's yaw, 0), and its motion `9051` keeps bone 0 (parent −1) at
//! the origin, unrotated, so the bone's frame is that placement. With `P`
//! the bone's position, `U` / `X` its up / side axes:
//! * the pivot `C = P + 1.5 U`, `D = P − C`;
//! * `D' = rot(X, −+0x64) · D`; `V = normalize(−D')` ((0, 1, 0) when zero);
//! * the facing `E = rot(V, +0x60) · rot(X, −90°) · D'`;
//! * Raiden's position `C + D'` (`vtable +0x6C`) and the rotation of the
//!   look-at frame from there along `E` with up `V` (`0x00DB6410`: side
//!   `V × dir`, up `dir × side`) as Euler angles (x `atan2(m12, m22)`, y
//!   `asin(−m02)`, z `atan2(m01, m00)`, `vtable +0x88`).
//!
//! So Raiden swings on a 1.5 m radius around a point 1.5 m above where the
//! event started, his up toward that point, turned by `+0x60` about it.
//! (The function also divides `m02` / `m12` by the third row's length and
//! `m01` by the second's; the frames here are orthonormal, so it does not
//! show.)

use bevy::math::{Quat, Vec2, Vec3};

/// `0x016496FC`: radians a frame per stick unit.
pub const RATE: f32 = 2e-5;
/// `0x018A9668`: the pivot's height above the bone and the swing's radius.
pub const RADIUS: f32 = 1.5;
/// `0x0163E0B8`: what an angle of exactly 0 becomes.
pub const NONZERO: f32 = 1e-4;
/// `0x0163DA10`: degrees to radians as the exe does it.
const DEG: f32 = 0.017_453_292;
/// `0x0163D14C`: the turn from the swing's radius to the facing.
const QUARTER: f32 = -1.570_796_4;

/// Event 0x24's limits: `0x00B89C20(0xF8, 4, 0x24, RAY, 100, 30, 30, 0)`
/// stores 30 / 30 into the context's `+0x104` (`+0x60`) / `+0x108` (`+0x64`).
pub const ARM_LIMITS: (f32, f32) = (30.0, 30.0);

/// `ZangekiOnParts`' limits for `0x00BD1D40` (`0x0163CF78`: 30° both).
pub const PART_LIMITS: (f32, f32) = (30.0, 30.0);
/// The same when the context's `+0x38` is 0xC (`0x0163BB08`: 50° both).
pub const PART_LIMITS_C: (f32, f32) = (50.0, 50.0);

/// The event state's angles and its target's bone 0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EventAim {
    /// The target's bone 0 position (`Et000d`: Raiden's position when the
    /// event started, `0x00B7DBE0`).
    pub base: Vec3,
    /// The target's yaw (Raiden's then).
    pub base_yaw: f32,
    /// `+0x60` (radians): the turn about Raiden's up.
    pub turn: f32,
    /// `+0x64` (radians): the swing about the target's side axis.
    pub swing: f32,
}

impl EventAim {
    /// The enter (`0x00BCDBC0`) zeroes both angles.
    pub fn new(base: Vec3, base_yaw: f32) -> EventAim {
        EventAim { base, base_yaw, turn: 0.0, swing: 0.0 }
    }

    /// The stick part of `0x00BCF3E0` with axes 1 / 1: `limits` = (the
    /// `+0x60` limit, the `+0x64` limit) in degrees (≤ 0: none).
    /// Original: 0x00BCF3E0 (event aim, stick)
    pub fn steer(&mut self, stick: Vec2, limits: (f32, f32)) {
        self.steer_axes(stick, (true, true), limits);
    }

    /// The stick part of `0x00BCF3E0` / `0x00BD1D40` with its axis
    /// arguments: an axis that is off zeroes its angle (after the clamps),
    /// and an angle of exactly 0 then becomes 1e-4. `0x00BD1D40` is the
    /// same on the part-QTE angles `+0xF4` (turn) / `+0xF8` (swing), run
    /// only while the context's `+0x1D0` is set; its one caller,
    /// `ZangekiOnParts` (`0x00BFFF20`), passes axes 1 / 1 and limits of
    /// [`PART_LIMITS_C`] when the context's `+0x38` is 0xC, else
    /// [`PART_LIMITS`].
    /// Original: 0x00BCF3E0 (event aim, stick), 0x00BD1D40 (part aim, stick)
    pub fn steer_axes(&mut self, stick: Vec2, axes: (bool, bool), limits: (f32, f32)) {
        self.turn -= stick.x * RATE;
        self.swing -= stick.y * RATE;
        let (lt, ls) = limits;
        if ls > 0.0 {
            let l = ls * DEG;
            if l < self.swing {
                self.swing = l;
            }
            if self.swing < -l {
                self.swing = -l;
            }
        }
        if lt > 0.0 {
            let l = lt * DEG;
            if l < self.turn {
                self.turn = l;
            }
            if self.turn < -l {
                self.turn = -l;
            }
        }
        if !axes.0 {
            self.turn = 0.0;
        }
        if !axes.1 {
            self.swing = 0.0;
        }
        if self.turn == 0.0 {
            self.turn = NONZERO;
        }
        if self.swing == 0.0 {
            self.swing = NONZERO;
        }
    }

    /// The placement part: Raiden's position, up and facing (unit vectors).
    /// Original: 0x00BCF3E0 (event aim, placement), 0x00DB6410 (look-at frame)
    pub fn place(&self) -> (Vec3, Vec3, Vec3) {
        self.place_on(self.base, Quat::from_rotation_y(self.base_yaw))
    }

    /// [`Self::place`] around a bone 0 at `bone` with the rotation `frame`
    /// (event 9: `Et000d`'s `6062` moves and turns its bone 0).
    /// Original: 0x00BCF3E0 (event aim, placement)
    pub fn place_on(&self, bone: Vec3, frame: Quat) -> (Vec3, Vec3, Vec3) {
        let up = frame * Vec3::Y;
        let side = frame * Vec3::X;
        let pivot = bone + up * RADIUS;
        let d = bone - pivot;
        let d1 = Quat::from_axis_angle(side, -self.swing) * d;
        let v = if d1.length_squared() > 0.0 { (-d1).normalize() } else { Vec3::Y };
        let e = Quat::from_axis_angle(v, self.turn) * (Quat::from_axis_angle(side, QUARTER) * d1);
        let pos = pivot + d1;
        let dir = e.try_normalize().unwrap_or(Vec3::Z);
        let x = v.cross(dir).try_normalize().unwrap_or(Vec3::X);
        let y = dir.cross(x).try_normalize().unwrap_or(Vec3::Y);
        (pos, y, dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steer_clamps_and_avoids_zero() {
        let mut a = EventAim::new(Vec3::ZERO, 0.0);
        a.steer(Vec2::ZERO, ARM_LIMITS);
        assert_eq!((a.turn, a.swing), (NONZERO, NONZERO));
        // −1000 a frame for 60 frames: 1.2 rad, held at 30°.
        for _ in 0..60 {
            a.steer(Vec2::new(-1000.0, 1000.0), ARM_LIMITS);
        }
        assert!((a.turn - 30.0 * DEG).abs() < 1e-6, "{}", a.turn);
        assert!((a.swing + 30.0 * DEG).abs() < 1e-6, "{}", a.swing);
        a.steer(Vec2::new(500.0, 0.0), ARM_LIMITS);
        assert!((a.turn - (30.0 * DEG - 0.01)).abs() < 1e-6);
    }

    #[test]
    fn steer_axes_off_gives_nonzero() {
        let mut a = EventAim::new(Vec3::ZERO, 0.0);
        a.steer_axes(Vec2::new(-1000.0, 1000.0), (false, true), PART_LIMITS_C);
        assert_eq!(a.turn, NONZERO);
        assert!((a.swing + 0.02).abs() < 1e-6, "{}", a.swing);
        a.steer_axes(Vec2::new(-1000.0, 1000.0), (true, false), PART_LIMITS_C);
        assert!((a.turn - (NONZERO + 0.02)).abs() < 1e-6);
        assert_eq!(a.swing, NONZERO);
    }

    #[test]
    fn rest_is_the_start() {
        let a = EventAim { base: Vec3::new(3.0, 20.0, -4.0), base_yaw: 0.7, turn: 0.0, swing: 0.0 };
        let (pos, up, dir) = a.place();
        assert!(pos.abs_diff_eq(a.base, 1e-5), "{pos}");
        assert!(up.abs_diff_eq(Vec3::Y, 1e-5), "{up}");
        assert!(dir.abs_diff_eq(Vec3::new(0.7f32.sin(), 0.0, 0.7f32.cos()), 1e-5), "{dir}");
    }

    #[test]
    fn turn_and_swing() {
        let a = EventAim { base: Vec3::ZERO, base_yaw: 0.0, turn: 0.3, swing: 0.0 };
        let (pos, up, dir) = a.place();
        assert!(pos.abs_diff_eq(Vec3::ZERO, 1e-5));
        assert!(up.abs_diff_eq(Vec3::Y, 1e-5));
        assert!(dir.abs_diff_eq(Vec3::new(0.3f32.sin(), 0.0, 0.3f32.cos()), 1e-5), "{dir}");
        // A swing keeps Raiden 1.5 m from the pivot, his up toward it.
        let s = 0.4;
        let a = EventAim { base: Vec3::ZERO, base_yaw: 0.0, turn: 0.0, swing: s };
        let (pos, up, dir) = a.place();
        let pivot = Vec3::Y * RADIUS;
        assert!(((pivot - pos).length() - RADIUS).abs() < 1e-5);
        assert!(up.abs_diff_eq((pivot - pos).normalize(), 1e-5), "{up}");
        // rot(X, −s) tilts the radius: Raiden swings forward (+Z).
        assert!((pos - Vec3::new(0.0, RADIUS - RADIUS * s.cos(), RADIUS * s.sin())).length() < 1e-5, "{pos}");
        assert!(dir.dot(up).abs() < 1e-5 && dir.x.abs() < 1e-5);
    }
}
