//! Raiden parkour execute slots (DiveRoll, HighJump, AvoidEnemy, DownwardCliff) and the
//! DownwardCliff enter. Engine calls (unit queries, stick-yaw update `0x00B8AF00`, the
//! shared tail calls, transforms) come back as inputs and request values.

use super::parkour_enters::{ParkourActor, StateChange};
use super::state_slots_b::TurnState;

const DEG: f32 = 0.017453292;

/// The turn-parameter record fields the executes copy (`record = actor+0x40D4`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TurnRecord {
    /// `+0x2C`.
    pub f2c: f32,
    /// `+0x30`.
    pub f30: f32,
}

/// Original: 0x00BDC910 (DiveRoll execute)
///
/// Once unit 0x30 is past frame 6 the turn rate/angle come from the record (no
/// degree conversion), extra is 0 and the caller runs the stick-yaw update
/// (`0x00B8AF00`; returns `true`). The shared tail calls are the caller's.
pub fn dive_roll_execute(past_frame6: bool, rec: &TurnRecord, t: &mut TurnState) -> bool {
    if !past_frame6 {
        return false;
    }
    t.rate = rec.f30;
    t.angle = rec.f2c;
    t.extra = 0.0;
    true
}

/// The jump node fields the HighJump / DownwardCliff executes use.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct JumpExecNode {
    /// `+0x24` (bit 31 = running).
    pub f24: u32,
    pub f30: f32,
    pub f34: f32,
    pub f38: f32,
    pub f3c: f32,
    pub f40: u32,
    pub f44: u32,
    pub f48: f32,
    pub f4c: f32,
    /// `+0x50` unit id (DownwardCliff).
    pub unit: u32,
    pub f54: u32,
    /// `+0x58` speed scale.
    pub scale: f32,
}

/// What an execute asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ExecOut {
    /// Run the stick-yaw update (`0x00B8AF00`).
    pub stick_yaw: bool,
    /// Post check (`0x00BD3620(.., 100)`).
    pub post_check: bool,
    /// Movement delta (x, y, z) to transform by the actor basis
    /// (`0x00DDC1D0` + `D3DXVec3TransformNormal`) then hand to actor vtable `+0x70`.
    pub delta: Option<[f32; 3]>,
    /// Effect start `0x00AA9280(0xD2)` (DownwardCliff).
    pub start_effect: Option<u32>,
}

/// Inputs of [`high_jump_execute`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HighJumpIn {
    /// Unit 0xB5 active (`0x00A9F760`).
    pub active: bool,
    /// Unit 0xB5 past frame 8.
    pub past_frame8: bool,
    /// Frame step.
    pub dt: f32,
    /// Record `+0x170` / `+0x174` (angle in degrees).
    pub rec_rate: f32,
    pub rec_angle_deg: f32,
    /// Record `+0xF8`.
    pub rec_f8: f32,
    /// Proxy `+0x94` / `+0x24` nonzero.
    pub proxy_flag: bool,
    /// Proxy gravity `+0xF4` of the actor object `+0x1D9`.
    pub gravity: f32,
}

/// Original: 0x00BDC9E0 (AnywayHighJump execute)
pub fn high_jump_execute(n: &mut JumpExecNode, t: &mut TurnState, i: &HighJumpIn) -> ExecOut {
    let mut o = ExecOut::default();
    if i.active {
        t.rate = i.rec_rate;
        t.angle = i.rec_angle_deg * DEG;
        t.extra = 0.0;
        o.stick_yaw = true;
    }
    let scale = i.rec_f8 * n.scale;
    if i.active {
        n.f48 += i.dt;
    }
    if i.proxy_flag {
        n.f54 = 1;
    }
    if i.active && i.past_frame8 {
        o.post_check = true;
    }
    if n.f24 & 0x8000_0000 != 0 && i.active {
        let c = n.f30.cos() * n.f34 * n.f48 * scale;
        let s = n.f30.sin() * n.f34 * n.f48 * scale;
        let old38 = n.f38;
        let new4c = i.gravity * i.dt * i.dt * scale * scale + n.f4c;
        n.f4c = new4c;
        let old3c = n.f3c;
        if n.f48 > 0.33333334 {
            n.f40 = 1;
        }
        n.f38 = c;
        n.f3c = s;
        o.delta = Some([0.0, (s - old3c) + new4c, c - old38]);
    }
    o
}

/// Inputs of [`downward_cliff_execute`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CliffExecIn {
    pub dt: f32,
    /// Unit 0x34 past frame 0x11.
    pub unit34_past_11: bool,
    /// Record `+0x168` / `+0x16C` (angle in degrees).
    pub rec_rate: f32,
    pub rec_angle_deg: f32,
    /// Actor Y (`+0x44`).
    pub actor_y: f32,
    /// Unit 0xD1 playing (`0x00A94DB0`).
    pub unit_d1_playing: bool,
    /// Y of the transformed delta's result (`0x008E0CE0(..)+4`), evaluated by the
    /// caller from [`ExecOut::delta`]; only read once `f48` > 1/30.
    pub transformed_y: f32,
}

/// Original: 0x00BDE790 (DownwardCliffOverJump execute)
pub fn downward_cliff_execute(n: &mut JumpExecNode, t: &mut TurnState, i: &CliffExecIn) -> ExecOut {
    let mut o = ExecOut::default();
    if n.f24 & 0x8000_0000 == 0 {
        return o;
    }
    let turn = |t: &mut TurnState| {
        t.rate = i.rec_rate;
        t.angle = i.rec_angle_deg * DEG;
        t.extra = 0.0;
    };
    if n.unit == 0x33 {
        turn(t);
        o.stick_yaw = true;
        return o;
    }
    if n.unit == 0x34 {
        if i.unit34_past_11 {
            turn(t);
            o.stick_yaw = true;
        }
        return o;
    }
    if n.f44 != 0 {
        o.stick_yaw = true;
        let c = n.f30.cos() * n.f34 * n.f48;
        let s = n.f30.sin() * n.f34 * n.f48;
        let (old38, old3c) = (n.f38, n.f3c);
        n.f38 = c;
        n.f3c = s;
        o.delta = Some([0.0, s - old3c, c - old38]);
        if i.actor_y < n.f4c && i.unit_d1_playing {
            o.start_effect = Some(0xD2);
        }
        if n.f48 > 0.033333335 && i.transformed_y < 0.0 {
            n.f40 = 1;
        }
        n.f48 += i.dt;
    }
    o
}

/// Node of the AvoidEnemy execute (`+0x30` unit, `+0x3C` float, `+0x40` flag).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AvoidExecNode {
    pub unit: u32,
    pub f3c: f32,
    pub f40: u32,
}

/// Inputs of [`avoid_enemy_execute`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AvoidExecIn {
    /// Unit 0x52 playing (`0x00A94DB0`).
    pub u52_playing: bool,
    /// Unit 0x52 reached frame 0x14.
    pub u52_at_14: bool,
    /// Unit 0x52 frame time (`0x00A95980`).
    pub u52_frame: f32,
    /// Unit 0x52 within frames 0x14..0x1E.
    pub u52_in_14_1e: bool,
    /// Unit 0x52 past frame 0x1E.
    pub u52_past_1e: bool,
    /// Unit 0x53 past frame 0x1E.
    pub u53_past_1e: bool,
    /// `DAT_01B7B914 & 0x80`.
    pub button80: bool,
    /// `0x00B8B5D0() == 1`.
    pub b8b5d0_is_1: bool,
    /// Actor `[0xD15]` (`+0x3454`).
    pub a3454: f32,
}

/// What [`avoid_enemy_execute`] asks for and writes to the actor.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AvoidExecOut {
    /// `0x00AA3F60(0x53)` unit stop.
    pub stop_unit: Option<u32>,
    /// Restart unit at frame (`0x00AA42D0(0x53, frame - 0.5)`).
    pub restart_unit: Option<(u32, f32)>,
    /// Actor `[0x2ED]` (`+0xBB4`).
    pub abb4: Option<f32>,
    /// Actor `[0xD0F]` (`+0x343C`) and `[0xD10]` (`+0x3440`).
    pub a343c: Option<(f32, f32)>,
    pub state_change: Option<StateChange>,
}

/// Original: 0x00BDCEA0 (AvoidEnemy execute)
///
/// The handle release / target-tracking block (`0x00A81330`, `0x00A7C7E0`,
/// `0x00A7C930`/`60`, vtable `+0x84/+0x88`) is the caller's.
pub fn avoid_enemy_execute(n: &mut AvoidExecNode, i: &AvoidExecIn) -> AvoidExecOut {
    let mut o = AvoidExecOut::default();
    if i.u52_playing && n.unit == 0x53 {
        o.stop_unit = Some(0x53);
    }
    if n.unit == 0x52 {
        if i.u52_at_14 {
            let v = 30.0 - i.u52_frame * 60.0;
            o.abb4 = Some(v);
            if i.a3454 <= 0.0 {
                o.a343c = Some((v, 0.05));
            }
            n.f3c = v + 20.0;
        }
        if i.u52_in_14_1e && i.button80 {
            n.f40 = 1;
        }
        if n.f40 != 0 && i.u52_past_1e {
            n.unit = 0x53;
            o.restart_unit = Some((0x53, i.u52_frame - 0.5));
        }
    } else if n.unit == 0x53 && i.u53_past_1e && i.b8b5d0_is_1 {
        o.state_change = Some((10, 100));
    }
    o
}

/// Inputs of [`downward_cliff_enter`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CliffEnterIn {
    /// Node `+0x20` == 0.
    pub first: bool,
    /// Actor `+0x4258` (fall height).
    pub fall_height: f32,
    /// Record `+0x158` / `+0x160` (via actor `+0xC0` -> `+4`).
    pub rec158: f32,
    pub rec160: f32,
    /// Proxy gravity `|+0xF4|`.
    pub gravity_abs: f32,
    /// Actor `+0x44`.
    pub actor_y: f32,
}

/// Engine requests of [`downward_cliff_enter`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CliffEnterOut {
    pub unit: Option<u32>,
    /// `0x00D83290(&node+0x30, rec158, rec160, |g|, 14.0)`.
    pub launch: Option<(f32, f32, f32, f32)>,
}

/// Original: 0x00BDE5D0 (DownwardCliffOverJump enter)
pub fn downward_cliff_enter(n: &mut JumpExecNode, a: &mut ParkourActor, i: &CliffEnterIn) -> CliffEnterOut {
    let mut o = CliffEnterOut::default();
    if !i.first {
        return o;
    }
    a.turn.flag_4170 = 1;
    a.turn.saved_rate = a.turn.rate;
    a.turn.saved_angle = a.turn.angle;
    a.turn.saved_extra = a.turn.extra;
    if i.fall_height > 3.1 || i.rec158 <= 6.0 {
        n.unit = 0xCF;
        o.unit = Some(0xCF);
        n.f34 = 14.0;
        o.launch = Some((i.rec158, i.rec160, i.gravity_abs, 14.0));
    } else {
        n.unit = if i.fall_height <= 1.5 { 0x33 } else { 0x34 };
        o.unit = Some(n.unit);
        if a.turn.proxy_collision != 1 {
            a.turn.proxy_collision = 1;
            a.proxy_aux = 0;
        }
        n.f54 = 1;
    }
    n.f4c = i.actor_y;
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dive_roll_copies_record() {
        let mut t = TurnState::default();
        assert!(!dive_roll_execute(false, &TurnRecord { f2c: 1.0, f30: 2.0 }, &mut t));
        assert!(dive_roll_execute(true, &TurnRecord { f2c: 1.0, f30: 2.0 }, &mut t));
        assert_eq!((t.angle, t.rate), (1.0, 2.0));
    }

    #[test]
    fn high_jump_moves_and_flags() {
        let mut n = JumpExecNode { f24: 0x8000_0000, f34: 1.0, scale: 1.0, f48: 0.4, ..Default::default() };
        let mut t = TurnState::default();
        let i = HighJumpIn { active: true, past_frame8: true, dt: 0.1, rec_f8: 1.0, ..Default::default() };
        let o = high_jump_execute(&mut n, &mut t, &i);
        assert!(o.stick_yaw && o.post_check && o.delta.is_some());
        assert_eq!(n.f40, 1);
    }

    #[test]
    fn cliff_enter_branches() {
        let mut n = JumpExecNode::default();
        let mut a = ParkourActor::default();
        let i = CliffEnterIn { first: true, fall_height: 1.0, rec158: 8.0, actor_y: 5.0, ..Default::default() };
        let o = downward_cliff_enter(&mut n, &mut a, &i);
        assert_eq!(o.unit, Some(0x33));
        assert_eq!(n.f54, 1);
        let i = CliffEnterIn { fall_height: 4.0, ..i };
        let o = downward_cliff_enter(&mut n, &mut a, &i);
        assert_eq!(o.unit, Some(0xCF));
        assert_eq!(n.f34, 14.0);
    }

    #[test]
    fn avoid_enemy_switches_to_53() {
        let mut n = AvoidExecNode { unit: 0x52, f40: 1, ..Default::default() };
        let i = AvoidExecIn { u52_at_14: true, u52_frame: 0.25, u52_past_1e: true, ..Default::default() };
        let o = avoid_enemy_execute(&mut n, &i);
        assert_eq!(n.unit, 0x53);
        assert_eq!(o.abb4, Some(15.0));
        assert_eq!(o.restart_unit, Some((0x53, -0.25)));
    }
}
