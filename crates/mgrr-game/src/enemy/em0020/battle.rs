//! Sam (`Em0020`): battle-stage helpers (0x00431610..0x00439C10): entering a
//! stage, the dodge picker, the pace and range thinks. Engine calls are
//! returned as data; random draws come in through closures.
#![allow(dead_code, clippy::too_many_arguments)]

const RAD_TO_DEG: f32 = 57.29578;

/// One engine call a think asks for, in call order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// `FUN_00420B80(id)`.
    Request(u32),
    /// `FUN_0042D970(id)`.
    Choose(u32),
    /// `FUN_0041BE30(id)`.
    Dodge(u32),
    /// `FUN_004334E0()`.
    Pick,
}

/// The `+0x1104` side switch: 0 and 2 go one way, 1 and 3 the other.
fn side_dodge(v1104: i32) -> Option<u32> {
    match v1104 {
        0 | 2 => Some(0x80001),
        1 | 3 => Some(0x80002),
        _ => None,
    }
}

/// Input of [`enter_431610`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Enter431610In {
    pub raiden: bool,
    pub v1384: i32,
    pub v870: f32,
    pub v12c0: f32,
    pub v12bc: f32,
    pub v12b8: f32,
}

/// Result of [`enter_431610`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Enter431610Out {
    /// Request `0x200003`, then Raiden's virtual call `+0x150(0x20, +0x4F0)`.
    pub request_and_call: bool,
    /// Writes `+0x14B0 = 0` (2 bytes) and `+0x1384 = 1`.
    pub clear_14b0_set_1384: bool,
    pub new_12b8: Option<f32>,
    /// Writes `+0x1370 = p2`.
    pub set_1370: bool,
}

/// Original: 0x00431610. Entering stage 1 (`p2 == 1`) once.
/// Gap: the original's second `+0x12B8` path stores a value left over from
/// the first path; the port follows the condition as read.
pub fn enter_431610(p2: i32, i: &Enter431610In) -> Enter431610Out {
    let mut o = Enter431610Out::default();
    if !i.raiden {
        return o;
    }
    if p2 == 1 {
        if i.v1384 != 0 {
            return o;
        }
        o.request_and_call = true;
        o.clear_14b0_set_1384 = true;
        let t = i.v870 - i.v12c0;
        let u = i.v870 - i.v12bc;
        if t < i.v12b8 {
            o.new_12b8 = Some(t);
        } else if i.v12b8 < u {
            o.new_12b8 = Some(u);
        }
    }
    o.set_1370 = true;
    o
}

/// Field values the reset stores.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reset431700 {
    pub v1074: f32,
    pub v10e4: f32,
    pub v1380: f32,
    pub vdc4: f32,
    pub v13a0: f32,
    /// Next request after the stores.
    pub request: u32,
    /// `FUN_009C4B00(3)` when `DAT_018B9174 == 0x610`.
    pub call_9c4b00: bool,
}

/// Original: 0x00431700 (partial). Zeroes the fields `+0x1070`, `+0x1078`,
/// `+0x1080`, `+0x10E8`, `+0x10EC`, `+0x137C`, `+0x1374`, `+0x1384`,
/// `+0x1388`, `+0x138C`, `+0x1390`, `+0x1394`, `+0xDC0`, `+0x11E0..+0x11E8`,
/// `+0x13A8`, `+0x13A4`, `+0xF98`, `+0x1398`, `+0x139C` and `+0x14B8`; the
/// parent reads (`+0x12CC`, `+0x10D8..+0x10E0`) stay with the caller.
/// Gap: `+0x107C` and `+0x11EC` get an uninitialised local.
pub fn reset_431700(stage: u32) -> Reset431700 {
    Reset431700 {
        v1074: 9.5,
        v10e4: -1.0,
        v1380: 1.0,
        vdc4: 1200.0,
        v13a0: 2.0,
        request: 0x10006,
        call_9c4b00: stage == 0x610,
    }
}

/// Input of [`can_enter_431850`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Enter431850In {
    pub v618: u32,
    pub flag4: bool,
    pub flag10: bool,
    pub flag9: bool,
    /// `FUN_0041D920(motion) != 0`.
    pub d920: bool,
    /// `FUN_00A8EF10() != 0`.
    pub ef10: bool,
    pub v12c8: bool,
}

/// Original: 0x00431850. Whether stage `p2` may start now; the `0x80000`
/// stage with `+0x12C8` set calls `FUN_00426A00` instead (`call_6a00`).
pub fn can_enter_431850(p2: u32, i: &Enter431850In) -> (bool, bool) {
    if p2 == 0x70000 || p2 == 0x200000 {
        return (false, false);
    }
    if i.v618 == 0x40008 && i.flag4 {
        return (false, false);
    }
    if i.d920 || i.flag10 || i.ef10 || i.flag9 {
        return (false, false);
    }
    if p2 != 0x20000 && p2 != 0x10000 && !i.flag4 {
        return (false, false);
    }
    if p2 != 0x80000 || !i.v12c8 {
        return (true, false);
    }
    (false, true)
}

/// Input of [`pick_dodge_431910`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pick431910In {
    pub can_dodge: bool,
    pub v10cc: i32,
    pub bit10: bool,
    /// Wrapped yaw difference to Raiden, radians.
    pub yaw_diff: f32,
    pub v1084: u32,
    pub motion: u32,
    pub v1104: i32,
}

/// Original: 0x00431910. Draws `rand(0, 2)`; the dodge needs it below `+0x10CC`.
/// Always ends by clearing `+0x10B4`, `+0x920` and `+0x924` unless it
/// returned early.
pub fn pick_dodge_431910(i: &Pick431910In, mut rand: impl FnMut(i32, i32) -> i32) -> Option<Act> {
    if !i.can_dodge || i.v10cc <= rand(0, 2) {
        return None;
    }
    if i.bit10 && (i.yaw_diff * RAD_TO_DEG).abs() > 60.0 {
        return Some(Act::Request(0x10000));
    }
    let target = if i.v1084 == 0x40000 {
        Some(0x80000)
    } else if i.v1084 == 0x4000d {
        Some(0x80008)
    } else if i.motion == 0x80006 {
        None
    } else {
        side_dodge(i.v1104).filter(|t| *t != i.motion)
    };
    target.map(Act::Dodge)
}

/// Original: 0x00431A50.
pub fn react_431a50(p1: i32, p2: i32) -> Option<u32> {
    if p2 != 0 && p1 == 0x22 {
        Some(0x200008)
    } else {
        None
    }
}

/// Input of [`think_432330`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Think432330In {
    pub v1234: bool,
    pub raiden: bool,
    /// The grab check on Raiden (`DAT_01BE9DB8` test and virtual `+0x354`).
    pub grab_ready: bool,
    pub v1084: u32,
    pub v10a4: f32,
    pub v1414: f32,
    pub v1200: bool,
    pub bit10: bool,
    pub can_dodge: bool,
    /// `FUN_004180D0() != 0`.
    pub d180d0: bool,
    pub v1220: bool,
    pub v1108: i32,
    pub v1370: i32,
    pub motion: u32,
}

/// Result of [`think_432330`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Think432330Out {
    pub request: Option<u32>,
    pub set_1234: bool,
    /// Runs [`pick_dodge_431910`].
    pub run_431910: bool,
}

/// Original: 0x00432330.
pub fn think_432330(p2: u32, i: &Think432330In) -> Think432330Out {
    let mut o = Think432330Out::default();
    if p2 == 0x20000 && !i.v1234 && i.raiden && i.grab_ready {
        o.request = Some(0x10006);
        o.set_1234 = true;
        return o;
    }
    let class = i.v1084 & 0xffff0000;
    let calm = i.v10a4 <= i.v1414 || class == 0x30000 || i.v1200;
    if !calm && !i.bit10 {
        if i.can_dodge && i.d180d0 {
            o.request = Some(0x30020);
        }
        return o;
    }
    if i.bit10 && (p2 == 0x80000 || class == 0x80000) {
        if !i.v1220 {
            o.request = Some(0x10000);
        }
        return o;
    }
    if (i.v1108 == 0 || (i.v1370 != 0 && i.v1108 != 2)) && (i.motion & 0xffff0000) != 0x80000 {
        o.run_431910 = true;
    }
    o
}

/// Input of [`think_434d20`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Think434d20In {
    pub flag4: bool,
    pub step: i32,
    pub v12c8: bool,
    pub bit10: bool,
    pub range: bool,
    pub v1200: bool,
    pub v108c: i32,
    pub motion: u32,
    pub v1108: i32,
    pub can_dodge: bool,
    /// Distance from Sam to Raiden.
    pub dist: f32,
}

/// Original: 0x00434D20. Draws `rand(0, 6)` first, then possibly `rand(0, 2)`.
pub fn think_434d20(i: &Think434d20In, mut rand: impl FnMut(i32, i32) -> i32) -> Vec<Act> {
    let mut out = Vec::new();
    if !i.flag4 || i.step == 0 || i.v12c8 || i.bit10 {
        return out;
    }
    let roll = rand(0, 6);
    if i.range && !i.v1200 {
        if i.v108c < rand(0, 2) {
            out.push(Act::Choose(0x80003));
        } else if (i.motion & 0xffff0000) == 0x80000 && i.v1108 == 0 {
            if roll == 0 {
                out.push(Act::Pick);
            }
            out.push(Act::Request(0x20005));
        }
    }
    if (i.motion & 0xffff0000) != 0x80000 || i.v1108 != 0 {
        return out;
    }
    if i.can_dodge {
        match roll {
            0 | 1 if i.dist < 2.0 => {
                out.push(Act::Choose(0x30013));
                return out;
            }
            2 | 3 if i.dist < 2.0 => {
                out.push(Act::Choose(0x30012));
                return out;
            }
            0..=5 => {}
            _ => {
                out.push(Act::Request(0x30007));
                return out;
            }
        }
    }
    out.push(Act::Pick);
    out
}

/// Original: 0x00435C70 result: whether the stage tail runs (`FUN_004320F0`,
/// then `FUN_008F3CB0` when `+0x7B0` is set, then `FUN_00AC8050`).
pub fn tail_435c70(v1068: i32, v7b0: bool) -> Option<bool> {
    if v1068 == 1 {
        None
    } else {
        Some(v7b0)
    }
}

/// Input of [`think_4363c0`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Think4363c0In {
    pub step: i32,
    pub flag4: bool,
    pub range: bool,
    pub bit10: bool,
    /// `FUN_00422950() != 0`.
    pub busy: bool,
    pub v137c: f32,
    /// `+0xA9C`, radians.
    pub v9c: f32,
    pub v1104: i32,
    pub v1108: i32,
    pub v920: f32,
    /// Raiden's virtual `+0x1D8` result.
    pub raiden_1d8: bool,
    pub can_dodge: bool,
    pub v1084: u32,
    /// Low byte of `DAT_01B7B914`.
    pub buttons: u8,
}

/// Original: 0x004363C0.
pub fn think_4363c0(i: &Think4363c0In, mut rand: impl FnMut(i32, i32) -> i32) -> Vec<Act> {
    let mut out = Vec::new();
    if i.step == 0 || !i.flag4 {
        return out;
    }
    if i.range && i.bit10 {
        out.push(Act::Request(0x10000));
    }
    if i.busy {
        return out;
    }
    let limit = if i.range { 40.0 } else { 90.0 };
    if !i.range && i.v137c > 0.0 {
        match rand(0, 1) {
            0 => out.push(Act::Request(0x20003)),
            1 => out.push(Act::Request(0x20004)),
            _ => {}
        }
        return out;
    }
    let deg = i.v9c * RAD_TO_DEG;
    if limit <= deg || deg <= -limit {
        let id = if i.range { Some(0x20001) } else { match i.v1104 {
            0 | 2 => Some(0x20003),
            1 | 3 => Some(0x20004),
            _ => None,
        } };
        if let Some(id) = id {
            out.push(Act::Request(id));
        }
    }
    if deg < limit && -limit < deg && i.v920 <= 0.0 {
        if i.raiden_1d8 {
            out.push(Act::Request(0x3001a));
        }
        match i.v1108 {
            0 => out.push(Act::Pick),
            1 => {
                if rand(0, 5) < 4 {
                    out.push(Act::Pick);
                } else if !i.range {
                    out.push(Act::Request(0x20001));
                }
            }
            2 => {
                if rand(0, 3) > 2 {
                    if !i.range {
                        out.push(Act::Request(0x20001));
                    }
                } else {
                    out.push(Act::Pick);
                }
            }
            _ => {}
        }
    }
    if i.v1108 == 0 && i.can_dodge {
        if i.v1084 == 0x80002 || i.v1084 == 0x80001 {
            if i.buttons & 0xc0 == 0 {
                out.push(Act::Choose(0x80003));
            } else if i.v1084 == 0x80002 {
                out.push(Act::Dodge(0x80001));
            } else {
                out.push(Act::Dodge(0x80002));
            }
            return out;
        }
        let target = if i.v1084 == 0x40000 { Some(0x80000) } else { side_dodge(i.v1104) };
        if let Some(t) = target {
            out.push(Act::Dodge(t));
        }
    }
    out
}

/// Input of the keep-distance thinks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Think4375a0In {
    pub busy: bool,
    pub range: bool,
    pub v9c: f32,
    pub step: i32,
    pub v10cc: i32,
    pub v1108: i32,
    pub can_dodge: bool,
    pub finished: bool,
    pub v1084: u32,
    pub v1104: i32,
}

/// Result of the keep-distance thinks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Think4375a0Out {
    /// Writes `+0x61C = 4`.
    pub set_step4: bool,
    pub act: Option<Act>,
}

/// Original: 0x004375A0 (`choose == false`) and 0x004376B0 (`choose == true`,
/// which asks the chooser `FUN_0042D970` for `0x80000` instead of dodging).
/// Draws with `FUN_00DDE2D0(0, 2)`.
pub fn think_keep_distance(
    choose: bool,
    i: &Think4375a0In,
    mut rand: impl FnMut(i32, i32) -> i32,
) -> Think4375a0Out {
    let mut o = Think4375a0Out::default();
    if i.busy {
        return o;
    }
    let limit = if i.range { 20.0 } else { 90.0 };
    let deg = i.v9c * RAD_TO_DEG;
    if deg < limit && -limit < deg && i.step == 3 {
        o.set_step4 = true;
    }
    if rand(0, 2) < i.v10cc && i.v1108 == 0 {
        if !i.can_dodge {
            if i.finished {
                o.act = Some(Act::Pick);
            }
        } else if i.v1084 == 0x40000 {
            o.act = Some(if choose { Act::Choose(0x80000) } else { Act::Dodge(0x80000) });
        } else {
            o.act = side_dodge(i.v1104).map(Act::Dodge);
        }
    }
    o
}

/// Original: 0x00437860. Picks while the step runs, the motion flag 4 is set
/// and `+0xDC0` is 1 or 2.
pub fn think_437860(step: i32, flag4: bool, vdc0: i32) -> bool {
    step != 0 && flag4 && (vdc0 == 1 || vdc0 == 2)
}

/// Input of [`update_439c10`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Update439c10In {
    pub v1068: i32,
    pub range: bool,
    pub raiden: bool,
    pub grab_ready: bool,
    /// `FUN_00B7C970() < 0`.
    pub b7c970_neg: bool,
    pub motion: u32,
    pub v618: u32,
    pub v1064: u32,
}

/// Result of [`update_439c10`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Update439c10Out {
    /// `+0x6B8 = 0` and `+0x10C4 = 0` are always written, then `FUN_00ACED80`.
    /// With `+0x1068 == 1` only the trio 0x438A80, 0x439190, 0x4312B0 runs.
    pub short_path: bool,
    /// `FUN_004377C0` (in range) or `FUN_00435DC0`.
    pub call_4377c0: bool,
    /// Releases the grab: Raiden's virtual `+0x388(0)` then request `0x10000`.
    pub release_grab: bool,
    /// `FUN_00417250`, `FUN_0041F750` follow the trio.
    pub tail: bool,
    /// `FUN_00421570`, `FUN_00420370` run.
    pub post: bool,
    /// `FUN_00417370` when `+0x1064` has bit `0x2000000`; otherwise the
    /// fields `+0x13C0..+0x13D0` are zeroed.
    pub call_417370: bool,
    pub clear_13c0: bool,
}

/// Original: 0x00439C10.
pub fn update_439c10(i: &Update439c10In) -> Update439c10Out {
    let mut o = Update439c10Out::default();
    if i.v1068 == 1 {
        o.short_path = true;
        return o;
    }
    o.call_4377c0 = i.range;
    o.release_grab = i.raiden && i.grab_ready && i.b7c970_neg && (i.motion & 0xffff0000) == 0x70000;
    o.tail = true;
    if i.v618 != 0x60000 && i.v618 != 0x200008 {
        o.post = true;
        if i.v1064 & 0x2000000 != 0 {
            o.call_417370 = true;
        } else {
            o.clear_13c0 = true;
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_once() {
        let i = Enter431610In { raiden: true, v870: 10.0, v12c0: 4.0, v12bc: 1.0, v12b8: 20.0, ..Default::default() };
        let o = enter_431610(1, &i);
        assert!(o.request_and_call && o.set_1370);
        assert_eq!(o.new_12b8, Some(6.0));
        let done = Enter431610In { v1384: 1, ..i };
        assert!(!enter_431610(1, &done).set_1370);
        assert!(!enter_431610(1, &Enter431610In { raiden: false, ..i }).set_1370);
    }

    #[test]
    fn gate_431850() {
        let i = Enter431850In { flag4: true, ..Default::default() };
        assert_eq!(can_enter_431850(0x20000, &i), (true, false));
        assert_eq!(can_enter_431850(0x70000, &i), (false, false));
        assert_eq!(can_enter_431850(0x30000, &Enter431850In::default()), (false, false));
        let w = Enter431850In { v12c8: true, ..i };
        assert_eq!(can_enter_431850(0x80000, &w), (false, true));
    }

    #[test]
    fn picker_431910() {
        let i = Pick431910In { can_dodge: true, v10cc: 3, v1104: 1, ..Default::default() };
        assert_eq!(pick_dodge_431910(&i, |_, _| 1), Some(Act::Dodge(0x80002)));
        assert_eq!(pick_dodge_431910(&i, |_, _| 3), None);
        let same = Pick431910In { motion: 0x80002, ..i };
        assert_eq!(pick_dodge_431910(&same, |_, _| 0), None);
        let turn = Pick431910In { bit10: true, yaw_diff: 1.5, ..i };
        assert_eq!(pick_dodge_431910(&turn, |_, _| 0), Some(Act::Request(0x10000)));
        assert_eq!(react_431a50(0x22, 1), Some(0x200008));
        assert_eq!(react_431a50(0x21, 1), None);
    }

    #[test]
    fn think_432330_paths() {
        let i = Think432330In { raiden: true, grab_ready: true, ..Default::default() };
        let o = think_432330(0x20000, &i);
        assert_eq!(o.request, Some(0x10006));
        assert!(o.set_1234);
        let calm = Think432330In { v10a4: 1.0, v1414: 2.0, ..Default::default() };
        assert!(think_432330(0, &calm).run_431910);
        let hot = Think432330In { v10a4: 3.0, v1414: 2.0, can_dodge: true, d180d0: true, ..Default::default() };
        assert_eq!(think_432330(0, &hot).request, Some(0x30020));
    }

    #[test]
    fn think_434d20_paths() {
        let i = Think434d20In { flag4: true, step: 1, motion: 0x80000, can_dodge: true, dist: 1.0, ..Default::default() };
        assert_eq!(think_434d20(&i, |_, _| 2), vec![Act::Choose(0x30012)]);
        assert_eq!(think_434d20(&i, |_, _| 6), vec![Act::Request(0x30007)]);
        let far = Think434d20In { dist: 5.0, ..i };
        assert_eq!(think_434d20(&far, |_, _| 0), vec![Act::Pick]);
        assert!(think_434d20(&Think434d20In { bit10: true, ..i }, |_, _| 0).is_empty());
    }

    #[test]
    fn think_4363c0_paths() {
        let i = Think4363c0In { step: 1, flag4: true, range: true, ..Default::default() };
        assert_eq!(think_4363c0(&Think4363c0In { bit10: true, busy: true, ..i }, |_, _| 0), vec![Act::Request(0x10000)]);
        let far = Think4363c0In { range: false, v137c: 1.0, ..i };
        assert_eq!(think_4363c0(&far, |_, _| 1), vec![Act::Request(0x20004)]);
        let side = Think4363c0In { v9c: 1.5, ..i };
        assert_eq!(think_4363c0(&side, |_, _| 0)[0], Act::Request(0x20001));
        let ahead = Think4363c0In { v1108: 0, ..i };
        assert_eq!(think_4363c0(&ahead, |_, _| 0), vec![Act::Pick]);
    }

    #[test]
    fn keep_distance() {
        let i = Think4375a0In { v10cc: 3, can_dodge: true, v1084: 0x40000, step: 3, ..Default::default() };
        let o = think_keep_distance(false, &i, |_, _| 0);
        assert!(o.set_step4);
        assert_eq!(o.act, Some(Act::Dodge(0x80000)));
        assert_eq!(think_keep_distance(true, &i, |_, _| 0).act, Some(Act::Choose(0x80000)));
        assert_eq!(think_keep_distance(true, &i, |_, _| 5).act, None);
        assert!(think_437860(1, true, 2));
        assert!(!think_437860(1, true, 3));
    }

    #[test]
    fn tails() {
        assert_eq!(tail_435c70(1, true), None);
        assert_eq!(tail_435c70(0, true), Some(true));
        let o = update_439c10(&Update439c10In { v618: 0x60000, ..Default::default() });
        assert!(o.tail && !o.post);
        let o = update_439c10(&Update439c10In { v1064: 0x2000000, ..Default::default() });
        assert!(o.post && o.call_417370 && !o.clear_13c0);
        assert!(update_439c10(&Update439c10In { v1068: 1, ..Default::default() }).short_path);
        assert_eq!(reset_431700(0x610).request, 0x10006);
    }
}
