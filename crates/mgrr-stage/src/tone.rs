//! The colour filter's tone curve as the exe builds it every frame
//! (`0x00EB50C0` → `0x00EB4790`, uploaded by `0x00EAC880`).
//!
//! The filter manager (static at `0x018D19C0`) keeps a `float[256]` table
//! (`+0x7C`, zero at start, entries the builder does not reach keep their
//! old value). The builder fits two natural cubic splines over a uniform
//! knot parameter: X = (−5, the `pnt` x bytes + `off`, 261) and
//! Y = (0, the `pnt` y bytes, 256); with `hdr_range` exactly 0.5 the first
//! knot is −2.5 and the ends are (143, 143), (261, 266). `off` and the
//! gain `s` come from the adapted luminance (`+0x4438`, `DAT_018D5DF8`):
//! `off = (lum − kido_base) × kido_range`, `s = 1 − off × 0.005` (not
//! below 0.98 unless `hdr_range` is 0.5). The splines are walked in 42
//! steps of `n / 48`; between two steps the table is filled by a linear
//! ramp of Y / 256 (× `s`, clamped to 0..1) over the integer X range.
//! The upload writes `round(clamp(v) × 255)` into B, G, R (A = 255).
//!
//! The debug flag `DAT_01BEA080 & 0x2000` (off = 0, s = 1) is never set in
//! the retail game and is not ported.

use crate::gad::FilterParams;

/// `StaticSpline<float,18>` capacity.
pub const SPLINE_CAP: usize = 18;

/// The forward-elimination factors of the (1, 4, 1) tridiagonal system:
/// `t[0] = 0`, `t[i] = 1 / (4 − t[i−1])`, each stored as f32.
/// Original: 0x00E13A40 (static initialiser of the table at 0x01DD8F60)
fn thomas_factors() -> [f32; SPLINE_CAP] {
    let mut t = [0f32; SPLINE_CAP];
    for i in 1..SPLINE_CAP {
        t[i] = (1.0f64 / (4.0 - t[i - 1] as f64)) as f32;
    }
    t
}

/// A natural cubic spline over the knot parameter 0, 1, …, n − 1:
/// segment `i` is `y[i] + b·u + c·u² + d·u³`.
#[derive(Debug, Clone, PartialEq)]
pub struct Spline {
    y: Vec<f32>,
    b: Vec<f32>,
    c: Vec<f32>,
    d: Vec<f32>,
}

impl Spline {
    /// `None` for fewer than 3 or more than 18 knots (the exe logs and
    /// leaves the spline unbuilt).
    /// Original: 0x009D2F00 (StaticSpline<float,18> build, vtable slot 1)
    pub fn build(y: &[f32]) -> Option<Spline> {
        let n = y.len();
        if !(3..=SPLINE_CAP).contains(&n) {
            return None;
        }
        let t = thomas_factors();
        let f = |v: f64| v as f32;
        let mut c = vec![0f32; n];
        for i in 1..n - 1 {
            c[i] = f(((y[i - 1] as f64 - y[i] as f64 * 2.0) + y[i + 1] as f64) * 3.0);
        }
        for i in 1..n - 1 {
            c[i] = f((c[i] as f64 - c[i - 1] as f64) * t[i] as f64);
        }
        for i in (1..n - 1).rev() {
            c[i] = f(c[i] as f64 - t[i] as f64 * c[i + 1] as f64);
        }
        let mut d = vec![0f32; n];
        for i in 0..n - 1 {
            d[i] = f((c[i + 1] as f64 - c[i] as f64) * 0.33333334f32 as f64);
        }
        let mut b = vec![0f32; n];
        for i in 0..n - 1 {
            b[i] = f(((y[i + 1] as f64 - y[i] as f64) - c[i] as f64) - d[i] as f64);
        }
        Some(Spline { y: y.to_vec(), b, c, d })
    }

    /// The value at parameter `t`: segment `clamp(floor(t), 0, n − 1)`,
    /// so past the last knot the value stays at `y[n − 1]`.
    /// Original: 0x009D3240 (StaticSpline<float,18> evaluate, vtable slot 2)
    pub fn eval(&self, t: f32) -> f32 {
        let hi = (self.y.len() - 1) as f64;
        let mut fl = (t as f64).floor();
        if fl <= 0.0 {
            fl = 0.0;
        }
        if hi < fl {
            fl = hi;
        }
        let i = fl as usize;
        let u = t as f64 - fl;
        (((self.d[i] as f64 * u + self.c[i] as f64) * u + self.b[i] as f64) * u + self.y[i] as f64) as f32
    }
}

/// The filter manager's tone table (`0x018D19C0 + 0x7C`).
#[derive(Debug, Clone, PartialEq)]
pub struct ToneCurve {
    pub table: [f32; 256],
}

impl Default for ToneCurve {
    fn default() -> Self {
        ToneCurve { table: [0.0; 256] }
    }
}

impl ToneCurve {
    /// Rebuilds the table from the frame's Work and the adapted luminance
    /// (`lum`, `+0x4438`). Returns false (table unchanged) when a spline
    /// cannot be built: more than 15 points, or none while `hdr_range` is
    /// not 0.5 (the exe would evaluate an empty spline there).
    /// Original: 0x00EB4790
    pub fn build(&mut self, f: &FilterParams, lum: f32) -> bool {
        let half = f.hdr_range == 0.5;
        let mut off = ((lum as f64 - f.kido_base as f64) * f.kido_range as f64) as f32;
        let mut s = (1.0 - off as f64 * 0.005f32 as f64) as f32;
        if half {
            off = (off as f64 * 1.0) as f32;
        } else if (s as f64) < 0.98f32 as f64 {
            s = 0.98;
        }
        let byte = |v: f32| v.round().clamp(0.0, 255.0);
        let mut xs = vec![if half { -2.5f32 } else { -5.0 }];
        let mut ys = vec![0f32];
        for &(x, y) in &f.points {
            xs.push((byte(x) as f64 + off as f64) as f32);
            ys.push(byte(y));
        }
        if half {
            xs.extend([143.0, 261.0]);
            ys.extend([143.0, 266.0]);
        } else {
            xs.push(261.0);
            ys.push(256.0);
        }
        let (Some(sx), Some(sy)) = (Spline::build(&xs), Spline::build(&ys)) else { return false };
        let step = (xs.len() as f64 / 48.0) as f32;
        // [0x10] previous y, [0x14] parameter, EDI previous integer x, ESI last index.
        let (mut a, mut t, mut i0, mut last) = (0f32, 0f32, 0i32, 0i32);
        for _ in 0..42 {
            let xv = sx.eval(t);
            let yv = (sy.eval(t) as f64 * (1.0 / 256.0)) as f32;
            let tn = (step as f64 + t as f64) as f32;
            let i0f = i0 as f32;
            let count = (xv as f64 - i0f as f64).trunc() as i32;
            let slope = if count != 0 { ((yv as f64 - a as f64) / count as f64) as f32 } else { 0.0 };
            let mut v = a;
            if xv as f64 >= i0f as f64 {
                let mut x = i0;
                loop {
                    last = x;
                    let w = (v as f64 * s as f64) as f32;
                    let slot = if x < 0 {
                        last = 0;
                        Some(0)
                    } else if x > 255 {
                        None
                    } else {
                        Some(x as usize)
                    };
                    if let Some(k) = slot {
                        self.table[k] = if w < 0.0 {
                            0.0
                        } else if w > 1.0 {
                            1.0
                        } else {
                            w
                        };
                    }
                    v = (v as f64 + slope as f64) as f32;
                    x += 1;
                    if !(x as f64 <= xv as f64) {
                        break;
                    }
                }
            }
            t = tn;
            i0 = (xv as f64).trunc() as i32;
            a = yv;
        }
        // The exe's tail fill writes 1.0 to the last index only (its store
        // index does not advance); with the 261 end knot it never runs.
        if last <= 255 {
            self.table[last as usize] = 1.0;
        }
        true
    }

    /// The 256 × 1 `ColorTableTexture` bytes (B = G = R, A = 255).
    /// Original: 0x00EAC880
    pub fn lut(&self) -> [u8; 256] {
        self.table.map(|v| (v.clamp(0.0, 1.0) as f64 * 255.0).round_ties_even() as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec4;

    fn work(points: Vec<(f32, f32)>, hdr: f32) -> FilterParams {
        FilterParams {
            flags: [0; 4],
            points,
            saido: Vec4::ZERO,
            color: Vec4::ONE,
            bg_color: Vec4::ZERO,
            glare_color: Vec4::ZERO,
            add_color: Vec4::ZERO,
            hdr_range: hdr,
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
    fn thomas_table() {
        let t = thomas_factors();
        assert_eq!(t[0], 0.0);
        assert_eq!(t[1], 0.25);
        assert!((t[17] - (2.0 - 3f32.sqrt()) ).abs() < 1e-6);
    }

    #[test]
    fn spline_hits_knots_and_holds_past_the_end() {
        let s = Spline::build(&[0.0, 10.0, 40.0, 50.0]).unwrap();
        for (i, y) in [0.0, 10.0, 40.0, 50.0].into_iter().enumerate() {
            assert!((s.eval(i as f32) - y).abs() < 1e-4);
        }
        assert_eq!(s.eval(7.5), 50.0);
        assert!(Spline::build(&[0.0, 1.0]).is_none());
        assert!(Spline::build(&[0.0; 19]).is_none());
    }

    #[test]
    fn curve_at_base_luminance() {
        // lum = kido_base: off = 0, s = 1.
        let f = work(vec![(64.0, 48.0), (192.0, 208.0)], 0.680882);
        let mut c = ToneCurve::default();
        assert!(c.build(&f, f.kido_base));
        let lut = c.lut();
        assert!(lut.windows(2).all(|w| w[0] <= w[1]));
        assert!((lut[64] as i32 - 48).abs() <= 1);
        assert!((lut[192] as i32 - 208).abs() <= 1);
        assert!(lut[255] >= 250);
        // Brighter adapted luminance shifts the knots right and scales down.
        let mut d = ToneCurve::default();
        assert!(d.build(&f, f.kido_max));
        assert!(d.lut()[128] < lut[128]);
        // No points and hdr_range ≠ 0.5: two knots, nothing built.
        let mut e = ToneCurve::default();
        assert!(!e.build(&work(vec![], 0.68), 0.0));
        assert_eq!(e.table, [0.0; 256]);
    }
}
