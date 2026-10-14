//! Sam (`Em0020`): the counter guard actions `0x20008` / `0x20009` and the
//! hits on a downed Raiden `0x80008..0x8000A` (0x0042F1C0..0x0042FCE0).
//! Engine calls come back as values; the caller performs them.
#![allow(dead_code, clippy::too_many_arguments)]

use super::reactions::UpdateScale;
use super::events::{
    counter_check_42ebc0, guard_exec, ExecOut, Turn, TURN_FAST, TURN_GUARD,
};

/// Result of a think: state requests in call order, plus the turn.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThinkOut {
    pub requests: Vec<u32>,
    pub turn: Option<Turn>,
}

/// Original: 0x0042F1C0 (think `0x20008`) and 0x0042F440 (think `0x20009`,
/// identical code). `ang_aa0` is `+0xAA0`, `ang_a9c` is `+0xA9C` (radians).
/// A counter motion hands over to the counter `0x30029`; otherwise a
/// finished motion with Raiden inside +-90 degrees returns to `0x10008`.
pub fn think_counter_guard(
    ang_aa0: f32,
    ang_a9c: f32,
    q_ac8120: bool,
    motion: u32,
    raiden: bool,
    finished: impl FnOnce() -> bool,
) -> ThinkOut {
    let mut o = ThinkOut::default();
    if let Some(r) = counter_check_42ebc0(ang_aa0, q_ac8120, motion) {
        o.requests.push(r);
        return o;
    }
    let deg = ang_a9c * 57.295_78;
    if deg < 90.0 && -90.0 < deg && finished() {
        o.requests.push(0x10008);
    }
    if raiden {
        o.turn = Some(TURN_GUARD);
    }
    o
}

/// Units of the counter guard execs: `0x20008` and `0x20009`.
pub const COUNTER_UNITS_20008: [u32; 3] = [0x131, 0x132, 0x133];
pub const COUNTER_UNITS_20009: [u32; 3] = [0x135, 0x136, 0x137];

/// Original: 0x0042F2C0 (`0x20008`) / 0x0042F540 (`0x20009`): the shared
/// guard exec; neither turns toward Raiden.
pub fn exec_counter_guard(units: [u32; 3], step: u32, finished: bool) -> (ExecOut, Option<u32>) {
    guard_exec(units, step, finished)
}

/// Which downed-Raiden think this is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DownThink {
    /// 0x0042F840 (`0x80008`): picks one of the two follow-ups at random.
    Pick,
    /// 0x0042FA70 (`0x80009`) and 0x0042FC20 (`0x8000A`): repeat `0x80008`.
    Repeat,
}

/// Original: 0x0042F840 / 0x0042FA70 / 0x0042FC20. `band` is `+0x1108`,
/// `repeat` is `+0x108C`, `last` is `+0x1084`. `raiden_down` means Raiden
/// exists, the cast check passes and `[0x2DE] != 0`.
pub fn think_down(
    kind: DownThink,
    flag4: bool,
    step: u32,
    band: u32,
    raiden_down: bool,
    repeat: i32,
    last: u32,
    mut rand: impl FnMut(i32, i32) -> i32,
) -> Vec<u32> {
    let mut req = Vec::new();
    if !flag4 || step == 0 {
        return req;
    }
    if (band == 0 || band == 1) && raiden_down {
        let again = repeat > 1 && (last == 0x80009 || last == 0x8000A);
        let target = match kind {
            DownThink::Repeat => Some(0x80008),
            DownThink::Pick => match rand(0, 1) {
                0 => Some(0x80009),
                1 => Some(0x8000A),
                _ => None,
            },
        };
        if let Some(t) = target {
            if again {
                req.push(0x80008);
            }
            req.push(t);
            return req;
        }
    }
    req.push(0x10008);
    req
}

/// Output of the downed-Raiden execs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DownExec {
    pub out: ExecOut,
    /// Blend of the played unit.
    pub blend: f32,
    /// Scale of `FUN_00ac80a0` when the update runs.
    pub update_scale: Option<UpdateScale>,
}

/// Original: 0x0042F970 (`0x80008`, unit `0x139`), 0x0042FB30 (`0x80009`,
/// unit `0x13A`) and 0x0042FCE0 (`0x8000A`, unit `0x13B`). `frame` is
/// `FUN_00a959f0`; only `0x80008` uses it (scale `+0x13A0` in the first 40
/// frames, 1.0 after); the other two always use `+0x13A0`.
pub fn exec_down(unit: u32, step: u32, finished: bool, frame: i32, raiden: bool) -> DownExec {
    let mut d = DownExec { blend: 0.2, ..Default::default() };
    if step == 0 {
        d.out.play = Some(unit);
        d.out.set_flag = true;
        d.out.advance = true;
    }
    if step == 0 || step == 1 {
        if finished {
            d.out.request = Some(0x10008);
        }
        d.update_scale = Some(if unit == 0x139 && frame >= 40 {
            UpdateScale::One
        } else {
            UpdateScale::V13a0
        });
    }
    if raiden {
        d.out.turn = Some(TURN_FAST);
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_motion_takes_priority() {
        let o = think_counter_guard(0.5, 0.0, true, 0x7C, true, || true);
        assert_eq!(o.requests, vec![0x30029]);
        assert!(o.turn.is_none());
        let o = think_counter_guard(1.0, 0.1, true, 0x7C, true, || true);
        assert_eq!(o.requests, vec![0x10008]);
        assert_eq!(o.turn, Some(TURN_GUARD));
    }

    #[test]
    fn down_think_repeats_first() {
        let r = think_down(DownThink::Pick, true, 1, 0, true, 2, 0x80009, |_, _| 1);
        assert_eq!(r, vec![0x80008, 0x8000A]);
        let r = think_down(DownThink::Repeat, true, 1, 2, true, 0, 0, |_, _| 0);
        assert_eq!(r, vec![0x10008]);
        assert!(think_down(DownThink::Pick, false, 1, 0, true, 0, 0, |_, _| 0).is_empty());
    }

    #[test]
    fn down_exec_scale() {
        assert_eq!(exec_down(0x139, 1, false, 10, false).update_scale, Some(UpdateScale::V13a0));
        assert_eq!(exec_down(0x139, 1, false, 50, false).update_scale, Some(UpdateScale::One));
        assert_eq!(exec_down(0x13A, 1, true, 50, true).out.request, Some(0x10008));
        assert!(exec_down(0x13A, 2, true, 0, false).update_scale.is_none());
    }
}
