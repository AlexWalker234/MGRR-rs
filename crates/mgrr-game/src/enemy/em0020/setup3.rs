//! Sam (`Em0020`): set-up, request hooks, the small thinks and execs of
//! 0x0041D210..0x00422E80, over [`SamOps`]. The pure decisions they share
//! are in `setup.rs` / `setup2.rs`.
#![allow(dead_code)]

use super::ops::{Call, Part, SamOps, Work};
use super::setup::{d8b0, d920, spawn_setup, spawn_stats};
use super::setup2::{pre_530, Pre530In};

/// Blends used by the execs.
pub const B_02: f32 = 0.2;
pub const B_60: f32 = 0.016_666_668;
pub const B_30: f32 = 0.033_333_335;
/// `0x00A96070` layer flag of `0x00AA4080` calls that pass it.
pub const LAYER: u32 = 0;

/// The set record a placement reads (`param_2` of vt+0x264).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SetRecord {
    /// `+0x1C..+0x24`.
    pub pos: [f32; 3],
    /// `+0x40`.
    pub yaw: f32,
    /// `+0x44`.
    pub mode: i32,
    /// `+0x70`.
    pub kind: i32,
}

/// Original: 0x0041D210 (vt+0x264). Copies the record's place and yaw;
/// mode 1 starts the paired event `0x200002` and stops the attached voice
/// (`0x008E3C10` when `+0x764`) and the event voice (`+0x7B0` vt+0xD0(0));
/// the R-00 named sub-phase and record kind 2 start past the finish.
pub fn placement(w: &mut Work, o: &mut impl SamOps, rec: &SetRecord) -> bool {
    let s = spawn_setup(rec.mode, rec.kind, o.in_r00() && o.in_named_subphase());
    w.v1068 = s.v1068;
    w.pos = [rec.pos[0], rec.pos[1], rec.pos[2], s.pos_w];
    w.rot[1] = rec.yaw;
    if s.post_200002 {
        o.request_direct(0x200002);
        o.emit(Call::Named("0x008E3C10"));
        o.emit(Call::EventVoice { vt: 0xD0, arg: 0 });
    }
    if let Some(v) = s.v1200 {
        w.v1200 = v;
    }
    if let Some(v) = s.v1414 {
        w.v1414 = v;
    }
    if let Some(v) = s.v1208 {
        w.v1208 = v;
    }
    if let Some(v) = s.v1480 {
        w.v1480 = v;
    }
    if let Some(v) = s.v14cc {
        w.v14cc = v;
    }
    if let Some(v) = s.v121c {
        w.v121c = v;
    }
    true
}

/// `0x0041D8B0` applied: the family hook.
fn family_hook(w: &mut Work, family: u32) {
    let (clear, v10b4) = d8b0(family);
    if clear {
        w.v1098 = 0;
    }
    w.v10b4 = v10b4;
}

/// The common tail of both request hooks: the same-action repeat counter
/// `+0x108C`, `+0x1380` = 1, the Zandatsu flag off, the voice stops
/// (vt+0x314, `0x008E6D00` when `+0x764`), `+0x10BC` = 0 and vt+0x1F8(0).
fn request_tail(w: &mut Work, o: &mut impl SamOps, id: u32) {
    if id == o.action() {
        w.v108c += 1;
    } else {
        w.v108c = 0;
    }
    w.v1380 = 1.0;
    o.set_zandatsu(false);
    o.stop_voice();
    o.emit(Call::Named("0x008E6D00"));
    w.v10bc = 0;
    o.vt_1f8();
}

/// Original: 0x0041DC50. The request hook in R-00: `0x200000` pins him to
/// x −0.185, y 1.737472, z within −67..−50; other ids (not `0x70000`)
/// outside `0x0041D920`'s list clear `+0x1218`; then `+0x1214` = 0, the
/// family hook and the common tail.
pub fn request_hook_r00(w: &mut Work, o: &mut impl SamOps, id: u32) {
    if id != 0x70000 {
        if id == 0x20_0000 {
            w.pos[0] = -0.185;
            w.pos[1] = 1.737_472;
            let z = w.pos[2];
            w.pos[2] = if z <= -67.0 { -67.0 } else if z >= -50.0 { -50.0 } else { z };
        } else if !d920(id, o.bea090(), o.in_named_subphase(), w.v10e4 > 0.0) {
            w.v1218 = 0;
        }
    }
    w.v1214 = 0;
    family_hook(w, id & 0xFFFF_0000);
    request_tail(w, o, id);
}

/// Original: 0x00420530. The request hook: R-00 → `0x0041DC50`; else the
/// battle-wait timer `+0x137C` (150..190 frames) when entering the wait
/// family, `+0x10E4` = 150 on an attack → damage change, `+0x12C8`
/// cleared, the family hook, the attack timer `+0x10CC`, the common tail,
/// and `+0x1390` when leaving the rush `0x30025`.
pub fn request_hook(w: &mut Work, o: &mut impl SamOps, id: u32) {
    if o.in_r00() {
        request_hook_r00(w, o, id);
        return;
    }
    let cur = o.action();
    let pre = pre_530(Pre530In {
        req: id,
        v618: w.v618,
        v1084: w.v1084,
        vdc0: w.vdc0,
        v1370: w.v1370,
        v12c8: w.v12c8,
        v10e8: w.v10e8,
        v108c: w.v108c,
        v1390: w.v1390,
        cur_state: cur,
        cur_after: cur,
    });
    if pre.wants_137c_roll {
        w.v137c = o.rand_f(0.0, 4.0) * 10.0 + 150.0;
    }
    if let Some(v) = pre.v10e4 {
        w.v10e4 = v as f32;
    }
    if pre.clear_12c8 {
        w.v12c8 = 0;
    }
    family_hook(w, id & 0xFFFF_0000);
    if pre.clear_10cc {
        w.v10cc = 0;
    }
    request_tail(w, o, id);
    w.v1390 = pre.v1390;
}

/// Original: 0x0041DE60 (exec `0x200002`). Unit `0x108`, the scabbard's
/// `0x1B` (blend 1/60) with its frame following his.
pub fn exec_sheathe(w: &mut Work, o: &mut impl SamOps) {
    match w.step {
        0 => {
            o.play(0x108, B_02, 0);
            if o.has_part(Part::Scabbard) {
                o.play_part(Part::Scabbard, 0x1B, B_60);
            }
            w.step += 1;
        }
        1 => {
            if o.has_part(Part::Scabbard) {
                o.sync_part_frame(Part::Scabbard);
            }
            o.update(1.0);
        }
        _ => {}
    }
}

/// Original: 0x0041E8D0 (think `0x200003`). Once (`+0xF98` free): the hand
/// cut-face attack object on bone `0x701`, sizes 2.0 / 5.0 before frame 10,
/// 1.0 / 0.2 after, offset (0, −0.5, 0).
pub fn think_hand_cut(w: &mut Work, o: &mut impl SamOps) {
    if w.vf98 {
        return;
    }
    let (a, b) = if o.frame() < 10 { (2.0, 5.0) } else { (1.0, 0.2) };
    o.emit(Call::AttackObject { bone: 0x701, a, b, offset: [0.0, -0.5, 0.0], name: None });
    w.vf98 = true;
}

/// `+0x590` of the ground check: the float at 0x0163CD88 (0.65; Ghidra
/// labels the address as part of a string `Bm0423_GroundCheck`).
pub const GROUND_CHECK_B: u32 = 0x3F26_6666;

/// Original: 0x0041F350 (think `0x30025`). Once: the ground-strike attack
/// object on his model, size 3.8 at (0, 0, 1).
pub fn think_ground_check(w: &mut Work, o: &mut impl SamOps) {
    if w.vf98 {
        return;
    }
    o.emit(Call::AttackObject {
        bone: -1,
        a: 3.8,
        b: f32::from_bits(GROUND_CHECK_B),
        offset: [0.0, 0.0, 1.0],
        name: None,
    });
    w.vf98 = true;
}

/// Original: 0x0041F500 (think `0x3000C`). Below a tenth of his hit points
/// with motion flag 10: a shock wave and, on Raiden (`+0xF4C` set), a
/// camera shake 3.0 / 0.05; then the ground check.
pub fn think_3000c(w: &mut Work, o: &mut impl SamOps, raiden_f4c: bool) {
    if w.v870 <= w.v874 / 10 && o.motion_flag(10) {
        o.emit(Call::ShockWave { offset: [0.0, -0.5, 3.0], r: 3.2, h: 3.0, kind: 0x1B, sub: 9, push: (0.8, 0.4) });
        if o.raiden_is_player() && raiden_f4c {
            o.shake(3.0, 0.05);
        }
    }
    think_ground_check(w, o);
}

/// Original: 0x0041EC40. Hit points: in R-00 `0x10006` and 3000 / 3000;
/// elsewhere the datsu target (bone `0x507`, 10 / 0.5, disabled), hit
/// points from `0x0041B760(0x40)`, the thresholds from table 0x44 / 0x47 /
/// 0x45 / 0x46 (percent of max), `+0x12C4` = 0x48, `+0x12D0` = 0x4A.
/// `has_table` is `+0x754`; `hp_param` is `0x0041B760(0x40)`.
pub fn hit_points(w: &mut Work, o: &mut impl SamOps, has_table: bool, hp_param: i32) {
    o.emit(Call::Named("0x00A929D0"));
    if !has_table {
        return;
    }
    if o.in_r00() {
        o.request_direct(0x10006);
        w.v874 = 3000;
        w.v870 = 3000;
        w.v12b4 = 0;
        w.v12b8 = 0;
        return;
    }
    o.emit(Call::Named("DAT_018B4414 = +0x4B4; DAT_01DC08DC = DAT_01DC08E0 = 0"));
    o.datsu_register(0x507, 10.0, 0.5);
    o.datsu_enable(false);
    let s = spawn_stats(hp_param, o.table_i(0x44), o.table_i(0x47), o.table_i(0x45), o.table_i(0x46));
    w.v874 = s.v874;
    w.v870 = s.v870;
    w.v12b4 = s.v12b4;
    w.v12b8 = s.v12b8;
    w.v12bc = s.v12bc;
    w.v12c0 = s.v12c0;
    w.v12c4 = o.table_i(0x48);
    w.v12d0 = o.table_f(0x4A);
}

/// Original: 0x00420150 (vt+0x44). The shutdown, in the exe's order.
pub const SHUTDOWN: [&str; 14] = [
    "0x008E3C10+0x008E1C60 (+0x764)",
    "0x00C57120(model)",
    "0x00A92A00",
    "0x00A944D0",
    "0x00EAA6E0(1.0, 0)",
    "0x00EAA840",
    "0x00A934C0",
    "0x008F1F80 (+0x7B0)",
    "+0x7B0 vt+4(1), +0x7B0 = 0",
    "DAT_018B4414 = +0x4B4; DAT_01DC08DC = DAT_01DC08E0 = 0",
    "0x00C1CF50 + 0x00C1D1C0",
    "+0x1194 = 0; hit list +0x118C freed (0x00DD48D0 when +0x1198)",
    "0x00A829B0 x2; 0x00905E50 on +0x119C..+0x11A8",
    "0x00ACEC90",
];

/// Original: 0x00420150 (vt+0x44).
pub fn shutdown(o: &mut impl SamOps) {
    for s in SHUTDOWN {
        o.emit(Call::Named(s));
    }
}

/// Where a received hit goes (`0x004202B0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitRoute {
    /// vt+0x1AC(attacker `+0x144`, hit, `+0x12C`, matrix): no part.
    Partless,
    /// vt+0x1A8(hit, arg, this).
    Part,
}

/// Original: 0x004202B0 (vt+0x19C). The hit's matrix (`+0x40`) and point
/// (`+0x100`) are copied; a hit without a part (`+0x84` = −1) goes to
/// vt+0x1AC, else vt+0x1A8.
pub fn hit_route(part: i16) -> HitRoute {
    if part == -1 {
        HitRoute::Partless
    } else {
        HitRoute::Part
    }
}

/// Original: 0x00422050 (exec `0x20002`). Unit `0x2E` → `0x27` with a
/// 120-frame hold (`+0x920`) → `0x2F` → vt+0x34C; turning to Raiden
/// (0.1, 5°) each frame. The exe's steps 0 and 1 fall into step 2 (no
/// break), so `0x27` replaces `0x2E` in the same frame. During the hold
/// in R-00 → step 4, else a big turn `0x20004` / `0x20003` at random.
pub fn exec_turn_round(w: &mut Work, o: &mut impl SamOps) {
    let mut s = w.step;
    if s == 0 {
        o.play(0x2E, B_02, 0);
        o.set_layer_flag();
        s = 1;
    }
    if s == 1 {
        o.update(1.0);
        s = 2;
    }
    match s {
        2 => {
            o.play(0x27, 0.0, 0);
            w.v920 = 120.0;
            s = 3;
        }
        3 => o.update(1.0),
        4 | 5 => {
            if s == 4 {
                o.play(0x2F, 0.0, 0);
                o.set_layer_flag();
                s = 5;
            }
            o.update(1.0);
            if o.finished() {
                o.vt_34c();
            }
        }
        _ => {}
    }
    w.step = s;
    if o.has_raiden() {
        o.turn_to_raiden(0.1, 0.000_174_532_92, 0.087_266_46);
    }
    if w.step < 4 {
        if w.v920 >= 0.0 {
            w.v920 -= w.v910;
            return;
        }
        if o.in_r00() {
            w.step = 4;
            return;
        }
        match o.rand_i(0, 1) {
            0 => o.request(0x20004),
            1 => o.request(0x20003),
            _ => {}
        }
    }
}

/// Original: 0x004222A0 (exec `0x30019`, the thrown recoil). Motion flag
/// 0x38 hands Raiden parameter 0x2A (R-00) / 0x2B; step 0: in R-00 his yaw
/// is 0 or π by `+0x58` against −62 (before the finish) or its sign
/// (after), unit `0x5C` (blend 1/30); the end → `0x10008` with `+0x1370`,
/// else the battle wait.
pub fn exec_thrown_recoil(w: &mut Work, o: &mut impl SamOps) {
    if o.motion_flag(0x38) {
        let p = o.param_i(if o.in_r00() { 0x2A } else { 0x2B });
        if o.has_raiden() {
            o.raiden_react(p, 0);
        }
    }
    match w.step {
        0 => {
            if o.in_r00() {
                let z = w.pos[2];
                // Before the finish: π at or below z −62, else 0; after:
                // π below z 0, else 0 (the exe's skip branch is never
                // taken for ordered values).
                let pi = std::f32::consts::PI;
                let yaw = Some(if w.v1200 == 0 { if z > -62.0 { 0.0 } else { pi } } else if z < 0.0 { pi } else { 0.0 });
                if let Some(y) = yaw {
                    w.rot[1] = y;
                }
            }
            o.play(0x5C, B_30, 0);
            o.set_layer_flag();
            w.step = 1;
            o.update(1.0);
        }
        1 => {
            o.update(1.0);
            if o.finished() {
                o.request(if w.v1370 != 0 { 0x10008 } else { 0x20000 });
            }
        }
        _ => {}
    }
}

/// Original: 0x00422E80 (the R-00 attack result, from vt+0x1A4): parried
/// (bit 4) resets the guard gauge (`+0x10DC` = `+0x10E0`, `+0x10D8` =
/// `+0x12CC`), requests the recoil `0x40013` and clears `+0x1098`; bits 2
/// / 8 only pick the scale. `+0x1230` counts; a positive scale (`+0x14D4`
/// / `+0x14D0` / `+0x14D8`) hands the linked player `0x00FDBC60(1)`.
pub fn attack_result_r00(w: &mut Work, o: &mut impl SamOps, result: u32) {
    let scale = if result & 4 != 0 {
        w.v10dc = w.v10e0;
        w.v10d8 = w.v12cc;
        o.request(0x40013);
        w.v1098 = 0;
        w.v14d4
    } else if result & 2 != 0 {
        w.v14d0
    } else if result & 8 != 0 {
        w.v14d8
    } else {
        return;
    };
    w.v1230 += 1;
    if scale > 0.0 && o.raiden_is_player() {
        let d = o.scaled_damage();
        o.raiden_react(d, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::super::ops::Rec;
    use super::*;

    #[test]
    fn placement_and_hooks() {
        let mut o = Rec { r00: true, named: true, ..Default::default() };
        let mut w = Work::default();
        assert!(placement(&mut w, &mut o, &SetRecord { pos: [1.0, 2.0, 3.0], yaw: 0.5, mode: 1, kind: 0 }));
        assert_eq!((w.pos, w.rot[1], w.v1480, w.v1200), ([1.0, 2.0, 3.0, 1.0], 0.5, 5.0, 1));
        assert!(o.has("reqd 0x200002"));
        w.pos[2] = -10.0;
        o.action = 0x20_0000;
        request_hook_r00(&mut w, &mut o, 0x20_0000);
        assert_eq!((w.pos[0], w.pos[2], w.v108c, w.v1380), (-0.185, -50.0, 1, 1.0));
        o.r00 = false;
        o.rand_f = vec![2.0];
        w.v1084 = 0x30000;
        request_hook(&mut w, &mut o, 0x20000);
        assert_eq!((w.v137c, w.v108c), (170.0, 0));
    }

    #[test]
    fn turn_round_hold() {
        let mut o = Rec::default();
        let mut w = Work { v910: 1.0, ..Default::default() };
        exec_turn_round(&mut w, &mut o);
        assert_eq!((w.step, w.v920), (3, 119.0));
        assert!(o.has("play 0x2e 0.2 0x0") && o.has("play 0x27 0 0x0"));
        w.v920 = -1.0;
        o.r00 = true;
        exec_turn_round(&mut w, &mut o);
        assert_eq!(w.step, 4);
        o.finished = true;
        exec_turn_round(&mut w, &mut o);
        assert!(o.has("34c"));
    }

    #[test]
    fn recoil_and_result() {
        let mut o = Rec { r00: true, raiden: true, flags: vec![0x38], ..Default::default() };
        let mut w = Work { pos: [0.0, 0.0, -70.0, 1.0], rot: [0.0, 1.0, 0.0, 0.0], ..Default::default() };
        exec_thrown_recoil(&mut w, &mut o);
        assert!(o.has("react 42 0"));
        assert_eq!(w.rot[1], std::f32::consts::PI);
        w.step = 0;
        w.pos[2] = -10.0;
        exec_thrown_recoil(&mut w, &mut o);
        assert_eq!(w.rot[1], 0.0);
        o.finished = true;
        w.v1370 = 1;
        exec_thrown_recoil(&mut w, &mut o);
        assert!(o.has("req 0x10008"));
        let mut w = Work { v12cc: 9, v14d4: 1.0, ..Default::default() };
        attack_result_r00(&mut w, &mut o, 4);
        assert_eq!((w.v10d8, w.v1230), (9, 1));
        assert!(o.has("req 0x40013"));
        assert_eq!(hit_route(-1), HitRoute::Partless);
    }
}
