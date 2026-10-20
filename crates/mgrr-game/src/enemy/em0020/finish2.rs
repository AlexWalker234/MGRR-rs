//! Sam (`Em0020`): the finish and its struggle over [`SamOps`]:
//! 0x00425760 (the mash think), 0x004259F0 (the finish exec), 0x0042C560
//! (his damage) and the outcomes 0x00432D20 / 0x00433120. The live port
//! (`finish_grab.rs`, `finish_outcome.rs`) uses its own simplified model.
#![allow(dead_code)]

use super::fx41::datsu_reregister;
use super::ops::{Call, Part, SamOps, Work, GF_EVENT};

/// Original: 0x00425760 (think `0x200005`). In step 2 with Raiden the X
/// mash prompt (`0x00CBC8F0(0x1000)`); a press (Raiden `+0xCFC` bit 0x40)
/// spawns EST 0x88 at `fx_point` (Raiden's `+0x1190` bone 0 with 0.5 m
/// along its rotation; the caller computes it, zero without the
/// attachment), `+0x1394` = 1 and `+0x920` += 10; the motion's end →
/// `0x200006`; 2000 frames (`+0x924`) or `+0x920` ≤ 0 → `0x200007`.
pub fn think_struggle(w: &mut Work, o: &mut impl SamOps, pressed: bool, fx_point: [f32; 4]) {
    if w.step != 2 || !o.raiden_is_player() {
        return;
    }
    o.emit(Call::Prompt(0x1000));
    if pressed {
        o.emit(Call::Effect { est: 0x88, pos: fx_point });
        w.v1394 = 1;
        w.v920 += 10.0;
    }
    if o.finished() {
        o.request(0x20_0006);
        return;
    }
    if w.v924 >= 2000.0 || w.v920 <= 0.0 {
        o.request(0x20_0007);
    }
}

/// The Raiden-side queries of 0x004259F0.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FinishIn {
    /// `0x0041C960(Raiden)`.
    pub raiden_ok: bool,
    /// `0x00416DB0()`.
    pub slowed: bool,
    /// The action read after them (`0x00A8CAB0`; `0xF6` is Raiden's
    /// Zandatsu finish).
    pub raiden_action: u32,
}

/// Original: 0x004259F0 (exec `0x200008`, the finish). Unit `0x11D` (the
/// finish music `0x0041B240`, the datsu target re-registered, `+0x14B2` =
/// 0x10) → unit `0xD1` with the target armed (10) and Raiden's flags 6 / 1
/// cleared (`0x004168F0`); `+0x95C` counts frames Raiden holds the
/// Zandatsu (the target off when he lets go); at the end the target off,
/// the event flags cleared, battle wait, `+0x14BA` = 1 and the music.
/// Step 5 (set by the hit intake) waits until Raiden is in `0xF6` and not
/// slowed: the event flags, unit `0x120`, vt+0x344(0xB, 1, 1), units
/// `0x121` .. `0x123`, his hit points 0 and `0x009C6930`.
pub fn exec_finish(w: &mut Work, o: &mut impl SamOps, i: &FinishIn) {
    let mut s = w.step;
    match s {
        0 => {
            o.play(0x11D, 0.0, 0);
            o.set_layer_flag();
            w.step = 1;
            o.emit(Call::Named("0x0041B240"));
            datsu_reregister(o);
            w.v14b2 = 0x10;
            s = 1;
        }
        2 => {
            o.play(0xD1, 0.0, 0);
            o.set_layer_flag();
            w.step = 3;
            w.v95c = 0;
            o.datsu_size(10.0);
            o.datsu_enable(true);
            if o.has_raiden() && i.raiden_ok {
                o.emit(Call::Named("0x004168F0(6)"));
                o.emit(Call::Named("0x004168F0(1)"));
            }
            s = 3;
        }
        5 => {
            if o.has_raiden() && i.raiden_ok && (i.slowed || i.raiden_action != 0xF6) {
                o.update(1.0);
                return;
            }
            let g = o.global_flags();
            o.set_global_flags(g | GF_EVENT);
            o.play(0x120, 0.0, 0);
            o.set_layer_flag();
            o.vt_344(0xB, 1, 1);
            w.step = 6;
            s = 6;
        }
        7 | 9 | 11 => {
            o.play(0x121 + (s - 7) / 2, 0.0, 0);
            o.set_layer_flag();
            w.step = s + 1;
            if s == 11 {
                w.v870 = 0;
                o.emit(Call::Named("0x009C6930"));
            }
            s += 1;
        }
        _ => {}
    }
    match s {
        1 => {
            o.update(1.0);
            if o.finished() {
                w.step = 2;
            }
        }
        3 => {
            o.update(1.0);
            if !o.zandatsu_held() {
                if w.v95c != 0 {
                    w.v95c = 0;
                    o.datsu_size(10.0);
                    o.datsu_enable(false);
                }
            } else {
                w.v95c += 1;
            }
            if o.finished() {
                o.datsu_size(10.0);
                o.datsu_enable(false);
                let g = o.global_flags();
                o.set_global_flags(g & !GF_EVENT);
                o.request(0x20000);
                w.v14ba = 1;
                o.emit(Call::Named("0x0041B240"));
            }
        }
        6 | 8 | 10 => {
            o.update(1.0);
            if o.finished() {
                w.step = s + 1;
            }
        }
        12 => {
            o.update(1.0);
            let _ = o.finished();
        }
        _ => {}
    }
}

/// Original: 0x0042C560 (vt+0x30C, his damage; outside R-00 only). Within
/// `+0x12B8..+0x12B4` and without `+0x1370` the amount is the scaled
/// damage (`0x00FDBC60`, at least 1). Without `+0x1370`: staying at or
/// above `+0x12B8` → `0x80006` once (`+0xDC0` = 2); reaching it shows the
/// `_dam1` R / L bodies (`+0xF78` / `+0xF74`) and `+0xDC0` = 1; the C body
/// (`+0xF70`) at half of `+0x12B8`. With `+0x1370` the R / L bodies come at
/// one / two thirds of the range. Hit points never drop below 1.
pub fn take_damage(w: &mut Work, o: &mut impl SamOps, amount: i32) {
    if o.in_r00() {
        return;
    }
    let (hp, top) = (w.v870, w.v12b4);
    let mut d = amount;
    if hp <= top && w.v12b8 <= hp && w.v1370 == 0 {
        d = o.scaled_damage().max(1);
    }
    if w.v1370 == 0 {
        if hp <= top && w.v12b8 <= hp - d {
            if w.vdc0 != 2 {
                o.request(0x80006);
            }
            w.vdc0 = 2;
        }
        if w.v870 - d <= w.v12b8 {
            o.emit(Call::Named("mesh +0xF78 shown"));
            o.emit(Call::Named("mesh +0xF74 shown"));
            w.vdc0 = 1;
        }
        o.take_hp(d);
        w.v870 = o.hp();
        if w.v870 <= w.v12b8 / 2 {
            o.emit(Call::Named("mesh +0xF70 shown"));
        }
        if w.v870 < 1 {
            w.v870 = 1;
        }
    } else {
        o.take_hp(d);
        w.v870 = o.hp();
        if w.v870 < 1 {
            w.v870 = 1;
        }
        let third = (w.v12b4 - w.v12b8) / 3;
        if w.v870 <= w.v12b4 - third {
            o.emit(Call::Named("mesh +0xF78 shown"));
        }
        if w.v870 <= w.v12b4 - third * 2 {
            o.emit(Call::Named("mesh +0xF74 shown"));
        }
    }
}

/// Original: 0x00432D20 (`raiden_wins`, exec `0x200006`) and 0x00433120
/// (exec `0x200007`). Motion flag 0x38: Sam hurt by 0x32 (the C body at
/// two thirds of the range) / Raiden handed parameter 0x2F (arg 1).
/// Units `0x115` / `0x110` → `0x116` / `0x111` → `0x11A` (the blade
/// re-linked to his root, bone `0xFFE`) until frame 109 → bone `0x701`,
/// `+0x1370` cleared → `0x11B` → the sword music `0x0041B200` and the
/// battle wait. Raiden is then placed by the paired transform
/// (`0x00A8CE90`, `Sam::finish_placement`).
pub fn exec_outcome(w: &mut Work, o: &mut impl SamOps, raiden_wins: bool) {
    if o.motion_flag(0x38) {
        if raiden_wins {
            o.hurt_self(0x32);
            if o.hp() <= w.v12b4 + ((w.v12b4 - w.v12b8) / 3) * -2 {
                o.emit(Call::Named("mesh +0xF70 shown"));
            }
        } else {
            let p = o.param_i(0x2F);
            o.raiden_react(p, 1);
        }
    }
    let (a, b) = if raiden_wins { (0x115, 0x116) } else { (0x110, 0x111) };
    let mut s = w.step;
    match s {
        0 => {
            o.play(a, 0.0, 0);
            o.set_layer_flag();
            w.step += 1;
        }
        1 => {
            o.update(1.0);
            if o.finished() {
                w.step = 2;
            }
        }
        2 | 3 | 6 | 7 => {
            if s == 2 || s == 6 {
                o.play(if s == 2 { b } else { 0x11B }, 0.0, 0);
                o.set_layer_flag();
                w.step += 1;
                s += 1;
            }
            o.update(1.0);
            if o.finished() {
                if s == 3 {
                    w.step = 4;
                } else {
                    o.emit(Call::Named("0x0041B200"));
                    o.request(0x20000);
                }
            }
        }
        4 | 5 => {
            if s == 4 {
                o.play(0x11A, 0.0, 0);
                o.set_layer_flag();
                w.step += 1;
                o.relink(Part::Blade, 0x12, false, 0xFFE, 0);
                w.vf90 = 0;
            }
            o.update(1.0);
            if o.frame() > 0x6D {
                w.step = 8;
            }
            if o.finished() {
                w.step = 6;
            }
        }
        8 | 9 => {
            if s == 8 {
                o.relink(Part::Blade, 0x12, false, 0, 0x701);
                w.vf90 = 0;
                if o.has_raiden() {
                    w.v1370 = 0;
                }
                w.step = 9;
            }
            o.update(1.0);
            if o.finished() {
                w.step = 6;
            }
        }
        _ => {}
    }
    if o.has_raiden() {
        o.emit(Call::Named("Raiden placed by 0x00A8CE90"));
    }
}

#[cfg(test)]
mod tests {
    use super::super::ops::Rec;
    use super::*;

    #[test]
    fn struggle_and_finish() {
        let mut o = Rec { raiden: true, ..Default::default() };
        let mut w = Work { step: 2, v920: 0.0, ..Default::default() };
        think_struggle(&mut w, &mut o, true, [0.0; 4]);
        assert_eq!((w.v920, w.v1394), (10.0, 1));
        assert!(!o.has("req 0x200007"));
        w.v924 = 2000.0;
        think_struggle(&mut w, &mut o, false, [0.0; 4]);
        assert!(o.has("req 0x200007"));
        let mut w = Work::default();
        o.finished = true;
        exec_finish(&mut w, &mut o, &FinishIn::default());
        assert_eq!((w.step, w.v14b2), (2, 0x10));
        exec_finish(&mut w, &mut o, &FinishIn::default());
        assert!(o.has("req 0x20000") && w.v14ba == 1);
        let mut w = Work { step: 5, ..Default::default() };
        let i = FinishIn { raiden_ok: true, slowed: false, raiden_action: 0xF6 };
        exec_finish(&mut w, &mut o, &i);
        assert_eq!(w.step, 7);
        exec_finish(&mut w, &mut o, &i);
        assert!(o.has("play 0x121 0 0x0"));
    }

    #[test]
    fn damage_thresholds() {
        let mut o = Rec { hp: 100, scaled: 30, ..Default::default() };
        let mut w = Work { v870: 100, v12b4: 100, v12b8: 50, ..Default::default() };
        take_damage(&mut w, &mut o, 5);
        assert_eq!((w.v870, w.vdc0), (70, 2));
        assert!(o.has("req 0x80006"));
        o.scaled = 30;
        take_damage(&mut w, &mut o, 5);
        assert_eq!((w.v870, w.vdc0), (40, 1));
    }

    #[test]
    fn outcome_steps() {
        let mut o = Rec { raiden: true, finished: true, frame: 0, ..Default::default() };
        let mut w = Work::default();
        for _ in 0..4 {
            exec_outcome(&mut w, &mut o, false);
        }
        assert_eq!(w.step, 6);
        assert!(o.has("relink Blade 0x12 false 0xffe 0x0"));
        exec_outcome(&mut w, &mut o, false);
        assert!(o.has("0x0041B200") || o.has("Named(\"0x0041B200\")"));
        assert!(o.has("req 0x20000"));
    }
}
