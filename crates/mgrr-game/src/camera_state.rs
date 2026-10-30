//! `cCameraGame` bookkeeping that the Raiden code reaches through small calls
//! (`Engine: Camera states`): the override slot and owner, the timed override
//! request, the snap behind the subject, the `StateNormal` reset and the mode
//! dispatch (`docs/re/camera_raiden.md`).

use crate::camera_core::*;
use crate::follow_cam::wrap;
use bevy::prelude::Vec3;

/// 7 degrees (`0.12217305`): the snap-behind / reset pitch (exe sign: + = above).
pub const SNAP_PITCH: f32 = 0.122_173_05;
/// The pivot height above the subject and the default distance.
pub const PIVOT_UP: f32 = 1.4;
pub const SNAP_DIST: f32 = 3.0;
/// 50 degrees: the `StateNormal` fov (`+0x4F8`).
pub const STATE_FOV: f32 = 0.872_664_63;

/// The override slot and its owner (`+0x8CC`, `+0x8D0`, `+0x8DC`, `+0x8E0`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OverrideSlot {
    pub owner: u32,
    pub on: u32,
    pub a: f32,
    pub b: f32,
}

impl OverrideSlot {
    /// Original: 0x00DA0F50: slot on / off with two values; off clears both.
    pub fn set(&mut self, on: u32, a: f32, b: f32) {
        self.on = on;
        if on != 0 {
            self.a = a;
            self.b = b;
        } else {
            self.a = 0.0;
            self.b = 0.0;
        }
    }

    /// Original: 0x00DA9230: set the owner; the slot is cleared (`+0x8DC`, `+0x8D0`,
    /// `+0x8E0` = 0).
    pub fn set_owner(&mut self, owner: u32) {
        self.owner = owner;
        self.a = 0.0;
        self.on = 0;
        self.b = 0.0;
    }

    /// Original: 0x00DA0F40.
    pub fn owner(&self) -> u32 {
        self.owner
    }

    /// Original: 0x00DA0F90.
    pub fn is_on(&self) -> u32 {
        self.on
    }
}

/// What a timed override request asks the caller to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestOutcome {
    /// Kind 0 while kind 1 runs: only the engine's warning, nothing changed.
    Warned,
    /// The request was stored.
    Stored,
    /// Stored with time 0: also snap behind the subject (`0x00DC0FF0`).
    StoredAndSnap,
}

/// The timed override state (`+0x8C0` time, `+0x8C4` half time, `+0x8C8` kind).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OverrideTimer {
    pub time: f32,
    pub half: f32,
    pub kind: u32,
}

impl OverrideTimer {
    /// Original: 0x00DC1270 (~56 callers): kind 0 is a timed override (`half` = t / 2;
    /// a warning, no change, when kind 1 is running); kinds 1..3 set `half` = 0;
    /// the kind is stored and t = 0 snaps behind. Other kinds store only the
    /// kind (the exe's switch has no case for them).
    pub fn request(&mut self, t: f32, kind: u32) -> RequestOutcome {
        match kind {
            0 => {
                if self.kind == 1 {
                    return RequestOutcome::Warned;
                }
                self.time = t;
                self.half = 0.5 * t;
            }
            1..=3 => {
                self.time = t;
                self.half = 0.0;
            }
            _ => {}
        }
        self.kind = kind;
        if t == 0.0 {
            RequestOutcome::StoredAndSnap
        } else {
            RequestOutcome::Stored
        }
    }

    /// Kind 0's reset (time −1, half −0.5 then 0); kind 1 keeps running
    /// (only the engine's warning).
    fn finish(&mut self) {
        if self.kind != 1 {
            self.kind = 0;
            self.time = -1.0;
        }
        self.half = 0.0;
    }

    /// Original: 0x00DC1410 (from `Camera::StateNormal`'s update
    /// `0x00DC7BC0`; skipped while the state object's kind is 5 or 12..14):
    /// one frame of `dt` of the timed override. `moving` is
    /// `0x00DB5440 && 0x00DB56A0` (the camera has its subject and the
    /// player moves, `0x00B95E30`): it drops the hold. `end` is the end
    /// frames `+0x770` (2.5 at the resets). Returns the state blend to
    /// start this frame (`0x00DA8810(frames)` from the current view).
    ///
    /// Kind 0: time 0 cuts the state blend (`+0x37C` / `+0x380` = 0, the
    /// start copied) and ends. Otherwise, while the half time is above 0 it
    /// counts down and the blend restarts every frame over the whole time
    /// (the view keeps easing toward the state's); then the time counts
    /// down: above `end` the blend restarts over it and the half is set to
    /// half of it again (a time of 0 there snaps behind, `0x00DC0FF0`; not
    /// reached from above), at or below `end` the override ends with a
    /// blend over `end`. Time ≤ −1 is idle. Kind 1 (RAY's scripts
    /// `0x00D50DC0` / `0x00D50E90` / `0x00D554D0`) counts the half up to the
    /// time, blending over (time − half) / 2 each frame, then ends with a
    /// cut. Kinds 2 / 3 (no call passes them) blend over the time on their
    /// first frame only, count up the same way and end with a cut.
    pub fn step(&mut self, dt: f32, moving: bool, end: f32) -> Option<f32> {
        let t = self.time;
        if t == 0.0 {
            self.finish();
            return Some(0.0);
        }
        match self.kind {
            1 => {
                if self.time < self.half {
                    // Kind 1's end: time −1, kind 0, a cut; the half is
                    // zeroed and then counts this frame (`0x00DC14FA`).
                    self.kind = 0;
                    self.time = -1.0;
                    self.half = dt;
                    return Some(0.0);
                }
                let f = (self.time - self.half) * 0.5;
                self.half += dt;
                Some(f)
            }
            2 | 3 => {
                if self.time < self.half {
                    self.kind = 0;
                    self.time = -1.0;
                    self.half = 0.0;
                    return Some(0.0);
                }
                let first = self.half == 0.0;
                self.half += dt;
                first.then_some(self.time)
            }
            _ => {
                if moving {
                    self.half = 0.0;
                }
                if self.half > 0.0 {
                    self.half -= dt;
                    return Some(t);
                }
                if t <= -1.0 {
                    return None;
                }
                let t = t - dt;
                if t > end {
                    self.kind = 0;
                    self.time = t;
                    self.half = 0.5 * t;
                    // `t == 0` here would also snap behind (`0x00DC0FF0`).
                    Some(t)
                } else {
                    self.finish();
                    Some(end)
                }
            }
        }
    }

    /// Original: 0x00DCD850 (its end): each frame of the direct view arms a
    /// 16-frame override (half 8) when none runs (time −1, kind 0), so the
    /// camera eases back from the direct view.
    pub fn arm_after_direct(&mut self) {
        if self.time == -1.0 && self.kind != 1 {
            self.kind = 0;
            self.time = DIRECT_RETURN;
            self.half = DIRECT_RETURN * 0.5;
        }
    }
}

/// `0x00DCD850`'s return override (frames).
pub const DIRECT_RETURN: f32 = 16.0;
/// The end frames `+0x770` at the resets (`DAT_0163D2A0`).
pub const OVERRIDE_END_DEFAULT: f32 = 2.5;

/// The result of placing the camera behind its subject.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// `+0x360` pitch, `+0x364` yaw.
    pub pitch: f32,
    pub yaw: f32,
    /// `+0x4F4` (and `+0x4A4`).
    pub dist: f32,
    /// `+0x4C0` the pivot (subject + 1.4 m), w kept.
    pub pivot: [f32; 4],
    /// `+0x4B0` the eye.
    pub eye: Vec3,
}

fn place_eye(pitch: f32, yaw: f32, dist: f32, frame: &Mat, pivot: &[f32; 4]) -> Vec3 {
    point_in_frame(Vec3::new(0.0, 0.0, -dist), Vec3::new(pitch, yaw, 0.0), frame)
        + Vec3::new(pivot[0], pivot[1], pivot[2])
}

/// Original: 0x00DC0FF0: `Camera::StateNormal` snap behind the subject (the caller
/// skips it while an override `+0x8C0` runs): yaw to the subject's, pitch to
/// 7 degrees, turn work cleared (caller), distance 3.0 (+1.0 when the player's
/// `+0x11A0` > 1 and no event subject is active), pivot = subject + 1.4 m and
/// the eye placed back along the angles in the frame (`+0x390`). `hook` is the
/// override application (`0x00DBE570`) that runs on the angles first.
pub fn snap_behind(
    pitch: f32,
    yaw: f32,
    subject_pos: [f32; 4],
    subject_yaw: f32,
    player_grade: Option<u32>,
    event_subject: bool,
    frame: &Mat,
    hook: impl FnOnce(&mut f32, &mut f32),
) -> Placement {
    let dyaw = wrap(subject_yaw - yaw);
    let dpitch = wrap(SNAP_PITCH - pitch);
    let mut yaw = wrap(wrap(dyaw + yaw));
    let mut pitch = wrap(wrap(pitch + dpitch));
    hook(&mut pitch, &mut yaw);
    let mut dist = SNAP_DIST;
    let pivot = [subject_pos[0], subject_pos[1] + PIVOT_UP, subject_pos[2], subject_pos[3]];
    if !event_subject && player_grade.is_some_and(|g| g > 1) {
        dist += 1.0;
    }
    Placement { pitch, yaw, dist, pivot, eye: place_eye(pitch, yaw, dist, frame, &pivot) }
}

/// Original: 0x00DA8EA0: the `StateNormal` reset: angles (pitch 7 degrees, yaw = the
/// subject's, 0 without one), work distance 3.0, pivot = subject + 1.4 m (the
/// origin + 1.4 without a subject), fov 50 degrees, the eye placed from the
/// angles: the offset is (0, 0, distance × -1.0 (`0x0163B73C`)), turned by the
/// Euler order 5 angles times the frame `+0x390`, plus the frame's
/// translation and the pivot (listing read in batch 15). The caller zeroes the turn work (`+0x774..+0x798`,
/// `+0x8C0`, `+0x8C4`, `+0x37C`, `+0x380`) and copies the view record twice.
pub fn state_normal_reset(subject_pos: Option<[f32; 4]>, subject_yaw: Option<f32>, frame: &Mat) -> (Placement, f32) {
    let yaw = subject_yaw.unwrap_or(0.0);
    let p = subject_pos.unwrap_or([0.0; 4]);
    let pivot = [p[0], p[1] + PIVOT_UP, p[2], p[3]];
    let pl = Placement { pitch: SNAP_PITCH, yaw, dist: SNAP_DIST, pivot, eye: place_eye(SNAP_PITCH, yaw, SNAP_DIST, frame, &pivot) };
    (pl, STATE_FOV)
}

/// What the mode dispatch runs (`+0x8B4` = 1..4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeStep {
    /// 1: input `0x00DB9880(1.0)` then `0x00DCDD10`.
    InputThenMode1,
    /// 2: `0x00DC1990`.
    Mode2,
    /// 3: `0x00DC7D60`.
    Mode3,
    /// 4: input `0x00DB9880(1.0)` then `0x00DC1AB0`.
    InputThenMode4,
}

/// Original: 0x00DD1C90: the step for the camera mode `+0x8B4` (none for 0 or > 4).
pub fn mode_step(mode: u32) -> Option<ModeStep> {
    match mode {
        1 => Some(ModeStep::InputThenMode1),
        2 => Some(ModeStep::Mode2),
        3 => Some(ModeStep::Mode3),
        4 => Some(ModeStep::InputThenMode4),
        _ => None,
    }
}

/// Original: 0x00DD2250: the gate: modes 1..4 run `0x00DD1C90`, others nothing.
pub fn mode_tick(mode: u32) -> Option<ModeStep> {
    if mode.wrapping_sub(1) < 4 {
        mode_step(mode)
    } else {
        None
    }
}

/// Original: 0x00DA4C00: true when the global `DAT_018B9174` is 0x370 or the mode is 5.
pub fn mode_is_5(global_18b9174: u32, mode: u32) -> bool {
    global_18b9174 == 0x370 || mode == 5
}

/// Original: 0x00DA4E50: any mode but 0.
pub fn mode_active(mode: u32) -> bool {
    mode != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_and_owner() {
        let mut s = OverrideSlot::default();
        s.set(1, 2.0, 3.0);
        assert_eq!((s.is_on(), s.a, s.b), (1, 2.0, 3.0));
        s.set(0, 9.0, 9.0);
        assert_eq!((s.is_on(), s.a, s.b), (0, 0.0, 0.0));
        s.set(1, 1.0, 1.0);
        s.set_owner(7);
        assert_eq!((s.owner(), s.is_on(), s.a, s.b), (7, 0, 0.0, 0.0));
    }

    #[test]
    fn request_kinds() {
        let mut t = OverrideTimer::default();
        assert_eq!(t.request(30.0, 0), RequestOutcome::Stored);
        assert_eq!((t.time, t.half, t.kind), (30.0, 15.0, 0));
        assert_eq!(t.request(10.0, 1), RequestOutcome::Stored);
        assert_eq!((t.time, t.half, t.kind), (10.0, 0.0, 1));
        // kind 0 while kind 1 runs: only a warning
        assert_eq!(t.request(5.0, 0), RequestOutcome::Warned);
        assert_eq!((t.time, t.kind), (10.0, 1));
        assert_eq!(t.request(0.0, 2), RequestOutcome::StoredAndSnap);
    }

    #[test]
    fn snap_places_eye_behind() {
        let p = snap_behind(0.5, 2.0, [10.0, 0.0, 5.0, 0.0], 0.0, Some(2), false, &IDENTITY, |_, _| {});
        assert!((p.pitch - SNAP_PITCH).abs() < 1e-6 && p.yaw.abs() < 1e-6);
        assert_eq!(p.dist, 4.0);
        assert_eq!(p.pivot, [10.0, 1.4, 5.0, 0.0]);
        // yaw 0: the eye is 4 m back along -z, above the pivot by the pitch
        assert!((p.eye.z - (5.0 - 4.0 * SNAP_PITCH.cos())).abs() < 1e-4, "{:?}", p.eye);
        assert!(p.eye.x == 10.0 && p.eye.y > 1.4 - 1e-6 || p.eye.y < 1.4);
        let q = snap_behind(0.0, 0.0, [0.0; 4], 1.0, Some(5), true, &IDENTITY, |pi, _| *pi = 0.0);
        assert_eq!((q.dist, q.pitch), (3.0, 0.0));
    }

    #[test]
    fn reset_defaults() {
        let (p, fov) = state_normal_reset(None, None, &IDENTITY);
        assert_eq!((p.pitch, p.yaw, p.dist, fov), (SNAP_PITCH, 0.0, 3.0, STATE_FOV));
        assert_eq!(p.pivot[1], 1.4);
    }

    #[test]
    fn modes() {
        assert_eq!(mode_tick(0), None);
        assert_eq!(mode_tick(3), Some(ModeStep::Mode3));
        assert_eq!(mode_tick(5), None);
        assert_eq!(mode_step(4), Some(ModeStep::InputThenMode4));
        assert!(mode_is_5(0x370, 0) && mode_is_5(0, 5) && !mode_is_5(0, 4));
        assert!(mode_active(2) && !mode_active(0));
    }

    #[test]
    fn timed_override_holds_then_ends() {
        // `ZangekiOnParts` phase 0xC: 25 with the end frames 25.
        let mut t = OverrideTimer { time: -1.0, ..Default::default() };
        assert_eq!(t.step(1.0, false, 25.0), None);
        t.request(25.0, 0);
        // 12.5 frames of hold (half 12.5 → ≤ 0), each a blend over 25.
        let mut holds = 0;
        while t.half > 0.0 {
            assert_eq!(t.step(1.0, false, 25.0), Some(25.0));
            holds += 1;
        }
        assert_eq!(holds, 13);
        // Then 24 ≤ 25: the end, a blend over the end frames.
        assert_eq!(t.step(1.0, false, 25.0), Some(25.0));
        assert_eq!((t.time, t.kind, t.half), (-1.0, 0, 0.0));
        assert_eq!(t.step(1.0, false, 25.0), None);
        // Above the end frames the time steps down and the half restarts.
        t.request(10.0, 0);
        t.half = 0.0;
        assert_eq!(t.step(1.0, false, 2.5), Some(9.0));
        assert_eq!((t.time, t.half), (9.0, 4.5));
        // Moving drops the hold.
        assert_eq!(t.step(1.0, true, 2.5), Some(8.0));
        // Time 0: a cut, then idle.
        t.request(0.0, 0);
        assert_eq!(t.step(1.0, false, 2.5), Some(0.0));
        assert_eq!(t.time, -1.0);
        // The direct view arms the 16-frame return only when idle.
        t.arm_after_direct();
        assert_eq!((t.time, t.half), (DIRECT_RETURN, 8.0));
        t.time = 5.0;
        t.arm_after_direct();
        assert_eq!(t.time, 5.0);
    }

    #[test]
    fn timed_override_kind1() {
        let mut t = OverrideTimer { time: -1.0, ..Default::default() };
        t.request(4.0, 1);
        assert_eq!(t.step(1.0, false, 2.5), Some(2.0));
        assert_eq!(t.step(1.0, false, 2.5), Some(1.5));
        // Kind 0 requests only warn while kind 1 runs.
        assert_eq!(t.request(30.0, 0), RequestOutcome::Warned);
        for _ in 0..3 {
            t.step(1.0, false, 2.5);
        }
        assert_eq!(t.step(1.0, false, 2.5), Some(0.0));
        assert_eq!((t.time, t.kind, t.half), (-1.0, 0, 1.0));
    }
}
