//! The Blade Mode aim (`0x00BD7640`): on entering Zangeki it picks the point Raiden
//! aims at, flags the close-target reposition and sets the camera yaw / pitch. The
//! world queries (cut lists, lock-on, raycasts, the camera) are the caller's: they
//! come in as [`AimWorld`] and go out as [`AimOut`].

use std::f32::consts::PI;

const DEG10: f32 = 0.174_532_92;
const DEG20: f32 = 0.349_065_84;
const PITCH_MAX: f32 = 0.610_865_24;
const PITCH_MIN: f32 = -0.698_131_7;
/// The aim point's height above an enemy's origin along its up axis.
const HEAD: f32 = 1.35;

/// One enemy the aim may pick, with the points the exe would read off it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AimEnemy {
    /// `+0x40` position (via `0x00C15010`).
    pub pos: [f32; 3],
    /// `+0x6FC` >= 1: the lock-on point search `0x00A866A0` decides.
    pub lockon_search: bool,
    /// What `0x00A866A0` found (offset (0, 1.35, 0), half the screen size); `None` = miss.
    pub lockon_point: Option<[f32; 3]>,
    /// `+0x6C4` >= 1: that bone's translation plus the `+0x6D0` offset.
    pub bone_point: Option<[f32; 3]>,
    /// `+0x4B4` == 0x20120: bone `-1`'s position (`0x00A12210`).
    pub root_bone: Option<[f32; 3]>,
    /// The enemy's up axis (`0x00A926E0`).
    pub up: [f32; 3],
}

/// What the aim reads from the world.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AimWorld {
    /// `DAT_01bea094 & 0x200000`: only the camera is set.
    pub camera_only: bool,
    /// Player position.
    pub player: [f32; 3],
    /// Zangeki `+0x574`, the reach; the search range is 1.2× this.
    pub reach: f32,
    /// `DAT_01bea3b0`: the camera pitch.
    pub cam_pitch: f32,
    /// `DAT_01bea3b4`: the camera yaw.
    pub cam_yaw: f32,
    /// A RAY part target `0x20200` / `0x2020A` exists: the yaw stays on the camera.
    pub ray_parts: bool,
    /// The player's facing yaw (`vfunc 0x84` `+4`), used without RAY parts.
    pub player_yaw: f32,
    /// The chosen point's fourth lane (`+0x55C`, copied from the list entry, the lock
    /// point `[3]` or the enemy point) is non-zero: the target pitch gets the extra 10°.
    pub target_w: bool,
    /// The `0x2070A` / `0x20016` conditions: pitch −20° when there is no target.
    pub low_pitch: bool,
    /// `0x00A81330`: lock-on held.
    pub lock_held: bool,
    /// The lock-on enemy (`0x00A7C8A0`, then `0x00B7B200`) when it is cuttable.
    pub lock_enemy: Option<AimEnemy>,
    /// The lock point `0x00A7C8B0`.
    pub lock_point: [f32; 3],
    /// `0x00C4EC80` lock object with `+0x14` set and `0x0085BF90`: its enemy and the
    /// extra range `lock[6]`.
    pub lock_obj: Option<(AimEnemy, f32)>,
    /// Cut list `+0x590` (`0x00C4D770`), within 45° of the facing.
    pub list_590: Vec<[f32; 3]>,
    /// Cut list `+0x5B8` (`0x00C58E90`, 30× range).
    pub list_5b8: Vec<[f32; 3]>,
    /// Cut list `+0x5A4` (`0x00C58B60`).
    pub list_5a4: Vec<[f32; 3]>,
    /// `0x00C152B0` non-zero: list `+0x5A4` aims at the player instead.
    pub list_5a4_self: bool,
    /// `0x00C25110`: the nearest cuttable enemy within 60°.
    pub nearest: Option<AimEnemy>,
}

/// What the aim decides.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AimOut {
    /// Zangeki `+0x550`: the aim point, (0,0,0) when none.
    pub target: [f32; 3],
    /// The camera yaw (`cam[0xDE]`).
    pub yaw: f32,
    /// The pitch passed to `0x00B8BB40`.
    pub pitch: f32,
    /// The target is under 4 m away: run the wall checks of [`reposition`].
    pub reposition: bool,
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

fn yaw_to(from: [f32; 3], to: [f32; 3]) -> f32 {
    (to[0] - from[0]).atan2(to[2] - from[2])
}

/// The point on an enemy: the lock-on search, a bone, the root bone or the head.
/// `None` leaves the target at zero.
fn enemy_point(e: &AimEnemy, player: [f32; 3], range: f32) -> Option<[f32; 3]> {
    if e.lockon_search {
        return e.lockon_point;
    }
    if let Some(b) = e.bone_point {
        return Some(b);
    }
    if dist(e.pos, player) >= range {
        return None;
    }
    if let Some(r) = e.root_bone {
        return Some(r);
    }
    Some([e.pos[0] + e.up[0] * HEAD, e.pos[1] + e.up[1] * HEAD, e.pos[2] + e.up[2] * HEAD])
}

/// The camera pitch before any target: the negated camera pitch, kept in −40°..35°.
pub fn base_pitch(cam_pitch: f32) -> f32 {
    let p = -cam_pitch;
    if p.to_degrees() > 35.0 {
        PITCH_MAX
    } else if p.to_degrees() < -40.0 {
        PITCH_MIN
    } else {
        p
    }
}

/// Original: 0x00BD7640 (Zangeki aim)
///
/// Pitch from [`base_pitch`]; yaw = camera yaw + π − 10°. Unless camera-only, the yaw
/// becomes the player's facing when no RAY part target exists, and the
/// target is, in order: the lock-on enemy within 1.2× reach; the lock object's enemy
/// within 1.2× reach + its range; the last of list `+0x590`; the player (yawed to the
/// lock point) while lock-on is held; the last of list `+0x5B8` at the player's height;
/// the last of list `+0x5A4` (or the player); the nearest enemy. A non-zero target
/// turns the yaw toward it and the pitch to −base, −(base + 10°) with
/// [`AimWorld::target_w`]; no target lowers the base
/// 20° with `low_pitch`. The look-at `0x00DDE510`, the camera write and the pitch
/// push `0x00B8BB40` stay with the caller.
pub fn blade_aim(w: &AimWorld) -> AimOut {
    let mut pitch = base_pitch(w.cam_pitch);
    let mut yaw = w.cam_yaw + PI - DEG10;
    if w.camera_only {
        return AimOut { target: [0.0; 3], yaw, pitch, reposition: false };
    }
    if !w.ray_parts {
        yaw = w.player_yaw;
    }
    let p = w.player;
    let range = w.reach * 1.2;
    let mut target = [0.0f32; 3];
    let mut lock_done = false;
    if w.lock_held {
        if let Some(e) = &w.lock_enemy {
            if dist(e.pos, p) < range {
                if let Some(t) = enemy_point(e, p, range) {
                    target = t;
                }
                lock_done = true;
            }
        }
    }
    if !lock_done {
        if let Some((e, extra)) = &w.lock_obj {
            yaw = yaw_to(p, e.pos);
            if dist(e.pos, p) < range + extra {
                target = e.pos;
                if let Some(t) = enemy_point(e, p, f32::INFINITY) {
                    target = t;
                }
            }
        } else if let Some(&t) = w.list_590.last() {
            target = t;
        } else if w.lock_held {
            target = p;
            yaw = yaw_to(p, w.lock_point);
        } else if let Some(&t) = w.list_5b8.last() {
            target = [t[0], p[1], t[2]];
        } else if let Some(&t) = w.list_5a4.last() {
            target = if w.list_5a4_self { p } else { t };
        } else if let Some(e) = &w.nearest {
            if let Some(t) = enemy_point(e, p, range) {
                target = t;
            }
        }
    }
    if target == [0.0; 3] {
        if w.low_pitch {
            pitch -= DEG20;
        }
        return AimOut { target, yaw, pitch, reposition: false };
    }
    if target != p {
        yaw = yaw_to(p, target);
    }
    if w.target_w {
        pitch += DEG10;
    }
    AimOut { target, yaw, pitch: -pitch, reposition: dist(target, p) < 4.0 }
}

/// The two wall checks of the close-target reposition (`zangekiReadyPosCheck1/2`,
/// raycasts `0x00445D40` / `0x0090B130`, only with `+0x188` = 0 and `0x008E2740`):
/// along the horizontal direction to the target, from 1.5 then 3.0 above the player,
/// pulled back `+0x574 · 0.8` then `+0x574 · 0.6`. The player moves to the first hit
/// (`vfunc 0x6C`); with no hit he stays. Returns `(heights, pull-backs)`.
pub fn reposition(reach: f32) -> ([f32; 2], [f32; 2]) {
    ([1.5, 3.0], [reach * 0.8, reach * 0.6])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> AimWorld {
        AimWorld { reach: 5.0, target_w: true, ..Default::default() }
    }

    #[test]
    fn pitch_clamps() {
        assert_eq!(base_pitch(-1.0), PITCH_MAX);
        assert_eq!(base_pitch(1.0), PITCH_MIN);
        assert_eq!(base_pitch(0.2), -0.2);
    }

    #[test]
    fn no_target_keeps_camera() {
        let mut w = world();
        w.cam_yaw = 0.5;
        w.ray_parts = true;
        w.low_pitch = true;
        let o = blade_aim(&w);
        assert_eq!(o.target, [0.0; 3]);
        assert!((o.yaw - (0.5 + PI - DEG10)).abs() < 1e-6);
        assert!((o.pitch + DEG20).abs() < 1e-6);
        w.ray_parts = false;
        w.player_yaw = 1.25;
        assert_eq!(blade_aim(&w).yaw, 1.25);
    }

    #[test]
    fn list_priority_and_yaw() {
        let mut w = world();
        w.list_5a4 = vec![[0.0, 0.0, 9.0]];
        w.list_5b8 = vec![[3.0, 7.0, 0.0]];
        let o = blade_aim(&w);
        assert_eq!(o.target, [3.0, 0.0, 0.0]);
        assert!((o.yaw - PI / 2.0).abs() < 1e-6);
        assert!((o.pitch + DEG10).abs() < 1e-6);
        assert!(o.reposition);
        w.list_590 = vec![[1.0, 0.0, 1.0], [0.0, 0.0, 10.0]];
        let o = blade_aim(&w);
        assert_eq!(o.target, [0.0, 0.0, 10.0]);
        assert!(!o.reposition);
        w.target_w = false;
        assert_eq!(blade_aim(&w).pitch, 0.0);
    }

    #[test]
    fn lock_enemy_head_point() {
        let mut w = world();
        w.lock_held = true;
        w.lock_enemy = Some(AimEnemy { pos: [0.0, 0.0, 2.0], up: [0.0, 1.0, 0.0], ..Default::default() });
        assert_eq!(blade_aim(&w).target, [0.0, 1.35, 2.0]);
        // Out of reach: the lock point branch (target = the player at the origin).
        w.lock_enemy.as_mut().unwrap().pos = [0.0, 0.0, 7.0];
        w.lock_point = [1.0, 0.0, 0.0];
        assert_eq!(blade_aim(&w).target, [0.0; 3]);
        assert_eq!(reposition(5.0), ([1.5, 3.0], [4.0, 3.0]));
    }
}
