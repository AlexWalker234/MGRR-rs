//! The filter manager's depth-of-field parameter block (`docs/fx.md`
//! "DOF"): three keyframe sets of a GAD `<Dof>` block, blended toward a
//! new Work's block and, in the event graphic mode, chosen by the event
//! frame (`StartFrame` / `EndFrame` of each set).
//!
//! Who drives it (`0x00A45590`): every frame the light-area Work's block
//! goes to `area` (`0x00EB0240`) with the area's blend frames; an event
//! GAD's block goes to `start` (`0x00EB0300`) with the graphic rate. The
//! step and the keyframe choice run only in the event graphic mode
//! (`0x00EB0210`, `0x00E6B900` = 3, i.e. `DAT_01DD9ED4` set).
//!
//! DEVIATION: the DOF draw itself (`hexagonalblur*` shaders) is not
//! ported, so `DofFrame::params` has no consumer yet; the value that picks
//! the keyframe (`0x00E773A0(&DAT_01BE5540)`) is inferred to be the event
//! frame.

use bevy::prelude::*;
use mgrr_stage::gad::{DofBlock, DofSet};

/// The DOF state of the filter manager (struct offsets in the comments).
#[derive(Resource, Debug, Clone)]
pub struct DofState {
    /// `+0x30`: the current three sets.
    pub cur: [DofSet; 3],
    /// `+0xD0`: the previous target block.
    pub prev: DofBlock,
    /// `+0x154`: the target block.
    pub target: DofBlock,
    /// `+0x1D8`: the step block (its sets' `[0..7]` are the per-frame
    /// steps; overwritten with the target when a blend ends).
    pub step: DofBlock,
    /// `+0x284`: frames left (10 for an event start, 1 with rate 0).
    pub frames: f32,
    /// `+0x298`: the event graphic rate (> 0: the steps scale by it × 10,
    /// with no end).
    pub rate: f32,
    /// `+0x29C` / `+0x2A0`: set 2's value `[0]` and `[4]` after the last
    /// step (readers not traced).
    pub probe: [f32; 2],
    /// `+0x25C..`: the chosen parameters (FocusOffset, EffectiveFocus,
    /// OpenRate, ShadingRate, EffectiveFocus2, ..).
    pub out: DofSet,
    /// `+0x2AC`.
    pub w_2ac: u32,
}

impl Default for DofState {
    fn default() -> Self {
        let d = DofBlock::default();
        DofState { cur: d.sets, prev: d, target: d, step: d, frames: 0.0, rate: 0.0, probe: [0.0; 2], out: d.sets[0], w_2ac: 0 }
    }
}

impl DofState {
    /// Clears the word at `+0x2AC` (its readers are not traced yet).
    /// Original: 0x00EB0450
    #[allow(dead_code)] // tested pure port
    pub fn clear_2ac(&mut self) {
        self.w_2ac = 0;
    }

    /// Steps toward the target over `frames` (the step block reset to the
    /// defaults first; values `[0..7]` of each set).
    /// Original: 0x00EAB260
    fn compute_steps(&mut self) {
        self.step = DofBlock::default();
        for k in 0..3 {
            for i in 0..7 {
                self.step.sets[k][i] = (self.target.sets[k][i] - self.cur[k][i]) / self.frames;
            }
            self.probe = [self.step.sets[k][0], self.step.sets[k][4]];
        }
    }

    /// Event start: `from` replaces the current sets, `to` the target
    /// block; 10 frames, or 1 when `rate` is 0.
    /// Original: 0x00EB0300
    pub fn start(&mut self, from: Option<&[DofSet; 3]>, to: Option<&DofBlock>, rate: f32) {
        self.frames = if rate == 0.0 { 1.0 } else { 10.0 };
        self.rate = rate;
        if let Some(f) = from {
            self.cur = *f;
        }
        if let Some(t) = to {
            self.target = *t;
        }
        self.compute_steps();
    }

    /// Area Work change (only when the block's (room, no) differs from the
    /// target's): rate 0, `time` frames (1 if the last blend over-ran);
    /// time 0 makes it the target, previous and step block at once (the
    /// current sets snap on the next step).
    /// Original: 0x00EB0240
    pub fn area(&mut self, block: Option<&DofBlock>, time: f32) {
        let Some(b) = block else { return };
        if b.id == self.target.id {
            return;
        }
        let time = if self.frames < 0.0 { 1.0 } else { time };
        self.rate = 0.0;
        self.frames = time;
        if time == 0.0 {
            self.frames = 1.0;
            self.step = *b;
            self.prev = *b;
            self.target = *b;
            return;
        }
        self.prev = self.target;
        self.target = *b;
        self.compute_steps();
    }

    /// One frame of the blend. Rate mode: `cur += step × rate × 10`.
    /// Frame mode: `cur += step` while frames remain (−1 per call, not
    /// time-scaled); at ≤ 0 the sets snap to the target and the target
    /// block is copied into the previous and step blocks.
    /// Original: 0x00EAB330
    pub fn step(&mut self) {
        if self.rate > 0.0 {
            let m = self.rate * 10.0;
            for k in 0..3 {
                for i in 0..7 {
                    self.cur[k][i] += self.step.sets[k][i] * m;
                }
                self.probe = [self.cur[k][0], self.cur[k][4]];
            }
            return;
        }
        if self.frames <= 0.0 {
            return;
        }
        for k in 0..3 {
            for i in 0..7 {
                self.cur[k][i] += self.step.sets[k][i];
            }
            self.probe = [self.cur[k][0], self.cur[k][4]];
        }
        self.frames -= 1.0;
        if self.frames <= 0.0 {
            self.cur = self.target.sets;
            self.step = self.target;
            self.prev = self.target;
        }
    }

    /// The keyframe choice by `v` (inferred: the event frame): set 1 when
    /// `v` > its StartFrame (and Start ≠ End), else set 0 likewise; the
    /// chosen set's first five values are lerped toward the next set's by
    /// `(v − Start) / (End − Start)` (at most 1). None: set 0 as is.
    /// Original: 0x00EAB5E0
    pub fn choose(&mut self, v: f32) {
        let active = |s: &DofSet| s[9] != s[8] && s[8] < v;
        let k = if active(&self.cur[1]) {
            1
        } else if active(&self.cur[0]) {
            0
        } else {
            self.out = self.cur[0];
            return;
        };
        let (a, b) = (self.cur[k], self.cur[k + 1]);
        let t = ((v - a[8]) / (a[9] - a[8])).min(1.0);
        for i in 0..5 {
            self.out[i] = b[i] * t + a[i] * (1.0 - t);
        }
    }

    /// Per frame: step and choice in the event graphic mode only.
    /// Original: 0x00EB0210
    pub fn frame(&mut self, event_mode: bool, v: f32) {
        if event_mode {
            self.step();
            self.choose(v);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn clear_2ac_zeroes_word() {
        let mut d = super::DofState { w_2ac: 5, ..Default::default() };
        d.clear_2ac();
        assert_eq!(d.w_2ac, 0);
    }

    use super::*;

    fn block(id: i32, focus: f32) -> DofBlock {
        let mut b = DofBlock { id: (0, id), ..Default::default() };
        for s in &mut b.sets {
            s[0] = focus;
        }
        b
    }

    #[test]
    fn area_blend_steps_then_snaps() {
        let mut d = DofState::default();
        d.area(Some(&block(1, 10.0)), 4.0);
        assert_eq!(d.frames, 4.0);
        assert_eq!(d.step.sets[0][0], 2.5);
        for _ in 0..3 {
            d.step();
        }
        assert_eq!(d.cur[0][0], 7.5);
        d.step();
        assert_eq!(d.cur[0][0], 10.0);
        assert_eq!(d.frames, 0.0);
        // Same identity: no restart.
        d.area(Some(&block(1, 50.0)), 4.0);
        assert_eq!(d.target.sets[0][0], 10.0);
    }

    #[test]
    fn area_time_zero_snaps_on_next_step() {
        let mut d = DofState::default();
        d.area(Some(&block(2, 8.0)), 0.0);
        assert_eq!(d.frames, 1.0);
        d.step();
        assert_eq!(d.cur[0][0], 8.0);
    }

    #[test]
    fn rate_mode_scales_by_ten() {
        let mut d = DofState::default();
        d.start(None, Some(&block(3, 10.0)), 0.05);
        assert_eq!(d.frames, 10.0);
        d.step();
        assert!((d.cur[0][0] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn keyframe_choice() {
        let mut d = DofState::default();
        d.cur[0][0] = 0.0;
        d.cur[1][0] = 10.0;
        d.cur[0][8] = 100.0;
        d.cur[0][9] = 200.0;
        d.choose(150.0);
        assert_eq!(d.out[0], 5.0);
        d.choose(300.0);
        assert_eq!(d.out[0], 10.0);
        d.choose(50.0);
        assert_eq!(d.out, d.cur[0]);
    }
}
