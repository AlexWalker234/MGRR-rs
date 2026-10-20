//! Cloth wind sources in motion: the per-frame driver of one source
//! (0x009FBDD0), the two local sources' step (0x009FF680) and the world wind
//! that sets those local sources up from the global wind work (0x009FFDF0).
//!
//! Source record words (0x24 per source, see `cloth_wind.rs`): 0 type
//! (1 = directional), 4..6 local position, 8..0xA local tip (`Offset2`),
//! 0xC radius, 0xD power (`Power`), 0xE interval (`Timer`), 0xF pulse
//! amplitude (`SwingRate`), 0x10 pulse speed (`SwingSpd`), 0x11 rest time
//! (`DelayMax`), 0x12 interval timer, 0x14..0x17 world position, 0x18..0x1B
//! direction, 0x1C pulse phase, 0x1D current power, 0x1E rest timer, 0x1F
//! swing amplitude (`RotMax`), 0x20 swing speed (`RotSpd`), 0x21 swing
//! phase, 0x22 swing mode (0 continuous, 1 stepped per interval, 2 random
//! per interval).

use crate::cloth_wind::{transform_normal, BoneMatrix, LOCAL_SOURCES};
use crate::cloth_work::ClothWork;
use crate::enemy::item::Lcg;
use crate::event_camera::wrap_angle;
use std::f32::consts::PI;

fn gf(cw: &ClothWork, i: usize) -> f32 {
    f32::from_bits(cw.w[i])
}

fn sf(cw: &mut ClothWork, i: usize, v: f32) {
    cw.w[i] = v.to_bits();
}

/// `D3DXMatrixRotationY` (row-vector convention).
fn rotation_y(a: f32) -> BoneMatrix {
    let (s, c) = a.sin_cos();
    [[c, 0.0, -s, 0.0], [0.0, 1.0, 0.0, 0.0], [s, 0.0, c, 0.0], [0.0, 0.0, 0.0, 1.0]]
}

/// `D3DXMatrixMultiply(a, b)`: `a` applied first.
fn mul(a: &BoneMatrix, b: &BoneMatrix) -> BoneMatrix {
    let mut o = [[0.0; 4]; 4];
    for (r, row) in o.iter_mut().enumerate() {
        for (c, v) in row.iter_mut().enumerate() {
            *v = (0..4).map(|k| a[r][k] * b[k][c]).sum();
        }
    }
    o
}

/// `D3DXVec3TransformNormal` plus the matrix translation.
fn coord(v: [f32; 3], m: &BoneMatrix) -> [f32; 3] {
    let n = transform_normal(v, m);
    [n[0] + m[3][0], n[1] + m[3][1], n[2] + m[3][2]]
}

/// Original: 0x009FBDD0 (step one wind source; `bone` is the source's bone
/// matrix, `None` for the global / local sources). While the rest timer
/// runs the power is 0. Otherwise the power pulses as
/// `(sin(phase) · amplitude + 1) · Power` clamped to 0..1, the source turns
/// about Y by `sin(swing phase) · RotMax` (in the bone's frame), the
/// position and tip go to the world, and every `Timer` frames the rest timer
/// restarts (and swing modes 1 / 2 step / re-roll the swing phase). A
/// directional source blows along tip − position scaled by the power; a
/// radial one slides its centre toward the tip over the interval and points
/// along that slide (+Y when it has not moved). `rng` is the game's LCG
/// (`DAT_01DD0814`, `0x00DDE300(−π, π)`).
pub fn drive_source(cw: &mut ClothWork, s: usize, bone: Option<&BoneMatrix>, dt: f32, rng: &mut Lcg) {
    if 0.0 < gf(cw, s + 0x1E) {
        sf(cw, s + 0x1E, gf(cw, s + 0x1E) - dt);
        sf(cw, s + 0x1D, 0.0);
        return;
    }
    let phase = wrap_angle(gf(cw, s + 0x10) * dt + gf(cw, s + 0x1C));
    sf(cw, s + 0x1C, phase);
    let p = (phase.sin() * gf(cw, s + 0xF) + 1.0) * gf(cw, s + 0xD);
    sf(cw, s + 0x1D, p);
    if p < 0.0 {
        sf(cw, s + 0x1D, 0.0);
    }
    if 1.0 < gf(cw, s + 0x1D) {
        sf(cw, s + 0x1D, 1.0);
    }
    // The turn uses the swing phase from before this frame's advance.
    let angle = gf(cw, s + 0x21).sin() * gf(cw, s + 0x1F);
    let mode = cw.w[s + 0x22];
    if mode == 0 {
        sf(cw, s + 0x21, wrap_angle(gf(cw, s + 0x20) * dt + gf(cw, s + 0x21)));
    }
    let rot = rotation_y(angle);
    let m = match bone {
        Some(b) => mul(&rot, b),
        None => rot,
    };
    let pos = coord([gf(cw, s + 4), gf(cw, s + 5), gf(cw, s + 6)], &m);
    for (k, v) in pos.iter().enumerate() {
        sf(cw, s + 0x14 + k, *v);
    }
    let tip3 = coord([gf(cw, s + 8), gf(cw, s + 9), gf(cw, s + 0xA)], &m);
    // DEVIATION: the tip's w is an unwritten stack word in the exe; 0 here.
    let tip = [tip3[0], tip3[1], tip3[2], 0.0];
    let t = gf(cw, s + 0x12) + dt;
    sf(cw, s + 0x12, t);
    let interval = gf(cw, s + 0xE);
    if !(t <= interval) {
        sf(cw, s + 0x12, 0.0);
        cw.w[s + 0x1E] = cw.w[s + 0x11];
        match mode {
            1 => sf(cw, s + 0x21, wrap_angle(dt * gf(cw, s + 0x20) + gf(cw, s + 0x21))),
            2 => sf(cw, s + 0x21, rng.float(-PI, PI)),
            _ => {}
        }
    }
    let pos4 = [gf(cw, s + 0x14), gf(cw, s + 0x15), gf(cw, s + 0x16), gf(cw, s + 0x17)];
    if cw.w[s] == 1 {
        let power = gf(cw, s + 0x1D);
        for k in 0..4 {
            sf(cw, s + 0x18 + k, (tip[k] - pos4[k]) * power);
        }
        return;
    }
    // DEVIATION: word 0x1B takes an unwritten stack word in the exe; 0 here.
    for (k, v) in [0.0, 0.0, 1.0, 0.0].iter().enumerate() {
        sf(cw, s + 0x18 + k, *v);
    }
    if !(0.0 < interval) {
        return;
    }
    let f = gf(cw, s + 0x12) / interval;
    let d: [f32; 4] = std::array::from_fn(|k| (tip[k] - pos4[k]) * f);
    for k in 0..4 {
        sf(cw, s + 0x14 + k, pos4[k] + d[k]);
    }
    let l = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    if !(0.0 < l) {
        for (k, v) in [0.0, 1.0, 0.0, d[3]].iter().enumerate() {
            sf(cw, s + 0x18 + k, *v);
        }
        return;
    }
    // 0x00DDF460 on the xyz (its NaN fallback is unreachable once l > 0).
    let n = l.sqrt();
    for k in 0..3 {
        sf(cw, s + 0x18 + k, d[k] / n);
    }
}

/// Original: 0x009FF680 (step the two local wind sources while word 4 is
/// set; the exe inlines 0x009FBDD0 with no bone).
pub fn step_local_winds(cw: &mut ClothWork, dt: f32, rng: &mut Lcg) {
    if cw.w[4] == 0 {
        return;
    }
    for s in LOCAL_SOURCES {
        drive_source(cw, s, None, dt, rng);
    }
}

/// The global wind work `DAT_01BE8EA0`: mode (1 blow away from `vec`, 2 blow
/// toward it, 3 blow along it; anything else none), power `+0x4`, vector
/// `+0x10`. Only 0x009FFDF0 references it by address in the exe (reads).
/// Re-searched 2026-10-20 (batch 15: xrefs, immediates and memory operands
/// `0x01BE8EA0..BF`, the neighbouring object `0x01BE8E40`'s methods): the
/// only store into the block is the CRT static init `0x014AFA60`, which
/// writes an uninitialised stack float to `+0x1C` (`0x01BE8EBC`, an unused
/// lane of the vector). The mode stays 0 (zeroed `.bss`): the PC exe never
/// blows the world wind, and neither does the port unless a test sets it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WorldWind {
    pub mode: u32,
    pub power: f32,
    pub vec: [f32; 4],
}

/// Original: 0x009FFDF0 (world wind into the local sources). `pos` is the
/// `+0x50` row of the word 0x2BD model when set, else of the word 0x2BC
/// model (`None` when there is no model: returns false). The direction by
/// mode is normalised (xyz) and scaled by the power; with it, the first
/// local source blows along (x, 0.4·|z|, z) and the second along
/// (x, −0.4·|z|, z). The first call (word 4 = 0) sets both sources up
/// (directional, power 0.005, the first on a random 5..8 s interval, random
/// 5..10 rest and 20°..40° swing re-rolled each interval; the second on a 5 s
/// interval, rest 15, swing 15°..25° at 4°..6° a frame) and sets word 4;
/// later calls only refresh the two directions. True when the wind blows.
pub fn world_wind(cw: &mut ClothWork, pos: Option<[f32; 4]>, wind: &WorldWind, rng: &mut Lcg) -> bool {
    let Some(p) = pos else { return false };
    let v = wind.vec;
    let mut d = match wind.mode {
        1 => std::array::from_fn::<f32, 4, _>(|k| p[k] - v[k]),
        2 => std::array::from_fn(|k| v[k] - p[k]),
        3 => v,
        _ => return false,
    };
    let l = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    if !(0.0 < l) {
        return false;
    }
    let n = l.sqrt();
    for x in d.iter_mut().take(3) {
        *x /= n;
    }
    for x in d.iter_mut() {
        *x *= wind.power;
    }
    let up = 0.4 * d[2].abs();
    let [a, b] = LOCAL_SOURCES;
    let set_dir = |cw: &mut ClothWork, s: usize, y: f32| {
        for (k, x) in [d[0], y, d[2], d[3]].iter().enumerate() {
            sf(cw, s + 8 + k, *x);
        }
    };
    if cw.w[4] != 0 {
        set_dir(cw, a, up);
        set_dir(cw, b, -up);
        return true;
    }
    cw.w[4] = 1;
    let w = d[3];
    let init = |cw: &mut ClothWork, s: usize| {
        cw.w[s] = 1;
        cw.w[s + 1] = 0xFFF;
        for k in 0..3 {
            cw.w[s + 4 + k] = 0;
            cw.w[s + 0x14 + k] = 0;
            cw.w[s + 0x18 + k] = 0;
        }
        sf(cw, s + 7, w);
        sf(cw, s + 0x17, w);
        sf(cw, s + 0x1B, w);
        cw.w[s + 0xC] = 0;
        sf(cw, s + 0xD, 0.005);
        sf(cw, s + 0x10, 0.174_532_92);
        for z in [0x12, 0x1C, 0x1E, 0x21] {
            cw.w[s + z] = 0;
        }
    };
    init(cw, a);
    set_dir(cw, a, up);
    sf(cw, a + 0xE, rng.float(5.0, 8.0));
    sf(cw, a + 0xF, 0.5);
    sf(cw, a + 0x11, rng.float(5.0, 10.0));
    sf(cw, a + 0x1F, rng.float(0.349_065_84, 0.698_131_7));
    cw.w[a + 0x22] = 2;
    cw.w[a + 0x20] = 0;
    init(cw, b);
    set_dir(cw, b, -up);
    sf(cw, b + 0xE, 5.0);
    sf(cw, b + 0xF, 1.0);
    sf(cw, b + 0x11, 15.0);
    sf(cw, b + 0x1F, rng.float(0.261_799_4, 0.436_332_32));
    sf(cw, b + 0x20, rng.float(0.069_813_17, 0.104_719_76));
    cw.w[b + 0x22] = 0;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn src(cw: &mut ClothWork, s: usize, ty: u32, local: [f32; 3], tip: [f32; 3]) {
        cw.w[s] = ty;
        for k in 0..3 {
            sf(cw, s + 4 + k, local[k]);
            sf(cw, s + 8 + k, tip[k]);
        }
        sf(cw, s + 0xD, 1.0); // power
        sf(cw, s + 0xE, 10.0); // interval
        sf(cw, s + 0x11, 3.0); // rest
    }

    #[test]
    fn rest_timer_holds_the_power_at_zero() {
        let mut cw = ClothWork::default();
        let s = LOCAL_SOURCES[0];
        sf(&mut cw, s + 0x1E, 2.0);
        sf(&mut cw, s + 0x1D, 0.7);
        drive_source(&mut cw, s, None, 0.5, &mut Lcg::default());
        assert_eq!((gf(&cw, s + 0x1E), gf(&cw, s + 0x1D)), (1.5, 0.0));
    }

    #[test]
    fn directional_source_blows_along_the_tip_in_the_bone_frame() {
        let mut cw = ClothWork::default();
        let s = 0xC;
        src(&mut cw, s, 1, [0.0, 0.0, 0.0], [0.0, 0.0, 2.0]);
        sf(&mut cw, s + 0xF, 0.5); // pulse amplitude
        sf(&mut cw, s + 0x10, PI / 2.0); // pulse speed: phase π/2 after dt 1
        // bone: translate (1, 2, 3)
        let bone = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [1.0, 2.0, 3.0, 1.0]];
        drive_source(&mut cw, s, Some(&bone), 1.0, &mut Lcg::default());
        // power (sin(π/2)·0.5 + 1)·1 = 1.5 clamped to 1
        assert_eq!(gf(&cw, s + 0x1D), 1.0);
        assert_eq!([gf(&cw, s + 0x14), gf(&cw, s + 0x15), gf(&cw, s + 0x16)], [1.0, 2.0, 3.0]);
        assert_eq!([gf(&cw, s + 0x18), gf(&cw, s + 0x19), gf(&cw, s + 0x1A)], [0.0, 0.0, 2.0]);
        assert_eq!(gf(&cw, s + 0x12), 1.0);
    }

    #[test]
    fn swing_turns_about_y_and_interval_starts_the_rest() {
        let mut cw = ClothWork::default();
        let s = 0xC;
        src(&mut cw, s, 1, [0.0; 3], [0.0, 0.0, 1.0]);
        sf(&mut cw, s + 0x21, PI / 2.0); // swing phase
        sf(&mut cw, s + 0x1F, PI / 2.0); // RotMax: turn 90°
        sf(&mut cw, s + 0x20, 0.25); // swing speed
        sf(&mut cw, s + 0x12, 9.5);
        cw.w[s + 0x22] = 1;
        drive_source(&mut cw, s, None, 1.0, &mut Lcg::default());
        // +Z turned 90° about Y is +X
        assert!((gf(&cw, s + 0x18) - 1.0).abs() < 1e-6 && gf(&cw, s + 0x1A).abs() < 1e-6);
        // the interval ran out: timer 0, rest = DelayMax, mode 1 steps the phase
        assert_eq!((gf(&cw, s + 0x12), gf(&cw, s + 0x1E)), (0.0, 3.0));
        assert!((gf(&cw, s + 0x21) - (PI / 2.0 + 0.25)).abs() < 1e-6);
        // mode 2 re-rolls it within ±π
        sf(&mut cw, s + 0x1E, 0.0);
        sf(&mut cw, s + 0x12, 9.5);
        cw.w[s + 0x22] = 2;
        drive_source(&mut cw, s, None, 1.0, &mut Lcg::default());
        assert!(gf(&cw, s + 0x21).abs() <= PI);
    }

    #[test]
    fn radial_source_slides_toward_the_tip() {
        let mut cw = ClothWork::default();
        let s = 0xC;
        src(&mut cw, s, 0, [0.0; 3], [4.0, 0.0, 0.0]);
        sf(&mut cw, s + 0x12, 4.0); // timer 4 → 5 of 10
        drive_source(&mut cw, s, None, 1.0, &mut Lcg::default());
        assert_eq!(gf(&cw, s + 0x14), 2.0);
        assert_eq!([gf(&cw, s + 0x18), gf(&cw, s + 0x19), gf(&cw, s + 0x1A)], [1.0, 0.0, 0.0]);
        // at timer 0 nothing slides: +Y
        let mut c2 = ClothWork::default();
        src(&mut c2, s, 0, [0.0; 3], [4.0, 0.0, 0.0]);
        sf(&mut c2, s + 0x12, -1.0);
        drive_source(&mut c2, s, None, 1.0, &mut Lcg::default());
        assert_eq!([gf(&c2, s + 0x18), gf(&c2, s + 0x19), gf(&c2, s + 0x1A)], [0.0, 1.0, 0.0]);
    }

    #[test]
    fn world_wind_sets_up_then_refreshes_the_local_sources() {
        let mut cw = ClothWork::default();
        let mut rng = Lcg::default();
        let none = WorldWind::default();
        assert!(!world_wind(&mut cw, Some([0.0, 0.0, 0.0, 1.0]), &none, &mut rng));
        let wind = WorldWind { mode: 3, power: 2.0, vec: [0.0, 0.0, -3.0, 1.0] };
        assert!(!world_wind(&mut cw, None, &wind, &mut rng));
        assert!(world_wind(&mut cw, Some([0.0; 4]), &wind, &mut rng));
        let [a, b] = LOCAL_SOURCES;
        assert_eq!(cw.w[4], 1);
        assert_eq!((cw.w[a], cw.w[a + 1], cw.w[a + 0x22], cw.w[b + 0x22]), (1, 0xFFF, 2, 0));
        // (0, 0, -1)·2 → tip (0, 0.8, -2) and (0, -0.8, -2), w = 1·2
        assert_eq!([gf(&cw, a + 8), gf(&cw, a + 9), gf(&cw, a + 0xA), gf(&cw, a + 0xB)], [0.0, 0.8, -2.0, 2.0]);
        assert_eq!(gf(&cw, b + 9), -0.8);
        let iv = gf(&cw, a + 0xE);
        assert!((5.0..=8.0).contains(&iv));
        assert_eq!((gf(&cw, b + 0xE), gf(&cw, b + 0x11), gf(&cw, a + 0xD)), (5.0, 15.0, 0.005));
        // mode 1 from a centre: refresh only
        sf(&mut cw, a + 0xE, 7.0);
        let away = WorldWind { mode: 1, power: 1.0, vec: [-1.0, 0.0, 0.0, 0.0] };
        assert!(world_wind(&mut cw, Some([0.0, 0.0, 0.0, 0.0]), &away, &mut rng));
        assert_eq!((gf(&cw, a + 8), gf(&cw, a + 9), gf(&cw, a + 0xE)), (1.0, 0.0, 7.0));
        // the local step drives both
        step_local_winds(&mut cw, 1.0, &mut rng);
        assert_eq!(gf(&cw, a + 0x12), 1.0);
        assert_eq!(gf(&cw, b + 0x12), 1.0);
    }
}
