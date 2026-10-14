//! AvoidMiddleOverJump (Raiden's state 6): the ninja run's vault over a
//! soldier.
//!
//! * The request: the ninja run's execute (`DashStatePl0010_execute`
//!   `0x00BDD4E0`), while the start unit `0x36` / `0x37` plays and no quick
//!   turn (`0x23`) is requested this frame, sets the turn parameters to 0.3 /
//!   π / 0 and searches the enemy list (`0x00C272E0`, manager
//!   `0x01BEBD80` `+0x3C`, *inferred* the enemy list: `0x00C26000` counts
//!   enemies with it) for the nearest enemy ahead ([`search`]); when it
//!   accepts message 0x24 (vt+0x14C) it becomes the context's avoided enemy
//!   (`+0x90`, `0x00A7C940`) and, with an object id of the soldier family
//!   ([`SOLDIER_FAMILY`]), state 6 is requested at priority 100. A later
//!   parkour request of the same execute (`0x00BB8AE0`, 100) replaces it.
//! * Enter `0x00BA9180`: the turn parameters saved, `0xA8` (`6060`), the
//!   next unit `+0x30` = `0xAB`, the state's enemy handle from the context
//!   (cleared when gone), the proxy's gravity off with its vertical speed 0,
//!   `+0x4170` = 1.
//! * Execute `0x00BDD120`: the proxy's velocities 0; `0xA8` done → `0xAA`
//!   (`6061`) with the root-motion scale (1, 2, 1) (`0x00A95FF0`) and, when
//!   the enemy still exists and accepts 0x24, message 0x24 to it (vt+0x150:
//!   `Em0010` → action `0xA000E`, `enemy/em0010/vault_over.rs`) and the
//!   lock-on marker `0x00B7B380` (not ported); `0xAA` done → `+0x34` = 1
//!   and `0xAB` (`6062`); while `0xAB` / `0xAC` plays the turn toward the
//!   stick at `kParkourInterpolateTurnRate` / `MaxAngle` (constants
//!   `+0x170` / `+0x174`, threshold 0) through `0x00B8AF00`; the foot
//!   effects (`0x00BD3910(0xB, 10)` / `0x00BD39D0(10)`).
//! * Post `0x00BC97C0`: the last unit done → `+0x38` = 1 and the parkour
//!   end `0x00BB90C0` (gravity back; FreeFall `0xE` (100) without ground
//!   within `kNeedHeightFreeFall`, else Landing `0x13` with ground within
//!   0.36 m or the proxy standing); slot 6 `0x00BA9290` repeats the landing
//!   test each frame after that while nothing is requested.
//! * Exit `0x00BA9340`: gravity back, the turn parameters restored,
//!   `+0x4170` = 0, the enemy handle cleared.
//!
//! The vault's Zangeki (event 9, `zangeki_vault.rs`) is reachable from
//! `0xAB` here as from MiddleOverJump's. Its `em0140` chance-slow branch
//! needs `Flag1` bit 0 in `6062`, which `pl0010_6062` does not have: not
//! ported. Not ported either: the lock-on marker, `0x008E0C00(+0x560)` (the
//! post's proxy call when the end test requests nothing), the proxy's
//! velocity calls `0x008E0B70` / `0x008E0BA0` (the port's vault has no proxy
//! velocity).

use super::*;

/// `0x00BDD4E0`'s search band: distance² 0.2..3 (`DAT_0163B7D4` /
/// `DAT_0163B75C`) and the cone 60° (`DAT_0163DAC8`, ±30°).
pub const SEARCH_MIN_D2: f32 = 0.2;
pub const SEARCH_MAX_D2: f32 = 3.0;
pub const SEARCH_CONE: f32 = 1.047_197_6;
/// The start units' turn parameters (`+0x4180` / `+0x417C` / `+0x4184`).
pub const START_TURN: (f32, f32, f32) = (0.3, std::f32::consts::PI, 0.0);
/// `0xAA`'s root-motion scale (`0x00A95FF0`).
pub const OVER_SCALE: Vec3 = Vec3::new(1.0, 2.0, 1.0);
/// The message the vault sends (vt+0x14C / vt+0x150).
pub const MESSAGE: u32 = 0x24;
/// Raiden's state the search requests.
pub const STATE: u32 = 6;

/// The object ids `0x00BDD4E0` accepts for the vault: `em0010`,
/// `em0140..em0145`, `em0150..em0153`, `em0160` / `em0161`, `em0170` /
/// `em0171`.
pub const SOLDIER_FAMILY: [u32; 15] = [
    0x20010, 0x20140, 0x20141, 0x20142, 0x20143, 0x20144, 0x20145, 0x20150, 0x20151, 0x20152, 0x20153, 0x20160, 0x20161, 0x20170, 0x20171,
];

/// One enemy as `0x00C272E0` and the request read it (built by
/// `combat.rs` each tick from the previous resolution).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VaultTarget {
    /// The enemy's index (`Enemy::index`).
    pub index: usize,
    /// Its object id (`+0x4B4`).
    pub object: u32,
    /// Its position (`+0x40`).
    pub pos: Vec3,
    /// `+0x4C0` bit 0x20 (set by the enemy init `0x00AC7C10`; no clearing
    /// write found) and not dying (`+0x4E4` = 0).
    pub listed: bool,
    /// vt+0x14C(0x24, Raiden): it would take the vault's message.
    pub accepts: bool,
}

/// Original: 0x00C272E0
///
/// The nearest listed enemy whose distance² from `from` lies in
/// `min_d2..=max_d2` and whose direction lies within `cone / 2` of `fwd`
/// (`acos` of the dot with the normalised direction, the CRT's
/// `0x00FDC4E0`); the distance includes the height. A zero offset takes
/// the direction (0, 1, 0).
pub fn search(targets: &[VaultTarget], from: Vec3, fwd: Vec3, min_d2: f32, max_d2: f32, cone: f32) -> Option<VaultTarget> {
    let mut best = None;
    let mut best_d2 = f32::MAX;
    for t in targets.iter().filter(|t| t.listed) {
        let d = t.pos - from;
        let d2 = d.length_squared();
        if d2 < min_d2 || d2 > max_d2 {
            continue;
        }
        let dir = if d2 > 0.0 { d / d2.sqrt() } else { Vec3::Y };
        let a = dir.dot(fwd).clamp(-1.0, 1.0).acos();
        if -0.5 * cone <= a && a <= cone * 0.5 && d2 < best_d2 {
            best_d2 = d2;
            best = Some(*t);
        }
    }
    best
}

/// Original: 0x00BDD4E0 (the start units' branch)
///
/// The search and its test: the enemy found accepts 0x24 and is of the
/// soldier family. Returns the enemy to avoid.
pub fn request(targets: &[VaultTarget], from: Vec3, yaw: f32) -> Option<VaultTarget> {
    // Raiden's local +Z (`0x00A925A0`).
    let fwd = Vec3::new(yaw.sin(), 0.0, yaw.cos());
    let t = search(targets, from, fwd, SEARCH_MIN_D2, SEARCH_MAX_D2, SEARCH_CONE)?;
    (t.accepts && SOLDIER_FAMILY.contains(&t.object)).then_some(t)
}

impl Controller {
    /// The start unit `0x36` / `0x37` plays (`0x00A9F760`).
    pub(super) fn ninja_starting(&self) -> bool {
        [anim::NINJA_START, anim::NINJA_START_MIRROR].iter().any(|&id| self.lib.map.get(id).is_some_and(|u| self.player.is(&u.motion)))
    }

    /// Original: 0x00BA9180 (AvoidMiddleOverJump enter)
    pub(super) fn start_avoid_vault(&mut self, target: usize) {
        self.set(Act::Vault);
        self.vault = VaultWork { middle: true, avoid: true, target: Some(target), unit: anim::MIDDLE_JUMP_OFF, ..Default::default() };
        self.air.vel.y = 0.0;
        self.play_vault_unit(anim::MIDDLE_JUMP_OFF, Vec3::ONE, 0.0);
    }

    /// Original: 0x00BDD120, 0x00BC97C0, 0x00BB90C0, 0x00BA9290
    ///
    /// One frame of the avoid vault (after the shared turn of `Act::Vault`,
    /// which the caller applies only in `0xAB`).
    pub(super) fn avoid_vault_tick(&mut self, pad: &PadState, cam_yaw: f32, free_fall: bool, land_near: bool, run_held: bool) {
        let v = self.vault;
        if v.unit == anim::MIDDLE_JUMP_OFF && self.player.finished() {
            self.vault.unit = anim::MIDDLE_JUMP_OVER;
            self.play_vault_unit(anim::MIDDLE_JUMP_OVER, OVER_SCALE, 0.0);
            // vt+0x14C then vt+0x150 on the enemy, if it still exists
            // (`combat.rs` delivers it and re-tests vt+0x14C there).
            if let Some(i) = v.target {
                if self.combat.vault_targets.iter().any(|t| t.index == i && t.accepts) {
                    self.vault_message = Some(i);
                }
            }
        } else if v.unit == anim::MIDDLE_JUMP_OVER && self.player.finished() {
            self.vault.last = true;
            self.vault.unit = anim::MIDDLE_JUMP_DOWN;
            self.play_vault_unit(anim::MIDDLE_JUMP_DOWN, Vec3::ONE, 0.0);
        }
        // The free-run input `0x00C07A90` in `0xAB`: event QTE 9.
        if self.vault.last && self.vault.unit == anim::MIDDLE_JUMP_DOWN && self.zangeki_vault_allowed(pad) {
            self.zangeki_vault_due = true;
        }
        if self.vault.last && (self.vault.ended || self.player.finished()) {
            self.vault.ended = true;
            self.vault.collide = true;
            if free_fall {
                self.enter(Act::Fall { ninja: run_held }, pad, cam_yaw);
            } else if land_near {
                self.enter(Act::Land, pad, cam_yaw);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(index: usize, object: u32, pos: Vec3) -> VaultTarget {
        VaultTarget { index, object, pos, listed: true, accepts: true }
    }

    #[test]
    fn search_band_cone_and_nearest() {
        let from = Vec3::ZERO;
        let fwd = Vec3::Z;
        // Too close (d² 0.16), too far (d² 4), outside the cone (45°), two
        // in: the nearer wins.
        let list = [
            t(0, 0x20010, Vec3::new(0.0, 0.0, 0.4)),
            t(1, 0x20010, Vec3::new(0.0, 0.0, 2.0)),
            t(2, 0x20010, Vec3::new(1.0, 0.0, 1.0)),
            t(3, 0x20010, Vec3::new(0.2, 0.0, 1.5)),
            t(4, 0x20010, Vec3::new(0.0, 0.0, 1.0)),
        ];
        assert_eq!(search(&list, from, fwd, SEARCH_MIN_D2, SEARCH_MAX_D2, SEARCH_CONE).map(|v| v.index), Some(4));
        // Height counts: 1 m ahead and 1.5 m up is d² 3.25 and 56° up.
        let up = [t(0, 0x20010, Vec3::new(0.0, 1.5, 1.0))];
        assert!(search(&up, from, fwd, SEARCH_MIN_D2, SEARCH_MAX_D2, SEARCH_CONE).is_none());
    }

    #[test]
    fn request_needs_family_and_acceptance() {
        let p = Vec3::new(0.0, 0.0, 1.0);
        assert_eq!(request(&[t(7, 0x20142, p)], Vec3::ZERO, 0.0).map(|v| v.index), Some(7));
        // A Gekko (`em0030`) is found but is not of the family.
        assert!(request(&[t(7, 0x20030, p)], Vec3::ZERO, 0.0).is_none());
        // The nearest refuses: no vault, even with another behind it.
        let mut a = t(1, 0x20010, p);
        a.accepts = false;
        assert!(request(&[a, t(2, 0x20010, Vec3::new(0.0, 0.0, 1.5))], Vec3::ZERO, 0.0).is_none());
        // Not listed (dying): skipped, the next one is taken.
        a.accepts = true;
        a.listed = false;
        assert_eq!(request(&[a, t(2, 0x20010, Vec3::new(0.0, 0.0, 1.5))], Vec3::ZERO, 0.0).map(|v| v.index), Some(2));
    }
}
