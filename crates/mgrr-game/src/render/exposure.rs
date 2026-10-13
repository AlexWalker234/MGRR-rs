//! Auto exposure (`kido_*` of the GAD `<Filter>`): the filter manager's
//! adapted luminance `+0x4438` (0 at construction, `0x00EBF000`) follows
//! the frame's luminance and shifts the saturation register.
//!
//! * feed (`0x00EAE710`, per frame from `0x00A52510` while the post chain
//!   flag `DAT_01EDAB78` is set and the debug bit `DAT_01BEA080 & 0x2000`
//!   is clear): the 1-pixel luminance target's BGRA8 texel →
//!   `(0.114478 B + 0.298912 R + 0.586611 G) × DAT_018D5DF4`;
//! * adaptation (`0x00EACE00`): `lum += (target − lum) × kido_spd`, clamped
//!   to [`kido_min`, `kido_max`];
//! * use (`0x00EB50C0`): `g_Saido += −(lum − kido_base) × saido_range ×
//!   kido_range` (all four components).
//!
//! DEVIATION / not found: the pass that renders the 1-pixel luminance
//! target (the `kido` passes `0x00FCDF50` / `0x00FCE0E0` / `0x00FCDFC0` of
//! the glare chain) is not ported, and no store to the scale
//! `DAT_018D5DF4` was found (0 in the image; written at runtime through a
//! pointer). Without a feed the port keeps the exposure term at 0 (the
//! saturation as authored) rather than the exe's no-feed value
//! (lum 0 → `kido_base × saido_range × kido_range`).

use mgrr_stage::gad::FilterParams;

/// Luma of the 1-pixel luminance target (bytes B, G, R, A), before the
/// `DAT_018D5DF4` scale.
/// Original: 0x00EAE710
pub fn target_luma(bgra: [u8; 4]) -> f32 {
    bgra[0] as f32 * 0.114478 + bgra[2] as f32 * 0.298912 + bgra[1] as f32 * 0.586611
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
