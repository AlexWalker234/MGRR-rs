//! Raiden (Pl0000) small helpers in `0x00B78F70..0x00B7B440`. Pure functions
//! over offset-named inputs; engine calls come back as values in results.

/// Result of the `+0xA00` mode switchers (`0x00B78F70/B79000/B79090`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ModeChange {
    pub mode_a00: i32,
    /// `0x00EAA6E0(10.0, 0)` is issued.
    pub engine_notify: bool,
    /// The `0x004039A0(mode, ..)` / `0x00DFFB20` / `0x00A8C8B0` refresh runs
    /// (only while `+0x4B0 == 0x11013`).
    pub refresh: bool,
}

/// Original: 0x00B78F70 (Raiden set mode 0), 0x00B79000 (mode 1), 0x00B79090 (mode 2)
pub fn set_mode(current_a00: i32, target: i32, state_4b0: i32) -> ModeChange {
    let mut r = ModeChange { mode_a00: current_a00, ..Default::default() };
    if current_a00 != target {
        r.mode_a00 = target;
        r.engine_notify = true;
        r.refresh = state_4b0 == 0x11013;
    }
    r
}

/// Original: 0x00B79180 (Raiden value below zero test); input is `+4` of the
/// vector returned by `0x008E0CE0`.
pub fn component_negative(v: f32) -> bool {
    v < 0.0
}

/// Original: 0x00B79650 (Raiden pick slot by kind): `+0xC` default, `+0x10`
/// for kind 1, `+0x14` for kind 2.
pub fn pick_by_kind(kind: u8, f0c: u32, f10: u32, f14: u32) -> u32 {
    match kind {
        1 => f10,
        2 => f14,
        _ => f0c,
    }
}

/// Original: 0x00B798A0 (Raiden count down +0x3BE4 to zero)
pub fn countdown_to_zero(timer_3be4: f32, dt: f32) -> f32 {
    if timer_3be4 > 0.0 {
        let t = timer_3be4 - dt;
        if t < 0.0 {
            0.0
        } else {
            t
        }
    } else {
        timer_3be4
    }
}

/// Fields read by `0x00B79F30`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InputMasks {
    pub e18: u32,
    pub e20: u32,
    pub e24: u32,
    pub e50: u32,
    pub e48: u32,
    pub e38: u32,
    pub e08: u32,
    pub e3c: u32,
    pub e58: u32,
    pub e40: u32,
    pub b94: i32,
}

/// Original: 0x00B79F30 (Raiden button mask for logical button id)
pub fn button_mask(m: &InputMasks, id: u32) -> u32 {
    match id {
        5 => m.e18,
        6 => m.e20,
        7 => m.e24,
        8 => m.e50,
        9 if m.b94 == 0 => m.e48,
        10 => m.e38,
        0xC => m.e08,
        0xD => m.e3c,
        0xE => m.e58,
        0xF => 8,
        0x10 => 1,
        0x11 => 0x200,
        0x12 => 0x100,
        0x13 => 0x8000,
        0x16 if m.b94 != 0 => m.e40,
        _ => 0,
    }
}

/// `+0x13E0/+0x13E4` flag pair and the three timers at `+0x13E8/EC/F0`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HeldFlags {
    pub f13e0: u32,
    pub f13e4: u32,
    pub timers: [f32; 3],
}

/// Original: 0x00B7A090 (Raiden timed flag latch); `dt` is `+0x910`.
pub fn update_held_flags(s: HeldFlags, dt: f32) -> HeldFlags {
    let mut o = s;
    let snap = s.f13e0;
    for bit in 0..3 {
        let m = 1u32 << bit;
        if snap & m != 0 && o.f13e4 & m == 0 {
            o.f13e4 |= m;
        }
    }
    for bit in 0..3 {
        let m = 1u32 << bit;
        // Bit 0 tests the snapshot, bits 1/2 the live word (as the original).
        let src = if bit == 0 { snap } else { o.f13e0 };
        if src & m == 0 && o.f13e4 & m != 0 {
            o.timers[bit] = -1.0;
        }
        if o.f13e4 & m != 0 {
            o.timers[bit] -= dt;
            if o.timers[bit] < 0.0 {
                // Bit 0 writes back the snapshot with the bit cleared.
                o.f13e0 = if bit == 0 { snap & !m } else { o.f13e0 & !m };
                o.f13e4 &= !m;
            }
        }
    }
    o
}

/// Result of the 15-frame hold counters (`0x00B7A490`, `0x00B7A600`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HoldCount {
    pub counter: i32,
    pub fired: bool,
}

/// Original: 0x00B7A490 (Raiden hold-to-trigger, counter +0xF5C)
pub fn hold_trigger_a(
    f3860: i32,
    f4c: i32,
    f58: i32,
    counter: i32,
    mask_e50: u32,
    mask_cf8: u32,
    mask_cfc: u32,
) -> HoldCount {
    if f3860 != 0 {
        return HoldCount { counter, fired: false };
    }
    if f4c == 0 && f58 == 0 {
        return HoldCount { counter: 0, fired: mask_e50 & mask_cfc != 0 };
    }
    let c = if mask_cf8 & mask_e50 != 0 { counter + 1 } else { 0 };
    HoldCount { counter: c, fired: c == 15 }
}

/// Original: 0x00B7A600 (Raiden hold-to-trigger on the second controller
/// view); `gate` is `e18 == 0 && vtable+0x32C() == 0`.
pub fn hold_trigger_b(gate: bool, f3d3: i32, f3d6: i32, counter: i32, mask_393: u32, mask_33e: u32) -> HoldCount {
    if !gate {
        return HoldCount { counter, fired: false };
    }
    if f3d3 == 0 && f3d6 == 0 {
        return HoldCount { counter: 0, fired: mask_393 & mask_33e != 0 };
    }
    let c = if mask_33e & mask_393 != 0 { counter + 1 } else { 0 };
    HoldCount { counter: c, fired: c > 14 }
}

/// Original: 0x00B7A840 (Raiden combo threshold reached)
pub fn combo_threshold_reached(f3860: i32, f2844: i32) -> bool {
    let need = if f3860 != 0 { 4 } else { 8 };
    need <= f2844
}

/// Original: 0x00B7A8A0 / 0x00B7A920 (Raiden release lock-on); returns how
/// many times `vtable+0x388(0)` is called. `peer` is `None` when
/// `0x00A7C8A0` finds nothing, else the result of its `vtable+0x158`.
pub fn release_calls(engine_flag: bool, peer: Option<i32>) -> u8 {
    if !engine_flag {
        return 2;
    }
    match peer {
        None => 1,
        Some(r) if r != 0 => 1,
        Some(_) => 0,
    }
}

/// Original: 0x00B7AC20 (Raiden snap X/Z onto the guide line). Position is
/// `+0x50..0x58`, line origin `+0xC10..0xC18`, direction `+0xC20..0xC28`.
/// Returns the new `(x, z)`, or `None` when `+0xC00 == 0`.
pub fn snap_to_line(active_c00: i32, pos: [f32; 3], origin: [f32; 3], dir: [f32; 3]) -> Option<(f32, f32)> {
    if active_c00 == 0 {
        return None;
    }
    let t = (dir[1] * (pos[1] - origin[1]) + dir[0] * (pos[0] - origin[0]) + dir[2] * (pos[2] - origin[2]))
        / (dir[1] * dir[1] + dir[0] * dir[0] + dir[2] * dir[2]);
    Some((dir[0] * t + origin[0], origin[2] + dir[2] * t))
}

/// Original: 0x00B7AD00 (Raiden cache linked object's `+0xF4` into `+0x3B60`)
pub fn cache_linked_f4(linked_f4: Option<u32>) -> u32 {
    linked_f4.unwrap_or(0)
}

/// Original: 0x00B7AD20 (Raiden restore `+0x3B60` into the linked object's
/// `+0xF4`); returns the value to store, `None` without a link.
pub fn restore_linked_f4(has_link: bool, cached_3b60: u32) -> Option<u32> {
    if has_link {
        Some(cached_3b60)
    } else {
        None
    }
}

/// Original: 0x00B7AD90 (Raiden motion allows action)
pub fn motion_allows(v330: i32, motion_id: i32, motion_flag: bool) -> bool {
    if v330 != 0 {
        return false;
    }
    if motion_id == 0xE8 && motion_flag {
        return false;
    }
    motion_id != 0xE9
}

/// Writes done by `0x00B7AA80` (end of the slow-motion / zan effect).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ZanEnd {
    /// `core_se_btl_slow_out` is stopped (`+0x3438 != 0`).
    pub stop_slow_se: bool,
    /// `+0x341C`, `+0x343C`, `+0x3454` set to -1.0.
    pub timers_reset: f32,
    pub f3458: i32,
    pub f3438: i32,
    pub f3434: i32,
    /// Global `DAT_01DC08D4`.
    pub global_08d4: i32,
}

/// Original: 0x00B7AA80 (Raiden end zan / slow effect)
pub fn zan_end(f3438: i32) -> ZanEnd {
    ZanEnd { stop_slow_se: f3438 != 0, timers_reset: -1.0, ..Default::default() }
}

/// Writes done by `0x00B7AA00` (start of the zan effect).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ZanStart {
    pub f3458: i32,
    pub global_08d4: i32,
    pub global_08d8: i32,
    /// `core_se_btl_char_zan` is played and `0x00DA9230(1)` called.
    pub play_se: bool,
}

/// Original: 0x00B7AA00 (Raiden start zan effect); `global_bea090` is
/// `DAT_01BEA090`. Returns `None` when bit 0x8000 blocks it.
pub fn zan_start(global_bea090: u32) -> Option<ZanStart> {
    if global_bea090 & 0x8000 != 0 {
        return None;
    }
    Some(ZanStart { f3458: 1, global_08d4: 1, global_08d8: 0, play_se: true })
}

/// Extra rotation applied to the attach matrix built from the `+0x2320` object's
/// `+0x1B0..0x1DC` basis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachTurn {
    None,
    /// `D3DXMatrixRotationX(pi/2)` pre-multiplied
    XHalfPi,
    /// `D3DXMatrixRotationX(pi)` pre-multiplied
    XPi,
}

/// Original: 0x00B7A260 (Raiden attach matrix). `up_dot` is the Y component of
/// the matrix's transformed up axis (after the `+0xF0` normal transform),
/// `fwd_dot` the Y component of its transformed Z axis. The matrix build
/// (`0x00DB6410`) and the D3DX calls stay with the caller.
pub fn attach_turn(up_dot: f32, fwd_dot: f32) -> AttachTurn {
    if up_dot > 0.4 {
        AttachTurn::XHalfPi
    } else if fwd_dot > 0.7 {
        AttachTurn::XPi
    } else {
        AttachTurn::None
    }
}

/// One call or store of [`reset_calls`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ResetCall {
    Vt(u32),
    Set(u32, u32),
    VtI(u32, i32),
    VtF(u32, f32),
}

/// Original: 0x00B7A760 (Raiden reset): vt+0x3F0, `+0x2644 = 0`, vt+0x1D4(1),
/// vt+0x220(10.0), in that order.
pub fn reset_calls() -> [ResetCall; 4] {
    [ResetCall::Vt(0x3F0), ResetCall::Set(0x2644, 0), ResetCall::VtI(0x1D4, 1), ResetCall::VtF(0x220, 10.0)]
}

/// Original: 0x00B7B270 (Raiden turn to lock target). `target_ok` is "the
/// `0x00A81330` / `0x00A7C8A0` target exists and its vt+0x228 returns non-zero";
/// then the caller reads the target point (`0x00C15010`, `0x00A8E880`) and
/// issues vt+0x308 with the returned four arguments.
pub fn turn_to_target(target_ok: bool, a: f32, b: f32, c: f32, d: f32) -> Option<(f32, f32, f32, f32)> {
    target_ok.then_some((a, b, c, d))
}

/// Which model the `0x00B7B440` part edits act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartTarget {
    /// Raiden's own model
    Own,
    /// the linked model at the costume link
    Link,
    /// the object from `0x0085C1B0`
    Obj85C1B0,
    /// the object from `0x004B5380`
    Obj4B5380,
}

/// One mesh-part visibility edit (name, hidden) or virtual call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartOp {
    Edit(PartTarget, &'static str, bool),
    Vt(PartTarget, u32),
}

fn dam_set(t: PartTarget, h0: bool, h1: bool, h2: bool, v: &mut Vec<PartOp>) {
    v.push(PartOp::Edit(t, "_dam0", h0));
    v.push(PartOp::Edit(t, "_dam1", h1));
    v.push(PartOp::Edit(t, "_dam2", h2));
}

/// Original: 0x00B7B440 (Raiden costume damage parts). Only costume 0xE uses
/// it. `cut` selects the cut-body set; `blood_side` swaps `_dam1` / `_dam2`;
/// `has_link` adds the linked-model edits. `"<DAT_0163ef94>"` is the part name
/// string stored at that exe address.
pub fn damage_parts(costume: i32, cut: bool, blood_side: bool, has_link: bool) -> Vec<PartOp> {
    let mut v = Vec::new();
    if costume != 0xE {
        return v;
    }
    if !cut {
        dam_set(PartTarget::Own, true, false, false, &mut v);
        if has_link {
            dam_set(PartTarget::Link, true, false, false, &mut v);
            v.push(PartOp::Vt(PartTarget::Link, 0x1C));
            dam_set(PartTarget::Link, true, false, false, &mut v);
        }
        v.push(PartOp::Edit(PartTarget::Own, "<DAT_0163ef94>", false));
        v.push(PartOp::Edit(PartTarget::Own, "eye_blow", false));
    } else {
        let (h1, h2) = if blood_side { (false, true) } else { (true, false) };
        dam_set(PartTarget::Own, false, h1, h2, &mut v);
        if has_link {
            dam_set(PartTarget::Obj85C1B0, false, h1, h2, &mut v);
            dam_set(PartTarget::Obj4B5380, false, h1, h2, &mut v);
            v.push(PartOp::Vt(PartTarget::Obj4B5380, 0x20));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_and_masks() {
        let r = set_mode(0, 1, 0x11013);
        assert!(r.engine_notify && r.refresh && r.mode_a00 == 1);
        assert!(!set_mode(2, 2, 0x11013).engine_notify);
        let m = InputMasks { e50: 5, e48: 7, e40: 9, b94: 1, ..Default::default() };
        assert_eq!(button_mask(&m, 8), 5);
        assert_eq!(button_mask(&m, 9), 0);
        assert_eq!(button_mask(&m, 0x16), 9);
        assert_eq!(button_mask(&m, 0x11), 0x200);
    }

    #[test]
    fn timers_and_holds() {
        assert_eq!(countdown_to_zero(0.5, 1.0), 0.0);
        assert_eq!(countdown_to_zero(3.0, 1.0), 2.0);
        let s = update_held_flags(HeldFlags { f13e0: 1, timers: [5.0; 3], ..Default::default() }, 1.0);
        assert_eq!(s.f13e4, 1);
        let s = update_held_flags(HeldFlags { f13e0: 0, f13e4: 1, ..Default::default() }, 1.0);
        assert_eq!((s.f13e0, s.f13e4), (0, 0));
        let h = hold_trigger_a(0, 1, 0, 14, 1, 1, 0);
        assert!(h.fired && h.counter == 15);
        assert!(!hold_trigger_a(1, 1, 0, 14, 1, 1, 0).fired);
        assert!(hold_trigger_b(true, 1, 0, 14, 1, 1).fired);
    }

    #[test]
    fn misc() {
        assert!(combo_threshold_reached(1, 4) && !combo_threshold_reached(0, 7));
        assert_eq!((release_calls(false, None), release_calls(true, Some(0))), (2, 0));
        let p = snap_to_line(1, [3.0, 0.0, 5.0], [0.0; 3], [1.0, 0.0, 0.0]).unwrap();
        assert_eq!(p, (3.0, 0.0));
        assert!(!motion_allows(0, 0xE9, false) && motion_allows(0, 1, false));
        assert!(zan_start(0x8000).is_none() && zan_end(1).stop_slow_se);
    }

    #[test]
    fn b7a_tail_helpers() {
        assert_eq!(attach_turn(0.5, 0.9), AttachTurn::XHalfPi);
        assert_eq!(attach_turn(0.1, 0.9), AttachTurn::XPi);
        assert_eq!(attach_turn(0.1, 0.1), AttachTurn::None);
        assert_eq!(reset_calls()[1], ResetCall::Set(0x2644, 0));
        assert!(turn_to_target(false, 0.0, 0.0, 0.0, 0.0).is_none());
        assert!(damage_parts(0xD, true, false, true).is_empty());
        let own = PartTarget::Own;
        assert_eq!(
            damage_parts(0xE, true, false, false),
            vec![PartOp::Edit(own, "_dam0", false), PartOp::Edit(own, "_dam1", true), PartOp::Edit(own, "_dam2", false)]
        );
        let p = damage_parts(0xE, false, false, true);
        assert_eq!(p[6], PartOp::Vt(PartTarget::Link, 0x1C));
        assert_eq!(p.last(), Some(&PartOp::Edit(own, "eye_blow", false)));
    }
}
