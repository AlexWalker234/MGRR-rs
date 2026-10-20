//! Sam (`Em0020`): exec `0x30020`, the wall-run jump attack (0x004290A0),
//! over [`SamOps`].
#![allow(dead_code)]

use super::helpers41::dash_speed;
use super::leap::leap_arc;
use super::ops::{Call, SamOps, Work};
use super::setup3::B_02;

const RAY: &str = "em0020_Jump_Attack";

fn xyz(v: [f32; 4]) -> [f32; 3] {
    [v[0], v[1], v[2]]
}

/// Original: 0x004290A0 (exec `0x30020`). Steps 10..16 apply gravity to
/// `+0x894` (vt+0x1D4 on), below 17 vt+0x220(2.0). Step 0 (`+0x1218`
/// counts the runs): in R-00 before the finish the wall point by the
/// camera (`DAT_01BEB8C0 + 0x1E4`): beyond ±150° `+0x1240` (`+0x1260` = 1),
/// within ±30° `+0x1250` (`+0x1260` = 0), else battle wait; later runs
/// take `+0x1240` when `+0x1260` is 0, else `+0x1250` (without Raiden by
/// the run count); outside R-00 / after the finish the point stays zero;
/// copied to `+0x10F0` (`0x00418090`). 3: the leap (`0x004229C0`, the
/// second unit set unless the second run). 4..5: sub-steps (`+0x620`) run
/// up `0x1B` → `5`, turning to Raiden. 6..7: hold `4` for 20..60 frames.
/// 8: the dive: unit `0xD`, the target 1 m short of Raiden (z −2 above
/// −41, +2 at or below −78 before the finish), the ground under it by the
/// ray `em0020_Jump_Attack` (0.1 up, 30 down), the arc 2.5 / 2.0 at the
/// dash speed. 10..12: along it with `0xE`; 13..14: `0x6A` at 0.49 a frame
/// facing Raiden; 15..16: `0x6B` until the ray finds ground past the
/// apex; 17..18: the landing `0x6C` (layer flags `0x8000040`, pause
/// `0x00A962D0(1, 0)`) → `0x10006`.
pub fn exec_wall_run(w: &mut Work, o: &mut impl SamOps) {
    let air = if (10..=0x10).contains(&w.step) {
        let g = w.v894 - (9.8 / (w.v910 * 60.0)) * 5.0;
        w.v894 = if g >= 0.0 { g } else { -g };
        true
    } else {
        false
    };
    o.set_zandatsu(air);
    if w.step < 0x11 {
        o.vt_220(2.0);
    }
    w.v894 *= w.v910;
    let s = w.step;
    match s {
        0 => {
            w.v1218 += 1;
            let mut p = [0.0f32; 4];
            if o.in_r00() {
                o.emit(Call::Named("0x008E3C10"));
                if w.v1200 == 0 {
                    let sel = if !o.has_raiden() {
                        Some(w.v1218 - 1)
                    } else if w.v1218 == 1 {
                        let a = o.cam_deg();
                        if a > 150.0 || a < -150.0 {
                            p = w.v1240;
                            w.v1260 = 1;
                        } else {
                            if a >= 30.0 || a <= -30.0 {
                                o.request(0x20000);
                                return;
                            }
                            p = w.v1250;
                            w.v1260 = 0;
                        }
                        None
                    } else {
                        Some(w.v1260)
                    };
                    if let Some(sel) = sel {
                        p = if sel == 0 { w.v1240 } else { w.v1250 };
                    }
                }
            }
            w.v10f0 = p;
            w.v1100 = 0;
            w.step = 3;
        }
        3 => {
            if leap_arc(w, o, w.v1218 != 2) {
                w.step = 5;
            }
        }
        4 | 5 => {
            let mut sub = w.v620;
            if sub == 0 || sub == 2 {
                o.play(if sub == 0 { 0x1B } else { 5 }, B_02, 0);
                o.set_layer_flag();
                w.v620 += 1;
                sub += 1;
            }
            match sub {
                1 => {
                    o.update(1.0);
                    if o.finished() {
                        w.v620 += 1;
                    }
                }
                3 => {
                    o.update(1.0);
                    if o.finished() {
                        w.step = 6;
                        w.v620 = 0;
                    }
                    // The exe aims at Raiden's `+0x40` here.
                    o.turn_to_raiden(0.2, super::attacks::MIN_TURN, super::attacks::DEG5);
                }
                _ => {}
            }
        }
        6 | 7 => {
            if s == 6 {
                o.play(4, B_02, 0);
                w.step += 1;
                w.v928 = o.rand_f(20.0, 60.0);
            }
            o.update(1.0);
            if w.v928 < 0.0 {
                w.step = 8;
            } else {
                w.v928 -= w.v910;
            }
        }
        8 => {
            o.play(0xD, B_02, 0);
            o.set_layer_flag();
            o.vt_220(10.0);
            o.emit(Call::Named("0x00A5DC60"));
            let r = o.raiden_v40();
            let from = w.v40;
            let mut d = [r[0] - from[0], r[1] - from[1], r[2] - from[2], r[3] - from[3]];
            if d[0] != 0.0 || d[1] != 0.0 || d[2] != 0.0 {
                let l2 = d[2] * d[2] + d[0] * d[0] + d[1] * d[1];
                if l2 > 0.0 {
                    let l = l2.sqrt();
                    for c in d.iter_mut().take(3) {
                        *c /= l;
                    }
                } else {
                    o.emit(Call::Named("0x00DD5650 (zero vector)"));
                    d[0] = 0.0;
                    d[1] = 1.0;
                    d[2] = 0.0;
                }
            }
            let mut t = [r[0] - d[0], r[1] - d[1], r[2] - d[2], r[3] - d[3]];
            if w.v1200 == 0 {
                if t[2] < -41.0 {
                    if t[2] <= -78.0 {
                        t[2] += 2.0;
                    }
                } else {
                    t[2] -= 2.0;
                }
            }
            let up = [t[0], t[1] + 0.1, t[2], t[3]];
            let down = [t[0], t[1] - 30.0, t[2], t[3]];
            if let Some(h) = o.ray(up, down, RAY) {
                t = h;
            }
            o.arc_build(from, t, 2.5, 2.0);
            w.v1484 = dash_speed(xyz(from), xyz(t), w.v910);
            w.step = 10;
            w.v924 = 0.0;
        }
        10 => {
            o.update(1.0);
            if o.finished() {
                w.step = 0xB;
            }
        }
        0xB => {
            o.play(0xE, B_02, 0);
            w.step += 1;
        }
        0xC => {
            o.update(1.0);
            let (t, p) = o.arc_follow(w.v1484, w.v924);
            w.v924 = t;
            w.pos[..3].copy_from_slice(&p);
            if t >= 0.5 {
                w.step = 0xD;
            }
            o.set_zandatsu(true);
        }
        0xD | 0xE => {
            if s == 0xD {
                o.play(0x6A, B_02, 0);
                o.set_layer_flag();
                o.vt_220(10.0);
                w.step = 0xE;
            }
            o.update(1.0);
            w.v894 = w.v910 * 0.49;
            let (t, p) = o.arc_follow(w.v894, w.v924);
            w.v924 = t;
            w.pos[..3].copy_from_slice(&p);
            if o.has_raiden() {
                w.rot[1] = o.yaw_to(o.raiden_v40());
            }
            if o.finished() {
                w.step += 1;
            }
            o.set_zandatsu(true);
        }
        0xF | 0x10 => {
            if s == 0xF {
                o.play(0x6B, B_02, 0);
                w.step += 1;
            }
            w.v894 = w.v910 * 0.49;
            let (t, p) = o.arc_follow(w.v894, w.v924);
            w.v924 = t;
            if t >= 1.0 {
                let v = w.v40;
                if o.ray([v[0], v[1] + 0.1, v[2], v[3]], [v[0], v[1] - 0.5, v[2], v[3]], RAY).is_some() {
                    w.step += 1;
                }
            }
            w.pos[0] = p[0];
            let y = w.pos[1];
            w.pos[1] = if w.v924 > 1.0 { (p[1] - y) * (w.v924 - 1.0) + y } else { (1.0 - w.v924) * (p[1] - y) + y };
            w.pos[2] = p[2];
        }
        0x11 | 0x12 => {
            if s == 0x11 {
                o.play(0x6C, 0.0, 0);
                o.emit(Call::Named("0x00A96070(0, 0x8000040, 1)"));
                w.step += 1;
                o.set_zandatsu(false);
                w.v894 = 0.0;
                o.stop_voice();
                o.emit(Call::Named("0x008E6D00"));
                o.emit(Call::Named("0x00A962D0(1, 0)"));
            }
            let (_, p) = o.arc_follow(w.v894, w.v924);
            w.v924 += w.v910 * 0.066_666_67;
            w.pos[..3].copy_from_slice(&p);
            o.update(1.0);
            if o.finished() {
                o.request(0x10006);
                o.emit(Call::Named("0x00A962D0(0, 0)"));
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::super::ops::Rec;
    use super::*;

    #[test]
    fn wall_point_by_camera() {
        let mut o = Rec { r00: true, raiden: true, yaw: 170.0, ..Default::default() };
        let mut w = Work { v1240: [1.0, 7.0, -38.6, 0.0], v1250: [0.0, 7.0, -84.6, 0.0], v910: 1.0, ..Default::default() };
        exec_wall_run(&mut w, &mut o);
        assert_eq!((w.step, w.v10f0, w.v1260), (3, w.v1240, 1));
        let mut w2 = Work { v910: 1.0, ..Default::default() };
        o.yaw = 90.0;
        exec_wall_run(&mut w2, &mut o);
        assert!(o.has("req 0x20000"));
        w.step = 0;
        o.yaw = 0.0;
        exec_wall_run(&mut w, &mut o);
        assert_eq!(w.v10f0, w.v1250, "the second run takes the other wall");
    }

    #[test]
    fn dive_target_clamps() {
        let mut o = Rec { raiden: true, raiden_pos: [0.0, 0.0, -40.0, 0.0], ..Default::default() };
        let mut w = Work { step: 8, v910: 1.0, ..Default::default() };
        exec_wall_run(&mut w, &mut o);
        assert_eq!(w.step, 10);
        assert!(o.has("arc 2.5 2") && o.has("ray em0020_Jump_Attack"));
    }
}
