//! Sam (`Em0020`): the attack and reaction execs of 0x0042A770..0x0042E3D0
//! (slash waves, the rush, knock-backs, the guard-break gauge and its
//! follow-up pick), over [`SamOps`].
#![allow(dead_code)]

use super::fx41::{probe_11a0, probe_11a4, probe_11a8};
use super::ops::{Call, Part, SamOps, Work};
use super::setup3::{B_02, B_30, B_60};

/// Turn limits (radians) of the vt+0x308 calls.
pub const MIN_TURN: f32 = 0.000_174_532_92;
pub const DEG5: f32 = 0.087_266_46;
pub const DEG20: f32 = 0.349_065_84;

/// `D3DXMatrixRotationY(a)` applied to `v` (row vector).
pub fn rot_y(v: [f32; 3], a: f32) -> [f32; 3] {
    let (s, c) = a.sin_cos();
    [v[0] * c + v[2] * s, v[1], -v[0] * s + v[2] * c]
}

/// The slash-wave bullet of 0x004206E0: speed 2.0, life 120 frames, kind
/// 0x2B, flags `0x42002000` / `0x2000000`, attack 0xCF / 100 / 0x96 / 0xF /
/// 2, fired through the bullet manager `0x00AD3BE0`; the slash-wave type
/// is aimed half way to Raiden (`0x00602820` / `0x00601C30`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlashWaveDesc {
    pub speed: f32,
    pub life: f32,
    pub kind: u32,
    pub flags: (u32, u32),
    pub attack: [u32; 5],
    pub aim_scale: f32,
}

/// Original: 0x004206E0 (the constants; the spawn point and aim math run
/// over his euler matrix `0x00DDC1D0(+0x90)` and are not ported).
pub const SLASH_WAVE: SlashWaveDesc = SlashWaveDesc {
    speed: 2.0,
    life: 120.0,
    kind: 0x2B,
    flags: (0x4200_2000, 0x0200_0000),
    attack: [0xCF, 100, 0x96, 0xF, 2],
    aim_scale: 0.5,
};

/// Original: 0x0042A770 (exec `0x30023`). Units `0x45` / `0x46` / `0x47`
/// with the scabbard's 0xF / 0x10 / 0x11; past frame 22 one slash wave
/// with a small random spread → battle wait. As in the exe, steps 0..1
/// jump to step 4 when `0x45` ends (steps 2..3 are not reached from 0).
pub fn exec_slash_wave(w: &mut Work, o: &mut impl SamOps) {
    match w.step {
        0 | 1 => {
            if w.step == 0 {
                o.play(0x45, B_02, 0);
                o.set_layer_flag();
                o.scabbard_unit(0xF, 0);
                w.step += 1;
            }
            if o.finished() {
                w.step = 4;
                return;
            }
            o.update(1.0);
        }
        2 | 3 => {
            if w.step == 2 {
                o.play(0x46, B_60, 0);
                o.scabbard_unit(0x10, 1);
                w.step += 1;
            }
            if !o.finished() {
                o.update(1.0);
                return;
            }
            w.step += 1;
        }
        4 | 5 => {
            if w.step == 4 {
                o.play(0x47, B_60, 0);
                o.set_layer_flag();
                o.scabbard_unit(0x11, 0);
                w.step += 1;
            }
            if o.frame() > 0x16 {
                let a = o.rand_f(-0.02, 0.12);
                let b = o.rand_f(-0.02, 0.02);
                let c = o.rand_f(0.01, 0.01);
                o.emit(Call::SlashWave { offset: [b, a + 1.0, 0.0, 0.0], aim: [b, a, c, 0.0] });
                w.step += 1;
            }
            o.update(1.0);
        }
        6 => {
            o.update(1.0);
            if o.finished() {
                o.request(0x20000);
            }
        }
        _ => {}
    }
}

/// Original: 0x0042AA10 (exec `0x30024`). As `0x30023` with four waves
/// past frame 2 (the first straight at 0.06 up, the rest x ±0.1, y
/// 0.02..0.1, z 0.5..0.8; three draws each), facing Raiden at `0x47`, and
/// the turn (0.2, 5°) on motion flag 0 every frame.
pub fn exec_four_waves(w: &mut Work, o: &mut impl SamOps) {
    match w.step {
        0 | 1 => {
            if w.step == 0 {
                o.play(0x45, B_02, 0);
                o.set_layer_flag();
                o.scabbard_unit(0xF, 0);
                w.step += 1;
            }
            if o.finished() {
                w.step = 4;
            } else {
                o.update(1.0);
            }
        }
        2 | 3 => {
            if w.step == 2 {
                o.play(0x46, B_60, 0);
                o.scabbard_unit(0x10, 0);
                w.step += 1;
            }
            if o.finished() {
                w.step += 1;
            } else {
                o.update(1.0);
            }
        }
        4 | 5 => {
            if w.step == 4 {
                o.play(0x47, B_60, 0);
                o.set_layer_flag();
                o.scabbard_unit(0x11, 0);
                w.step += 1;
                if o.has_raiden() {
                    w.rot[1] = o.yaw_to(o.raiden_pos());
                }
            }
            if o.frame() > 2 {
                for i in 0..4 {
                    let mut x = o.rand_f(-0.1, 0.1);
                    let mut y = o.rand_f(0.02, 0.1);
                    let z = o.rand_f(0.5, 0.8);
                    if i == 0 {
                        x = 0.0;
                        y = 0.06;
                    }
                    o.emit(Call::SlashWave { offset: [x, y + 0.1, 0.0, 0.0], aim: [x, y, z, 0.0] });
                }
                w.step += 1;
            }
            o.update(1.0);
        }
        6 => {
            o.update(1.0);
            if o.finished() {
                o.request(0x20000);
            }
        }
        _ => {}
    }
    if o.has_raiden() && o.motion_flag(0) {
        o.turn_to_raiden(0.2, MIN_TURN, DEG5);
    }
}

/// The rush's glide (steps 5 / 9 of 0x0042AD40): `+0x11E0` normalised and
/// scaled by the frame rate and the decaying speed, added to `+0x50`.
fn glide(w: &mut Work, speed: f32) {
    let g = &mut w.v11e0;
    let len = (g[1] * g[1] + g[0] * g[0] + g[2] * g[2]).sqrt();
    let k = w.v910 * speed;
    for i in 0..4 {
        g[i] = g[i] / len * k;
        w.pos[i] += g[i];
    }
}

/// Original: 0x0042AD40 (exec `0x30025`, the rush; outside R-00). Unit
/// `0x41` (scabbard 0xC; the QTE camera `0x00A92F90(0, 0.5)` on later
/// rushes, the counter `+0x138C` wraps at 3); each dash faces 0.5 m beside
/// Raiden, plays `0x37` with the root motion sped up to reach him (≤ 2×,
/// `+0x11D0`) until 30 m or frame 25; then the slash `0x7F` (`0x80` on the
/// third) gliding at 0.25 × 0.98 a frame before frame 17, 0.7 × 0.95 after
/// (turning 0.8 / 5°); `0x7F` repeats via `0x30025`, `0x80` ends it:
/// `+0x10E4` = 90, `+0x1390`, the attack object freed, `0x10006`.
pub fn exec_rush(w: &mut Work, o: &mut impl SamOps) {
    let mut s = w.step;
    if s == 0 {
        o.play(0x41, B_02, 0);
        o.set_layer_flag();
        if w.v138c < 3 {
            if w.v138c != 0 {
                o.emit(Call::Named("0x00A92F90(0, 0.5) + 0x00407B10"));
            }
        } else {
            w.v138c = 0;
        }
        o.scabbard_unit(0xC, 0);
        w.step = 1;
        s = 1;
    }
    match s {
        1 => {
            o.update(1.0);
            if o.finished() {
                w.step = 2;
            }
        }
        2 | 3 => {
            if s == 2 {
                w.v138c += 1;
                o.emit(Call::Helper(0x3E));
                if o.has_raiden() {
                    let d = rot_y([-0.5, 0.0, 0.0], w.rot[1]);
                    let r = o.raiden_v40();
                    w.rot[1] = o.yaw_to([r[0] + d[0], r[1] + d[1], r[2] + d[2], r[3]]);
                }
                o.play(0x37, B_60, 0);
                o.set_layer_flag();
                o.scabbard_unit(10, 0);
                if w.v11cc < w.va8c {
                    let r = (w.va8c / w.v11cc).min(2.0);
                    w.v11d0 = w.v910 * r;
                }
                w.step = 3;
            }
            w.rot[1] = o.yaw_to(o.raiden_pos());
            o.update(w.v11d0);
            if w.va8c < 30.0 || o.frame() > 0x19 {
                w.v11d0 = 1.0;
                w.step = if w.v138c > 2 { 8 } else { 4 };
                // inferred: the register-mangled store is (0, 0, 1) turned by
                // his yaw.
                let f = rot_y([0.0, 0.0, 1.0], w.rot[1]);
                w.v11e0 = [f[0], f[1], f[2], 0.0];
                w.v920 = 0.7;
                w.v924 = 0.25;
            }
        }
        4 | 5 | 8 | 9 => {
            let third = s >= 8;
            if s == 4 || s == 8 {
                o.play(if third { 0x80 } else { 0x7F }, B_60, 0);
                o.set_layer_flag();
                o.scabbard_unit(if third { 0x14 } else { 0x13 }, 0);
                w.step = s + 1;
            }
            o.stop_voice();
            if o.frame() < 0x11 {
                w.rot[1] = o.yaw_to(o.raiden_pos());
                let v = w.v924;
                glide(w, v);
                w.v924 *= 0.98;
            } else {
                let v = w.v920;
                glide(w, v);
                w.v920 *= 0.95;
                if o.has_raiden() {
                    o.turn_to_raiden(0.8, MIN_TURN, DEG5);
                }
            }
            o.update(1.0);
            if o.finished() {
                if !third {
                    o.request_direct(0x30025);
                    w.step = 2;
                } else {
                    w.v10e4 = 90.0;
                    if w.v1390 == 0 {
                        w.v1390 = 1;
                    }
                    if w.vf98 {
                        o.emit(Call::FreeAttackObject);
                        w.vf98 = false;
                    }
                    o.request_direct(0x10006);
                    o.scabbard_unit(4, 0);
                }
            }
        }
        _ => {}
    }
}

/// Original: 0x0042B810 (exec `0x3000E`). Unit `0x41` (scabbard 0xC), then
/// `0x19` (the scabbard part's unit 4) → battle wait with `+0x1380` = 1;
/// the turn (0.8, 20°) on motion flag 0.
pub fn exec_3000e(w: &mut Work, o: &mut impl SamOps) {
    match w.step {
        0 | 1 => {
            if w.step == 0 {
                o.play(0x41, B_02, 0);
                o.set_layer_flag();
                o.scabbard_unit(0xC, 0);
                w.step += 1;
            }
            o.update(1.0);
            if o.finished() {
                w.step += 1;
            }
        }
        2 => {
            o.play(0x19, B_02, 0);
            o.set_layer_flag();
            if o.has_part(Part::Scabbard) {
                o.play_part(Part::Scabbard, 4, B_60);
            }
            w.step += 1;
        }
        3 => {
            o.update(1.0);
            if o.finished() {
                o.request(0x20000);
                w.v1380 = 1.0;
            }
        }
        _ => {}
    }
    if o.has_raiden() && o.motion_flag(0) {
        o.turn_to_raiden(0.8, MIN_TURN, DEG20);
    }
}

/// Original: 0x0042BAE0 (exec `0x40009`, knocked flying). Unit `0xDE`
/// (1/30) with speed 0.25, air flag `+0xA20` and 15 frames `+0xA24`, the
/// fall `0xDF` until grounded (1/15 m), the landing `0xE0`; then
/// `0x30026` when `+0xA8C` < 9, else `0x1000C`.
pub fn exec_knocked_flying(w: &mut Work, o: &mut impl SamOps) {
    let mut s = w.step;
    if s == 0 {
        o.play(0xDE, B_30, 0);
        o.set_layer_flag();
        w.v894 = 0.25;
        w.va24 = 15.0;
        w.step = 1;
        w.va20 = 1;
        o.set_zandatsu(true);
        w.v8a0 = 0;
        s = 1;
    }
    match s {
        1 => {
            o.update(1.0);
            if o.finished() {
                w.step = 2;
            }
        }
        2 | 3 => {
            if s == 2 {
                o.play(0xDF, B_02, 0);
                o.set_layer_flag();
                w.step = 3;
            }
            o.update(1.0);
            o.stop_voice();
            if o.grounded(super::leap::LAND_H) {
                w.step = 4;
            }
        }
        4 | 5 => {
            if s == 4 {
                o.play(0xE0, B_02, 0);
                o.set_layer_flag();
                w.step = 5;
                w.v8a0 = 1;
                o.set_zandatsu(false);
            }
            o.update(1.0);
            if o.finished() {
                o.request(if w.va8c < 9.0 { 0x30026 } else { 0x1000C });
            }
        }
        _ => {}
    }
}

/// Original: 0x0042BE00. The guard-break gauge: unless invulnerable
/// (vt+0x1FC) `+0x10D8` −= `damage`; at a third of `+0x12CC` he steps 0.5 m
/// back and the guard `0x100000..3` becomes its break `0x100004..7`; at 0:
/// a camera shake on Raiden (20, 0.05), the stun `0x4000C`, `+0x10E4` =
/// 280, his own vt+0x30C(`+0x12C4`) (his damage), the gauge refilled and
/// `+0x10E8` = 1.
pub fn guard_gauge(w: &mut Work, o: &mut impl SamOps, damage: i32) {
    if o.invulnerable() {
        return;
    }
    w.v10d8 -= damage;
    if w.v10d8 <= w.v12cc / 3 {
        let d = rot_y([0.0, 0.0, -0.5], w.rot[1]);
        for i in 0..3 {
            w.pos[i] += d[i];
        }
        let brk = match w.v618 {
            0x10_0000..=0x10_0003 => Some(w.v618 + 4),
            _ => None,
        };
        if let Some(id) = brk {
            o.request(id);
        }
    }
    if w.v10d8 < 1 {
        if o.raiden_is_player() {
            o.shake(20.0, 0.05);
        }
        o.request(0x4000C);
        w.v10e4 = 280.0;
        o.hurt_self(w.v12c4);
        w.v10d8 = w.v12cc;
        w.v10e8 = 1;
    }
}

/// Original: 0x0042BFC0 (exec `0x4000C`, stunned). `0xF2` → `0xF3`; the
/// exe's step 2 sets the step back to 1 and falls into step 3's timer, so
/// `0xF3` replays each time it ends and `+0x10E4` only counts down on
/// those frames; at 0 → `0xF4` → battle wait.
pub fn exec_stunned(w: &mut Work, o: &mut impl SamOps) {
    let mut s = w.step;
    if s == 0 {
        o.play(0xF2, B_02, 0);
        o.set_layer_flag();
        w.step = 1;
        w.v14e4 = 0;
        s = 1;
    }
    match s {
        1 => {
            o.update(1.0);
            if o.finished() {
                w.step = 2;
            }
        }
        2 | 3 => {
            if s == 2 {
                o.play(0xF3, B_02, 0);
                w.step = 1;
            }
            o.update(1.0);
            if w.v10e4 >= 0.0 {
                w.v10e4 -= w.v910;
            } else {
                w.step = 4;
            }
        }
        4 | 5 => {
            if s == 4 {
                o.play(0xF4, B_02, 0);
                o.set_layer_flag();
                w.step = 5;
            }
            o.update(1.0);
            if o.finished() {
                o.request(0x20000);
            }
        }
        _ => {}
    }
}

/// Original: 0x0042C740. The Zandatsu opened: `+0x10D8` = 0; with Raiden
/// his slow (`0x00B85350`), the datsu target armed (10), `0x40014`,
/// `+0x10E8` = 1.
pub fn zandatsu_opened(w: &mut Work, o: &mut impl SamOps) {
    w.v10d8 = 0;
    if o.raiden_is_player() {
        o.emit(Call::RaidenSlow);
        o.datsu_size(10.0);
        o.datsu_enable(true);
        o.request(0x40014);
        w.v10e8 = 1;
    }
}

/// Original: 0x0042C800. The follow-up pick after `+0x1098` ≥ 2 hits:
/// outside R-00 only under the chance `+0x14DC` and while `+0x14E4` <
/// `+0x14E0`. A 0..7 draw (`0x00DDE2D0`) and his side `+0x1104` (0 / 2 →
/// the first id, 1 / 3 → the second, others nothing): with `+0x10A4` <
/// 400: 0 → dodges `0x80001` / `0x80002` (`0x0041BE30`), 1..3 → requests
/// `0x30012` / `0x30013`, 4..5 → `0x3001E`, else `0x10000E`; from 400: 0 →
/// the dodges, 1 → `0x30012` / `0x30013` through the dodge chooser, 2..5
/// → `0x3001E`, else the wall run `0x30020` once `+0x10A4` ≥ `+0x1414`
/// before the finish, or `0x10000E`.
pub fn follow_up_pick(w: &mut Work, o: &mut impl SamOps) {
    if w.v1098 < 2 {
        return;
    }
    let f = o.rand_f(0.0, 1.0);
    if (f > w.v14dc || w.v14e0 <= w.v14e4) && !o.in_r00() {
        return;
    }
    w.v14e4 += 1;
    let r = o.rand_i(0, 7);
    let side = match w.v1104 {
        0 | 2 => Some(false),
        1 | 3 => Some(true),
        _ => None,
    };
    let pair = |o: &mut _, a: u32, b: u32, dodge: bool| {
        let o: &mut _ = o;
        if let Some(second) = side {
            let id = if second { b } else { a };
            if dodge {
                SamOps::request_dodge(o, id);
            } else {
                SamOps::request(o, id);
            }
        }
    };
    if w.v10a4 < 400.0 {
        match r {
            0 => pair(o, 0x80001, 0x80002, true),
            1..=3 => pair(o, 0x30012, 0x30013, false),
            4 | 5 => o.request(0x3001E),
            _ => o.request(0x10_000E),
        }
    } else {
        match r {
            0 => pair(o, 0x80001, 0x80002, true),
            1 => pair(o, 0x30012, 0x30013, true),
            2..=5 => o.request(0x3001E),
            _ => {
                if w.v1414 <= w.v10a4 && w.v1200 == 0 {
                    o.request(0x30020);
                } else {
                    o.request(0x10_000E);
                }
            }
        }
    }
}

/// Original: 0x0042DFF0 (exec `0x80004`). Units `0x52` → `0x53` → `0x54`
/// → battle wait, waiting on the motion's end (the exec makes no update
/// call); in step 3 the turn (0.8, 20°) on motion flag 0 and `+0x50` +=
/// `+0x90` × (5, 0, 0).
pub fn exec_80004(w: &mut Work, o: &mut impl SamOps) {
    match w.step {
        0 | 4 => {
            o.play(if w.step == 0 { 0x52 } else { 0x54 }, B_02, 0);
            o.set_layer_flag();
            w.step += 1;
        }
        2 => {
            o.play(0x53, B_02, 0);
            w.step += 1;
        }
        1 | 3 => {
            if w.step == 3 {
                if o.has_raiden() && o.motion_flag(0) {
                    o.turn_to_raiden(0.8, MIN_TURN, DEG20);
                }
                w.pos[0] += w.rot[0] * 5.0;
                w.pos[1] += w.rot[1] * 0.0;
                w.pos[2] += w.rot[2] * 0.0;
            }
            if o.finished() {
                w.step += 1;
            }
        }
        5 => {
            if o.finished() {
                o.request(0x20000);
            }
        }
        _ => {}
    }
}

/// Original: 0x0042E3D0 (think `0x80006`, first frame). The side `+0x10A0`
/// from `+0x1104`, corrected by the probes `+0x11A4` / `+0x11A8` /
/// `+0x11A0` in the exe's order: both side probes with side 0 → 1; only
/// `+0x11A8` with side 1 → 0; both and `+0x11A0` clear → side 2, step 6;
/// all three → battle wait.
pub fn think_80006(w: &mut Work, o: &mut impl SamOps) {
    if w.step != 0 {
        return;
    }
    match w.v1104 {
        0 | 2 => w.v10a0 = 0,
        1 | 3 => w.v10a0 = 1,
        _ => {}
    }
    if probe_11a4(o) && probe_11a8(o) && w.v10a0 == 0 {
        w.v10a0 = 1;
        return;
    }
    if !probe_11a4(o) && probe_11a8(o) && w.v10a0 == 1 {
        w.v10a0 = 0;
        return;
    }
    if probe_11a4(o) && probe_11a8(o) && !probe_11a0(o) {
        w.v10a0 = 2;
        w.step = 6;
        return;
    }
    if probe_11a4(o) && probe_11a8(o) && probe_11a0(o) {
        o.request(0x20000);
    }
}

#[cfg(test)]
mod tests {
    use super::super::ops::Rec;
    use super::*;

    #[test]
    fn rot_y_matches_d3dx() {
        let v = rot_y([0.0, 0.0, 1.0], std::f32::consts::FRAC_PI_2);
        assert!((v[0] - 1.0).abs() < 1e-6 && v[2].abs() < 1e-6);
    }

    #[test]
    fn slash_waves() {
        let mut o = Rec { finished: true, frame: 30, ..Default::default() };
        let mut w = Work::default();
        exec_slash_wave(&mut w, &mut o);
        assert_eq!(w.step, 4);
        exec_slash_wave(&mut w, &mut o);
        assert_eq!(w.step, 6);
        assert_eq!(o.log.iter().filter(|l| l.starts_with("SlashWave")).count(), 1);
        let mut w = Work { step: 4, ..Default::default() };
        o.log.clear();
        exec_four_waves(&mut w, &mut o);
        assert_eq!(o.log.iter().filter(|l| l.starts_with("SlashWave")).count(), 4);
        assert!(o.has("SlashWave { offset: [0.0, 0.16, 0.0, 0.0], aim: [0.0, 0.06, 0.5, 0.0] }"));
    }

    #[test]
    fn rush_three_dashes() {
        let mut o = Rec { raiden: true, finished: true, frame: 30, ..Default::default() };
        let mut w = Work { v910: 1.0, va8c: 10.0, v11cc: 5.0, ..Default::default() };
        exec_rush(&mut w, &mut o);
        assert_eq!(w.step, 2);
        exec_rush(&mut w, &mut o);
        assert_eq!((w.step, w.v138c, w.v11d0), (4, 1, 1.0));
        exec_rush(&mut w, &mut o);
        assert!(o.has("reqd 0x30025"));
        w.v138c = 3;
        w.step = 8;
        w.vf98 = true;
        exec_rush(&mut w, &mut o);
        assert!(o.has("reqd 0x10006") && o.has("FreeAttackObject"));
        assert_eq!((w.v10e4, w.v1390), (90.0, 1));
    }

    #[test]
    fn gauge_and_pick() {
        let mut o = Rec { raiden: true, ..Default::default() };
        let mut w = Work { v10d8: 10, v12cc: 30, v618: 0x10_0002, v12c4: 7, ..Default::default() };
        guard_gauge(&mut w, &mut o, 11);
        assert!(o.has("req 0x100006") && o.has("req 0x4000c") && o.has("hurt 7"));
        assert_eq!((w.v10d8, w.v10e4), (30, 280.0));
        let mut w = Work { v1098: 2, v1104: 1, v14e0: 5, v10a4: 500.0, v1414: 200.0, ..Default::default() };
        o.rand_i = vec![7];
        o.log.clear();
        follow_up_pick(&mut w, &mut o);
        assert_eq!(o.log, ["req 0x30020"]);
        o.rand_i = vec![0];
        o.log.clear();
        follow_up_pick(&mut w, &mut o);
        assert_eq!(o.log, ["dodge 0x80002"]);
    }

    #[test]
    fn probes_pick_the_side() {
        let mut o = Rec { probes: [false, true, true, true], ..Default::default() };
        let mut w = Work { v1104: 0, ..Default::default() };
        think_80006(&mut w, &mut o);
        assert_eq!(w.v10a0, 1);
        let mut w = Work { v1104: 1, ..Default::default() };
        o.probes = [false, false, true, true];
        think_80006(&mut w, &mut o);
        assert_eq!((w.v10a0, w.step), (2, 6));
    }

    #[test]
    fn stunned_loops() {
        let mut o = Rec { finished: true, ..Default::default() };
        let mut w = Work { v10e4: 1.0, v910: 1.0, ..Default::default() };
        exec_stunned(&mut w, &mut o);
        assert_eq!(w.step, 2);
        exec_stunned(&mut w, &mut o);
        assert_eq!((w.step, w.v10e4), (1, 0.0));
        exec_knocked_flying(&mut Work { va8c: 4.0, step: 5, ..Default::default() }, &mut o);
        assert!(o.has("req 0x30026"));
    }
}
