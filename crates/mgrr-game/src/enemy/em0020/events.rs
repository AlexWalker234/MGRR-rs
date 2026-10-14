//! Sam (`Em0020`): events, attacks and reactions in 0x00425xxx..0x0042Fxxx.
//!
//! Pure step/decision parts. Engine calls (`FUN_00aa4080` play,
//! `FUN_00ac80a0` update, `FUN_00a94ce0` finished, `FUN_00a8c760` flag test,
//! `FUN_00420b80` state request) come back as values in the result structs.
#![allow(dead_code, clippy::too_many_arguments)]

/// State requested to return to the battle wait.
pub const BATTLE_WAIT: u32 = 0x20000;
/// Slow turn toward Raiden (rate 0.2, 0.01 deg .. 5 deg).
pub const TURN_SLOW: Turn = Turn { rate: 0.2, min: 0.000_174_532_92, max: 0.087_266_46 };
/// Fast turn toward Raiden (rate 0.8, up to 20 deg).
pub const TURN_FAST: Turn = Turn { rate: 0.8, min: 0.000_174_532_92, max: 0.349_065_84 };
/// Guard turn toward Raiden (rate 0.1, up to 4 deg).
pub const TURN_GUARD: Turn = Turn { rate: 0.1, min: 0.000_174_532_92, max: 0.069_813_17 };

/// Arguments of the virtual turn call (`vt+0x308(rate, min, max, 0)`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    pub rate: f32,
    pub min: f32,
    pub max: f32,
}

/// What one tick of an action asks the engine to do.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExecOut {
    /// Unit passed to `FUN_00aa4080` (blend 0.2 unless noted).
    pub play: Option<u32>,
    /// `FUN_00a96070(0, 0x8000000, 1)`.
    pub set_flag: bool,
    /// `FUN_00a8ccb0(1)`.
    pub advance: bool,
    /// `FUN_00ac80a0(1, 1)`.
    pub update: bool,
    /// `FUN_00420b80(id, 0, 0, 0, 0)`.
    pub request: Option<u32>,
    /// Virtual turn toward Raiden.
    pub turn: Option<Turn>,
}

/// "Play a unit, wait for it, return to the battle wait". `update_first`
/// is whether the update runs before the finished test (0x00428FD0 style)
/// or after it (0x0042CBF0 style).
pub fn unit_then_wait(step: u32, unit: u32, update_first: bool, finished: bool) -> ExecOut {
    let mut o = ExecOut::default();
    if step == 0 {
        o.play = Some(unit);
        o.set_flag = true;
        o.advance = true;
    } else if step != 1 {
        return o;
    }
    if update_first {
        o.update = true;
    }
    if finished {
        o.request = Some(BATTLE_WAIT);
    }
    if !update_first {
        o.update = true;
    }
    o
}

/// Units of the thirteen 0x0042CBF0.. execs in address order.
pub const CBF0_UNITS: [u32; 13] =
    [0xB5, 0xB6, 0xB7, 0xB8, 0xBA, 0xBB, 0xBC, 0xBD, 0xC7, 0xC8, 0xC9, 0xCA, 0xCB];

/// Original: 0x0042CBF0 (Sam exec; also 0x0042CCB0, 0x0042CD70,
/// 0x0042CE30, 0x0042CEF0, 0x0042CFB0, 0x0042D070, 0x0042D130, 0x0042D1F0,
/// 0x0042D2B0, 0x0042D370, 0x0042D430, 0x0042D4F0). `index` selects the exec
/// in [`CBF0_UNITS`].
pub fn cbf0_exec(index: usize, step: u32, finished: bool) -> (ExecOut, bool) {
    // The bool is `+0x940 = 0` (seen in 0x0042CBF0 step 0).
    (unit_then_wait(step, CBF0_UNITS[index], false, finished), step == 0)
}

/// Original: 0x0042CBD0 (Sam trigger; also 0x0042CC90..0x0042D4D0).
/// Returns `(call 0x0042C800, new +0x940)`.
pub fn cbd0_trigger(v940: i32) -> (bool, i32) {
    if v940 == 0 {
        (true, v940 + 1)
    } else {
        (false, v940)
    }
}

/// Original: 0x00428FD0 (unit `0x6F`).
pub fn exec_428fd0(step: u32, finished: bool) -> ExecOut {
    unit_then_wait(step, 0x6F, true, finished)
}
/// Original: 0x0042C220 (unit `0xD0`).
pub fn exec_42c220(step: u32, finished: bool) -> ExecOut {
    unit_then_wait(step, 0xD0, false, finished)
}
/// Original: 0x0042C2C0 (unit `0xD1`).
pub fn exec_42c2c0(step: u32, finished: bool) -> ExecOut {
    unit_then_wait(step, 0xD1, false, finished)
}
/// Original: 0x0042C360 (unit `0xEE`).
pub fn exec_42c360(step: u32, finished: bool) -> ExecOut {
    unit_then_wait(step, 0xEE, false, finished)
}
/// Original: 0x0042C400 (unit `0xF6`). Also stores `+0x824 = 4` (u16) and
/// `+0x828 = 0x78` each tick; returned as `(out, v824, v828)`.
pub fn exec_42c400(step: u32, finished: bool) -> (ExecOut, u16, u32) {
    (unit_then_wait(step, 0xF6, true, finished), 4, 0x78)
}
/// Original: 0x0042D590 (unit `0xCD`).
pub fn exec_42d590(step: u32, finished: bool) -> ExecOut {
    unit_then_wait(step, 0xCD, false, finished)
}

/// Original: 0x0042C4B0 (unit `0xF7`; on finish `0x40011` when `+0x1370 != 0`).
pub fn exec_42c4b0(step: u32, v1370: u32, finished: bool) -> ExecOut {
    let mut o = unit_then_wait(step, 0xF7, true, finished);
    if o.request.is_some() && v1370 != 0 {
        o.request = Some(0x40011);
    }
    o
}

/// Which "play, wait, turn toward Raiden" exec.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TurnExec {
    /// 0x00426B30, unit `0x39`, slow turn.
    E426b30,
    /// 0x00426C20, unit `0x3A`, slow turn; step 1 also calls `FUN_00a959f0(0)`.
    E426c20,
    /// 0x00426D30, unit `0x3B`, slow turn.
    E426d30,
    /// 0x0042B9F0, unit `0x84`, fast turn.
    E42b9f0,
}

/// Original: 0x00426B30, 0x00426C20, 0x00426D30, 0x0042B9F0. `raiden` is
/// `+0xA84 != 0`, `flag0` is `FUN_00a8c760(0)`. The bool is the extra
/// `FUN_00a959f0(0)` call (0x00426C20 step 1 only).
pub fn turn_exec(
    which: TurnExec,
    step: u32,
    finished: bool,
    raiden: bool,
    flag0: bool,
) -> (ExecOut, bool) {
    let (unit, turn) = match which {
        TurnExec::E426b30 => (0x39, TURN_SLOW),
        TurnExec::E426c20 => (0x3A, TURN_SLOW),
        TurnExec::E426d30 => (0x3B, TURN_SLOW),
        TurnExec::E42b9f0 => (0x84, TURN_FAST),
    };
    let mut o = ExecOut::default();
    let mut extra = false;
    if step == 0 {
        o.play = Some(unit);
        o.set_flag = true;
        o.advance = true;
    }
    if which == TurnExec::E426c20 {
        // Step 0 updates and stops waiting; step 1 waits.
        o.update = step <= 1;
        if step == 1 {
            extra = true;
            if finished {
                o.request = Some(BATTLE_WAIT);
            }
        }
    } else if step <= 1 {
        o.update = true;
        if finished {
            o.request = Some(BATTLE_WAIT);
        }
    }
    if raiden && flag0 {
        o.turn = Some(turn);
    }
    (o, extra)
}

/// Original: 0x00429070. Requests the battle wait unless
/// `DAT_018b9174 - 0xA00 < 0x100`.
pub fn gate_429070(global_18b9174: u32) -> Option<u32> {
    if global_18b9174.wrapping_sub(0xA00) > 0xFF {
        Some(BATTLE_WAIT)
    } else {
        None
    }
}

/// Original: 0x0042B7E0. Requests `0x3000C` when `+0xA8C < 81.0` and the
/// step is 2.
pub fn event_42b7e0(va8c: f32, step: u32) -> Option<u32> {
    if va8c < 81.0 && step == 2 {
        Some(0x3000C)
    } else {
        None
    }
}

/// Output of 0x0042BD20.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Exec42bd20 {
    pub out: ExecOut,
    /// Blend override for the play call (`0.033333335`).
    pub blend: Option<f32>,
    /// `vt+0x1D4(1)` was called.
    pub vt_1d4: bool,
    /// Stores `+0x894 = 0.08`, `+0xA24 = 9.0`, `+0xA20 = 1`.
    pub store: Option<(f32, f32, u32)>,
    /// `FUN_00a8cb60(2)` and `vt+0x314()`.
    pub finish_calls: bool,
}

/// Original: 0x0042BD20 (unit `0xEC`, then `0x40009`).
pub fn exec_42bd20(step: u32, finished: bool) -> Exec42bd20 {
    let mut e = Exec42bd20::default();
    if step == 0 {
        e.out.play = Some(0xEC);
        e.blend = Some(0.033_333_335);
        e.out.set_flag = true;
        e.vt_1d4 = true;
        e.store = Some((0.08, 9.0, 1));
        e.out.advance = true;
    } else if step != 1 {
        return e;
    }
    e.out.update = true;
    if finished {
        e.out.request = Some(0x40009);
        e.finish_calls = true;
    }
    e
}

/// Original: 0x004268F0 (attack pick). `rand` is `FUN_00dde2a0(lo, hi)`;
/// the caller also stores `+0x13A8 = 1`.
pub fn pick_4268f0(
    v13a8: u32,
    v870: i32,
    v12b8: i32,
    v1108: i32,
    mut rand: impl FnMut(i32, i32) -> i32,
) -> u32 {
    let r = rand(0, 10);
    if v13a8 == 0 {
        return 0x30024 + (v870 < v12b8) as u32;
    }
    match r {
        2 | 3 => {
            if v870 < v12b8 {
                0x3001A
            } else {
                0x30025
            }
        }
        4 | 5 => 0x3001A,
        6 | 7 => 0x30007,
        8 | 9 => {
            if v1108 != 2 {
                0x3000A
            } else {
                0x30007
            }
        }
        0 | 1 => 0x30024,
        _ => {
            let mut s = rand(0, 1);
            if v12b8 <= v870 {
                s = 0;
            }
            match s {
                0 => 0x30024,
                1 => 0x30025,
                _ => 0,
            }
        }
    }
}

/// Original: 0x00426A00 (attack pick by range).
pub fn pick_426a00(v12b8: i32, v870: i32, mut rand: impl FnMut(i32, i32) -> i32) -> u32 {
    let mut r = rand(0, 8);
    if v12b8 < v870 {
        r = rand(0, 7);
    }
    match r {
        0 => 0x30003,
        1 => 0x30004,
        2 => 0x30005,
        3 => 0x30006,
        4 => 0x30007,
        5 | 6 => 0x3000A,
        7 => 0x3001E,
        8 => 0x30025,
        _ => 0,
    }
}

/// Original: 0x0042CA40 (side pick from Raiden's bearing). `bearing_deg` is
/// `None` when any earlier engine check fails.
pub fn side_pick_42ca40(bearing_deg: Option<f32>) -> u32 {
    if let Some(x) = bearing_deg {
        if x < 0.0 && x > -180.0 {
            return 0x100000;
        }
        if (x > 0.0 && x <= 90.0) || (x > 90.0 && x < 180.0) {
            return 0x100001;
        }
    }
    0x100008
}

/// Original: 0x0042E970. Returns `(request, set +0x1220)`.
pub fn event_42e970(step: u32, finished: bool, v122c: f32) -> (Option<u32>, bool) {
    if step != 0 && finished {
        if 1.0 < v122c {
            return (Some(0x10001), true);
        }
        return (Some(0x10000), false);
    }
    (None, false)
}

/// Motions that arm the counter guard.
pub fn is_counter_motion(id: u32) -> bool {
    matches!(id, 0x7C..=0x80 | 0x82..=0x86)
}

/// Original: 0x0042EBC0. `ang` is `+0xAA0`, `q_ac8120` is `FUN_00ac8120()`,
/// `motion` is `FUN_00a8cab0()`. Requests the counter `0x30029`.
pub fn counter_check_42ebc0(ang: f32, q_ac8120: bool, motion: u32) -> Option<u32> {
    if ang < 0.872_664_63 && q_ac8120 && is_counter_motion(motion) {
        Some(0x30029)
    } else {
        None
    }
}

/// Original: 0x0042EC30. Step 0 plays `0x127`; step 1 requests `0x10008`
/// once motion flag 4 is set, and updates.
pub fn exec_42ec30(step: u32, flag4: bool) -> ExecOut {
    let mut o = ExecOut::default();
    if step == 0 {
        o.play = Some(0x127);
        o.advance = true;
    } else if step == 1 {
        if flag4 {
            o.request = Some(0x10008);
        }
        o.update = true;
    }
    o
}

/// Output of the guard thinks 0x0042ECC0 / 0x0042EF80.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GuardThink {
    pub request: Option<u32>,
    /// Call `FUN_0042E9D0` (0x0042ECC0 only).
    pub call_e9d0: bool,
    pub turn: Option<Turn>,
}

/// Original: 0x0042ECC0. `v442` is `+0x1108`.
pub fn guard_think_42ecc0(
    ang_aa0: f32,
    q_ac8120: bool,
    motion: u32,
    step: u32,
    v442: u32,
    raiden: bool,
    finished: impl FnOnce() -> bool,
    mut rand: impl FnMut(i32, i32) -> i32,
) -> GuardThink {
    let mut g = GuardThink::default();
    if let Some(r) = counter_check_42ebc0(ang_aa0, q_ac8120, motion) {
        g.request = Some(r);
        return g;
    }
    if step == 3 {
        if v442 == 0 {
            g.call_e9d0 = true;
        }
        if (rand(0, 3) as u32) < 2 {
            if finished() {
                g.call_e9d0 = true;
            }
        } else if v442 == 2 {
            match rand(0, 1) {
                0 => g.request = Some(0x20008),
                1 => g.request = Some(0x20009),
                _ => {}
            }
        }
    }
    if raiden {
        g.turn = Some(TURN_GUARD);
    }
    g
}

/// Original: 0x0042EF80 (counter check, then the guard turn in step 3).
pub fn guard_think_42ef80(
    ang_aa0: f32,
    q_ac8120: bool,
    motion: u32,
    step: u32,
    raiden: bool,
) -> GuardThink {
    let mut g = GuardThink::default();
    if let Some(r) = counter_check_42ebc0(ang_aa0, q_ac8120, motion) {
        g.request = Some(r);
        return g;
    }
    if step == 3 && raiden {
        g.turn = Some(TURN_GUARD);
    }
    g
}

pub const GUARD_UNITS_42EE00: [u32; 3] = [0x129, 0x12A, 0x12B];
pub const GUARD_UNITS_42F040: [u32; 3] = [0x12D, 0x12E, 0x12F];

/// Original: 0x0042EE00 (units `0x129..0x12B`) and 0x0042F040 (units
/// `0x12D..0x12F`). Returns the output and the new step (`None` = same).
pub fn guard_exec(units: [u32; 3], step: u32, finished: bool) -> (ExecOut, Option<u32>) {
    let mut o = ExecOut::default();
    let mut ns = None;
    match step {
        0 | 1 => {
            if step == 0 {
                o.play = Some(units[0]);
                o.set_flag = true;
                ns = Some(1);
            }
            if finished {
                ns = Some(2);
            }
            o.update = true;
        }
        2 | 3 => {
            if step == 2 {
                o.play = Some(units[1]);
                ns = Some(3);
            }
            o.update = true;
        }
        4 | 5 => {
            if step == 4 {
                o.play = Some(units[2]);
                o.set_flag = true;
                ns = Some(5);
            }
            if finished {
                o.request = Some(0x10008);
            }
        }
        _ => {}
    }
    (o, ns)
}

/// Output of 0x0042D630.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Exec42d630 {
    pub out: ExecOut,
    pub new_step: Option<u32>,
    /// `+0x1400 = 0` stored in step 2.
    pub clear_1400: bool,
    /// New `+0x920` timer.
    pub timer: Option<f32>,
}

/// Original: 0x0042D630 (unit chain `0xB2`, `0xBF`, `0xC0`, `0xC1`). `dt` is
/// `+0x910`, `timer` `+0x920`, `v1400` `+0x1400`; `rand` is `FUN_00dde2a0`
/// (timer is rand(5,10) * 6).
pub fn exec_42d630(
    step: u32,
    finished: bool,
    flag4: bool,
    timer: f32,
    dt: f32,
    v1400: u32,
    raiden: bool,
    mut rand: impl FnMut(i32, i32) -> i32,
) -> Exec42d630 {
    let mut e = Exec42d630::default();
    match step {
        0 | 1 => {
            if step == 0 {
                e.out.play = Some(0xB2);
                e.out.set_flag = true;
                e.new_step = Some(1);
            }
            e.out.update = true;
            if finished || flag4 {
                e.new_step = Some(2);
            }
        }
        2 | 3 => {
            if step == 2 {
                e.out.play = Some(0xBF);
                e.out.set_flag = true;
                e.new_step = Some(3);
                e.clear_1400 = true;
                e.timer = Some(rand(5, 10) as f32 * 6.0);
            }
            e.out.update = true;
            if finished {
                e.new_step = Some(4);
            }
        }
        4 | 5 => {
            if step == 4 {
                e.out.play = Some(0xC0);
                e.new_step = Some(5);
            }
            e.out.update = true;
            let t = timer - dt;
            e.timer = Some(t);
            if v1400 == 0 {
                if t < 0.0 {
                    e.new_step = Some(6);
                }
            } else {
                e.new_step = Some(8);
            }
        }
        6 | 7 => {
            if step == 6 {
                e.out.play = Some(0xC1);
                e.out.set_flag = true;
                e.new_step = Some(7);
            }
            e.out.update = true;
            if finished {
                e.out.request = Some(BATTLE_WAIT);
            }
        }
        8 => e.out.request = Some(0x3001C),
        9 => {
            e.out.update = true;
            if finished {
                e.out.request = Some(0x3001C);
            }
        }
        _ => {}
    }
    if raiden {
        e.out.turn = Some(TURN_SLOW);
    }
    e
}

/// Engine answers read by 0x0042D970.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pick42d970 {
    /// `DAT_018b9174 - 0xA00 < 0x100`.
    pub r00: bool,
    /// Raiden pitch (`DAT_01beb8c0 + 0x1E4`) in degrees.
    pub pitch_deg: f32,
    /// `DAT_01bea090 & 0x10`.
    pub bea090_bit4: bool,
    /// `FUN_00907640` on `+0x11A0`, `+0x119C`, `+0x11A4` all non-zero.
    pub all_three: bool,
    /// `FUN_004170E0()`.
    pub q4170e0: bool,
    /// `FUN_00417120()`.
    pub q417120: bool,
    /// `FUN_00417160()`.
    pub q417160: bool,
    /// `FUN_004171A0()`.
    pub q4171a0: bool,
}

/// Result of 0x0042D970.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick42d970Out {
    /// Hand the request to `FUN_0041BE30`.
    Delegate(u32),
    /// `FUN_00420b80(id, ...)`.
    Request(u32),
}

/// Original: 0x0042D970 (rewrites a requested attack id).
pub fn pick_42d970(
    req: u32,
    q: &Pick42d970,
    mut rand: impl FnMut(i32, i32) -> i32,
) -> Pick42d970Out {
    use Pick42d970Out::*;
    if !q.r00 {
        return Delegate(req);
    }
    if rand(0, 10) == 0 && q.pitch_deg <= -20.0 && -160.0 <= q.pitch_deg && !q.bea090_bit4 {
        return Request(0x30021);
    }
    let mut p = req;
    if q.all_three && q.q4171a0 {
        p = 0x80005;
    }
    let tail = |p: u32| if !q.q4171a0 { 0x30013 } else { p };
    let common = |p: u32| {
        if !q.q417120 {
            0x30011
        } else if !q.q4170e0 {
            0x30010
        } else {
            p
        }
    };
    let out = match p {
        0x30010 => {
            if !q.q4170e0 {
                p
            } else if !q.q417160 {
                0x30012
            } else {
                tail(p)
            }
        }
        0x30011 => {
            if !q.q417120 {
                p
            } else if !q.q417160 {
                0x30012
            } else {
                tail(p)
            }
        }
        0x30012 => {
            if !q.q417160 {
                p
            } else if !q.q4171a0 {
                0x30013
            } else {
                common(p)
            }
        }
        0x30013 => {
            if !q.q4171a0 {
                p
            } else if !q.q417160 {
                0x30012
            } else {
                common(p)
            }
        }
        _ => p,
    };
    Request(out)
}

/// Output of 0x0042E3D0.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Think42e3d0 {
    pub v10a0: Option<u16>,
    pub new_step: Option<u32>,
    pub request: Option<u32>,
}

/// Engine answers read by 0x0042E3D0 (`FUN_00907640` on the slots).
#[derive(Clone, Copy, Debug, Default)]
pub struct Slots42e3d0 {
    pub s11a4: bool,
    pub s11a8: bool,
    pub s11a0: bool,
    /// `FUN_00417120()`.
    pub q417120: bool,
}

/// Original: 0x0042E3D0 (step 0 only). `v1104` selects the side.
pub fn think_42e3d0(step: u32, v1104: u32, v10a0: u16, s: &Slots42e3d0) -> Think42e3d0 {
    let mut t = Think42e3d0::default();
    if step != 0 {
        return t;
    }
    let mut cur = v10a0;
    match v1104 {
        0 | 2 => cur = 0,
        1 | 3 => cur = 1,
        _ => {}
    }
    t.v10a0 = Some(cur);
    if s.s11a4 && s.s11a8 && cur == 0 {
        t.v10a0 = Some(1);
        return t;
    }
    if !s.s11a4 && s.s11a8 && cur == 1 {
        t.v10a0 = Some(0);
        return t;
    }
    if s.s11a4 && s.s11a8 && !s.s11a0 {
        t.v10a0 = Some(2);
        t.new_step = Some(6);
        return t;
    }
    if s.s11a4 && s.s11a8 && s.q417120 {
        t.request = Some(BATTLE_WAIT);
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wait_exec_flow() {
        let a = unit_then_wait(0, 0x6F, true, false);
        assert_eq!(a.play, Some(0x6F));
        assert!(a.set_flag && a.advance && a.update);
        assert_eq!(unit_then_wait(1, 0x6F, true, true).request, Some(BATTLE_WAIT));
        assert_eq!(unit_then_wait(2, 0x6F, true, true), ExecOut::default());
    }

    #[test]
    fn trigger_once() {
        assert_eq!(cbd0_trigger(0), (true, 1));
        assert_eq!(cbd0_trigger(1), (false, 1));
        assert_eq!(cbf0_exec(12, 0, false).0.play, Some(0xCB));
    }

    #[test]
    fn picks() {
        assert_eq!(pick_4268f0(0, 5, 9, 0, |_, _| 3), 0x30025);
        assert_eq!(pick_4268f0(1, 5, 9, 0, |_, _| 3), 0x3001A);
        assert_eq!(pick_4268f0(1, 9, 5, 0, |_, _| 3), 0x30025);
        assert_eq!(pick_4268f0(1, 0, 0, 2, |_, _| 9), 0x30007);
        assert_eq!(pick_4268f0(1, 0, 0, 1, |_, _| 9), 0x3000A);
        assert_eq!(pick_426a00(10, 1, |_, _| 5), 0x3000A);
        assert_eq!(pick_426a00(10, 1, |_, _| 8), 0x30025);
        assert_eq!(side_pick_42ca40(Some(-30.0)), 0x100000);
        assert_eq!(side_pick_42ca40(Some(120.0)), 0x100001);
        assert_eq!(side_pick_42ca40(None), 0x100008);
        assert_eq!(side_pick_42ca40(Some(0.0)), 0x100008);
    }

    #[test]
    fn counter_and_guard() {
        assert_eq!(counter_check_42ebc0(0.5, true, 0x81), None);
        assert_eq!(counter_check_42ebc0(0.5, true, 0x82), Some(0x30029));
        let g = guard_think_42ecc0(2.0, false, 0, 3, 2, true, || false, |_, hi| if hi == 3 { 3 } else { 0 });
        assert_eq!(g.request, Some(0x20008));
        assert_eq!(g.turn, Some(TURN_GUARD));
        let (o, ns) = guard_exec(GUARD_UNITS_42EE00, 1, true);
        assert_eq!((o.update, ns), (true, Some(2)));
        let (o, _) = guard_exec(GUARD_UNITS_42F040, 5, true);
        assert_eq!(o.request, Some(0x10008));
    }

    #[test]
    fn chain_42d630() {
        let e = exec_42d630(2, false, false, 0.0, 1.0, 0, false, |_, _| 7);
        assert_eq!(e.timer, Some(42.0));
        assert!(e.clear_1400);
        let e = exec_42d630(5, false, false, 1.0, 2.0, 0, true, |_, _| 0);
        assert_eq!(e.new_step, Some(6));
        assert_eq!(e.out.turn, Some(TURN_SLOW));
        assert_eq!(exec_42d630(5, false, false, 9.0, 1.0, 1, false, |_, _| 0).new_step, Some(8));
    }

    #[test]
    fn rewrite_42d970() {
        let mut q = Pick42d970 { r00: true, q4170e0: true, ..Default::default() };
        assert_eq!(pick_42d970(0x30010, &q, |_, _| 1), Pick42d970Out::Request(0x30012));
        q.r00 = false;
        assert_eq!(pick_42d970(0x30010, &q, |_, _| 1), Pick42d970Out::Delegate(0x30010));
        q.r00 = true;
        q.pitch_deg = -90.0;
        assert_eq!(pick_42d970(0x30010, &q, |_, _| 0), Pick42d970Out::Request(0x30021));
    }

    #[test]
    fn think_sides() {
        let s = Slots42e3d0 { s11a4: true, s11a8: true, s11a0: true, q417120: true };
        assert_eq!(think_42e3d0(0, 0, 0, &s).v10a0, Some(1));
        let s = Slots42e3d0 { s11a4: true, s11a8: true, s11a0: false, q417120: false };
        let t = think_42e3d0(0, 1, 0, &s);
        assert_eq!((t.v10a0, t.new_step), (Some(2), Some(6)));
    }

    #[test]
    fn small_events() {
        assert_eq!(gate_429070(0xA10), None);
        assert_eq!(gate_429070(0), Some(BATTLE_WAIT));
        assert_eq!(event_42b7e0(80.0, 2), Some(0x3000C));
        assert_eq!(event_42e970(1, true, 2.0), (Some(0x10001), true));
        assert_eq!(exec_42bd20(1, true).out.request, Some(0x40009));
        assert_eq!(exec_42c4b0(1, 1, true).request, Some(0x40011));
        let (o, extra) = turn_exec(TurnExec::E426c20, 1, true, true, true);
        assert!(extra && o.turn == Some(TURN_SLOW) && o.request == Some(BATTLE_WAIT));
    }
}
