//! The Gekko's small think / message / target decisions, written as pure
//! functions over the values the original reads (`docs/re/r00_level.md`,
//! Em0030 actions section). The engine calls the originals make (the group
//! event test, the target registry, the ray casts) are inputs here.

/// What a think or exec asks of the Gekko, in call order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Req {
    /// `Em0030_requestAction(action, leg state)` (0x00B66B20).
    Action(u32, u32),
    /// `SetWait` (vtable +0x34C, 0x00B66D00).
    SetWait,
}

/// Original: 0x00B66D00 (Em0030 vt+0x34C, SetWait): `0x40000` when the
/// stuck-ready bit (`+0xE68` 0x8000000) is up, else `0x10000`, leg state 0.
pub fn set_wait(stuck_ready: bool) -> (u32, u32) {
    (if stuck_ready { 0x40000 } else { 0x10000 }, 0)
}

/// Original: 0x00B63440 (Em0030 vt+0x1B0): held by an object of class
/// `0x01BE9DB8`. Returns `(result, reset_hold_count)`: in Raiden's action
/// `0xE4` the hold count `+0x940` is reloaded from battle parameter 0x1E and
/// the result is true; in `0xE2` the result is true without the reload.
pub fn held_by_item(holder_is_item: bool, raiden_action: u32) -> (bool, bool) {
    if !holder_is_item {
        return (false, false);
    }
    match raiden_action {
        0xE4 => (true, true),
        0xE2 => (true, false),
        _ => (false, false),
    }
}

/// Inputs of the "can be targeted" family.
pub struct TargetGate {
    pub engine_block: bool,
    pub flag_39a_4000000: bool,
    pub hidden: bool,
    pub zandatsu_ready: bool,
    pub hp: i32,
    pub step: i32,
    pub group_event: bool,
}

/// Original: 0x00B67940 (Em0030 vt+0x13C, "can be targeted"): alive, past
/// step 0, no hidden / blocked state, Zandatsu not ready, no group event.
pub fn can_be_targeted(g: &TargetGate) -> bool {
    !g.engine_block
        && !g.flag_39a_4000000
        && !g.hidden
        && !g.zandatsu_ready
        && g.hp > 0
        && g.step != 0
        && !g.group_event
}

/// Original: 0x00B69220 (Em0030 vt+0x338, cut message): with a non-empty
/// list the message goes out only when the Gekko's own id is not in it;
/// then, with a voice present, the voice call and the `0x20030` message.
pub fn cut_message_sends(listed_ids: &[i32], own_id: i32, has_voice: bool) -> bool {
    let listed = listed_ids.iter().any(|&i| i == own_id);
    !listed && has_voice
}

/// Shared tail of the idle / patrol / notice thinks (0x00B6A200, 0x00B6A270,
/// 0x00B6A310): a route and the stop done give `0x10005`; then a group
/// event gives `0x20000` (both requested in this order).
pub fn route_or_found(stop_done: bool, route: i32, group_event: bool) -> Vec<u32> {
    let mut v = Vec::new();
    if stop_done && route != -1 {
        v.push(0x10005);
    }
    if group_event {
        v.push(0x20000);
    }
    v
}

/// Original: 0x00B6A200 (Em0030: patrol think): nothing while `+0xE6C`
/// 0x4000 is up or the step counter `+0x61C` is not positive.
pub fn patrol_think(e6c: u32, step: i32, stop_done: bool, route: i32, group_event: bool) -> Vec<u32> {
    if e6c & 0x4000 != 0 || step <= 0 {
        return Vec::new();
    }
    route_or_found(stop_done, route, group_event)
}

/// Original: 0x00B6A270 (Em0030: notice think): with caution level 3 and
/// Raiden behind (angle beyond 3pi/4) or nearer than 12 m (144 m^2) the step
/// is set to 4 (`Err(4)`); otherwise the route / found tail.
pub fn notice_think(caution: i32, angle: f32, dist2: f32, stop_done: bool, route: i32, group_event: bool) -> Result<Vec<u32>, i32> {
    if caution == 3 && (angle > 2.3561945 || dist2 < 144.0) {
        return Err(4);
    }
    Ok(route_or_found(stop_done, route, group_event))
}

/// Original: 0x00B6A530 / 0x00B6A780 (Em0030: found think, both copies): a
/// group event gives `0x20000`.
pub fn found_think(group_event: bool) -> Option<u32> {
    group_event.then_some(0x20000)
}

/// Original: 0x00B6BB00 (Em0030 vt+0x188, stuck): on message 1 with an
/// attacker, unless already in `0x30000`, the previous action / step / leg
/// state are remembered (`+0xDEC` / `+0xDF0` / `+0xDF4`) and `0x30000` is
/// requested with the same leg state.
pub fn stuck_message(msg: i32, has_attacker: bool, action: u32, step: u32, leg_state: u32) -> Option<(u32, u32, u32, Req)> {
    if !has_attacker || msg != 1 || action == 0x30000 {
        return None;
    }
    Some((action, step, leg_state, Req::Action(0x30000, leg_state)))
}

/// Original: 0x00B67FC0 (Em0030: notice timer). `blocked_globals` are the
/// global bits 0x2000000 / 0x40000000 / 0x8000000 (any gives true at once);
/// `cannot_notice` is the engine test that returns false. The timer
/// `+0xBD0` grows by `dt` unless Raiden is the target with a path; it
/// reaching `limit`, or Raiden beyond `range` metres, means notice.
pub fn notice_timer(blocked_globals: bool, cannot_notice: bool, idle_timer: bool, timer: &mut f32, dt: f32, limit: f32, dist2: f32, range: f32) -> bool {
    if blocked_globals {
        return true;
    }
    if cannot_notice {
        return false;
    }
    let mut r = false;
    if idle_timer {
        *timer += dt;
        if *timer >= limit {
            r = true;
        }
    } else {
        *timer = 0.0;
    }
    if range * range < dist2 {
        r = true;
    }
    r
}

/// The three free-leg flags `+0x1814..+0x181C` of 0x00B6B350.
#[derive(Clone, Copy, Debug)]
pub struct FreeLegs {
    pub a: bool,
    pub b: bool,
    pub c: bool,
}

/// Original: 0x00B6B350 (Em0030: leg-state step choice). `leg_state` is
/// `+0xDC8 & 0xFFFF`, `roll` the original's `rand(0, 100)`. Every request
/// resets the leg state to its argument and `SetWait` to 0, and the three
/// blocks re-read it, so a request in one can be followed by another.
/// Nothing at all while the step counter is not zero.
pub fn leg_step_choice(step: i32, leg_state: u32, legs: FreeLegs, roll: u32) -> Vec<Req> {
    let mut out = Vec::new();
    if step != 0 {
        return out;
    }
    let mut s = leg_state & 0xFFFF;
    let (a, b, c) = (legs.a, legs.b, legs.c);
    let push = |r: Req, s: &mut u32, out: &mut Vec<Req>| {
        *s = match r {
            Req::Action(_, st) => st,
            Req::SetWait => 0,
        };
        out.push(r);
    };
    if s == 2 && !a {
        if roll & 1 == 0 {
            if !c {
                if b {
                    push(Req::Action(0x40003, 4), &mut s, &mut out);
                } else {
                    push(Req::SetWait, &mut s, &mut out);
                }
            } else {
                push(Req::Action(0x40003, 3), &mut s, &mut out);
            }
        } else if b {
            push(Req::Action(0x40003, 4), &mut s, &mut out);
        } else if !c {
            push(Req::SetWait, &mut s, &mut out);
        } else {
            push(Req::Action(0x40003, 3), &mut s, &mut out);
        }
    }
    if s == 3 && !c {
        if b {
            push(Req::Action(0x40003, 4), &mut s, &mut out);
        } else if !a {
            push(Req::SetWait, &mut s, &mut out);
        } else {
            push(Req::Action(0x40003, 2), &mut s, &mut out);
        }
    }
    if s == 4 && !b {
        if c {
            push(Req::Action(0x40003, 3), &mut s, &mut out);
        } else if !a {
            push(Req::SetWait, &mut s, &mut out);
        } else {
            push(Req::Action(0x40003, 2), &mut s, &mut out);
        }
    }
    out
}

/// Original: 0x00B6A8D0 (Em0030: alert think): a group event gives
/// `0x20000`; when Raiden is in state 7, 8 or 10 the queued action becomes
/// `0x10008`, the point `+0x1960` copies the escape point `+0x18E0` and
/// `0x10007` is requested. Returns `(group_event_action, go_to_escape)`.
pub fn alert_think(group_event: bool, raiden_state: u32) -> (Option<u32>, bool) {
    (group_event.then_some(0x20000), matches!(raiden_state, 7 | 8 | 10))
}

/// Where Em0030 vt+0x2A4 sends the Gekko, 0x00B69A70.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lost {
    /// Flag `+0xE68` 0x10000 up: nothing.
    Nothing,
    /// Stuck-ready (0x8000000): `0x20001`.
    StuckLost,
    /// No route: last known point = the escape point, `+0x18D0` = 0.
    WalkToEscape,
    /// A route: last known point = the route point (w = 1).
    WalkToRoute,
}

/// Original: 0x00B69A70 (Em0030 vt+0x2A4, "lost"). `WalkTo*` also request
/// `0x10008`.
pub fn lost(e68: u32, route: i32) -> Lost {
    if e68 & 0x10000 != 0 {
        Lost::Nothing
    } else if e68 & 0x8000000 != 0 {
        Lost::StuckLost
    } else if route == -1 {
        Lost::WalkToEscape
    } else {
        Lost::WalkToRoute
    }
}

/// What Em0030 vt+0x268 does with a message, 0x00B675F0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Message {
    /// Caution level 2 at the message point.
    CautionTwo,
    /// Caution level 4 at the message point.
    CautionFour,
    /// `+0xBE8` = 0 / 1.
    SetBe8(u32),
    /// Message 0x15: set a slot from the message.
    SetSlot,
    Ignored,
}

/// Original: 0x00B675F0 (Em0030 vt+0x268, messages): ignored while `+0x4E4`
/// is set.
pub fn message(kind: u32, blocked_4e4: bool) -> Message {
    if blocked_4e4 {
        return Message::Ignored;
    }
    match kind {
        1 => Message::CautionTwo,
        2 => Message::CautionFour,
        9 => Message::SetBe8(0),
        0xF => Message::SetBe8(1),
        0x15 => Message::SetSlot,
        _ => Message::Ignored,
    }
}

/// A Zandatsu target the Gekko registers (`FUN_00C59410` / `FUN_00C593A0`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZandatsuTarget {
    pub range: f32,
    pub height: f32,
    /// The stun target's half-angle (pi) and cone (30 degrees), else `None`.
    pub angles: Option<(f32, f32)>,
    pub kind: u32,
    pub flags: u32,
}

/// Original: 0x00B67880 (Em0030: Zandatsu target, stun): alive, not stuck /
/// hidden / blocked, step > 0 and no group event gives a target of 3 m /
/// 1.5 m, pi, 30 degrees, kind `0x1003`.
pub fn zandatsu_stun_target(g: &TargetGate) -> Option<ZandatsuTarget> {
    if can_be_targeted(g) {
        Some(ZandatsuTarget { range: 3.0, height: 1.5, angles: Some((std::f32::consts::PI, 0.5235988)), kind: 0x1003, flags: 0 })
    } else {
        None
    }
}

/// Original: 0x00B679A0 (Em0030: Zandatsu target, legless): needs the
/// legless bit `+0xE68` 0x40000, hp > 0, no blocking global 0x2000000 and
/// the engine test 0x00B62A40. In Raiden's state 2: 3.5 m, 1.5 m, kind 2,
/// flags 8; otherwise 4 m, 1.5 m, kind 0x28, flags 8.
#[allow(clippy::too_many_arguments)]
pub fn zandatsu_legless_target(engine_block: bool, hidden: bool, global_2000000: bool, zandatsu_ready: bool, hp: i32, e68: u32, test_b62a40: bool, raiden_state2: bool) -> Option<ZandatsuTarget> {
    if engine_block || hidden || global_2000000 || zandatsu_ready || hp <= 0 || e68 & 0x40000 == 0 || !test_b62a40 {
        return None;
    }
    Some(if raiden_state2 {
        ZandatsuTarget { range: 3.5, height: 1.5, angles: None, kind: 2, flags: 8 }
    } else {
        ZandatsuTarget { range: 4.0, height: 1.5, angles: None, kind: 0x28, flags: 8 }
    })
}

/// Original: 0x00B64B30 (Em0030 exec 0x60001, flinch by side): the unit by
/// the leg state: default `0xA6`, 2 gives `0xA7`, 3 gives `0xA9`, 4 gives `0xA8`.
pub fn flinch_side_unit(leg_state: u32) -> u32 {
    match leg_state & 0xFFFF {
        2 => 0xA7,
        3 => 0xA9,
        4 => 0xA8,
        _ => 0xA6,
    }
}

/// Original: 0x00B64880 (Em0030: hit relay for the wire): hit-stop, 10
/// frames invincible and the relay happen only when the Gekko's own flag
/// `+0x4C0` bit 0 is up, the hit kind is not 0 / 1 / 2 / 0x1B0 / 0x147 and
/// the attacker's `+0x4C0` has bit 0x10. The original returns 0 always.
pub fn wire_hit_relay(own_bit0: bool, kind: u32, attacker_bit10: bool) -> bool {
    own_bit0 && !matches!(kind, 0 | 1 | 2 | 0x1B0 | 0x147) && attacker_bit10
}

/// Original: 0x00B66D60 (Em0030: path ray) parameters: height offset 0.5 m,
/// filter `0x3FF001B`, flag 0x10.
pub const PATH_RAY: (f32, u32, u32) = (0.5, 0x3FF001B, 0x10);

/// Original: 0x00B671A0 (Em0030: attack line ray): from 2 m above the Gekko
/// to 1.5 m above Raiden, radius 0.1, filter `0x3FF001B`.
pub const ATTACK_LINE: (f32, f32, f32, u32) = (2.0, 1.5, 0.1, 0x3FF001B);

/// Original: 0x00B671A0: the line is blocked when any object it hit has a
/// kind id the two registries list.
pub fn attack_line_clear(hit_kinds_listed: &[bool]) -> bool {
    !hit_kinds_listed.iter().any(|&l| l)
}

/// Original: 0x00B67430 (Em0030: space ray): from 1.5 m above the Gekko
/// along a direction turned by its matrix, radius 0.2, filter `0x3FF001B`.
pub const SPACE_RAY: (f32, f32, u32) = (1.5, 0.2, 0x3FF001B);

/// Original: 0x00B67D50 (Em0030: move target): whether the escape point is
/// used. With `+0x17F4` clear, when the target is not reached; with it set,
/// when Raiden is beyond 20 m, or not reached while a ray result / the area
/// link is set.
pub fn move_target_uses_escape(link_17f4: bool, reached: bool, dist2: f32, ray_state6: bool, link_1830: bool) -> bool {
    if !link_17f4 {
        !reached
    } else {
        dist2 > 400.0 || (!reached && (ray_state6 || link_1830))
    }
}

/// Original: 0x00B67D50: the reach radius in metres (4 m in `0x40002`).
pub fn move_target_reach(action: u32) -> f32 {
    if action == 0x40002 {
        4.0
    } else {
        1.5
    }
}

/// Original: 0x00B6A560 (Em0030 exec 0x10005, patrol walk): the walk
/// reaches the point when the squared planar distance is under 2.25.
pub fn patrol_reached(dx: f32, dz: f32) -> bool {
    dx * dx + dz * dz < 2.25
}

/// Original: 0x00B6A7B0 (Em0030 exec 0x10006, patrol stop): at the end of
/// the stop unit: with a route flag `+0x808` request `0x10005` (arg 0);
/// else when within 1.5 m the step returns to 0, otherwise `0x10005` with
/// leg state 1.
pub fn patrol_stop_end(has_route: bool, dx: f32, dz: f32) -> PatrolStop {
    if has_route {
        PatrolStop::Walk(0)
    } else if patrol_reached(dx, dz) {
        PatrolStop::Restart
    } else {
        PatrolStop::Walk(1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatrolStop {
    /// Request `0x10005` with this leg-state argument.
    Walk(u32),
    /// Step back to 0.
    Restart,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leg_choice_chains() {
        let legs = FreeLegs { a: false, b: true, c: false };
        let v = leg_step_choice(0, 2, legs, 1);
        assert_eq!(v, vec![Req::Action(0x40003, 4)]);
        let v = leg_step_choice(0, 3, FreeLegs { a: false, b: false, c: false }, 0);
        assert_eq!(v, vec![Req::SetWait]);
        assert!(leg_step_choice(1, 2, legs, 0).is_empty());
    }

    #[test]
    fn small_rules() {
        assert_eq!(set_wait(true), (0x40000, 0));
        assert_eq!(lost(0x8000000, -1), Lost::StuckLost);
        assert_eq!(message(0xF, false), Message::SetBe8(1));
        assert_eq!(flinch_side_unit(3), 0xA9);
        let mut t = 0.0;
        assert!(notice_timer(false, false, true, &mut t, 1.0, 0.5, 0.0, 10.0));
        assert!(zandatsu_legless_target(false, false, false, false, 5, 0x40000, true, true).is_some());
    }
}
