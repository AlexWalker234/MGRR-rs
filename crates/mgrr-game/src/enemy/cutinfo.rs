//! A body's cut regions (`CutInfo.bxm`) and how the soldier judges a cut
//! piece by them (`docs/combat.md` "Cutting enemies").
//!
//! **The file** (reader `0x00A105C0`; boxes `0x00A10300`, clusters
//! `0x00A10470`): a `BoxList` of boxes `Index`, `BoxMax*` / `BoxMin*` in the
//! bind-pose model space (0x30-byte records, the index at `+0x20`), and a
//! `ClsInfoList` of clusters, each listing for some box *slots* (the box's
//! position in the list) how many of the cluster's vertices lie in it
//! (`VertexNum Index Num`). `em0142`: boxes 0 chest, 1 head, 2–4 right arm
//! (upper, fore, hand), 5–7 left arm, 8–10 right leg (thigh, shin, foot),
//! 11–13 left leg, 14 the whole body, 16.. belts and armour.
//!
//! **Box states** (`0x00A10040` by box index; per piece `0x00976700`): 0 the
//! box is whole in the piece, 1 a cut crossed it (now or before, inherited
//! from the parent piece), 2 not in the piece (no cluster of the piece
//! touches it; also every index the file does not list). `0x00A91D70` turns
//! them into three 64-bit sets read by `0x0043F830` "damaged" (listed and
//! state 1 or 2) and `0x0043F860` "gone" (listed and state 2).
//!
//! **Judging a piece** `Em0010_cutEvaluate` (`0x00B392C0`, vtable `+0x33C`):
//! the piece's class (debris `0x42000`, armour debris `0x42004` or the
//! enemy's own id = a body piece) and the cut kind for the reaction
//! (`0x00B4C530`, `CutReaction`). The pieces of one cut (`0x00ACF1D0`): every
//! piece is judged; the body piece with the most present boxes (any of the
//! 64 indices; the last of equals) goes on as the enemy, the other body
//! pieces become dead parts, the rest debris. No body piece: the enemy
//! dies whole (`0x00B39E70` → vtable `+0x344`).
//!
//! DEVIATION / *inferred*: the cluster → vertex mapping is not ported (the
//! clusters count vertices, they do not say which); a vertex belongs to the
//! boxes its bind-pose position lies in, a box is crossed when the plane
//! parts its vertices, present in a half when that half keeps one of them.

use bevy::prelude::*;
use mgrr_formats::bxm::Bxm;

/// One region box (`BoxList/Box`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutBox {
    pub index: u32,
    pub min: Vec3,
    pub max: Vec3,
}

/// A body's `CutInfo.bxm`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CutInfo {
    pub boxes: Vec<CutBox>,
}

impl CutInfo {
    pub fn parse(data: &[u8]) -> anyhow::Result<CutInfo> {
        let bxm = Bxm::parse(data)?;
        let mut boxes = Vec::new();
        if let Some(list) = bxm.root.find("BoxList") {
            for b in list.children_named("Box") {
                let f = |n: &str| b.attr(n).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
                let Some(index) = b.attr("Index").and_then(|v| v.parse::<u32>().ok()) else { continue };
                if index >= 64 {
                    continue;
                }
                boxes.push(CutBox { index, min: Vec3::new(f("BoxMinX"), f("BoxMinY"), f("BoxMinZ")), max: Vec3::new(f("BoxMaxX"), f("BoxMaxY"), f("BoxMaxZ")) });
            }
        }
        Ok(CutInfo { boxes })
    }

    /// The boxes (bit = box index) a bind-pose point lies in.
    pub fn mask_of(&self, p: Vec3) -> u64 {
        self.boxes.iter().filter(|b| p.cmpge(b.min).all() && p.cmple(b.max).all()).fold(0, |m, b| m | (1u64 << b.index))
    }

    /// The listed indices.
    pub fn listed(&self) -> u64 {
        self.boxes.iter().fold(0, |m, b| m | (1u64 << b.index))
    }
}

/// Box states of a body or piece, by box index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoxStates {
    pub state: [u8; 64],
    /// The indices the file lists (`0x00A10000`).
    pub listed: u64,
}

impl BoxStates {
    /// A whole body: every listed box whole (`0x00A10470` sets 0 for the
    /// boxes the clusters name; all of `em0142`'s are named), the rest 2.
    pub fn whole(info: &CutInfo) -> BoxStates {
        let listed = info.listed();
        let mut state = [2u8; 64];
        for (i, s) in state.iter_mut().enumerate() {
            if listed & (1 << i) != 0 {
                *s = 0;
            }
        }
        BoxStates { state, listed }
    }

    fn is_listed(&self, i: u32) -> bool {
        i < 64 && self.listed & (1 << i) != 0
    }

    /// `0x0043F830`: listed and crossed or gone.
    pub fn damaged(&self, i: u32) -> bool {
        self.is_listed(i) && self.state[i as usize] != 0
    }

    /// `0x0043F860`: listed and not in the piece.
    pub fn gone(&self, i: u32) -> bool {
        self.is_listed(i) && self.state[i as usize] == 2
    }

    /// Listed and in the piece.
    pub fn present(&self, i: u32) -> bool {
        self.is_listed(i) && self.state[i as usize] != 2
    }

    /// Present boxes among `0..n`.
    pub fn present_count(&self, n: u32) -> i32 {
        (0..n).filter(|&i| self.present(i)).count() as i32
    }

    /// The states of the two halves of a cut through a body in `self`:
    /// `masks[v]` the boxes vertex `v` belongs to, `above[v]` its side.
    pub fn split(&self, masks: &[u64], above: &[bool]) -> [BoxStates; 2] {
        let mut count = [[0u32; 64]; 2];
        for (m, &a) in masks.iter().zip(above) {
            let h = usize::from(!a);
            let mut bits = *m;
            while bits != 0 {
                let i = bits.trailing_zeros() as usize;
                count[h][i] += 1;
                bits &= bits - 1;
            }
        }
        let mut out = [*self, *self];
        #[allow(clippy::needless_range_loop)]
        for i in 0..64 {
            if !self.is_listed(i as u32) || self.state[i] == 2 {
                continue;
            }
            // No vertex of the body in the box: unknown here, kept.
            if count[0][i] + count[1][i] == 0 {
                continue;
            }
            let crossed = count[0][i] > 0 && count[1][i] > 0;
            for h in 0..2 {
                out[h].state[i] = if count[h][i] == 0 {
                    2
                } else if crossed {
                    1
                } else {
                    self.state[i]
                };
            }
        }
        out
    }
}

/// What a piece is (`ctx+0x18`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceClass {
    /// `0x42000`: plain debris.
    Debris,
    /// `0x42004`: a piece of armour (kind 0..4: which, damage = parameter
    /// `0x7A` of the record the kind picks).
    Armour,
    /// The enemy's own id (`+0x4B4`): a body piece.
    Body,
}

/// The judgement of one piece (`+0xDC8`: kind, `+0xDCC`: the kind under a
/// Zandatsu kind `0x10`, `+0xDD0`: the side).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PieceEval {
    pub class: PieceClass,
    pub kind: u32,
    pub sub: u32,
    /// `+0x4F3` copied for the kinds that use it.
    pub side: i32,
}

/// The soldier's state the judgement reads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EvalContext {
    /// `+0x19B8`: never cut into body pieces.
    pub no_body: bool,
    /// `+0xDD4` flags (`0x4000000` no body pieces; `0x200000` armour).
    pub dd4: u32,
    /// `+0xDD8` bit `0x200000`: kinds `0x1C` / `0x1D`.
    pub dd8: u32,
    /// `+0x4E4`: dying.
    pub dying: bool,
    /// Open to the Zandatsu (vtable `+0x1D8`).
    pub datsu: bool,
    /// The action group is `0x12xxxx` (`+0x618`): no Zandatsu kind.
    pub group_12: bool,
    /// `0x00B353C0` = `0x4D` (bodies `0x20010`, `0x20140`, `0x20142`,
    /// `0x20144`, `0x20160` or `+0xDDC` bit `0x40000`).
    pub kind_4d: bool,
    /// The motion's `FlagsTrack` bits 5 / 6 (`0x00A8C760`, `+0x790`).
    pub flag5: bool,
    pub flag6: bool,
    /// `+0xDD4`.. `param_2[0x33]` (`+0xE94`): *inferred* 0 (its writer was
    /// not traced).
    pub e94: i32,
    /// `+0x4F3`.
    pub side: i32,
}

/// `0x00B392C0` for one piece.
pub fn evaluate(s: &BoxStates, c: &EvalContext) -> PieceEval {
    let d = |i| s.damaged(i);
    let g = |i| s.gone(i);
    let debris = PieceEval { class: PieceClass::Debris, kind: 0, sub: 0, side: 0 };
    let armour = |kind| PieceEval { class: PieceClass::Armour, kind, sub: 0, side: 0 };
    if c.no_body || c.dd4 & 0x400_0000 != 0 {
        return debris;
    }
    // Core boxes 0..12 present.
    let core = s.present_count(13);
    if core == 1 || (c.e94 > 3 && core < 4) {
        return debris;
    }
    // Armour pieces.
    if c.dd4 & 0x20_0000 != 0 && g(0x2A) && g(0x2B) && !d(0x29) {
        return armour(1);
    }
    if !d(0x1E) && d(0x28) {
        return armour(0);
    }
    if g(0x27) {
        if !d(0x20) {
            return armour(2);
        }
        if !d(0x29) || !d(0x22) {
            return armour(1);
        }
        if !d(0x24) {
            return armour(4);
        }
        if !d(0x26) {
            return armour(3);
        }
    }
    let body = |kind: u32, sub: u32, side: i32| PieceEval { class: PieceClass::Body, kind, sub, side };
    // The Zandatsu kind over the body kinds (`LAB_00b39d68` / `_dd5` / `_e26`).
    let datsu = |mut e: PieceEval| {
        if c.datsu && !c.group_12 {
            e.sub = e.kind;
            e.kind = 0x10;
        }
        e
    };
    let any = |ids: &[u32]| ids.iter().any(|&i| d(i));
    // Only the whole-body box (14) or the back (19) crossed: a light hit.
    if (d(0xE) || d(0x13)) && !any(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13]) {
        let e = datsu(body(0x1E, 1, 0));
        return if c.dd8 & 0x20_0000 != 0 { PieceEval { kind: 0x1C, ..e } } else { e };
    }
    let enter = (!d(10) && !d(13)) || any(&[0, 1, 2, 4, 5, 6, 7, 8, 9, 11, 12]);
    if !enter {
        // Only feet: 0x11 right foot, 0x12 left foot (both: 0).
        let mut kind = 0;
        if !d(0xD) {
            kind = 0x11;
        }
        if !d(0xA) {
            kind = 0x12;
        }
        let e = datsu(body(kind, 0, 0));
        return if c.dd8 & 0x20_0000 != 0 { PieceEval { kind: 0x1C, ..e } } else { e };
    }
    if d(0x10) && !any(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13]) {
        // Only the belt (16).
        let e = datsu(body(0x1B, 0, 0));
        return if c.dd8 & 0x20_0000 != 0 { PieceEval { kind: 0x1C, ..e } } else { e };
    }
    if g(0) {
        return debris;
    }
    // Tail of the death kinds (`LAB_00b39d68`).
    let tail_death = |e: PieceEval| {
        let mut e = datsu(e);
        if c.dd8 & 0x20_0000 != 0 {
            e.kind = 0x1D;
        }
        e
    };
    let flags = |k: u32, k5: u32, k6: u32| {
        let mut k = k;
        if c.flag5 {
            k = k5;
        }
        if c.flag6 {
            k = k6;
        }
        k
    };
    // Through the waist (20 and 21 crossed, both kept).
    if d(0x14) && !g(0x14) && d(0x15) && !g(0x15) {
        if !g(2) && !g(9) && !g(10) {
            return tail_death(body(flags(0x14, 0x18, 0x1A), 0, c.side));
        }
        if !g(5) && !g(0xC) && !g(0xD) {
            return tail_death(body(flags(0x13, 0x17, 0x19), 0, c.side));
        }
        if !d(0x11) {
            return tail_death(body(0x15, 0, 0));
        }
        if !d(0x12) {
            return tail_death(body(0x16, 0, 0));
        }
    }
    // Through the chest of the R-00 soldiers' bodies.
    if d(0) && c.kind_4d {
        if !g(8) && !g(2) {
            if c.flag5 {
                return tail_death(body(0x18, 0, 0));
            }
            if c.flag6 {
                return tail_death(body(0x1A, 0, 0));
            }
        }
        if !g(0xB) && !g(5) {
            if c.flag5 {
                return tail_death(body(0x17, 0, 0));
            }
            if c.flag6 {
                return tail_death(body(0x19, 0, 0));
            }
        }
        if (g(8) || g(9) || g(10)) && (g(0xB) || g(0xC) || g(0xD)) {
            if g(1) {
                return debris;
            }
            return tail_death(body(flags(2, 0xB, 0xD), 0, c.side));
        }
        return tail_death(body(flags(1, 10, 0xC), 1, c.side));
    }
    // Limbs (`LAB_00b39ce4`: the limb kinds; `LAB_00b39b2d`: kind 3).
    let alive_head = !d(1) && !c.dying;
    let limb = |k: u32| {
        let mut k = flags(k, 0xE, 0xF);
        if c.dd8 & 0x20_0000 != 0 {
            k = 0x1C;
        }
        datsu(body(k, 0, 0))
    };
    let kind3 = || {
        let mut k = flags(3, 10, 0xC);
        if c.dd8 & 0x20_0000 != 0 {
            k = 0x1D;
        }
        datsu(body(k, 0, 0))
    };
    let kind1 = |sub| {
        let mut k = flags(1, 10, 0xC);
        if c.dd8 & 0x20_0000 != 0 {
            k = 0x1D;
        }
        datsu(body(k, sub, 0))
    };
    if d(8) {
        // Right thigh.
        return if alive_head { limb(5) } else { kind3() };
    }
    if d(9) || d(10) {
        if !alive_head {
            return kind3();
        }
        return if !d(0xB) && !d(0xC) { limb(9) } else { limb(5) };
    }
    if d(0xB) {
        return if alive_head { limb(4) } else { kind3() };
    }
    if d(0xC) || d(0xD) {
        if !alive_head {
            return kind3();
        }
        return if d(8) || d(9) { limb(4) } else { limb(8) };
    }
    if d(2) || d(3) || d(4) {
        // Right arm.
        return if alive_head { limb(7) } else { kind1(0) };
    }
    if d(5) || d(6) || d(7) {
        // Left arm.
        return if alive_head { limb(6) } else { kind1(0) };
    }
    if d(1) {
        // The head.
        let e = body(flags(1, 10, 0xC), 1, c.side);
        return tail_death(e);
    }
    // Nothing of the core crossed.
    let e = datsu(body(0x1E, 1, 0));
    if c.dd8 & 0x20_0000 != 0 {
        PieceEval { kind: 0x1C, ..e }
    } else {
        e
    }
}

/// `0x00ACF1D0`: the piece that goes on as the enemy — the body piece with
/// the most present boxes (the last of equals); `None`: no body piece.
pub fn main_piece(evals: &[PieceEval], states: &[BoxStates]) -> Option<usize> {
    // inferred: the record `+0x20` (filled by the class's vfunc +0x33C /
    // +0x338, not traced) is −1 for every piece, so its override is idle.
    main_piece_with(evals, states, |_| -1)
}

/// [`main_piece`] with the records' `+0x20` words (`priority(k)`). The exe
/// keeps one running value that starts at −1: a body piece whose `+0x20`
/// is below it stores *its index* there (so later pieces compare their
/// `+0x20` with an index), and a stored index wins over the box count.
///
/// Original: 0x00ACF1D0
pub fn main_piece_with(evals: &[PieceEval], states: &[BoxStates], priority: impl Fn(usize) -> i32) -> Option<usize> {
    let mut best: Option<(usize, i32)> = None;
    let mut forced = -1i32;
    for (k, (e, s)) in evals.iter().zip(states).enumerate() {
        if e.class != PieceClass::Body {
            continue;
        }
        let n = s.present_count(64);
        if best.is_none_or(|b| n >= b.1) {
            best = Some((k, n));
        }
        if priority(k) < forced {
            forced = k as i32;
        }
    }
    if forced != -1 {
        return Some(forced as usize);
    }
    best.map(|b| b.0)
}

/// One piece's output words of `0x00ACF1D0` (12 bytes per piece).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PieceOut {
    /// Word 0: the class the piece goes on as.
    pub class: u32,
    /// Word 1: the enemy's own id (`+0x4B0`) on a non-main body piece with
    /// an owner.
    pub parent_id: Option<u32>,
    /// Word 2: 1 on the main piece with an owner.
    pub main: bool,
}

/// The class word given to a body piece without an owner.
pub const PIECE_CLASS_NO_OWNER: u32 = 0x42000;

/// The pieces' output words. `piece_class[k]`: record `+0x18` (the piece's
/// class; the body's equals the enemy's `+0x4B4`); `owner_class`: the
/// class (`+0x4B4`) of the enemy's owner object (handle → `0x00A81330`
/// → `0x00A7C8A0`, cast to the owner type `DAT_01BE9CA0`, as `0x00AC89D0`),
/// `None` without one. Returns the words and the main piece, which becomes
/// `None` (then `0x009FDDE0` runs) when the main body piece has no owner.
///
/// Original: 0x00ACF1D0 (output loop)
pub fn piece_outputs(piece_class: &[u32], own_class: u32, own_id: u32, main: Option<usize>, owner_class: Option<u32>) -> (Vec<PieceOut>, Option<usize>) {
    let mut main_out = main;
    let out = piece_class
        .iter()
        .enumerate()
        .map(|(k, &c)| {
            if c != own_class {
                return PieceOut { class: c, parent_id: None, main: false };
            }
            match (main == Some(k), owner_class) {
                (true, Some(oc)) => PieceOut { class: oc, parent_id: None, main: true },
                (true, None) => {
                    main_out = None;
                    PieceOut { class: PIECE_CLASS_NO_OWNER, parent_id: None, main: false }
                }
                (false, Some(oc)) => PieceOut { class: oc, parent_id: Some(own_id), main: false },
                (false, None) => PieceOut { class: PIECE_CLASS_NO_OWNER, parent_id: None, main: false },
            }
        })
        .collect();
    (out, main_out)
}

/// What the soldier does for its piece's kind (`0x00B4C530`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CutReaction {
    /// Kinds 1–3, 0xA–0xD, 0x13–0x1A (`0xB0000`, hit points 0; the death
    /// motion by kind in `0x00B3F320`) and 0x1D (`0xB000C`).
    Death,
    /// 0x10: the Zandatsu kind (the spine; `0x00B4C530` does nothing).
    Datsu,
    /// 4, 5, 8, 9: a leg (`0xA001A`, legless mode `+0x1744` = 1; 8 / 9 set
    /// `+0xDD4` bit `0x20000`).
    Leg,
    /// 6 (`0xA001B`, motion 0x379) / 7 (`0xA001C`, mirrored): an arm
    /// (`+0x1744` = 2).
    Arm,
    /// 0xE (legless wait or `0x60007`), 0xF (`0xA001D`, motion 0x4E9).
    Legless,
    /// 0x11 / 0x12: a foot (`0xA001E`, motions 0x4EC / 0x4EB).
    Foot,
    /// 0x1B: the belt (`0xA001F`, motion 0x4EE).
    Belt,
    /// 0x1C (`0xA0020`).
    Special,
    /// 0x1E: the light hit `0xA0000`.
    Light,
    None,
}

pub fn reaction(kind: u32) -> CutReaction {
    match kind {
        1..=3 | 0xA..=0xD | 0x13..=0x1A | 0x1D => CutReaction::Death,
        0x10 => CutReaction::Datsu,
        4 | 5 | 8 | 9 => CutReaction::Leg,
        6 | 7 => CutReaction::Arm,
        0xE | 0xF => CutReaction::Legless,
        0x11 | 0x12 => CutReaction::Foot,
        0x1B => CutReaction::Belt,
        0x1C => CutReaction::Special,
        0x1E => CutReaction::Light,
        _ => CutReaction::None,
    }
}

/// The soldier's limb segments (mesh prefixes) by the boxes they hold, root
/// first: a segment goes with the piece when its box is not whole in the
/// soldier's piece (*inferred*: the exe draws the cut model itself).
pub const SEGMENTS: [(&str, u32); 13] = [
    ("R_arm_", 2),
    ("R_arm_B", 3),
    ("R_arm_B", 4),
    ("L_arm_", 5),
    ("L_arm_B", 6),
    ("L_arm_B", 7),
    ("R_leg_", 8),
    ("R_leg_B", 9),
    ("R_leg_C", 10),
    ("L_leg_", 11),
    ("L_leg_B", 12),
    ("L_leg_C", 13),
    ("head", 1),
];

/// The segments the soldier's piece `s` has lost (the outermost first
/// segment of each limb whose box is not whole).
pub fn lost_segments(s: &BoxStates) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for limb in [&SEGMENTS[0..3], &SEGMENTS[3..6], &SEGMENTS[6..9], &SEGMENTS[9..12], &SEGMENTS[12..13]] {
        if let Some((name, _)) = limb.iter().find(|(_, b)| s.damaged(*b)) {
            out.push(name);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info() -> CutInfo {
        let mut boxes = Vec::new();
        for i in (0..=21).chain(30..=43).chain(50..=53).chain([60]) {
            if i == 15 {
                continue;
            }
            boxes.push(CutBox { index: i, min: Vec3::ZERO, max: Vec3::ONE });
        }
        CutInfo { boxes }
    }

    fn ctx() -> EvalContext {
        EvalContext { kind_4d: true, ..Default::default() }
    }

    fn with(base: &BoxStates, crossed: &[u32], gone: &[u32]) -> BoxStates {
        let mut s = *base;
        for &i in crossed {
            s.state[i as usize] = 1;
        }
        for &i in gone {
            s.state[i as usize] = 2;
        }
        s
    }

    #[test]
    fn whole_body_light_hit() {
        let w = BoxStates::whole(&info());
        let s = with(&w, &[14], &[]);
        assert_eq!(evaluate(&s, &ctx()).kind, 0x1E);
        assert_eq!(evaluate(&s, &ctx()).class, PieceClass::Body);
    }

    #[test]
    fn main_piece_priority_quirk_and_outputs() {
        let body = with(&BoxStates::whole(&info()), &[14, 2], &[3, 4]);
        let e = evaluate(&body, &ctx());
        assert_eq!(e.class, PieceClass::Body);
        let evals = [e, e, e];
        let states = [body, body, body];
        assert_eq!(main_piece_with(&evals, &states, |_| -1), Some(2));
        // Piece 0's −5 < −1 stores index 0; piece 1's 3 is not below 0,
        // piece 2's −1 is: index 2.
        assert_eq!(main_piece_with(&evals, &states, |k| [-5, 3, -1][k]), Some(2));
        assert_eq!(main_piece_with(&evals, &states, |k| [-5, 3, 4][k]), Some(0));
        let (o, m) = piece_outputs(&[0x20010, 0x20010, 7], 0x20010, 9, Some(0), None);
        assert_eq!(m, None);
        assert_eq!(o[0].class, PIECE_CLASS_NO_OWNER);
        assert_eq!(o[2], PieceOut { class: 7, parent_id: None, main: false });
        let (o, m) = piece_outputs(&[0x20010, 0x20010], 0x20010, 9, Some(1), Some(0x20020));
        assert_eq!(m, Some(1));
        assert_eq!(o, vec![PieceOut { class: 0x20020, parent_id: Some(9), main: false }, PieceOut { class: 0x20020, parent_id: None, main: true }]);
    }

    #[test]
    fn arm_cut_off() {
        let w = BoxStates::whole(&info());
        // The soldier keeps a crossed upper arm, loses forearm and hand.
        let body = with(&w, &[14, 2], &[3, 4]);
        let e = evaluate(&body, &ctx());
        assert_eq!((e.class, e.kind), (PieceClass::Body, 7));
        assert_eq!(lost_segments(&body), vec!["R_arm_"]);
        // The arm without the chest: debris.
        let arm: Vec<u32> = (0..13).filter(|i| ![2, 3, 4].contains(i)).collect();
        let a = with(&w, &[14, 2], &arm);
        assert_eq!(evaluate(&a, &ctx()).class, PieceClass::Debris);
        assert_eq!(main_piece(&[evaluate(&body, &ctx()), evaluate(&a, &ctx())], &[body, a]), Some(0));
    }

    #[test]
    fn chest_cut_kills() {
        let w = BoxStates::whole(&info());
        let top = with(&w, &[0, 14], &[8, 9, 10, 11, 12, 13, 20]);
        let e = evaluate(&top, &ctx());
        assert_eq!(reaction(e.kind), CutReaction::Death);
        let datsu = evaluate(&top, &EvalContext { datsu: true, ..ctx() });
        assert_eq!((datsu.kind, datsu.sub), (0x10, e.kind));
    }

    #[test]
    fn one_box_is_debris() {
        let w = BoxStates::whole(&info());
        let gone: Vec<u32> = (0..13).filter(|&i| i != 4).collect();
        assert_eq!(evaluate(&with(&w, &[14], &gone), &ctx()).class, PieceClass::Debris);
    }

    #[test]
    fn split_counts_sides() {
        let w = BoxStates::whole(&info());
        let masks = [1u64 << 3, 1 << 3, 1 << 4];
        let above = [true, false, false];
        let [a, b] = w.split(&masks, &above);
        assert_eq!((a.state[3], b.state[3]), (1, 1));
        assert_eq!((a.state[4], b.state[4]), (2, 0));
        // Boxes without vertices keep their state.
        assert_eq!(a.state[0], 0);
    }
}
