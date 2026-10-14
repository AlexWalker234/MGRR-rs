//! RAY's carried laser: its attack collision (`docs/combat.md`, "RAY's
//! carried laser").
//!
//! Every RAY laser is one bullet made by `0x00AD09E0(owner, 6, description)`
//! → `0x00ACAF30` (kind `0x37`, carried on the owner's bone id 6; the
//! description's `+0x170` = the owner's key): RAY's head laser (action
//! `0xB`, `0x00AF95F0`, param `0x15`) and laser 2 (action `0x18`,
//! `0x00AF3100`, param `0x16`) with hit kind `0xBA`, the roof body's
//! laser (action 5, `0x005552E0`, param `0x1A`) with `0xBD`, and the
//! tower's actions (`0x005511C0` / `0x005515F0`, param `0x1D`; also
//! `0x0054C680`, `0x005502E0`), which store no `0xBD`. Kind `0x37` runs
//! `0x00AD1950`: the setup `0x00ACB780` once, then `0x00ACC6E0` every frame.
//!
//! * The setup makes a `CollisionCapsule` attack collision (`0x00D7DEA0`,
//!   group `0xE`, the bullet's key `+0xB9C`, the description's record;
//!   type `+0x380` = the hit kind; sweeping, `+0x38C` = 1) on the bullet's
//!   own matrix (`0x00D77C50(.., -1)`), turned −90° about X (`+0x580`):
//!   for `0xBD` length 20 (`DAT_0163CCD8`) and an offset (0, 0, 10)
//!   (`0x00D77C90`, `DAT_0163B618`; bullet `+0x111C` = 1), else length 2.2
//!   (`DAT_0169FDE0`) and no offset. Radius 1, or 3 when the owner's class
//!   is `0x20600` (Sam, not in R-00).
//! * `0x00ACC6E0` (while `+0x1200`, which `0x00AD0A90` clears): the beam's
//!   start / end from the bullet's effect controller (`0x00EA9EC0` /
//!   `0x00EA9F00`) and an "esp103" ray between them (its hit replaces the
//!   end); the bullet's matrix from bone 6 (`0x00A12210`); then, unless
//!   `+0x111C`, the capsule's ends are set outright (`0x00A6B620`: `+0x540`
//!   = the start, `+0x550` = the end moved 1.2 m on along the beam, the end
//!   first raised 2 m when it is within 2 m of the start; `+0x598` = 1, so
//!   the shape update `0x00A6B450` no longer places them).
//!
//! So the head laser and laser 2 hurt along the whole drawn beam and 1.2 m
//! past its end, the roof laser along a fixed 20 m from bone 6 along its +Z.
//! Group `0xE` meets the defence groups 1 (Raiden's body), 2, 4 and 9, not
//! Raiden's deflect sets 3 / `0x10`; RAY's own hit bodies share its key.
//!
//! Not found: when the collision is freed (after `0x00AD0A90` the ends are
//! no longer updated; the bullet's end was not traced: the port drops the
//! collision with the beam). The head laser's sweep (`+0x560` is never
//! refreshed once the ends are explicit) is not ported.

use bevy::prelude::*;

/// The hit kind of the roof laser (`0x005552E0`), the one that switches.
pub const ROOF_KIND: u32 = 0xBD;
/// The hit kind of the head laser and laser 2.
pub const HEAD_KIND: u32 = 0xBA;
/// The bone id the bullet rides (`0x00AD09E0`'s second argument).
pub const CARRY_BONE: i16 = 6;
/// Collision group.
pub const GROUP: u32 = crate::collision_pairs::LASER;
/// Capsule lengths (`0x00ACB780`).
pub const HEAD_LENGTH: f32 = 2.2;
pub const ROOF_LENGTH: f32 = 20.0;
/// The roof capsule's offset along the bullet's +Z (`0x00D77C90`).
pub const ROOF_OFFSET: f32 = 10.0;
/// Radius (3.0 for an owner of class `0x20600`).
pub const RADIUS: f32 = 1.0;
/// `0x00ACC6E0`: a beam shorter than this has its end raised by
/// [`RAISE`]; the capsule reaches [`REACH`] past the end.
pub const MIN_SPAN: f32 = 2.0;
pub const RAISE: f32 = 2.0;
pub const REACH: f32 = 1.2;

/// The hit kind of a beam started with battle parameter `param`.
/// Original: 0x005552E0 (`0xBD`), 0x00AF95F0 / 0x00AF3100 (`0xBA`)
pub fn kind_of_param(param: u32) -> u32 {
    if param == 0x1A {
        ROOF_KIND
    } else {
        HEAD_KIND
    }
}

/// The capsule placed by the shape update on the bullet's matrix
/// `carrier` (bone 6): the +Y end (`+0x540`) and the −Y end (`+0x550`).
/// Original: 0x00ACB780, 0x00A6B450, 0x00D7D970
pub fn placed_ends(kind: u32, carrier: Mat4) -> (Vec3, Vec3) {
    let (len, off) = if kind == ROOF_KIND { (ROOF_LENGTH, ROOF_OFFSET) } else { (HEAD_LENGTH, 0.0) };
    // Local ±Y turned −90° about X lies along ∓Z.
    (carrier.transform_point3(Vec3::new(0.0, 0.0, off - len * 0.5)), carrier.transform_point3(Vec3::new(0.0, 0.0, off + len * 0.5)))
}

/// The ends `0x00ACC6E0` sets outright from the beam's start and end.
/// Original: 0x00ACC6E0 (the `0x00A6B620` call)
pub fn beam_ends(start: Vec3, mut end: Vec3) -> (Vec3, Vec3) {
    if start.distance(end) < MIN_SPAN {
        end.y += RAISE;
    }
    let d = end - start;
    let dir = if d.length_squared() > 1e-12 { d.normalize() } else { Vec3::Y };
    (start, end + dir * REACH)
}

/// The capsule this frame: the beam's ends unless the kind is the roof's
/// (the bullet's `+0x111C`); without a beam, the placed capsule.
pub fn capsule(kind: u32, carrier: Mat4, beam: Option<(Vec3, Vec3)>) -> (Vec3, Vec3) {
    match beam {
        Some((s, e)) if kind != ROOF_KIND => beam_ends(s, e),
        _ => placed_ends(kind, carrier),
    }
}

/// The sweep of a placed capsule (`+0x38C` = 1, `0x00D78380`): from the
/// −Y end's last place to the +Y end now, when they differ.
/// Original: 0x00D78380
pub fn sweep(last_tip: Option<Vec3>, base_now: Vec3) -> Option<(Vec3, Vec3)> {
    last_tip.filter(|t| t.distance_squared(base_now) > 1e-12).map(|t| (t, base_now))
}

/// Does the capsule (radius [`RADIUS`]) reach the defence capsule
/// `q0`-`q1` of radius `r`?
pub fn touches(a: Vec3, b: Vec3, q0: Vec3, q1: Vec3, r: f32) -> bool {
    let rr = RADIUS + r;
    crate::combat::segment_distance2(a, b, q0, q1) <= rr * rr
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_switch_on_the_roof_kind() {
        let m = Mat4::from_translation(Vec3::new(0.0, 30.0, 0.0));
        let (a, b) = placed_ends(ROOF_KIND, m);
        assert!(a.distance(Vec3::new(0.0, 30.0, 0.0)) < 1e-5 && b.distance(Vec3::new(0.0, 30.0, 20.0)) < 1e-4);
        let (a, b) = placed_ends(HEAD_KIND, m);
        assert!((a.z + 1.1).abs() < 1e-5 && (b.z - 1.1).abs() < 1e-5);
        assert_eq!(kind_of_param(0x1A), ROOF_KIND);
        assert_eq!(kind_of_param(0x15), HEAD_KIND);
        // The roof laser ignores the beam; the others follow it.
        let beam = Some((Vec3::ZERO, Vec3::new(0.0, 0.0, -50.0)));
        assert_eq!(capsule(ROOF_KIND, m, beam), placed_ends(ROOF_KIND, m));
        let (s, e) = capsule(HEAD_KIND, m, beam);
        assert_eq!(s, Vec3::ZERO);
        assert!((e.z + 51.2).abs() < 1e-4);
    }

    #[test]
    fn short_beam_end_is_raised() {
        let (_, e) = beam_ends(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0));
        let d = Vec3::new(1.0, 2.0, 0.0).normalize();
        assert!(e.distance(Vec3::new(1.0, 2.0, 0.0) + d * REACH) < 1e-5);
        assert!(touches(Vec3::ZERO, Vec3::Z * 10.0, Vec3::new(1.2, 0.0, 5.0), Vec3::new(1.2, 2.0, 5.0), 0.3));
        assert!(!touches(Vec3::ZERO, Vec3::Z * 10.0, Vec3::new(1.4, 0.0, 5.0), Vec3::new(1.4, 2.0, 5.0), 0.3));
    }
}
