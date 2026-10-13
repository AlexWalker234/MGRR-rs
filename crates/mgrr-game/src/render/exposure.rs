//! Auto exposure (`kido_*` of the GAD `<Filter>`): the filter manager's
//! adapted luminance `+0x4438` (0 at construction, `0x00EBF000`) follows
//! the frame's luminance and shifts the saturation register.
//!
//! * the texel: `0x00A2F510` (frame slot list `0x00A3AEC0`) draws
//!   `filter03.pso` (64 taps over u, v ∈ 0.3..0.7, averaged) of the scene
//!   colour target (`DAT_01B83C0C`) into texel (0, 0) of the 8 × 1 target
//!   `0x01BE0630` and copies it into ring slot `DAT_01EDAB9C` (0..3) of four
//!   8 × 8 textures at `0x01BE0718 + 0x4C·k` (`render::filter::luma_pass`);
//! * feed (`0x00EAE710`, per frame from `0x00A52510` while the post chain
//!   flag `DAT_01EDAB78` is set and the debug bit `DAT_01BEA080 & 0x2000`
//!   is clear): locks the previous ring slot, BGRA8 texel →
//!   `(0.114478 B + 0.298912 R + 0.586611 G) × DAT_018D5DF4`.
//!   `DAT_018D5DF0..DAT_018D5DF8` are fields of the static filter manager
//!   at `0x018D19C0` (`+0x4430` hdr_range, `+0x4434` = 1 / hdr_range,
//!   `+0x4438` the adapted luminance; 0.5 / 2 / 0 at construction,
//!   `0x00EBF000`), so the scale is 1 / the frame Work's `hdr_range`;
//! * adaptation (`0x00EACE00`): `lum += (target − lum) × kido_spd`, clamped
//!   to [`kido_min`, `kido_max`];
//! * use (`0x00EB50C0`): `g_Saido += −(lum − kido_base) × saido_range ×
//!   kido_range` (all four components).
//!
//! * the tone curve is rebuilt from the same luminance (`mgrr_stage::tone`).
//!
//! `0x00FCDF50` / `0x00FCE0E0` / `0x00FCDFC0` (called from `0x00EBBFD0`) are
//! not luminance passes: they set the samplers / constants of
//! `FilterScrShot` / `FilterScrShot4` / `FilterScrShot2` (`0x00FD0740`,
//! `0x00FD0B00`, `0x00FD0830`), the screenshot filter's chain.
//! DEVIATION: the texel arrives through an asynchronous readback (one or
//! two frames late instead of one), and adaptation runs once per rendered
//! frame that has a new texel (the exe: once per 60 Hz frame).

use super::filter::{FilterFrame, LumaFeed};
use bevy::prelude::*;
use mgrr_stage::gad::FilterParams;
use mgrr_stage::tone::ToneCurve;

/// Luma of the 1-pixel luminance target (bytes B, G, R, A), before the
/// `DAT_018D5DF4` scale.
/// Original: 0x00EAE710
pub fn target_luma(bgra: [u8; 4]) -> f32 {
    bgra[0] as f32 * 0.114478 + bgra[2] as f32 * 0.298912 + bgra[1] as f32 * 0.586611
}

/// The filter manager's exposure state: the adapted luminance and the
/// tone table (static, so both persist across stages).
#[derive(Resource, Default)]
pub struct Exposure {
    pub eye: EyeAdaptation,
    pub curve: ToneCurve,
}

/// Per frame: the curve and the `g_Saido` term from the luminance adapted
/// so far (`0x00EB50C0`, from `0x00EB5760`), then one adaptation step
/// toward the newest luminance texel (`0x00EAE710`, later in the frame).
/// A filter blended from two curves (`FilterGpu::work` = `None`) keeps its
/// LUT and is not adapted.
pub fn drive_exposure(feed: Res<LumaFeed>, mut exp: ResMut<Exposure>, mut frame: ResMut<FilterFrame>) {
    let Some(params) = frame.params.as_mut() else { return };
    let Some(work) = params.work.clone() else { return };
    let lum = exp.eye.lum;
    if exp.curve.build(&work, lum) {
        params.lut = exp.curve.lut();
    }
    params.saido_term = exp.eye.saido_term(&work);
    let texel = feed.0.lock().ok().and_then(|mut t| t.take());
    if let Some([r, g, b, a]) = texel {
        let inv = if work.hdr_range != 0.0 { 1.0 / work.hdr_range } else { 0.0 };
        exp.eye.adapt(target_luma([b, g, r, a]) * inv, &work);
        debug!("exposure: texel {:?} target {:.2} lum {:.2} saido term {:.4}", [r, g, b, a], target_luma([b, g, r, a]) * inv, exp.eye.lum, params.saido_term);
    }
}

/// The adapted luminance (`+0x4438`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EyeAdaptation {
    pub lum: f32,
}

impl EyeAdaptation {
    /// One frame toward `target`.
    /// Original: 0x00EACE00
    pub fn adapt(&mut self, target: f32, f: &FilterParams) {
        self.lum += (target - self.lum) * f.kido_spd;
        if self.lum < f.kido_min {
            self.lum = f.kido_min;
        }
        if f.kido_max < self.lum {
            self.lum = f.kido_max;
        }
    }

    /// The term added to every component of `g_Saido` (`0x00EB50C0`).
    pub fn saido_term(&self, f: &FilterParams) -> f32 {
        -((self.lum - f.kido_base) * f.saido_range * f.kido_range)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::Vec4;

    fn params() -> FilterParams {
        // R-00 `r100_00.gad` Work 0 values.
        FilterParams {
            flags: [0; 4],
            points: Vec::new(),
            saido: Vec4::ZERO,
            color: Vec4::ONE,
            bg_color: Vec4::ZERO,
            glare_color: Vec4::ZERO,
            add_color: Vec4::ZERO,
            hdr_range: 0.680882,
            kido_base: 101.706,
            kido_range: 0.198235,
            kido_min: 4.11765,
            kido_max: 148.667,
            saido_range: 0.0147529,
            kido_spd: 0.0167059,
            glare_range: 0.0,
            glare_range_alpha_mul: 0.0,
        }
    }

    #[test]
    fn adapts_and_clamps() {
        let f = params();
        let mut e = EyeAdaptation::default();
        e.adapt(0.0, &f);
        assert_eq!(e.lum, f.kido_min);
        e.lum = f.kido_base;
        assert!(e.saido_term(&f).abs() < 1e-6);
        e.adapt(1000.0, &f);
        assert!((e.lum - (101.706 + (1000.0 - 101.706) * 0.0167059)).abs() < 1e-3);
        for _ in 0..1000 {
            e.adapt(1000.0, &f);
        }
        assert_eq!(e.lum, f.kido_max);
        assert!(e.saido_term(&f) < 0.0);
    }

    #[test]
    fn luma_weights() {
        assert!((target_luma([255, 255, 255, 255]) - 255.0 * 1.000001).abs() < 1e-2);
        assert!((target_luma([0, 0, 255, 0]) - 76.22256).abs() < 1e-3);
    }
}
