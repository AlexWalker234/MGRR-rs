//! `Em0030Wire`: the object the Gekko throws at Raiden (`0x5000A`) and that
//! then holds and pulls him. Behaviour from the exe (`docs/re/r00_level.md`,
//! Gekko sections); the world is not wired to it yet (no entity, no hit
//! body), so this module is the pure rules, a step machine and tests.
//!
//! The wire is a small object of its own: created by `0x00B68250` at the
//! Gekko's link (Raiden), it has an action (`+0x618`: 0 idle, 1 hold, 2
//! pull, 3 set by hit kind `0x33`, never handled by its update) and a step
//! (`+0x61C`). Its update (`0x00B70D90`) takes the frame time and runs the
//! hold (`0x00B684E0`) or the pull (`0x00B68620`). Both play paired units of
//! the wire's animation map *on the linked object* (`0x00AA4520`).

/// Original: 0x00B68250 (create the wire): the spawn id passed to the
/// object factory (`0x00A82090("Em0030Wire", ...)`).
pub const SPAWN_ID: u32 = 0x3030B;
/// Original: 0x00B66A90 (drop the wire): the class id the Gekko's link must
/// carry for the wire to be released (`0x3030A`).
pub const LINK_CLASS_ID: u32 = 0x3030A;

/// The wire's action (`+0x618`), set with `0x00A8CAF0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WireAction {
    #[default]
    Idle,
    /// Thrown: the hold loop (`0x00B684E0`).
    Hold,
    /// Raiden caught: the pull (`0x00B68620`).
    Pull,
    /// Set by a link with hit kind `0x33`; the update does nothing with it.
    Kind33,
}

/// Original: 0x00B62BA0 (Em0030Wire vt+0x40, startup): the numbers it sets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Startup {
    /// `0x00A92FB0(2)` (time group) and `0x00E08640(2)`.
    pub collision_group: u32,
    /// `+0x640`.
    pub mode: u32,
    /// `0x00A8E4D0(first, second)`: the pair of vectors `+0x694` / `+0x6A4`
    /// (the original registers them as the capsule; *meaning inferred*).
    pub vec_a: [f32; 3],
    pub vec_b: [f32; 3],
}

/// Original: 0x00B62BA0 (Em0030Wire vt+0x40, startup). The base start must
/// succeed (`0x00A98340`), else the object is not created.
pub const STARTUP: Startup = Startup { collision_group: 2, mode: 2, vec_a: [0.2, 3.0, 2.0], vec_b: [0.9, 1.2, 1.1] };

/// Original: 0x00B62C70 (Em0030Wire vt+0x14C, "can take a hit kind"): only
/// kinds `0x32` / `0x33`, and only while the wire is linked to a live
/// object.
pub fn can_take_hit_kind(kind: u32, linked: bool) -> bool {
    matches!(kind, 0x32 | 0x33) && linked
}

/// Original: 0x00B62CB0 (Em0030Wire vt+0x150, "start a hit kind"): with an
/// attacker the link is replaced by it; kind `0x32` puts the wire in its
/// pull, `0x33` in action 3. Returns the new action, if any. Without an
/// attacker nothing happens.
pub fn start_hit_kind(kind: u32, has_attacker: bool) -> Option<WireAction> {
    if !has_attacker {
        return None;
    }
    match kind {
        0x32 => Some(WireAction::Pull),
        0x33 => Some(WireAction::Kind33),
        _ => None,
    }
}

/// The hit record the wire's attack builder fills (`0x00B682C0`); only the
/// fields the exe sets are here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WireHit {
    /// `[0]`: the hit kind the record carries (grab 200, knock-back 0xC9).
    pub kind: i32,
    /// Byte `+0x11`: attack level.
    pub level: u8,
    /// Words `[0x23]` / `[0x24]` (flag sets, OR-ed in).
    pub flags_a: u32,
    pub flags_b: u32,
    /// `[1]`, `[2]`, `[3]` (all 1) and the byte `+0x10` (0) of the grab
    /// record; the knock-back leaves them alone.
    pub grab_fields: Option<[u32; 3]>,
    /// The source `[5]` is the wire itself (`+0x4F0`) for the grab and the
    /// Gekko for the knock-back.
    pub source_is_wire: bool,
}

/// Original: 0x00B682C0 (Em0030Wire vt+0x130, hit record): the wire's hit
/// kind `0x16` is a 200 grab (level 3, flag `0x2000`), kind `0x17` the
/// `0xC9` knock-back (flags `0x20000000` / `0x40000` and `0x2000000`,
/// level 7). Other kinds fill nothing (`None` here). The original also
/// needs the record pool (`0x00D73030`), the Gekko and its link, else it
/// returns 0.
pub fn hit_record(kind: i16) -> Option<WireHit> {
    match kind {
        0x16 => Some(WireHit { kind: 200, level: 3, flags_a: 0x2000, flags_b: 0, grab_fields: Some([1, 1, 1]), source_is_wire: true }),
        0x17 => Some(WireHit { kind: 0xC9, level: 7, flags_a: 0x2000_0000 | 0x4_0000, flags_b: 0x200_0000, grab_fields: None, source_is_wire: false }),
        _ => None,
    }
}

/// What `0x00B683D0` (Em0030Wire vt+0x1A0, the grab) decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrabOutcome {
    /// Not a grab hit, or one end cannot take kind `0x32`.
    Refused,
    /// Kind `0x32` is started on the Gekko, on Raiden (with the hit's
    /// attacker) and on the wire. *Inferred: the third call is the wire's
    /// own (the decompile shows the called object overwritten).*
    Reserved,
}

/// Original: 0x00B683D0 (Em0030Wire vt+0x1A0, grab): a record of kind 200
/// whose Gekko (`gekko_ok`) and Raiden (`raiden_ok`, he must exist) both
/// take kind `0x32` (`can_take_hit_kind` of each).
pub fn grab(record_kind: i32, gekko_ok: bool, raiden_present: bool, raiden_ok: bool) -> GrabOutcome {
    if record_kind == 200 && gekko_ok && raiden_present && raiden_ok {
        GrabOutcome::Reserved
    } else {
        GrabOutcome::Refused
    }
}

/// What the wire asks of the world in a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmd {
    /// Play this unit of the wire's animation map on the linked object
    /// (`0x00AA4520(unit, link, 0, 0, 1.0, flags, -1.0, 1.0)`); `flags` are
    /// the call's layer flags (`0x8000000` or 0).
    PlayOnLink { unit: u32, flags: u32 },
    /// The wire's own per-frame motion step (vtable `+0x64`).
    Step,
    /// Pull: copy the layer-0 motion frame of the Gekko onto the wire's own
    /// motion player (`0x00407B40` → `0x00407B10`; *which object is read is
    /// inferred: the Gekko*).
    SyncFrameFromGekko,
}

/// The wire's object state.
#[derive(Debug, Clone, Default)]
pub struct Wire {
    pub action: WireAction,
    pub step: u32,
    /// `+0xA04`: the frame time of the wire's time group.
    pub frame_time: f32,
}

/// Original: 0x00B68620 (the wire's pull): the unit and layer flags of each
/// even step: 0 → `0x17F`, 2 → `0x181` (no flags), 4 → `0x182`, 6 → `0x183`.
pub fn pull_unit(step: u32) -> Option<(u32, u32)> {
    match step {
        0 => Some((0x17F, 0x800_0000)),
        2 => Some((0x181, 0)),
        4 => Some((0x182, 0x800_0000)),
        6 => Some((0x183, 0x800_0000)),
        _ => None,
    }
}

impl Wire {
    /// Original: 0x00B70D90 (Em0030Wire vt+0x4C, update): frame time, then
    /// the hold (action 1) or the pull (action 2). `motion_finished` is
    /// `0x00A94CE0(0)` of the wire's own player; `gekko_linked` that the
    /// owner resolves.
    pub fn update(&mut self, frame_time: f32, motion_finished: bool, gekko_linked: bool) -> Vec<Cmd> {
        self.frame_time = frame_time;
        match self.action {
            WireAction::Hold => self.hold(motion_finished),
            WireAction::Pull => self.pull(gekko_linked),
            _ => Vec::new(),
        }
    }

    /// Original: 0x00B684E0 (the wire's hold): unit `0x176` at step 0,
    /// `0x177` at step 2; steps 1 and 3 wait; every pass steps the wire's
    /// motion and a finished motion moves to the next step (steps beyond 3
    /// do nothing).
    pub fn hold(&mut self, motion_finished: bool) -> Vec<Cmd> {
        let mut out = Vec::new();
        match self.step {
            0 => {
                out.push(Cmd::PlayOnLink { unit: 0x176, flags: 0x800_0000 });
                self.step += 1;
            }
            1 | 3 => {}
            2 => {
                out.push(Cmd::PlayOnLink { unit: 0x177, flags: 0x800_0000 });
                self.step += 1;
            }
            _ => return out,
        }
        out.push(Cmd::Step);
        if motion_finished {
            self.step += 1;
        }
        out
    }

    /// Original: 0x00B68620 (the wire's pull): an even step starts its unit
    /// on the linked object and moves on; at every step up to 7 the wire
    /// follows the Gekko's motion frame (with the Gekko present) and steps
    /// its motion. Odd steps only change from outside (the Gekko's tug of
    /// war sets 2, 4 and 6 with `0x00A8CB60`).
    pub fn pull(&mut self, gekko_linked: bool) -> Vec<Cmd> {
        let mut out = Vec::new();
        if self.step > 7 {
            return out;
        }
        if let Some((unit, flags)) = pull_unit(self.step) {
            out.push(Cmd::PlayOnLink { unit, flags });
            self.step += 1;
        }
        if gekko_linked {
            out.push(Cmd::SyncFrameFromGekko);
        }
        out.push(Cmd::Step);
        out
    }

    /// `0x00A8CB60(n)`: set the step (the Gekko's tug of war does it on
    /// itself, on Raiden and on the wire).
    pub fn set_step(&mut self, n: u32) {
        self.step = n;
    }
}

/// Original: 0x00B66A90 (Em0030: drop the wire). With a link: when it is a
/// `0x3030A` object whose own link resolves to Raiden's class, Raiden's
/// `+0x870` is cleared (`0x005FF620`, he is let go); the wire's attach
/// lists are detached (`0x00AC8B20`), the wire ends (`0x00A805F0`) and the
/// Gekko's link is cleared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DropWire {
    pub release_raiden: bool,
    pub end_wire: bool,
}

/// Original: 0x00B66A90. `link_class` is the id of the linked object (None
/// without a link), `raiden_linked` whether that object's link resolves to
/// Raiden's class.
pub fn drop_wire(link_class: Option<u32>, raiden_linked: bool) -> Option<DropWire> {
    let class = link_class?;
    Some(DropWire { release_raiden: class == LINK_CLASS_ID && raiden_linked, end_wire: true })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_kind_gate() {
        assert!(can_take_hit_kind(0x32, true));
        assert!(can_take_hit_kind(0x33, true));
        assert!(!can_take_hit_kind(0x32, false));
        assert!(!can_take_hit_kind(0x34, true));
        assert_eq!(start_hit_kind(0x32, true), Some(WireAction::Pull));
        assert_eq!(start_hit_kind(0x33, true), Some(WireAction::Kind33));
        assert_eq!(start_hit_kind(0x32, false), None);
    }

    #[test]
    fn records() {
        let g = hit_record(0x16).unwrap();
        assert_eq!((g.kind, g.level, g.flags_a), (200, 3, 0x2000));
        assert!(g.source_is_wire);
        let k = hit_record(0x17).unwrap();
        assert_eq!((k.kind, k.level), (0xC9, 7));
        assert_eq!((k.flags_a, k.flags_b), (0x2004_0000, 0x200_0000));
        assert!(hit_record(0x18).is_none());
    }

    #[test]
    fn grab_needs_all_three() {
        assert_eq!(grab(200, true, true, true), GrabOutcome::Reserved);
        assert_eq!(grab(0xC9, true, true, true), GrabOutcome::Refused);
        assert_eq!(grab(200, false, true, true), GrabOutcome::Refused);
        assert_eq!(grab(200, true, false, true), GrabOutcome::Refused);
        assert_eq!(grab(200, true, true, false), GrabOutcome::Refused);
    }

    #[test]
    fn hold_steps() {
        let mut w = Wire { action: WireAction::Hold, ..Default::default() };
        assert_eq!(w.update(1.0, false, true), vec![Cmd::PlayOnLink { unit: 0x176, flags: 0x800_0000 }, Cmd::Step]);
        assert_eq!(w.step, 1);
        // The motion ends: step 2 starts 0x177 on the next pass.
        assert_eq!(w.update(1.0, true, true), vec![Cmd::Step]);
        assert_eq!(w.step, 2);
        assert_eq!(w.update(1.0, false, true)[0], Cmd::PlayOnLink { unit: 0x177, flags: 0x800_0000 });
        assert_eq!(w.step, 3);
        w.update(1.0, true, true);
        assert_eq!(w.step, 4);
        assert!(w.update(1.0, true, true).is_empty());
        assert_eq!(w.step, 4);
    }

    #[test]
    fn pull_follows_gekko() {
        let mut w = Wire { action: WireAction::Pull, ..Default::default() };
        let c = w.update(1.0, false, true);
        assert_eq!(c, vec![Cmd::PlayOnLink { unit: 0x17F, flags: 0x800_0000 }, Cmd::SyncFrameFromGekko, Cmd::Step]);
        assert_eq!(w.step, 1);
        // Odd steps stay until set from outside.
        assert_eq!(w.update(1.0, false, true), vec![Cmd::SyncFrameFromGekko, Cmd::Step]);
        assert_eq!(w.step, 1);
        w.set_step(2);
        assert_eq!(w.update(1.0, false, false)[0], Cmd::PlayOnLink { unit: 0x181, flags: 0 });
        w.set_step(6);
        assert_eq!(w.update(1.0, false, true)[0], Cmd::PlayOnLink { unit: 0x183, flags: 0x800_0000 });
        w.set_step(8);
        assert!(w.update(1.0, false, true).is_empty());
    }

    #[test]
    fn drop_rules() {
        assert_eq!(drop_wire(None, true), None);
        assert_eq!(drop_wire(Some(LINK_CLASS_ID), true), Some(DropWire { release_raiden: true, end_wire: true }));
        assert!(!drop_wire(Some(LINK_CLASS_ID), false).unwrap().release_raiden);
        assert!(!drop_wire(Some(0x1234), true).unwrap().release_raiden);
    }

    #[test]
    fn startup_numbers() {
        assert_eq!(STARTUP.collision_group, 2);
        assert_eq!(STARTUP.vec_a, [0.2, 3.0, 2.0]);
        assert_eq!(STARTUP.vec_b, [0.9, 1.2, 1.1]);
    }
}
