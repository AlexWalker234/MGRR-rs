//! The Gekko's zone request (`0x00B68090`, the "turn request" of the
//! notes) and the step logic of the actions `0x40007`, `0x30000` and
//! `0x5000A` (the wire throw), kept pure so they can be tested without a
//! motion library. `Gekko::execute` runs them.

/// Original: 0x00B68090 (Em0030: turn request): the action it asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoneRequest {
    pub action: u32,
    pub param: u32,
    /// `+0xD44` bit `0x4000000` is set after the request.
    pub set_d44_flag: bool,
}

/// The "reaction" action groups the zone request leaves alone: `0x60000`
/// (hits), `0x90000` (leg cut), `0x80000` (death), `0xC0000`, `0xA0000`
/// (grabs).
pub fn is_reaction_group(action: u32) -> bool {
    matches!(action & 0xFFFF_0000, 0x60000 | 0x90000 | 0x80000 | 0xC0000 | 0xA0000)
}

/// Original: 0x00AC81F0 / 0x00AC8270 (sphere test of the Gekko's point
/// against the manager's list of spheres, kind 0): the margin added to each
/// sphere's radius, 0 until the Gekko has been inside (`+0xE68` bit `0x100`),
/// 2.0 while it stays.
pub fn zone_margin(seen: bool) -> f32 {
    if seen {
        2.0
    } else {
        0.0
    }
}

/// Original: 0x00B68090 (Em0030: turn request).
///
/// `blocked` is `+0x4E4` (non-zero → nothing); `seen` the `+0xE68` bit
/// `0x100`; `inside` the sphere test with `zone_margin(seen)`; `bit16`
/// `+0xE68` bit `0x10000`. Returns the new `seen` and the request.
/// Leaving the zone clears `seen`. Entering sets it and asks for `0x40007`
/// (param 0), or `0xB0004` (param 0) with `bit16`, unless in a reaction
/// group. Staying (already seen) asks again: `0xB0004` param 1 with
/// `bit16`, else `0x40007` param 2, not while already in `0x40007` or a
/// reaction group.
pub fn zone_request(blocked: bool, seen: bool, inside: bool, action: u32, bit16: bool) -> (bool, Option<ZoneRequest>) {
    if blocked {
        return (seen, None);
    }
    if !inside {
        return (false, None);
    }
    let ask = |action, param| Some(ZoneRequest { action, param, set_d44_flag: true });
    if !seen {
        if is_reaction_group(action) {
            return (true, None);
        }
        return (true, if bit16 { ask(0xB0004, 0) } else { ask(0x40007, 0) });
    }
    if action == 0x40007 || is_reaction_group(action) {
        return (true, None);
    }
    (true, if bit16 { ask(0xB0004, 1) } else { ask(0x40007, 2) })
}

/// What a frame of `0x00B61230` (action `0x40007`) does.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ZoneStep {
    /// Unit to play (blend in seconds).
    pub play: Option<(u32, f32)>,
    /// The hit stop is armed (`+0x824` = 1, `+0x828` = `0x78`) at step 0.
    pub hit_stop: Option<u32>,
    /// Go back to the combat wait.
    pub set_wait: bool,
    pub next_step: u32,
}

/// Original: 0x00B61230 (Em0030 exec 0x40007). Unit `0x1AA` (blend 1/12) and
/// the hit stop at step 0, which also runs step 1: root motion until the
/// motion ends. Step 2 plays `0x1AB`; step 3 waits while the zone flag
/// (`seen`) stays up; step 4 until the motion ends; step 5 plays `0x1AC`
/// (blend 1/6) and step 6 goes back to the wait when it ends. `finished`
/// is the motion test; `seen` the `+0xE68` bit `0x100`.
pub fn zone_step(step: u32, finished: bool, seen: bool) -> ZoneStep {
    let mut s = ZoneStep { next_step: step, ..Default::default() };
    match step {
        0 => {
            s.play = Some((0x1AA, 1.0 / 12.0));
            s.hit_stop = Some(0x78);
            s.next_step = 1;
            if finished {
                s.next_step = 2;
            }
        }
        1 | 4 if finished => s.next_step = step + 1,
        2 => {
            s.play = Some((0x1AB, 1.0 / 12.0));
            s.next_step = 3;
        }
        3 if !seen => s.next_step = 4,
        5 => {
            s.play = Some((0x1AC, 1.0 / 6.0));
            s.next_step = 6;
        }
        6 if finished => s.set_wait = true,
        _ => {}
    }
    s
}

/// What a frame of `0x00B63370` (action `0x30000`) does.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HoldStep {
    /// Motion rate set (`0x00A96030`): 0 at step 0, 1 at step 2.
    pub rate: Option<f32>,
    /// The waiting timer `[0x248]` runs down by the frame time (steps 0, 1).
    pub tick_timer: bool,
    /// Back to the wait, then the attack cooldown is the interval × 60.
    pub set_wait: bool,
    pub next_step: u32,
}

/// Original: 0x00B63370 (Em0030 exec 0x30000): the held motion. Step 0
/// freezes the motion (rate 0, and the sound state `0x00E2D400`); step 1
/// waits (the step is advanced from outside; *which caller is not traced:
/// the stuck message `0x00B6BB00` only starts the action*); step 2 restores
/// rate 1; step 3 runs the motion out and returns to the wait. Steps 0 and 1
/// also run root motion and the timer.
pub fn hold_step(step: u32, finished: bool) -> HoldStep {
    let mut s = HoldStep { next_step: step, ..Default::default() };
    match step {
        0 => {
            s.rate = Some(0.0);
            s.tick_timer = true;
            s.next_step = 1;
        }
        1 => s.tick_timer = true,
        2 => {
            s.rate = Some(1.0);
            s.next_step = 3;
            if finished {
                s.set_wait = true;
            }
        }
        3 if finished => s.set_wait = true,
        _ => {}
    }
    s
}

/// What a frame of `0x00B6BC60` (action `0x5000A`, the wire throw) does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ThrowStep {
    /// Step 0: create the wire (`0x00B68250`) on the Gekko's link, link it,
    /// give it action 1.
    pub create_wire: bool,
    pub play: Option<u32>,
    /// Step 3 at the end: drop the wire (`0x00B66A90(2)`) and go back to the
    /// wait (no attack cooldown is armed).
    pub drop_and_wait: bool,
    pub next_step: u32,
}

/// Original: 0x00B6BC60 (Em0030 exec 0x5000A: wire throw). Every frame
/// `+0xE68` bit `0x20000000` is set and bit 1 of the byte `[0x36D]`. Step 0
/// creates the wire and plays `0x173` (blend 1/12); step 1 runs it out;
/// step 2 plays `0x174`; step 3 runs it out, then drops the wire and waits.
/// After the switch, with a look target and motion flag 0 up, the Gekko
/// turns toward it (0.03, 0.1°, 5°).
pub fn throw_step(step: u32, finished: bool) -> ThrowStep {
    let mut s = ThrowStep { next_step: step, ..Default::default() };
    match step {
        0 => {
            s.create_wire = true;
            s.play = Some(0x173);
            s.next_step = 1;
            if finished {
                s.next_step = 2;
            }
        }
        1 if finished => s.next_step = 2,
        2 => {
            s.play = Some(0x174);
            s.next_step = 3;
            if finished {
                s.drop_and_wait = true;
            }
        }
        3 if finished => s.drop_and_wait = true,
        _ => {}
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zone_enter_and_stay() {
        // Outside: seen cleared.
        assert_eq!(zone_request(false, true, false, 0x40000, false), (false, None));
        // Entering from the wait.
        let (seen, r) = zone_request(false, false, true, 0x40000, false);
        assert!(seen);
        assert_eq!(r, Some(ZoneRequest { action: 0x40007, param: 0, set_d44_flag: true }));
        // Entering with bit 16.
        let (_, r) = zone_request(false, false, true, 0x40000, true);
        assert_eq!(r.unwrap().action, 0xB0004);
        assert_eq!(r.unwrap().param, 0);
        // Entering during a hit reaction: seen set, no request.
        assert_eq!(zone_request(false, false, true, 0x60001, false), (true, None));
        // Staying: asks again with param 2 / 1, but not from 0x40007.
        assert_eq!(zone_request(false, true, true, 0x40000, false).1.unwrap().param, 2);
        assert_eq!(zone_request(false, true, true, 0x40000, true).1.unwrap().param, 1);
        assert_eq!(zone_request(false, true, true, 0x40007, false).1, None);
        assert_eq!(zone_request(false, true, true, 0xA0002, false).1, None);
        // Blocked: no change at all.
        assert_eq!(zone_request(true, true, true, 0x40000, false), (true, None));
        assert_eq!(zone_margin(false), 0.0);
        assert_eq!(zone_margin(true), 2.0);
    }

    #[test]
    fn zone_action_steps() {
        let s = zone_step(0, false, true);
        assert_eq!((s.play, s.hit_stop, s.next_step), (Some((0x1AA, 1.0 / 12.0)), Some(0x78), 1));
        assert_eq!(zone_step(1, true, true).next_step, 2);
        assert_eq!(zone_step(1, false, true).next_step, 1);
        assert_eq!(zone_step(2, false, true).play.unwrap().0, 0x1AB);
        assert_eq!(zone_step(3, false, true).next_step, 3);
        assert_eq!(zone_step(3, false, false).next_step, 4);
        assert_eq!(zone_step(4, true, false).next_step, 5);
        assert_eq!(zone_step(5, false, false).play.unwrap().0, 0x1AC);
        assert!(zone_step(6, true, false).set_wait);
        assert!(!zone_step(6, false, false).set_wait);
    }

    #[test]
    fn hold_action_steps() {
        let s = hold_step(0, false);
        assert_eq!((s.rate, s.next_step, s.tick_timer), (Some(0.0), 1, true));
        assert_eq!(hold_step(1, true).next_step, 1);
        let s = hold_step(2, false);
        assert_eq!((s.rate, s.next_step), (Some(1.0), 3));
        assert!(!hold_step(3, false).set_wait);
        assert!(hold_step(3, true).set_wait);
    }

    #[test]
    fn throw_steps() {
        let s = throw_step(0, false);
        assert!(s.create_wire);
        assert_eq!((s.play, s.next_step), (Some(0x173), 1));
        assert_eq!(throw_step(1, true).next_step, 2);
        assert_eq!(throw_step(2, false).play, Some(0x174));
        assert!(throw_step(3, true).drop_and_wait);
        assert!(!throw_step(3, false).drop_and_wait);
    }

    #[test]
    fn reaction_groups() {
        for a in [0x60000, 0x60004, 0x90000, 0x80003, 0xC0001, 0xA0002] {
            assert!(is_reaction_group(a), "{a:#x}");
        }
        assert!(!is_reaction_group(0x40000));
        assert!(!is_reaction_group(0xB0004));
    }
}
