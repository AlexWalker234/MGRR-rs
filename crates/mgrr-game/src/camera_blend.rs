//! The camera's two blends that game code starts (`cCameraGame` at
//! `DAT_01BEA1D0`), see `docs/re/camera_raiden.md` §2:
//!
//! * **State blend** (`+0x37C` frames, `+0x380` elapsed, the start view
//!   `+0x410`): `0x00DA8810(frames)` copies the current final view (`+0x460`,
//!   `0x00DA01F0`) as the start and zeroes the count. Each frame the camera's
//!   end step (`0x00DD03E0` → `0x00DB8AD0`) adds the frame delta; while it is
//!   below `frames` the final view is the start view lerped toward the
//!   state's own view (`+0x4B0`, `0x00DA0060`: eye, target, up, the rest of
//!   the 0x40-byte block, distance, fov) by elapsed / frames — straight, or
//!   eased by `0x00DA6B30(t, 1.4)` when the camera kind `+0x8C8` is 2. Past
//!   it the state's view is taken whole. `frames` 0 is a cut.
//! * **Direct-view entry blend** (the one-frame view slot at `+0x580`, 0xC0
//!   bytes: `+0` set, `+0x10` eye, `+0x20` target, `+0x30` up, `+0x44` roll,
//!   `+0x50` its own pose, `+0x54` "blend given", `+0x60` start view,
//!   `+0xB0` ease `[dur, elapsed, s, a]`): `0x00DB3E80(frames, snap)` on
//!   `+0x580` sets `+0x54` = 1 and the ease (frames, 0, 1.4, 1), and with
//!   `snap` copies the camera's current view into `+0x60` (`0x00DA8900`);
//!   `0x00DB3ED0(dur, s, a)` sets a custom ease the same way. When a direct
//!   view starts (`0x00DCD850`, `+0x570` = 0): `0x00DB3F20` copies the
//!   current view into `+0x60` and, unless `+0x54` was set, takes the
//!   default ease (40, 0, 1.4, 1); `+0x54` = 0. Each frame (`0x00DC4FC0`)
//!   elapsed + 1 clamped to `dur`; while below it the view is blended from
//!   `+0x60` to the direct view by the ease's value (`0x00DB51C0`;
//!   `0x00DBECB0`: eye / target lerped, up slerped, fov lerped).
//!
//!   The writer of the slot (`+0x580` = 1 with its eye / target) was **not
//!   found** (no code stores to `+0x580`..`+0x5C4` other than the clears in
//!   `0x00DC0C90` / `0x00DC0F20`, searched by absolute and camera-relative
//!   addresses), so the port never starts a direct view: the requests are
//!   stored ([`DirectBlend::request`]) and the entry / step are ported for
//!   when one does.

use crate::follow_cam::{state_blend_weight, Ease};
use bevy::math::Vec3;

/// A view as the port's camera passes it on: eye, target, vertical fov (rad).
pub type View = (Vec3, Vec3, f32);

fn lerp_view(a: View, b: View, w: f32) -> View {
    (a.0.lerp(b.0, w), a.1.lerp(b.1, w), a.2 + (b.2 - a.2) * w)
}

/// Original: 0x00DA8810, 0x00DB8AD0, 0x00DA0060 (the camera's state blend)
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StateBlend {
    /// `+0x37C`.
    pub frames: f32,
    /// `+0x380`.
    pub elapsed: f32,
    /// `+0x410`.
    pub from: Option<View>,
}

impl StateBlend {
    /// Original: 0x00DA8810: blend from `current` (the last final view) over
    /// `frames`.
    pub fn start(&mut self, frames: f32, current: View) {
        self.frames = frames;
        self.elapsed = 0.0;
        self.from = Some(current);
    }

    /// Original: 0x00DB8AD0: one step of `dt` frames over the state's `view`.
    pub fn apply(&mut self, view: View, dt: f32, eased: bool) -> View {
        let Some(from) = self.from else { return view };
        let next = self.elapsed + dt;
        if next < self.frames {
            self.elapsed = next;
            let w = state_blend_weight(next, self.frames, eased).unwrap_or(1.0);
            lerp_view(from, view, w)
        } else {
            view
        }
    }
}

/// Original: 0x00DB3E80, 0x00DB3ED0, 0x00DB3F20, 0x00DC4FC0 (direct view slot `+0x580`)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DirectBlend {
    /// `+0x54`: the next entry's blend was given.
    pub given: bool,
    /// `+0x60`.
    pub from: Option<View>,
    /// `+0xB0..+0xBC`.
    pub ease: Ease,
}

impl Default for DirectBlend {
    fn default() -> Self {
        DirectBlend { given: false, from: None, ease: Ease { dur: 0.0, elapsed: 0.0, s: 1.4, a: 1.0 } }
    }
}

/// `0x00DB3F20`'s default entry blend (frames).
pub const DIRECT_DEFAULT_FRAMES: f32 = 40.0;

impl DirectBlend {
    /// Original: 0x00DB3E80: the next direct view enters over `frames` (eased
    /// 1.4); `snap` copies the current view as its start now.
    pub fn request(&mut self, frames: f32, snap: Option<View>) {
        self.given = true;
        self.ease = Ease { dur: frames, elapsed: 0.0, s: 1.4, a: 1.0 };
        if let Some(v) = snap {
            self.from = Some(v);
        }
    }

    /// Original: 0x00DB3ED0: a custom ease (`s` kept ≥ 0).
    pub fn request_ease(&mut self, dur: f32, s: f32, a: f32) {
        self.given = true;
        self.ease = Ease { dur, elapsed: 0.0, s: s.max(0.0), a };
    }

    /// Original: 0x00DB3F20: a direct view starts over `current`.
    pub fn enter(&mut self, current: View) {
        self.from = Some(current);
        if !self.given {
            self.ease = Ease { dur: DIRECT_DEFAULT_FRAMES, elapsed: 0.0, s: 1.4, a: 1.0 };
        }
        self.given = false;
    }

    /// Original: 0x00DC4FC0: one frame of the entry over the direct `view`.
    pub fn step(&mut self, view: View) -> View {
        let e = &mut self.ease;
        let t = e.elapsed + 1.0;
        e.elapsed = if t < 0.0 || t > e.dur { 0.0_f32.max(e.dur.min(t)) } else { t };
        if e.dur > e.elapsed {
            if let Some(from) = self.from {
                return lerp_view(from, view, self.ease.value());
            }
        }
        view
    }
}

/// The camera requests Raiden's code made since the camera last ran.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CamRequest {
    /// `0x00DA8810(frames)`.
    pub state_blend: Option<f32>,
    /// `0x00DB3E80(frames, snap)`.
    pub direct_blend: Option<(f32, bool)>,
}

impl CamRequest {
    /// Both calls as the Zandatsu states make them (same frames).
    pub fn both(&mut self, frames: f32, snap: bool) {
        self.state_blend = Some(frames);
        self.direct_blend = Some((frames, snap));
    }
}

impl crate::follow_cam::FollowCam {
    /// Raiden's camera calls since the last frame (both copy the last final
    /// view, `+0x460`), then the state blend's step over `view` (the camera's
    /// end step `0x00DD03E0`; the port's camera kind `+0x8C8` stays 0, the
    /// straight blend: the timed override `0x00DC1270` is not driven).
    /// Original: 0x00DD03E0 (state blend part)
    pub fn apply_blends(&mut self, req: CamRequest, view: View) -> View {
        let cur = self.last_view.unwrap_or(view);
        if let Some(f) = req.state_blend {
            self.state_blend.start(f, cur);
        }
        if let Some((f, snap)) = req.direct_blend {
            self.direct_blend.request(f, snap.then_some(cur));
        }
        let out = self.state_blend.apply(view, 1.0, false);
        self.last_view = Some(out);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_blend_lerps_then_passes() {
        let a: View = (Vec3::ZERO, Vec3::Z, 1.0);
        let b: View = (Vec3::X * 10.0, Vec3::Z, 0.5);
        let mut s = StateBlend::default();
        assert_eq!(s.apply(b, 1.0, false), b);
        s.start(10.0, a);
        let v = s.apply(b, 1.0, false);
        assert!((v.0.x - 1.0).abs() < 1e-5);
        for _ in 0..8 {
            s.apply(b, 1.0, false);
        }
        assert_eq!(s.apply(b, 1.0, false), b);
        // 0 frames: a cut.
        s.start(0.0, a);
        assert_eq!(s.apply(b, 1.0, false), b);
    }

    #[test]
    fn direct_blend_default_and_given() {
        let a: View = (Vec3::ZERO, Vec3::Z, 1.0);
        let b: View = (Vec3::X, Vec3::Z, 1.0);
        let mut d = DirectBlend::default();
        d.enter(a);
        assert_eq!(d.ease.dur, DIRECT_DEFAULT_FRAMES);
        assert!(!d.given);
        d.request(0.0, None);
        d.enter(a);
        assert_eq!(d.ease.dur, 0.0);
        assert_eq!(d.step(b), b);
    }
}
