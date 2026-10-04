//! Extensions `cUIEx0003` and `cUIEx0501`: a node drawn as a strip of
//! horizontal rows whose x offsets jump to new random values every few
//! frames (the HUD's "glitch"), and for 0501 drawn with the
//! `uicustomobj*` shaders (`mgrr_render::ui::UiProgram`): the screen-pixel
//! grid (scanlines) and a red-channel offset.
//!
//! From the exe:
//! * data (`0x00CCF8F0` / `0x00CCFAB0`): `[0]` rows − 1 (< 1 → 2 rows),
//!   `[1]` interval in frames, `[2]` chance in percent (0..100), `[3]` 0 =
//!   grid on (0501: draw mode 5 `uicustomobjshader`, else 7
//!   `uicustomobjlightshader`), `[4]` red offset in texels (`g_RedOffset` =
//!   offset / texture size), `[6]` / `[7]` small / large amplitude in pixels;
//! * offsets (`0x00CB4810`): per row, with probability `chance` % the large
//!   amplitude else the small one, `(1 − 2·rand) · amplitude`; the previous
//!   target is kept;
//! * update (`0x00CB48A0`): time accumulates; past the interval it resets
//!   and draws new targets, else rows sit at `lerp(previous, target,
//!   elapsed / interval)`;
//! * geometry (`0x00CE8060` images / `0x00CE8F90` 0501 images, `0x00D20740`
//!   text — at most 3 rows): the node's quad cut into rows from top to
//!   bottom, row `k` shifted by its offset; every vertex takes the node's
//!   first (top-left) colour.

use mgrr_formats::uid::UidNode;

pub const EXT_STRIP: u32 = 3;
pub const EXT_GLITCH: u32 = 501;

/// The parameters of a strip node.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StripParams {
    pub ext: u32,
    pub rows: usize,
    /// Seconds between new targets.
    pub interval: f32,
    pub chance: u32,
    /// 0501: drawn with the grid (`uicustomobjshader`), else without.
    pub grid: bool,
    /// Red channel offset in texels (0501).
    pub red_offset: f32,
    pub small: f32,
    pub large: f32,
}

impl StripParams {
    pub fn of(node: &UidNode) -> Option<StripParams> {
        if node.extension != EXT_STRIP && node.extension != EXT_GLITCH {
            return None;
        }
        let d = &node.extension_data;
        let count = d[0] as i32;
        Some(StripParams {
            ext: node.extension,
            rows: if count < 1 { 2 } else { (count as usize + 1).min(64) },
            interval: d[1] as i32 as f32 / 60.0,
            chance: (d[2] as i32).clamp(0, 100) as u32,
            grid: d[3] == 0,
            red_offset: if node.extension == EXT_GLITCH { d[4] as i32 as f32 } else { 0.0 },
            small: f32::from_bits(d[6]),
            large: f32::from_bits(d[7]),
        })
    }
}

/// The game's linear congruential generator for these effects
/// (`0x01DD0814`: `x · 0x19660D + 0x3C6EF35F`, uniform = `(x >> 8) · 2⁻²⁴`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiRng(pub u32);

impl UiRng {
    pub fn next_unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(0x19660D).wrapping_add(0x3C6EF35F);
        (self.0 >> 8) as f32 * (1.0 / 16_777_216.0)
    }

    /// 0..100 (the percent roll).
    pub fn percent(&mut self) -> u32 {
        ((self.next_unit() * 100.0) as u32).min(99)
    }
}

/// Runtime state of a strip node.
#[derive(Debug, Clone, PartialEq)]
pub struct StripState {
    pub params: StripParams,
    previous: Vec<f32>,
    target: Vec<f32>,
    elapsed: f32,
    t: f32,
}

impl StripState {
    /// Two rounds of targets, as the extension's setup draws them.
    pub fn new(params: StripParams, rng: &mut UiRng) -> StripState {
        let mut s = StripState { params, previous: vec![0.0; params.rows], target: vec![0.0; params.rows], elapsed: 0.0, t: 0.0 };
        s.next_targets(rng);
        s.next_targets(rng);
        s
    }

    fn next_targets(&mut self, rng: &mut UiRng) {
        for i in 0..self.params.rows {
            let amp = if rng.percent() < self.params.chance { self.params.large } else { self.params.small };
            self.previous[i] = self.target[i];
            self.target[i] = (1.0 - 2.0 * rng.next_unit()) * amp;
        }
    }

    pub fn update(&mut self, dt: f32, rng: &mut UiRng) {
        self.elapsed += dt;
        if self.elapsed < self.params.interval {
            self.t = self.elapsed / self.params.interval;
        } else {
            self.elapsed = 0.0;
            self.t = 0.0;
            self.next_targets(rng);
        }
    }

    /// X offset of row `k` (layout pixels, node space).
    pub fn offset(&self, k: usize) -> f32 {
        match (self.previous.get(k), self.target.get(k)) {
            (Some(&p), Some(&c)) => (c - p) * self.t + p,
            _ => 0.0,
        }
    }

    pub fn rows(&self) -> usize {
        self.params.rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_stay_within_the_amplitudes() {
        let p = StripParams { ext: EXT_GLITCH, rows: 2, interval: 3.0 / 60.0, chance: 9, grid: true, red_offset: 2.0, small: 0.2, large: 3.0 };
        let mut rng = UiRng(1);
        let mut s = StripState::new(p, &mut rng);
        let mut big = 0;
        for _ in 0..600 {
            s.update(1.0 / 60.0, &mut rng);
            for k in 0..2 {
                let o = s.offset(k);
                assert!(o.abs() <= 3.0 + 1e-5);
                if o.abs() > 0.2 + 1e-5 {
                    big += 1;
                }
            }
        }
        assert!(big > 0, "the 9 % large jumps never happened");
        assert_eq!(StripParams { rows: 8, ..p }.rows, 8);
    }
}
