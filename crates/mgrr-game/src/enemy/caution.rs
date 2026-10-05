//! The enemies' caution manager (`cEnemyCautionStateManager`, the
//! enemy's sub-object at `+0xC10`; update `0x00A89560`), translated from
//! the exe (`docs/enemies.md` "Perception").
//!
//! Levels (`+0x3C`): 1 normal, 2 notice, 3 alert, 4 battle. Each level has a
//! row of the caution table (`DAT_018A7C18`, installed by `0x00A82B40`:
//! yaw limits and distances squared) with two sight cones: the **reflex**
//! cone (found at once) and the **scout** cone (seen). Per frame:
//!
//! * the target's body (feet to 2.1 m, `0x00A85AA0`) is tested against both
//!   cones from the enemy's eye: |yaw| below the row's (squared) limit, the
//!   distance², the pitch window overlapping the body, the line of sight
//!   (`0x00A853D0`);
//! * seen for more than 20 frames turns the manager **suspicious**
//!   (`+0x134` bit 25; 20 frames unseen clear it);
//! * while suspicious the meter (`+0x100`) fills 1 a frame plus
//!   `b · 0.2 · closeness`; the reflex cone goes straight to battle
//!   (`0x00A88080`), a full meter (`b` of the row) one level up
//!   (`0x00A87FF0`).
//!
//! Entering a level calls the enemy back: 2 → notice (`Em0010_onNotice`
//! `0x00B48ED0`), 3 → `0x00B320B0` (flags only), 4 → found
//! (`Em0010_onFound` `0x00B48F90`).

use bevy::math::Vec3;

/// One level's row (`[id, a, b, reflex yaw, reflex pitch, reflex dist,
/// scout yaw, scout pitch, scout dist]` before the install squares the yaw
/// limits and distances).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CautionRow {
    /// `+0x18`: not read by the update (the drop-back time, not traced).
    pub a: f32,
    /// `+0x1C`: the meter's goal and closeness bonus.
    pub b: f32,
    /// Reflex cone (`+0x30` yaw limit — the squared angle, compared with the
    /// yaw itself as the exe does —, `+0x34` pitch, `+0x38` distance²).
    pub reflex_yaw: f32,
    pub reflex_pitch: f32,
    pub reflex_dist2: f32,
    /// Scout cone (`+0x24` / `+0x28` / `+0x2C`).
    pub scout_yaw: f32,
    pub scout_pitch: f32,
    pub scout_dist2: f32,
}

impl CautionRow {
    /// `0x00A82B40`: a table row as installed.
    pub fn install(r: [f32; 9]) -> CautionRow {
        CautionRow { a: r[1], b: r[2], reflex_yaw: r[3] * r[3], reflex_pitch: r[4], reflex_dist2: r[5] * r[5], scout_yaw: r[6] * r[6], scout_pitch: r[7], scout_dist2: r[8] * r[8] }
    }
}

/// The soldiers' default table (`DAT_018A7C18`, levels 1..4).
pub const DEFAULT_TABLE: [[f32; 9]; 4] = [
    [1.0, -60.0, 1.0, std::f32::consts::FRAC_PI_3, 0.174533, 15.0, std::f32::consts::FRAC_PI_3, 0.261799, 25.0],
    [2.0, 180.0, 180.0, std::f32::consts::FRAC_PI_3, 0.174533, 15.0, std::f32::consts::FRAC_PI_3, 0.261799, 25.0],
    [3.0, 900.0, 30.0, std::f32::consts::PI, std::f32::consts::FRAC_PI_2, 50.0, std::f32::consts::PI, std::f32::consts::FRAC_PI_2, 50.0],
    [4.0, 900.0, -60.0, std::f32::consts::PI, std::f32::consts::FRAC_PI_2, 50.0, std::f32::consts::PI, std::f32::consts::FRAC_PI_2, 50.0],
];

/// Frames of sight that make the manager suspicious (`DAT_0163CCD8`).
pub const SUSPICION_FRAMES: f32 = 20.0;
/// Height of the target's body the cones look for (`0x00A85AA0`, 2.1 m for
/// Raiden).
pub const TARGET_HEIGHT: f32 = 2.1;

/// A level change for the enemy to act on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CautionEvent {
    /// Level 2 (`vtable +0x298`, the notice look).
    Notice,
    /// Level 3 (`vtable +0x29C`).
    Alert,
    /// Level 4 (`vtable +0x2A0`, found).
    Battle,
}

/// What the eye sees this frame.
#[derive(Debug, Clone, Copy)]
pub struct Sight {
    pub eye: Vec3,
    /// The eye's yaw (`atan2(dx, dz)`) and pitch (+ = up; 0 unless the
    /// manager follows the head's pitch, `+0x110`).
    pub yaw: f32,
    pub pitch: f32,
    /// The target's feet.
    pub target: Vec3,
    /// Line of sight from the eye to the target.
    pub visible: bool,
}

/// The manager's state.
#[derive(Debug, Clone)]
pub struct CautionManager {
    pub rows: [CautionRow; 4],
    /// 1..4.
    pub level: u8,
    pub suspicious: bool,
    /// `+0x11C`: frames seen (or unseen while suspicious).
    pub seen_frames: f32,
    /// `+0x100`.
    pub meter: f32,
}

fn wrap(a: f32) -> f32 {
    let t = std::f32::consts::TAU;
    let mut a = a;
    while a < -std::f32::consts::PI {
        a += t;
    }
    while a > std::f32::consts::PI {
        a -= t;
    }
    a
}

impl CautionManager {
    /// The default table with the soldier's `SetInfo` cones over levels 1 and
    /// 2 (`ReflexView*` / `ScoutView*`: yaw°, pitch°, distance m;
    /// *inferred* that the set's values replace those rows).
    pub fn new(reflex_deg: Option<(f32, f32, f32)>, scout_deg: Option<(f32, f32, f32)>) -> CautionManager {
        let mut table = DEFAULT_TABLE;
        for row in table.iter_mut().take(2) {
            if let Some((y, p, d)) = reflex_deg {
                row[3] = y.to_radians();
                row[4] = p.to_radians();
                row[5] = d;
            }
            if let Some((y, p, d)) = scout_deg {
                row[6] = y.to_radians();
                row[7] = p.to_radians();
                row[8] = d;
            }
        }
        CautionManager { rows: table.map(CautionRow::install), level: 1, suspicious: false, seen_frames: 0.0, meter: 0.0 }
    }

    fn row(&self) -> &CautionRow {
        &self.rows[(self.level.clamp(1, 4) - 1) as usize]
    }

    /// Sets the level (`0x00A85340`: the row, the meter cleared).
    pub fn set_level(&mut self, level: u8) {
        self.level = level.clamp(1, 4);
        self.meter = 0.0;
    }

    /// Goes to battle (`0x00A88080`, a hit or the group alert).
    pub fn battle(&mut self) -> Option<CautionEvent> {
        if self.level == 4 {
            return None;
        }
        self.set_level(4);
        Some(CautionEvent::Battle)
    }

    fn up(&mut self) -> Option<CautionEvent> {
        // `0x00A87FF0`.
        if self.level >= 4 {
            return None;
        }
        self.set_level(self.level + 1);
        Some(match self.level {
            2 => CautionEvent::Notice,
            3 => CautionEvent::Alert,
            _ => CautionEvent::Battle,
        })
    }

    /// One frame (`0x00A89560`), `frames` = the enemy's time step.
    pub fn update(&mut self, s: &Sight, frames: f32) -> Option<CautionEvent> {
        if self.level >= 4 {
            return None;
        }
        let r = *self.row();
        let to = s.target - s.eye;
        let top = s.target + Vec3::Y * TARGET_HEIGHT - s.eye;
        let d2 = top.length_squared();
        let yaw = wrap(to.x.atan2(to.z) - s.yaw).abs();
        let pitch_of = |v: Vec3| v.y.atan2(Vec3::new(v.x, 0.0, v.z).length());
        let (mut hi, mut lo) = (pitch_of(top), pitch_of(to));
        if hi < lo {
            std::mem::swap(&mut hi, &mut lo);
        }
        let overlap = |a: f32| lo < s.pitch + a && s.pitch - a < hi;
        let in_reflex = yaw < r.reflex_yaw && d2 <= r.reflex_dist2 && overlap(r.reflex_pitch) && s.visible;
        let in_scout = !in_reflex && yaw <= r.scout_yaw && d2 <= r.scout_dist2 && overlap(r.scout_pitch) && s.visible;
        let seen = in_reflex || in_scout;
        // Closeness bonus between the reflex and scout distances.
        let (dr, ds) = (r.reflex_dist2.sqrt(), r.scout_dist2.sqrt());
        let mut rate = frames;
        if ds - dr > 0.0 {
            let f = (1.0 - (d2.sqrt() - dr) / (ds - dr)).clamp(0.0, 1.0);
            rate += r.b * 0.2 * f;
        }
        if !self.suspicious {
            self.seen_frames = if seen { self.seen_frames + frames } else { 0.0 };
            if self.seen_frames > SUSPICION_FRAMES {
                self.suspicious = true;
                self.seen_frames = 0.0;
            }
        } else {
            self.seen_frames = if seen { 0.0 } else { self.seen_frames + frames };
            if self.seen_frames > SUSPICION_FRAMES {
                self.suspicious = false;
                self.seen_frames = 0.0;
            }
        }
        if self.suspicious {
            self.meter += rate;
            if in_reflex {
                return self.battle();
            }
            if r.b > 0.0 && r.b < self.meter {
                return self.up();
            }
        } else {
            self.meter = 0.0;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sight(dist: f32, visible: bool) -> Sight {
        Sight { eye: Vec3::new(0.0, 1.6, 0.0), yaw: 0.0, pitch: 0.0, target: Vec3::new(0.0, 0.0, dist), visible }
    }

    #[test]
    fn scout_then_notice_then_battle() {
        let mut m = CautionManager::new(Some((60.0, 15.0, 15.0)), Some((60.0, 20.0, 25.0)));
        // 20 m: the scout cone only. 21 frames make it suspicious, then the
        // level-1 meter (b = 1) fills: notice.
        let mut ev = None;
        for _ in 0..30 {
            ev = ev.or(m.update(&sight(20.0, true), 1.0));
        }
        assert_eq!(ev, Some(CautionEvent::Notice));
        assert_eq!(m.level, 2);
        // Inside the reflex cone while suspicious: battle at once.
        assert_eq!(m.update(&sight(10.0, true), 1.0), Some(CautionEvent::Battle));
        // Hidden: nothing.
        let mut m = CautionManager::new(None, None);
        for _ in 0..100 {
            assert_eq!(m.update(&sight(10.0, false), 1.0), None);
        }
    }
}
