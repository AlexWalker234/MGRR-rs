//! Sam (`Em0020`): the leaps (0x004229C0 with its tail 0x00422DB9,
//! 0x00428880) and the exec 0x00428D30, over [`SamOps`].
#![allow(dead_code)]

use super::helpers41::dash_speed;
use super::ops::{Part, SamOps, Work, GF_2000000};
use super::setup3::{B_02, B_30, B_60};

/// Ground test height of the landings (vt+0x320).
pub const LAND_H: f32 = 0.066_666_67;

fn xyz(v: [f32; 4]) -> [f32; 3] {
    [v[0], v[1], v[2]]
}

/// Original: 0x004229C0 (and its landing tail 0x00422DB9, the exe's case
/// 6 split off by Ghidra). The leap along the arc, sub-step `+0x1100`;
/// `alt` picks the second unit set (0x12..0x15 instead of 0xD..0x10).
/// Sub-step 5 applies gravity 9.8 / (rate × 60) × 5 to `+0x894` (kept
/// positive) before the steps run, and the vt+0x1D4 flag is whether that
/// happened. The arc (`0x00422440`, 3.0 / 0.5) runs from `+0x40` to
/// `+0x10F0` at 0.49 a frame (`0x00A581B0`), his yaw toward Raiden's
/// `+0x40`. Returns true when the landing unit ends.
/// Sub-step 3 takes the arc point's x / z and moves y toward it by
/// |1 − t|; sub-step 5 takes the point (the listing at 0x00422C17 /
/// 0x00422D42: the decompile shows zeros because the out buffer is
/// zeroed before the call).
pub fn leap_arc(w: &mut Work, o: &mut impl SamOps, alt: bool) -> bool {
    let air = if w.v1100 == 5 {
        let g = w.v894 - (9.8 / (w.v910 * 60.0)) * 5.0;
        w.v894 = if g >= 0.0 { g } else { -g };
        true
    } else {
        false
    };
    o.set_zandatsu(air);
    w.v894 *= w.v910;
    let mut s = w.v1100;
    if s == 0 {
        o.play(if alt { 0x12 } else { 0xD }, B_02, 0);
        o.set_layer_flag();
        w.v1100 = 1;
        o.vt_220(10.0);
        o.emit(super::ops::Call::Named("0x00A5DC60"));
        o.emit(super::ops::Call::Named("0x008E3C10"));
        o.vt_318();
        w.v1414 *= 3.0;
        s = 1;
    }
    match s {
        1 => {
            o.update(1.0);
            if o.finished() {
                w.v1100 = 2;
            }
            false
        }
        2 | 3 => {
            if s == 2 {
                if alt {
                    o.play(0x13, B_02, 0);
                    o.set_layer_flag();
                } else {
                    o.play(0xE, B_02, 0);
                }
                w.v894 = 0.49;
                w.v1100 = 3;
                o.arc_build(w.v40, w.v10f0, 3.0, 0.5);
                w.v924 = 0.0;
            }
            o.update(1.0);
            w.v894 = 0.49;
            let (t, p) = o.arc_follow(0.49, w.v924);
            w.v924 = t;
            w.pos[0] = p[0];
            let k = if 1.0 < t { t - 1.0 } else { 1.0 - t };
            w.pos[1] += (p[1] - w.pos[1]) * k;
            w.pos[2] = p[2];
            w.rot[1] = o.yaw_to(o.raiden_v40());
            if t >= 2.0 {
                w.v1100 = 4;
            }
            if !alt && o.finished() {
                w.step = 4;
            }
            false
        }
        4 | 5 => {
            if s == 4 {
                o.play(if alt { 0x14 } else { 0xF }, B_02, 0);
                w.v1100 = 5;
            }
            w.v894 = 0.49;
            let (t, p) = o.arc_follow(0.49, w.v924);
            w.v924 = t;
            w.pos[0] = p[0];
            w.pos[1] = p[1];
            w.pos[2] = p[2];
            w.rot[1] = o.yaw_to(o.raiden_v40());
            o.update(1.0);
            if t >= 2.0 {
                w.v1100 = 6;
            }
            false
        }
        6 | 7 => {
            if s == 6 {
                land_tail(w, o, alt)
            } else {
                o.update(1.0);
                o.finished()
            }
        }
        _ => false,
    }
}

/// Original: 0x00422DB9 (the landing step of 0x004229C0): unit 0x10 / 0x15
/// (blend 1/30), the vt+0x1D4 flag off, speed 0, then as sub-step 7.
pub fn land_tail(w: &mut Work, o: &mut impl SamOps, alt: bool) -> bool {
    o.play(if alt { 0x15 } else { 0x10 }, B_30, 0);
    o.set_layer_flag();
    w.v1100 = 7;
    o.set_zandatsu(false);
    w.v894 = 0.0;
    o.update(1.0);
    o.finished()
}

/// Original: 0x00428880 (exec `0x3001B`, the leap at Raiden). Without
/// Raiden → battle wait. Step 0 faces him, unit `0xD`, vt+0x220(10), the
/// dash speed `+0x1484` (`0x00418220`) and the arc (4.0 / 2.5) to his
/// place; the exe advances the step twice there and falls into step 1's
/// test. Step 2..3: unit `0xE` along the arc until half way (vt+0x1D4(1)),
/// 4..5: the slash `0x7D` then, at its end, `0xF` (in the air) or `0x10`
/// (landed, vt+0x320 at 1/15 m), 6: wait to land, 7: → battle wait.
pub fn exec_leap_at_raiden(w: &mut Work, o: &mut impl SamOps) {
    if !o.has_raiden() {
        o.request(0x20000);
        return;
    }
    let mut s = w.step;
    if s == 0 {
        let rp = o.raiden_pos();
        w.rot[1] = o.yaw_to(rp);
        o.play(0xD, B_02, 0);
        o.set_layer_flag();
        o.vt_220(10.0);
        w.step += 1;
        o.emit(super::ops::Call::Named("0x00A5DC60"));
        o.vt_318();
        let from = w.v40;
        w.v1484 = dash_speed(xyz(from), xyz(rp), w.v910);
        o.arc_build(from, rp, 4.0, 2.5);
        w.v924 = 0.0;
        w.step += 1;
        s = 1;
    }
    match s {
        1 => {
            o.update(1.0);
            if o.finished() {
                w.step += 1;
            }
        }
        2 | 3 => {
            if s == 2 {
                o.play(0xE, B_02, 0);
                w.step += 1;
            }
            o.update(1.0);
            let (t, p) = o.arc_follow(w.v1484, w.v924);
            w.v924 = t;
            w.pos[0] = p[0];
            w.pos[1] = p[1];
            w.pos[2] = p[2];
            if t >= 0.5 {
                w.step += 1;
            }
            o.set_zandatsu(true);
        }
        4 | 5 => {
            if s == 4 {
                o.play(0x7D, B_02, 0);
                o.set_layer_flag();
                w.step += 1;
                w.v93c = 0.0;
            }
            o.update(1.0);
            if o.finished() {
                o.stop_voice();
                w.v894 = w.v93c;
                if !o.grounded(LAND_H) {
                    w.step += 1;
                    o.play(0xF, B_30, 0);
                } else {
                    w.step = 7;
                    o.play(0x10, B_30, 0x800_0000);
                }
            }
            let (t, p) = o.arc_follow(w.v1484, w.v924);
            w.v924 = t;
            if t <= 2.0 {
                w.v93c = p[1] - w.pos[1];
                w.pos[0] = p[0];
                w.pos[1] = p[1];
                w.pos[2] = p[2];
            }
        }
        6 => {
            o.update(1.0);
            if o.grounded(LAND_H) {
                w.step += 1;
                o.play(0x10, B_30, 0x800_0000);
            }
        }
        7 => {
            o.update(1.0);
            if o.finished() {
                o.request(0x20000);
            }
        }
        _ => {}
    }
}

/// Original: 0x00428D30 (exec `0x3001C`). Motion flag 0x38 hands Raiden
/// parameter 0x1E (R-00) / 0x1F (motion flag 10: the scaled damage
/// `0x00FDBC60`); the global flag `0x2000000` while unit `0x71` plays with
/// the scabbard's `0x19` in sync → battle wait.
pub fn exec_3001c(w: &mut Work, o: &mut impl SamOps) {
    if o.motion_flag(0x38) {
        let mut p = o.param_i(if o.in_r00() { 0x1E } else { 0x1F });
        if o.motion_flag(10) {
            p = o.scaled_damage();
        }
        if o.has_raiden() {
            o.raiden_react(p, 0);
        }
    }
    match w.step {
        0 => {
            let g = o.global_flags();
            o.set_global_flags(g | GF_2000000);
            o.play(0x71, B_02, 0);
            o.set_layer_flag();
            if o.has_part(Part::Scabbard) {
                o.play_part(Part::Scabbard, 0x19, B_60);
                // The exe's `0x00A96070` after the part's unit (on the part).
                o.set_layer_flag();
            }
            w.step += 1;
        }
        1 => {}
        _ => return,
    }
    o.update(1.0);
    if o.has_part(Part::Scabbard) {
        o.sync_part_frame(Part::Scabbard);
    }
    if o.finished() {
        o.request(0x20000);
        let g = o.global_flags();
        o.set_global_flags(g & !GF_2000000);
    }
}

#[cfg(test)]
mod tests {
    use super::super::ops::Rec;
    use super::*;

    #[test]
    fn arc_leap_runs_out() {
        let mut o = Rec { finished: true, ..Default::default() };
        let mut w = Work { v910: 1.0, ..Default::default() };
        assert!(!leap_arc(&mut w, &mut o, false));
        assert_eq!(w.v1100, 2);
        o.finished = false;
        for _ in 0..8 {
            leap_arc(&mut w, &mut o, false);
        }
        assert!(w.v1100 >= 6);
        o.finished = true;
        let mut done = false;
        for _ in 0..3 {
            done |= leap_arc(&mut w, &mut o, false);
        }
        assert!(done);
        assert!(o.has("play 0x10 0.033333335 0x0"));
    }

    #[test]
    fn leap_at_raiden_steps() {
        let mut o = Rec { raiden: true, ..Default::default() };
        let mut w = Work { v910: 1.0, ..Default::default() };
        exec_leap_at_raiden(&mut w, &mut o);
        assert_eq!(w.step, 2);
        assert!(o.has("arc 4 2.5"));
        o.raiden = false;
        exec_leap_at_raiden(&mut w, &mut o);
        assert!(o.has("req 0x20000"));
    }

    #[test]
    fn exec_3001c_global_flag() {
        let mut o = Rec { ..Default::default() };
        let mut w = Work::default();
        exec_3001c(&mut w, &mut o);
        assert_eq!(o.gflags, GF_2000000);
        o.finished = true;
        exec_3001c(&mut w, &mut o);
        assert_eq!(o.gflags, 0);
    }
}
