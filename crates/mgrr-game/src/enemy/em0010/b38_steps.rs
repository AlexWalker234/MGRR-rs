//! Step machines of the Em0010 soldier block `0x00B356F0..0x00B3DA70`
//! that issue motions. Engine calls come back as values; offsets are object offsets.
//!
//! The step counter is the int at `+0x61C`. A motion play is the call
//! `0x00AA4080(id, 0, blend, 1.0, flags, -1.0, 1.0)`; `0x00AC80A0(1,1)` is the
//! per-frame motion update and `0x00A94CE0(0)` the "motion finished" test.

use super::b34_request::{motion_b3d300, timer_b37970};

/// `0x00AA4080` motion play.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Play {
    pub id: i32,
    pub blend: f32,
    pub flags: u32,
}

const F_8000000: u32 = 0x0800_0000;
const F_40: u32 = 0x40;
const B_1_12: f32 = 0.083333336;
const B_1_6: f32 = 0.16666667;

fn play(id: i32, blend: f32, flags: u32) -> Play {
    Play { id, blend, flags }
}

/// Result shared by the simple step machines.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StepOut {
    /// new `+0x61C`
    pub step: i32,
    pub plays: Vec<Play>,
    /// `0x00AC80A0(1,1)` was run
    pub update: bool,
    /// requests through `0x00B39F00(id,0,0,0)`
    pub requests: Vec<i32>,
    /// `vt+0x34C` (state end) was called
    pub vt34c: bool,
    /// `b2bca0` calls with the data address of their first argument
    pub b2bca0: Vec<u32>,
}

/// Original: 0x00B356F0 (Em0010 step machine, motion 0x38D) - the steps.
///
/// The wall check that follows on every step is [`wall_ray_b356f0`].
pub fn step_b356f0(step: i32) -> StepOut {
    let mut o = StepOut { step, ..Default::default() };
    if step == 0 {
        o.plays.push(play(0x38D, 0.1, 0));
        o.step = 1;
    } else if step != 1 {
        return o;
    }
    o.update = true;
    o
}

/// Inputs of the wall check at the end of `0x00B356F0`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WallIn {
    /// `0x00C13920()->vt+0x28(0)` is nonzero
    pub c13920: bool,
    /// `+0x19C4`
    pub w19c4: i32,
    /// `DAT_01BEA004 == 0`
    pub g_ea004_zero: bool,
    /// `DAT_01BEA000 == DAT_01BE9FFC`
    pub g_ea000_eq: bool,
    /// `*DAT_01BE9FF4` (the phase id; `0x13007` required)
    pub phase: u32,
    /// own position `+0x40..+0x48`
    pub pos: [f32; 3],
    /// the player's (`0x00A7C8A0`) position `+0x40..+0x48`
    pub player: [f32; 3],
    /// the id `*0x009F8B60()` (the ray mask is `id << 16 | 3`)
    pub ray_id: u32,
}

/// The ray `0x00445D40(from, to, mask, 0, 0x60, 0, "vrWallCheck", 0)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallRay {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub mask: u32,
    pub kind: u32,
}

/// Original: 0x00B356F0 (Em0010 step machine) - the wall check.
///
/// With every gate passed and the player within 7.0 m (inclusive), a ray
/// from 0.5 m above this soldier to 0.5 m above the player. When
/// `0x0090B130` reports no hit ([`wall_clear_b356f0`]) the exe calls
/// `0x00C209F0()->vt+0x14(9)` and zeroes `+0x19C4`.
// DEVIATION: the w lanes of both end points add an uninitialised stack
// float in the exe; only x/y/z are kept.
pub fn wall_ray_b356f0(i: &WallIn) -> Option<WallRay> {
    if !i.c13920 || i.w19c4 == 0 || !i.g_ea004_zero || !i.g_ea000_eq || i.phase != 0x13007 {
        return None;
    }
    let d = [i.player[0] - i.pos[0], i.player[1] - i.pos[1], i.player[2] - i.pos[2]];
    let dist = (d[2] * d[2] + d[1] * d[1] + d[0] * d[0]).sqrt();
    if dist > 7.0 {
        return None;
    }
    Some(WallRay {
        from: [i.pos[0], i.pos[1] + 0.5, i.pos[2]],
        to: [i.player[0], i.player[1] + 0.5, i.player[2]],
        mask: i.ray_id << 16 | 3,
        kind: 0x60,
    })
}

/// `0x00B356F0`'s reaction to the ray: `Some(9)` (the notify id, and
/// `+0x19C4 = 0`) when nothing was hit.
pub fn wall_clear_b356f0(hit: bool) -> Option<i32> {
    if hit { None } else { Some(9) }
}

/// Result of `0x00B36970`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct B36970Out {
    pub out: StepOut,
    /// OR-ed into the byte `+0xDB4` on every call
    pub flag_db4: u8,
    /// `0x00B34FD0(&DAT_0163B604, 1)` was called (step 0)
    pub b34fd0: bool,
    /// `0x00B2E200(+0x18E4)` was called (the end)
    pub b2e200: bool,
    /// the voice line `0x00E5E0C0(name, self, -1, 0)` (the end)
    pub voice: Option<&'static str>,
}

/// Original: 0x00B36970 (Em0010 down and up, action 0xA0015)
///
/// Down `0x1DF`, lying `0x1E0`, up `0x1E1` (`0x564..0x566` for class
/// `0x20170`); the mirror bit `+0x1748 & 1` adds play flag `0x40`. The
/// lying unit falls through to its update on the play frame, and the up
/// unit to its end test.
pub fn step_b36970(step: i32, class: u32, mirror: bool, done: bool) -> B36970Out {
    let mut o = B36970Out { flag_db4: 8, ..Default::default() };
    o.out.step = step;
    let alt = class == 0x20170;
    let m = if mirror { F_40 } else { 0 };
    match step {
        0 | 1 => {
            if step == 0 {
                o.out.plays.push(play(if alt { 0x564 } else { 0x1DF }, 0.033333335, F_8000000 | m));
                o.b34fd0 = true;
                o.out.step = 1;
            }
            if done {
                o.out.step += 1;
            } else {
                o.out.update = true;
            }
        }
        2 | 3 => {
            if step == 2 {
                o.out.plays.push(play(if alt { 0x565 } else { 0x1E0 }, 0.0, m));
                o.out.step = 3;
            }
            o.out.update = true;
            if done {
                o.out.step += 1;
            }
        }
        4 | 5 => {
            if step == 4 {
                o.out.plays.push(play(if alt { 0x566 } else { 0x1E1 }, 0.0, F_8000000 | m));
                o.out.step = 5;
            }
            if done {
                o.b2e200 = true;
                o.out.vt34c = true;
                o.voice = Some("em0010_vo_line_action_awake");
            } else {
                o.out.update = true;
            }
        }
        _ => {}
    }
    o
}

/// Result of `0x00B358D0`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct B358d0Out {
    pub out: StepOut,
    /// step 0: `+0x19C0 = 1`, `0x00AC8E10(0)`, `0x00AC8EB0(1,1)`, `0x00C4D1A0(+0x4F0,1)`
    pub arm: bool,
}

/// Original: 0x00B358D0 (Em0010 step machine, motions 0x393/0x394)
pub fn step_b358d0(step: i32, done: bool) -> B358d0Out {
    let mut o = B358d0Out::default();
    o.out.step = step;
    let mut s = step;
    match s {
        0 | 1 => {
            if s == 0 {
                o.arm = true;
                o.out.plays.push(play(0x393, 0.1, F_8000000));
                s = 1;
            }
            o.out.update = true;
            if done {
                s += 1;
            }
        }
        2 => {
            o.out.plays.push(play(0x394, 0.1, 0));
            s = 3;
            o.out.update = true;
        }
        3 => o.out.update = true,
        _ => {}
    }
    o.out.step = s;
    o
}

/// Writes of `0x00B359E0` besides the step.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct B359e0Out {
    pub out: StepOut,
    /// case 0: `+0x870 = 0`, `+0x4E4 = 1`, `+0xDD4 |= 0x10000000`, `b345b0(+0x1748, -1.0)`, notify 10
    pub init: bool,
    /// case 1 end: `+0x15C0 = 0`
    pub clear_15c0: bool,
    /// case 2: `b346d0(0)` (and `+0x920 = 180.0`)
    pub set_timer: bool,
    /// new value of the timer `+0x920` when it was touched
    pub t920: Option<f32>,
    /// `0x009FDDE0()` called (timer ran out)
    pub finish: bool,
}

/// Original: 0x00B359E0 (Em0010 step machine, motion 0x395 and a 180-frame wait)
pub fn step_b359e0(step: i32, done: bool, t920: f32, t910: f32) -> B359e0Out {
    let mut o = B359e0Out::default();
    o.out.step = step;
    let mut s = step;
    let mut tail = false;
    if s == 0 {
        o.init = true;
        o.out.plays.push(play(0x395, 0.1, F_8000000));
        s = 1;
    }
    if s == 1 {
        o.out.update = true;
        if done {
            s += 1;
            o.clear_15c0 = true;
        }
    } else if s == 2 {
        o.set_timer = true;
        o.t920 = Some(180.0);
        s = 3;
        tail = true;
    } else if s == 3 {
        tail = true;
    }
    if tail {
        let t = o.t920.unwrap_or(t920) - t910;
        o.t920 = Some(t);
        if t < 0.0 {
            o.finish = true;
        }
        o.out.update = true;
    }
    o.out.step = s;
    o
}

/// Result of `0x00B389A0`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct B389a0Out {
    pub out: StepOut,
    /// `+0x19DC`
    pub t19dc: f32,
    /// case 0: `b380e0(0)`, `+0x19D4 = 0`, `0x00EAA6E0(10.0, 0)`
    pub init: bool,
}

/// Original: 0x00B389A0 (Em0010 step machine, motion 0x3BB; sets the +0x19DC timer)
///
/// `p92`/`p93` are `0x00AC85C0(5,0x92/0x93)`; `rng` is `0x00DDE300(0, p93)`.
pub fn step_b389a0(step: i32, p92: f32, rng: f32) -> B389a0Out {
    let mut o = B389a0Out::default();
    o.t19dc = rng * 60.0 + p92 * 60.0;
    o.out.step = step;
    if step == 0 {
        o.out.plays.push(play(0x3BB, 0.0, F_8000000));
        o.init = true;
        o.out.step = 1;
    } else if step != 1 {
        return o;
    }
    o.out.update = true;
    o
}

/// Original: 0x00B38A80 (Em0010 step machine, motion 0x2A1)
///
/// `cast` is the player-object type test; it triggers `b2bca0(&0x01646514)`.
pub fn step_b38a80(step: i32, cast: bool) -> StepOut {
    let mut o = StepOut { step, ..Default::default() };
    if step == 0 {
        o.plays.push(play(0x2A1, B_1_12, 0));
        if cast {
            o.b2bca0.push(0x0164_6514);
        }
        o.step = 1;
    } else if step != 1 {
        return o;
    }
    o.update = true;
    o
}

/// Original: 0x00B38B30 (Em0010 step machine, motion 0x2A2)
///
/// Returns also whether `+0xDD8 &= 0xDFFFFFFF` ran (step 0).
pub fn step_b38b30(step: i32, done: bool, cast: bool) -> (StepOut, bool) {
    let mut o = StepOut { step, ..Default::default() };
    let mut clear = false;
    if step == 0 {
        o.plays.push(play(0x2A2, B_1_12, F_8000000));
        if cast {
            o.b2bca0.push(0x0164_651C);
        }
        clear = true;
        o.step = 1;
    } else if step != 1 {
        return (o, false);
    }
    o.update = true;
    if done {
        o.vt34c = true;
        if cast {
            o.b2bca0.push(0x0163_B604);
        }
    }
    (o, clear)
}

/// The four near-identical `0x00B38C50/D00/DB0/E60` machines.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct B38c50Out {
    pub out: StepOut,
    /// `+0xDB4 |= 2` (always)
    pub flag_db4: u8,
    /// step 0: `0x00A8D280()` and `b34fd0(data, 1)`
    pub start_data: Option<u32>,
    /// `+0xA84 != 0` -> `0x00A8E880(+0xA84 + 0x40)`
    pub follow: bool,
}

/// Original: 0x00B38C50 (Em0010 step machine, motion 0x538)
pub fn step_b38c50(step: i32, done: bool, a84: bool) -> B38c50Out {
    b38c50_like(0x538, 0x0164_6524, step, done, a84)
}
/// Original: 0x00B38D00 (Em0010 step machine, motion 0x539)
pub fn step_b38d00(step: i32, done: bool, a84: bool) -> B38c50Out {
    b38c50_like(0x539, 0x0164_652C, step, done, a84)
}
/// Original: 0x00B38DB0 (Em0010 step machine, motion 0x53A)
pub fn step_b38db0(step: i32, done: bool, a84: bool) -> B38c50Out {
    b38c50_like(0x53A, 0x0164_6534, step, done, a84)
}
/// Original: 0x00B38E60 (Em0010 step machine, motion 0x53B)
pub fn step_b38e60(step: i32, done: bool, a84: bool) -> B38c50Out {
    b38c50_like(0x53B, 0x0164_653C, step, done, a84)
}

fn b38c50_like(motion: i32, data: u32, step: i32, done: bool, a84: bool) -> B38c50Out {
    let mut o = B38c50Out { flag_db4: 2, follow: a84, ..Default::default() };
    o.out.step = step;
    let mut run = true;
    if step == 0 {
        o.out.plays.push(play(motion, B_1_6, F_8000000));
        o.out.step = 1;
        o.start_data = Some(data);
    } else if step != 1 {
        run = false;
    }
    if run {
        o.out.update = true;
        if done {
            o.out.vt34c = true;
        }
    }
    o
}

/// Extra effects of `0x00B38F10` (motions 0x540..0x542).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct B38f10Out {
    pub out: StepOut,
    /// `b34fd0(data, 1)` data address
    pub data: Option<u32>,
    /// step 0: `0x00A8D280()`, `vt+0x308(1.0, 0.0017453292, pi, 0)`, `vt+0x220(5.0)`, `0x00B30B70()`
    pub start: bool,
    pub follow: bool,
}

/// Original: 0x00B38F10 (Em0010 step machine, motions 0x540/0x541/0x542)
pub fn step_b38f10(step: i32, done: bool, a84: bool) -> B38f10Out {
    let mut o = B38f10Out { follow: a84, ..Default::default() };
    o.out.step = step;
    let mut s = step;
    if (0..=3).contains(&s) {
        if s == 0 {
            o.out.plays.push(play(0x540, B_1_12, F_8000000));
            s = 1;
            o.start = true;
            o.data = Some(0x0163_B604);
        } else if s == 2 {
            o.out.plays.push(play(0x541, B_1_12, F_8000000));
            s = 3;
            o.data = Some(0x0163_B604);
        }
        o.out.update = true;
        if done {
            s += 1;
        }
    } else if s == 4 || s == 5 {
        if s == 4 {
            o.out.plays.push(play(0x542, B_1_12, F_8000000));
            s = 5;
            o.data = Some(0x0164_6544);
        }
        o.out.update = true;
        if done {
            o.out.vt34c = true;
        }
    }
    o.out.step = s;
    o
}

/// Inputs of `0x00B390F0`.
#[derive(Clone, Copy, Debug, Default)]
pub struct B390f0In {
    /// `0x00A81330() != 0` and the object from `0x00A7C8A0` passes the type test
    pub early_out: bool,
    /// +0x4B0
    pub c4b0: u32,
    /// +0xDDC
    pub ddc: u32,
}

/// Table written by `0x00B390F0`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct B390f0Out {
    /// `+0x4A0`
    pub w4a0: i32,
    /// dwords at `+0x197C..=+0x19A0`
    pub table: [u32; 10],
    /// else branch only: word at `+0x19A0` and dword at `+0x19A2`
    pub tail: Option<(u16, u32)>,
    /// `+0xDDC` after `&= 0xFFFF7FFF`
    pub ddc: u32,
}

/// Original: 0x00B390F0 (Em0010 sets the 0x197C motion-id table by class)
///
/// `None` when the early exit is taken. Ends with `vt+0x34C()`.
pub fn table_b390f0(i: &B390f0In) -> Option<B390f0Out> {
    if i.early_out {
        return None;
    }
    let ddc = i.ddc & 0xFFFF_7FFF;
    if i.c4b0 == 0x20150 || i.c4b0 == 0x20152 {
        Some(B390f0Out {
            w4a0: 0xB,
            table: [
                0x0293_0292, 0x0293_0293, 0x0298_0297, 0x0294_0299, 0x0294_0294, 0x0296_0295,
                0x029B_029A, 0x029E_029C, 0x02C1_029F, 0x02B1_029D,
            ],
            tail: None,
            ddc,
        })
    } else {
        Some(B390f0Out {
            w4a0: 0,
            table: [
                0x0245_0241, 0x0247_0247, 0x025D_025A, 0x024E_0260, 0x0250_024F, 0x0265_0264,
                0x0254_0253, 0x0229_0255, 0x022E_022C, 0x0000_0263,
            ],
            tail: Some((0x263, 0x01EA_01F6)),
            ddc,
        })
    }
}

/// Result of `0x00B3BB60`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct B3bb60Out {
    pub out: StepOut,
    /// notify 10 (past step 0/1)
    pub notify10: bool,
    /// `0x00A8C760(10)` hit: `+0x19C0 = 1` and the arm calls
    pub arm: bool,
}

/// Original: 0x00B3BB60 (Em0010 step machine, motion 0x38F)
pub fn step_b3bb60(step: i32, c760: bool, done: bool) -> B3bb60Out {
    let mut o = B3bb60Out::default();
    o.out.step = step;
    if step == 0 {
        o.out.plays.push(play(0x38F, 0.1, F_8000000));
        o.out.step = 1;
    } else if step != 1 {
        return o;
    }
    o.out.update = true;
    o.notify10 = true;
    o.arm = c760;
    if done {
        o.out.requests.push(0xC0002);
    }
    o
}

/// Inputs of `0x00B3D190`.
#[derive(Clone, Copy, Debug, Default)]
pub struct B3d190In {
    pub step: i32,
    /// byte `+0x1748` & 1
    pub bit1748: bool,
    /// `0x00A952E0(0, 20.0) != 0`
    pub c952e0: bool,
    pub done: bool,
    /// +0xFA4, +0x13DC
    pub wfa4: i32,
    pub w13dc: i32,
    /// +0x18E4 (int), +0x4A8
    pub w18e4: i32,
    pub c4a8: u32,
    /// +0xA8C, +0xAA0
    pub dist2: f32,
    pub ang: f32,
    /// `0x00DDE2D0(0,2)` results, in call order
    pub rng2: [i32; 2],
    /// `0x00B3CB30() != 0`
    pub c3cb30: bool,
}

/// Result of `0x00B3D190`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct B3d190Out {
    pub out: StepOut,
    /// `+0xDB4 |= 8` (always)
    pub flag_db4: u8,
    /// `+0x1088` when written
    pub t1088: Option<f32>,
    /// `+0xDD8 &= 0xBFFFFFFF`
    pub clear_dd8: bool,
    /// `0x00B30B70()` at step 0
    pub b30b70: bool,
    /// number of `0x00DDE2D0` calls consumed
    pub rng_used: usize,
}

/// Original: 0x00B3D190 (Em0010 step machine, motion 0x1D0 then request choice)
pub fn step_b3d190(i: &B3d190In) -> B3d190Out {
    let mut o = B3d190Out { flag_db4: 8, ..Default::default() };
    o.out.step = i.step;
    if i.step == 0 {
        o.out.plays.push(play(0x1D0, 0.0, if i.bit1748 { F_8000000 | F_40 } else { F_8000000 }));
        o.out.step = 1;
        o.b30b70 = true;
    } else if i.step != 1 {
        return o;
    }
    if i.c952e0 {
        o.rng_used += 1;
    }
    if i.done {
        if i.wfa4 == 0 || i.w13dc == 0 {
            o.t1088 = Some(timer_b37970(i.w18e4, i.c4a8));
            o.out.vt34c = true;
            if i.dist2 < 30.25 && i.ang < 1.0471976 {
                o.clear_dd8 = true;
                let r = i.rng2[o.rng_used.min(1)];
                o.rng_used += 1;
                o.out.requests.push(r + 0x19);
            }
            if i.c3cb30 {
                return o;
            }
        } else {
            o.out.requests.push(0x23);
        }
    }
    o.out.update = true;
    o
}

/// Inputs of `0x00B3D300`.
#[derive(Clone, Copy, Debug, Default)]
pub struct B3d300In {
    pub step: i32,
    pub c4b0: u32,
    /// byte `+0x1748` & 1
    pub bit1748: bool,
    /// `+0x914` (signed turn angle), `+0x94` (heading), `+0x940` (side)
    pub ang: f32,
    pub heading: f32,
    pub side: i32,
    /// `0x00AC82F0() != 0`
    pub c82f0: bool,
    /// `0x00A94CE0(0) != 0`
    pub done: bool,
    /// `vt+0x324()` result
    pub v324: bool,
    /// `0x00B3B110() != 0`
    pub c3b110: bool,
    /// +0x4E4
    pub w4e4: i32,
    /// +0x764 != 0
    pub w764: bool,
}

/// Result of `0x00B3D300`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct B3d300Out {
    pub out: StepOut,
    /// `+0xDB4 |= 8` (always)
    pub flag_db4: u8,
    /// `+0x8A0 = 0`
    pub clear_8a0: bool,
    /// new `+0x940`, `+0x94`
    pub side: i32,
    pub heading: f32,
    /// step 0: scale of the object at `+0x918` set to 1.0 at `+0xE4..+0xEC`
    pub reset_scale: bool,
    /// local vector rotated by the matrix at `+0x10` into `+0x890`
    pub local_move: Option<[f32; 3]>,
    /// `+0x920` (step 2)
    pub w920: Option<f32>,
    /// `0x008E6D00()`, `0x00B30B70()`, `vt+0x314()`, `vt+0x1D4(1)`
    pub c8e6d00: bool,
    pub b30b70: bool,
    pub vt314: bool,
    pub vt1d4: bool,
    /// step 5: `0x00B2E200(+0x18E4)` and the `0x00B3B400()` fallback
    pub b2e200: bool,
    pub b3b400: bool,
}

/// Original: 0x00B3D300 (Em0010 turn-around step machine, motions 0x4C3..0x4C9 / 0x550..0x552)
///
/// Gap: the matrix transform of the local vector is left to the caller.
pub fn step_b3d300(i: &B3d300In) -> B3d300Out {
    let mut o = B3d300Out { flag_db4: 8, side: i.side, heading: i.heading, ..Default::default() };
    o.out.step = i.step;
    let fl = |f: u32| if i.bit1748 { f | F_40 } else { f };
    let mut s = i.step;
    let mut tail = false;
    match s {
        0 => {
            o.clear_8a0 = true;
            let blend = if i.c82f0 { 0.033333335 } else { 0.0 };
            let a = i.ang;
            if a * a >= 2.4674013 {
                o.side = 0;
                o.heading = a + std::f32::consts::PI + i.heading;
            } else {
                o.side = 1;
                o.heading = i.heading + a;
            }
            let id = motion_b3d300(0, i.c4b0, o.side).unwrap_or(0);
            o.out.plays.push(play(id, blend, fl(F_8000000)));
            o.reset_scale = true;
            o.local_move = Some([0.0, 0.0, -0.1]);
            s = 1;
            o.c8e6d00 = i.w764;
            o.b30b70 = true;
            tail = true;
        }
        1 => tail = true,
        2 => {
            let id = motion_b3d300(2, i.c4b0, i.side).unwrap_or(0);
            o.out.plays.push(play(id, 0.0, fl(0)));
            let z = if i.side == 1 { 0.1 } else { -0.1 };
            o.w920 = Some(z);
            o.local_move = Some([0.0, 0.0, z]);
            o.vt314 = true;
            s = 3;
            o.vt1d4 = true;
            o.out.update = true;
            if i.v324 {
                s = 4;
            }
        }
        3 => {
            o.vt1d4 = true;
            o.out.update = true;
            if i.v324 {
                s = 4;
            }
        }
        4 | 5 => {
            if s == 4 {
                let id = motion_b3d300(4, i.c4b0, i.side).unwrap_or(0);
                o.out.plays.push(play(id, B_1_12, fl(F_8000000)));
                s = 5;
            }
            o.out.update = true;
            if i.done {
                o.b2e200 = true;
                if !i.c3b110 {
                    if i.w4e4 == 0 {
                        o.b3b400 = true;
                    } else {
                        s = 6;
                    }
                }
            }
        }
        6 => o.out.update = true,
        _ => {}
    }
    if tail {
        o.vt1d4 = true;
        o.out.update = true;
        if i.done {
            s += 1;
            if i.v324 {
                s = 4;
            }
        }
    }
    o.out.step = s;
    o
}

/// Original: 0x00B3DA70 (Em0010 wait step)
///
/// Returns `(vt+0x1F0(0) called, request)`; `r320` is `vt+0x320(0.06666667)`.
pub fn step_b3da70(w1764: i32, r320: bool) -> (bool, Option<i32>) {
    (w1764 == 0, if r320 { Some(0xA0009) } else { None })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wall_check_b356f0() {
        let mut i = WallIn { c13920: true, w19c4: 1, g_ea004_zero: true, g_ea000_eq: true, phase: 0x13007, pos: [0.0; 3], player: [7.0, 0.0, 0.0], ray_id: 2 };
        let r = wall_ray_b356f0(&i).unwrap();
        assert_eq!(r.from, [0.0, 0.5, 0.0]);
        assert_eq!(r.to, [7.0, 0.5, 0.0]);
        assert_eq!(r.mask, 0x20003);
        i.player[0] = 7.01;
        assert!(wall_ray_b356f0(&i).is_none());
        i.player[0] = 1.0;
        i.phase = 0x13008;
        assert!(wall_ray_b356f0(&i).is_none());
        assert_eq!(wall_clear_b356f0(false), Some(9));
        assert_eq!(wall_clear_b356f0(true), None);
    }

    #[test]
    fn down_up_b36970() {
        let o = step_b36970(0, 0x20010, true, false);
        assert_eq!(o.flag_db4, 8);
        assert_eq!(o.out.plays, vec![Play { id: 0x1DF, blend: 0.033333335, flags: 0x0800_0040 }]);
        assert!(o.b34fd0 && o.out.update && o.out.step == 1);
        assert_eq!(step_b36970(1, 0x20010, false, true).out.step, 2);
        let o = step_b36970(2, 0x20170, false, true);
        assert_eq!(o.out.plays[0], Play { id: 0x565, blend: 0.0, flags: 0 });
        assert!(o.out.update);
        assert_eq!(o.out.step, 4);
        let o = step_b36970(4, 0x20010, false, true);
        assert_eq!(o.out.plays[0].id, 0x1E1);
        assert!(o.out.vt34c && o.b2e200 && !o.out.update);
        assert_eq!(o.voice, Some("em0010_vo_line_action_awake"));
        assert_eq!(step_b36970(6, 0x20010, false, true).out, StepOut { step: 6, ..Default::default() });
    }

    #[test]
    fn simple_steps() {
        let o = step_b358d0(0, true);
        assert_eq!(o.out.step, 2);
        assert!(o.arm);
        assert_eq!(o.out.plays[0].id, 0x393);
        let o = step_b359e0(2, false, 0.0, 1.0);
        assert_eq!((o.out.step, o.t920), (3, Some(179.0)));
        let o = step_b389a0(0, 1.0, 0.5);
        assert_eq!(o.t19dc, 90.0);
        assert!(!step_b356f0(5).update);
        let o = step_b38c50(1, true, true);
        assert!(o.out.vt34c && o.follow && o.flag_db4 == 2);
        let o = step_b38f10(0, true, false);
        assert_eq!(o.out.step, 2);
        assert_eq!(step_b38f10(2, false, false).out.plays[0].id, 0x541);
        let o = step_b3bb60(1, true, true);
        assert_eq!(o.out.requests, vec![0xC0002]);
    }

    #[test]
    fn table_and_d190() {
        let t = table_b390f0(&B390f0In { c4b0: 0x20150, ddc: 0x8000, ..Default::default() }).unwrap();
        assert_eq!((t.w4a0, t.ddc), (0xB, 0));
        assert!(table_b390f0(&B390f0In { early_out: true, ..Default::default() }).is_none());
        let i = B3d190In { step: 1, done: true, w18e4: 2, dist2: 1.0, ang: 0.5, rng2: [1, 1], ..Default::default() };
        let o = step_b3d190(&i);
        assert_eq!(o.out.requests, vec![0x1A]);
        assert!(!step_b3d190(&B3d190In { c3cb30: true, ..i }).out.update);
    }

    #[test]
    fn turn_machine() {
        let i = B3d300In { step: 0, c4b0: 0x20170, ang: 2.0, heading: 1.0, ..Default::default() };
        let o = step_b3d300(&i);
        assert_eq!((o.side, o.out.plays[0].id, o.out.step), (0, 0x550, 1));
        let j = B3d300In { ang: 0.5, ..i };
        let o = step_b3d300(&j);
        assert_eq!((o.side, o.out.plays[0].id), (1, 0x4C7));
        let k = B3d300In { step: 1, done: true, v324: true, ..i };
        assert_eq!(step_b3d300(&k).out.step, 4);
        let m = B3d300In { step: 4, side: 1, done: true, w4e4: 1, ..i };
        let o = step_b3d300(&m);
        assert_eq!((o.out.plays[0].id, o.out.step), (0x4C9, 6));
        assert_eq!(step_b3da70(0, true), (true, Some(0xA0009)));
    }
}
