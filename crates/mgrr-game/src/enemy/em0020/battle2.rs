//! Sam (`Em0020`): attachments, battle state, attack results, footsteps,
//! the battle rules (0x00430F60..0x00435DC0) and the pa50 phase script
//! `0x00D51790`, over [`SamOps`].
#![allow(dead_code)]

use super::attacks::zandatsu_opened;
use super::ops::{Call, Part, SamOps, Work, GF_2000000, GF_EVENT};
use super::setup::d920;
use super::setup3::attack_result_r00;

/// Original: 0x00430F60. Creates and links his parts once the model is
/// ready (`ready` = `0x00AA3EB0`): hair (`0x20021`, slot 0 on bone 5),
/// scabbard (`0x20024`, slot 0x11 on bone `0x7F0`, plays `em0024_0000`)
/// and, with it, the blade (`0x30100`, slot 0x12 on bone `0x700`, its
/// helper and camera target), the face (`0x20026`, slots 0x14..0x1B on
/// bones 0..6 and 10, its `+0x518` = Sam), the mask (`0x20022` in R-00,
/// else `0x20023`, slot 0x13 on bone 5); then resets the push work.
pub fn setup_parts(w: &mut Work, o: &mut impl SamOps, ready: bool) -> bool {
    if !ready {
        return false;
    }
    w.v1060 = 1;
    if o.spawn_part(Part::Hair, "Em0020_HAIR", 0x20021) {
        o.relink(Part::Hair, 0, false, 5, 0);
    }
    if o.spawn_part(Part::Scabbard, "Em0020_SCABBARD", 0x20024) {
        o.relink(Part::Scabbard, 0x11, false, 0x7F0, 0);
        if o.has_part(Part::Scabbard) {
            o.emit(Call::Named("scabbard: em0024_0000 (0x00A9E290, blend 0.2)"));
        }
        if o.spawn_part(Part::Blade, "Em0020_BLADE", 0x30100) {
            o.relink(Part::Blade, 0x12, false, 0x700, 0);
            o.emit(Call::Named("blade: 0x00A7C960, 0x004039A0(0), 0x00DFFB20(+0xFB0), 0x00E030A0, 0x00A8C8B0(+0x4B0)"));
        }
    }
    if o.spawn_part(Part::Face, "Em0020_FACE", 0x20026) {
        for (slot, bone) in (0x14..=0x1A).zip(0..=6) {
            o.relink(Part::Face, slot, false, bone, bone);
        }
        o.relink(Part::Face, 0x1B, false, 10, 10);
        o.emit(Call::Named("face +0x518 = Sam"));
    }
    let mask = if o.in_r00() { 0x20022 } else { 0x20023 };
    if o.spawn_part(Part::Mask, "Em0020_MASK", mask) {
        o.relink(Part::Mask, 0x13, false, 5, 5);
        o.emit(Call::Named("mask: 0x00A11C60(5)"));
    }
    w.vf9c = 0;
    w.v13f0 = [0.0; 4];
    w.v13e0 = 0;
    w.v1404 = 0.5;
    w.v1410 = 0.0;
    w.v1408 = 2.5;
    w.v140c = 0.2;
    w.v14a0 = [0.0; 4];
    w.v14b0 = 0;
    true
}

/// Original: 0x004312B0. Per frame: his parts hidden (vt+0x20) / shown
/// (vt+0x1C) with his visibility (`+0x4C0` bit 0, latch `+0x1060`); the
/// blade in the hand (bone `0x700`) or, on motion flag 0x34, in the
/// scabbard (latch `+0xF90`) unless `+0x1370`; the hair's vt+0x4C; motion
/// flag 0x36 starts the QTE camera (helper 6 on the blade, `+0x13AC`) and
/// its end releases it, unless global flag `0x2000000`; the scabbard's
/// frame follows his.
pub fn parts_tick(w: &mut Work, o: &mut impl SamOps) {
    let vis = w.v4c0 & 1;
    let order = [Part::Blade, Part::Face, Part::Scabbard, Part::Hair];
    if vis == 0 && w.v1060 != 0 {
        for p in order {
            if o.has_part(p) {
                o.part_vcall(p, 0x20);
            }
        }
        w.v1060 = 0;
        return;
    }
    if vis != 0 && w.v1060 == 0 {
        for p in order {
            if o.has_part(p) {
                o.part_vcall(p, 0x1C);
            }
        }
        w.v1060 = 1;
    }
    if w.v1370 == 0 {
        if !o.motion_flag(0x34) {
            if w.vf90 == 0 {
                if o.has_part(Part::Blade) {
                    o.relink(Part::Blade, 0x12, false, 0x700, 0);
                    w.vf90 = 1;
                } else {
                    o.emit(Call::Named("0x00A9E060(0x12)"));
                }
            }
        } else if w.vf90 == 0 && o.has_part(Part::Blade) && o.has_part(Part::Scabbard) {
            o.relink(Part::Blade, 0x12, true, 0, 0);
            w.vf90 = 0;
        }
    }
    if o.has_part(Part::Hair) {
        o.part_vcall(Part::Hair, 0x4C);
    }
    if o.global_flags() & GF_2000000 == 0 {
        if w.v13ac == 0 && o.motion_flag(0x36) {
            if o.has_part(Part::Blade) {
                o.emit(Call::Helper(6));
                w.v13ac = 1;
            }
        } else if !o.motion_flag(0x36) && w.v13ac != 0 {
            o.emit(Call::CamRelease);
            w.v13ac = 0;
        }
    }
    if o.has_part(Part::Scabbard) {
        o.sync_part_frame(Part::Scabbard);
    }
}

/// Original: 0x00431610. With Raiden: `arg` 1 requests the sword-lost
/// event `0x200003` once (`+0x1384`), Raiden's vt+0x150(0x20, model),
/// `+0x14B0` = 0 and the threshold `+0x12B8` moved to his hit points less
/// `+0x12C0` when lower, else less `+0x12BC` when higher; `+0x1370` =
/// `arg`.
pub fn sword_lost(w: &mut Work, o: &mut impl SamOps, arg: i32) {
    if !o.has_raiden() {
        return;
    }
    if arg == 1 {
        if w.v1384 != 0 {
            return;
        }
        o.request(0x20_0003);
        o.emit(Call::RaidenVt150);
        w.v14b0 = 0;
        w.v1384 = 1;
        let t = w.v870 - w.v12c0;
        if t < w.v12b8 {
            w.v12b8 = t;
        } else {
            let t2 = w.v870 - w.v12bc;
            if w.v12b8 < t2 {
                w.v12b8 = t2;
            }
        }
    }
    w.v1370 = arg;
}

/// Original: 0x00431700. The battle state reset: start point `+0x1070` =
/// (0, 9.5, 0), the guard gauge from table 0x41 / 0x42, timers, `+0xDC4`
/// = 1200, `+0x13A0` = 2.0, `0x10006`; in phase `0x610` the event flag 3.
pub fn battle_reset(w: &mut Work, o: &mut impl SamOps) {
    w.v1070 = [0.0, 9.5, 0.0, w.v1070[3]];
    w.v1080 = 0;
    w.v12cc = o.table_i(0x41);
    let f = o.table_f(0x42);
    w.v10e0 = f;
    w.v10dc = f;
    w.v10d8 = w.v12cc;
    w.v10e4 = -1.0;
    w.v10e8 = 0;
    w.v10ec = 0;
    w.v137c = 0.0;
    w.v1374 = 0;
    w.v1384 = 0;
    w.v1380 = 1.0;
    w.v1388 = 0;
    w.v138c = 0;
    w.vdc4 = 1200.0;
    w.v1390 = 0;
    w.v1394 = 0;
    w.vdc0 = 0;
    w.v11e0 = [0.0, 0.0, 0.0, w.v11e0[3]];
    w.v13a8 = 0;
    w.v13a0 = 2.0;
    w.v13a4 = 0;
    o.request(0x10006);
    w.vf98 = false;
    w.v1398 = 0;
    w.v139c = 0;
    if o.phase() == 0x610 {
        o.emit(Call::EventFlag(3));
    }
    w.v14b8 = 0;
}

/// Original: 0x00431A80 (vt+0x188). With an argument and a target object
/// (`0x00A7C8A0` after `0x00A7C950` / `0x00A7C960`) and his grab test →
/// the QTE `0x70000`.
pub fn grab_test(o: &mut impl SamOps, arg: i32, target: bool) {
    if arg != 0 {
        o.emit(Call::Named("0x00A7C950 + 0x00A7C960"));
        if target && o.can_grab() {
            o.request(0x70000);
        }
    }
}

/// Original: 0x00431AE0 (vt+0x1A4). R-00 → `0x00422E80`. Outside: nothing
/// during the rush; a parried attack (bit 4) → the recoil `0x40013` (a
/// dodge `0x0041F670(1)` at low health on a 1-in-2), `0x4000D` from the
/// counter `0x30029`, `+0x1098` = 0; bit 2 / 8 count only, with the flinch
/// `0x4000D` out of `0x30029` and (bit 8) a dodge out of `0x3001A` /
/// `0x30009`; a parry of `0x3000C` that followed `0x3000E` opens the
/// Zandatsu (`0x0042C740`). `+0x1230` counts.
pub fn attack_result(w: &mut Work, o: &mut impl SamOps, result: u32) {
    if o.in_r00() {
        attack_result_r00(w, o, result);
        return;
    }
    if o.action() == 0x30025 {
        return;
    }
    if result & 4 == 0 {
        if result & 2 == 0 {
            if result & 8 == 0 {
                return;
            }
            if o.action() == 0x30029 {
                o.request(0x4000D);
            }
            if o.action() == 0x3001A || o.action() == 0x30009 {
                let mut s = o.rand_i(0, 1);
                if o.hp() <= w.v12b8 {
                    s = o.rand_i(0, 2);
                }
                if s != 0 {
                    o.emit(Call::Dodge(1));
                }
            }
        } else {
            if w.v1084 == 0x3000E && o.action() == 0x3000C {
                zandatsu_opened(w, o);
                return;
            }
            if o.action() == 0x30029 {
                o.request(0x4000D);
                w.v1230 += 1;
                return;
            }
        }
        w.v1230 += 1;
        return;
    }
    if w.v1084 != 0x3000E || o.action() != 0x3000C {
        o.request(0x40013);
        if o.hp() <= w.v12b8 && o.rand_i(0, 1) == 0 {
            o.emit(Call::Dodge(1));
        }
        if o.action() == 0x30029 {
            o.request(0x4000D);
        }
        w.v1230 += 1;
        w.v1098 = 0;
        return;
    }
    zandatsu_opened(w, o);
}

/// Original: 0x004320F0. Foot contacts (`+0x598` / `+0x594`, or motion
/// flags 0x11 / 0x12): the bones 0x12 / 0x16 projected to the ground
/// (`em0020_foot`, 1 m up, 5 m down) and the attribute helper 0xC there.
pub fn footsteps(o: &mut impl SamOps, v598: i32, v594: i32) {
    if v598 == 1 || o.motion_flag(0x11) {
        o.emit(Call::Foot { bone: 0x12 });
    }
    if v594 != 1 && !o.motion_flag(0x12) {
        return;
    }
    o.emit(Call::Foot { bone: 0x16 });
}

/// Original: 0x00435DC0 (outside R-00). The battle rules, in the exe's
/// order: the far flag `+0x1080` (> 60 m from `+0x1070`), Raiden's lock
/// once (`+0x1398`), datsu target off while `+0x1370`; nothing during an
/// unfinished rush or with the event flags; the cool-down `+0x10E4` (with
/// `+0x12C8` it alone runs); below `+0x12B8` the 1200 / 150-frame cycle
/// `+0xDC4` switches `+0xDC0` and requests `0x1000A` / `0x80006`; per
/// action family the wait timer `+0x137C`, `+0x10EC` and whether the guard
/// gauge refills after `+0x10DC` frames; the datsu target off unless the
/// finish; after a damage family with the cool-down out → `0x80006` /
/// `0x1000A` / `0x004334E0` by `+0x1108`.
pub fn battle_rules(w: &mut Work, o: &mut impl SamOps) {
    let d = [w.v40[0] - w.v1070[0], w.v40[1] - w.v1070[1], w.v40[2] - w.v1070[2]];
    w.v1080 = if (d[2] * d[2] + d[1] * d[1] + d[0] * d[0]).sqrt() <= 60.0 { 0 } else { 1 };
    if w.v1398 == 0 && o.raiden_is_player() {
        o.emit(Call::Named("0x00B7EBA0(model): Raiden's lock"));
        w.v1398 = 1;
    }
    if w.v1370 != 0 {
        o.datsu_size(2.0);
        o.datsu_enable(false);
        w.v1320 = 0;
        return;
    }
    if o.action() == 0x30025 && w.v1390 == 0 {
        return;
    }
    if o.global_flags() & GF_EVENT != 0 {
        return;
    }
    if w.v12c8 != 0 {
        if w.v10e4 < 0.0 {
            w.v10e4 = -1.0;
            return;
        }
        w.v10e4 -= w.v910;
        if w.v10e4 > 0.0 || w.vdc0 != 1 {
            return;
        }
        w.v13a4 = 1;
        return;
    }
    if w.v870 <= w.v12b8 {
        let act = o.action();
        if !d920(act, o.bea090(), o.in_named_subphase(), w.v10e4 > 0.0) && w.v10e4 <= 0.0 {
            let s = w.vdc0;
            if w.vdc4 < 0.0 {
                if s == 0 {
                    w.vdc0 = 1;
                    if w.v1108 != 2 && !o.vt_1d8() && !o.queued(0x3001A) {
                        o.request(0x1000A);
                    }
                    w.vdc4 = 1200.0;
                    w.v920 = 0.0;
                    w.v137c = 0.0;
                } else if s == 1 {
                    w.vdc0 = 0;
                    w.vdc4 = 150.0;
                    w.v920 = 0.0;
                    w.v137c = 0.0;
                }
                w.v13a8 = 0;
            } else {
                w.vdc4 -= w.v910;
                if s == 1
                    && w.v1108 == 0
                    && o.motion_flag(4)
                    && o.action() != 0x80006
                    && w.v1084 != 0x80006
                {
                    o.request(0x80006);
                }
            }
        }
    }
    let mut out = false;
    if w.v10e4 < 0.0 {
        w.v10e4 = -1.0;
    } else {
        w.v10e4 -= w.v910;
        if w.v10e4 <= 0.0 {
            out = true;
            if w.vdc0 == 1 {
                w.v13a4 = 1;
            }
        }
    }
    if o.action() == 0x4000C {
        out = false;
    }
    let fam = o.action() & 0xFFFF_0000;
    let mut refill = false;
    match fam {
        0x40000 => {
            w.v137c = 0.0;
            w.v10ec = 0;
            refill = true;
            if o.action() == 0x40013 {
                w.v10dc = w.v10e0;
            }
        }
        0x100000 => {
            w.v10dc = w.v10e0;
            w.v137c = 0.0;
        }
        0x60000 | 0x80000 => {
            w.v137c = 0.0;
            w.v10ec = 0;
        }
        0x30000 | 0x50000 | 0x70000 | 0x200000 => {
            w.v137c = 0.0;
            refill = true;
            w.v10ec = 0;
        }
        0x10000 => {
            refill = true;
            w.v10ec = 0;
        }
        0x20000 => {
            w.v137c -= w.v910;
            refill = true;
            w.v10ec = 0;
        }
        _ => {}
    }
    if (w.v10e8 == 0 || !o.zandatsu_held()) && o.action() != 0x20_0008 {
        o.datsu_size(2.0);
        o.datsu_enable(false);
        w.v1320 = 0;
    }
    if w.v10e4 < 0.0 && !o.zandatsu_held() {
        w.v10e8 = 0;
    }
    if fam != 0x40000 {
        w.v10e8 = 0;
    }
    if refill && w.v12b8 < w.v870 {
        w.v10dc -= w.v910;
        if w.v10dc <= 0.0 {
            w.v10dc = w.v10e0;
            w.v10d8 = w.v12cc;
        }
    }
    if out && fam == 0x40000 && !o.vt_1d8() {
        match w.v1108 {
            0 => o.request(0x80006),
            1 => o.request(0x1000A),
            _ => o.emit(Call::Named("0x004334E0")),
        }
    }
}

/// Fields 0x004357E0 (his startup) sets from the battle parameters
/// (`0x00AC8570(n)` floats, `0x00AC8660(0, 0x5E)` an integer), when the
/// parameter table `+0x754` is there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StartupParams {
    pub v14bc: f32,
    pub v14c0: f32,
    pub v14c4: f32,
    pub v14c8: f32,
    pub v14dc: f32,
    pub v14e0: i32,
    pub v14d0: f32,
    pub v14d4: f32,
    pub v14d8: f32,
    pub v14e8: f32,
}

/// Original: 0x004357E0 (the parameter tail): 0x57 / 0x58 in seconds × 60
/// and doubled, the follow-up chance 0x5D and count 0x5E, the parry scales
/// 0x59 / 0x5B / 0x5A, the damage scale 0x63.
pub fn startup_params(o: &impl SamOps, p5e: i32) -> StartupParams {
    let a = o.param_f(0x57) * 60.0;
    let b = o.param_f(0x58);
    StartupParams {
        v14bc: a,
        v14c0: b * 60.0,
        v14c4: a * 2.0,
        v14c8: 2.0 * b * 60.0,
        v14dc: o.param_f(0x5D),
        v14e0: p5e,
        v14d0: o.param_f(0x59),
        v14d4: o.param_f(0x5B),
        v14d8: o.param_f(0x5A),
        v14e8: o.param_f(0x63),
    }
}

/// What the pa50 phase script asks for (`0x00D51790`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pa50 {
    /// The scene's Sam (`DAT_01D5BAD4` → `0x00C19C00`, RTTI `0x01B34C30` /
    /// `0x0041C9E0`) stored in `+0x11C`, then `0x0041DB20`.
    FindSam,
    /// The player's hit points set to half his maximum (`0x00A8EE20(0x00B7C980(0) / 2)`).
    PlayerHalfHp,
    /// `+0x124` = 4, `DAT_01BEA090` |= 0x10, global flag `0x2000000` off.
    SecondPart,
    /// Player hit points 1, `0x00D44940`, `0x00B8A040(1, 0, 0)`, vt+0x388(0).
    PlayerDown,
    /// `0x00A4D790(pos, rot, 0)`: the end camera / warp.
    Warp { pos: [f32; 3], rot: [f32; 3] },
}

/// Original: 0x00D51790. By the stage name `DAT_018B925C`:
/// `btl_sam_2_start` finds Sam and halves the player's hit points; before
/// the second part (`DAT_01BEA090` bit 0x10) `btl_sam_3` or
/// `btl_sam_2_end` start it; `btl_sam_2_end` warps to (−0.0802807,
/// 7.02713, 23.887) facing 1°.
pub fn pa50_script(stage: &str, bea090: u8) -> Vec<Pa50> {
    let mut v = Vec::new();
    if stage == "btl_sam_2_start" {
        v.extend([Pa50::FindSam, Pa50::PlayerHalfHp]);
    }
    if bea090 & 0x10 == 0 && (stage == "btl_sam_3" || stage == "btl_sam_2_end") {
        v.extend([Pa50::SecondPart, Pa50::FindSam, Pa50::PlayerDown]);
    }
    if stage == "btl_sam_2_end" {
        v.push(Pa50::Warp { pos: [-0.080_280_7, 7.027_13, 23.887], rot: [0.0, 0.017_453_292, 0.0] });
    }
    v
}

#[cfg(test)]
mod tests {
    use super::super::ops::Rec;
    use super::*;

    #[test]
    fn parts_and_tick() {
        let mut o = Rec { parts: true, ..Default::default() };
        let mut w = Work::default();
        assert!(setup_parts(&mut w, &mut o, true));
        assert!(o.has("spawn Mask Em0020_MASK 0x20023"));
        assert_eq!((w.v1404, w.v1408, w.v140c), (0.5, 2.5, 0.2));
        o.log.clear();
        parts_tick(&mut w, &mut o);
        assert_eq!(w.v1060, 0);
        assert_eq!(o.log.len(), 4);
        w.v4c0 = 1;
        o.flags = vec![0x36];
        parts_tick(&mut w, &mut o);
        assert_eq!((w.v1060, w.vf90, w.v13ac), (1, 1, 1));
    }

    #[test]
    fn sword_lost_threshold() {
        let mut o = Rec { raiden: true, ..Default::default() };
        let mut w = Work { v870: 1000, v12b8: 900, v12c0: 50, v12bc: 300, ..Default::default() };
        sword_lost(&mut w, &mut o, 1);
        assert_eq!((w.v12b8, w.v1370, w.v1384), (900, 1, 1));
        let mut w = Work { v870: 1000, v12b8: 980, v12c0: 50, ..Default::default() };
        sword_lost(&mut w, &mut o, 1);
        assert_eq!(w.v12b8, 950);
    }

    #[test]
    fn results_outside_r00() {
        let mut o = Rec { action: 0x3000C, raiden: true, ..Default::default() };
        let mut w = Work { v1084: 0x3000E, ..Default::default() };
        attack_result(&mut w, &mut o, 4);
        assert!(o.has("req 0x40014"));
        o.action = 0x30029;
        o.hp = 10;
        attack_result(&mut w, &mut o, 4);
        assert!(o.has("req 0x40013") && o.has("req 0x4000d"));
        assert_eq!(w.v1230, 1);
    }

    #[test]
    fn rules_cycle() {
        let mut o = Rec { action: 0x20000, ..Default::default() };
        let mut w = Work { v870: 10, v12b8: 20, vdc4: -1.0, v10e4: -1.0, v910: 1.0, v12cc: 5, ..Default::default() };
        battle_rules(&mut w, &mut o);
        assert_eq!((w.vdc0, w.vdc4), (1, 1200.0));
        assert!(o.has("req 0x1000a"));
        battle_rules(&mut w, &mut o);
        assert_eq!(w.vdc4, 1199.0);
        let mut o = Rec { action: 0x40013, ..Default::default() };
        let mut w = Work { v870: 50, v12b8: 20, v10e4: 0.5, v910: 1.0, v10e0: 1.0, v12cc: 9, ..Default::default() };
        battle_rules(&mut w, &mut o);
        assert_eq!(w.v10d8, 9);
        assert!(o.has("req 0x80006"));
    }

    #[test]
    fn pa50() {
        assert_eq!(pa50_script("btl_sam_2_start", 0).len(), 2);
        assert_eq!(pa50_script("btl_sam_2_end", 0x10).len(), 1);
        assert_eq!(pa50_script("btl_sam_3", 0).len(), 3);
    }
}
