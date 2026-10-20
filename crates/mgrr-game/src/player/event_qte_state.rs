//! `ZangekiEventQte` (child 0x34 of `Zangeki`: enter `0x00BCDBC0`, execute
//! `0x00C05F10`, exit `0x00BCE980`) on the Blade Mode context: the event's
//! flag block `+0xD8..+0xF0`, the per-event slow at the enter, the child
//! request, the `+0x500` / `+0x334` handshake of the executes, and the
//! small Zangeki gates around it (`ZangekiReady` enter `0x00BB8000`, the
//! move request `0x00BD6CA0`, the landing request `0x00BBB430`,
//! `ZangekiChance` execute / exit `0x00BF89B0` / `0x00BCD2C0`).
//!
//! Engine calls (camera, HUD `0x00546E40`, proxy, effects) stay with the
//! caller; these functions return what the exe writes or asks for.

use super::blade_states::{event_kind_330, ZangekiCtx};

/// The event's context fields (`+0xD8..+0x100`, `+0x32C`, `+0x334`) and the
/// globals the event executes flip.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EventQteFields {
    /// `+0xD8`, `+0xDC`, `+0xE0`, `+0xE4`, `+0xE8`, `+0xEC`, `+0xF0`, set
    /// per event by the enter ([`enter_flags`]). `+0xD8` skips the enter's
    /// child request; `+0xDC` is read by `0x00B93090` (Idle 0x3D, not 0x43);
    /// `+0xF0` asks for 0x36.
    pub flags: [bool; 7],
    /// `+0xF4` / `+0xF8` / `+0xFC` / `+0x100`: the two pairs `0x00BFCA80`
    /// copies to Raiden's `[0xF7D]` / `[0xF7E]`; cleared by the exit.
    /// *unresolved*: no writer of them was read.
    pub f4_100: [u32; 4],
    /// `+0x334`: set by `0x00B89DF0` (`MonQteObj`'s hit `0x00538A90`), 0 at
    /// the enter; `0x00BFCA80` holds `+0x500` while it is set.
    pub f334: bool,
    /// `+0x32C`: set to 1 by every event execute's end path and by the
    /// exit's proxy hand-back.
    pub f32c: bool,
    /// `DAT_01BEA9A0`: 1 while an event execute runs, 0 at its end.
    pub running: bool,
    /// `DAT_01BEA060` bit 0x400: set by the enter, cleared by the exit
    /// (which also clears bit 8).
    pub bea060_400: bool,
    /// The execute state's `+0x1E0`: set to 1 by the enter, cleared by
    /// `0x00BFCA80` when it asks its burst.
    pub once_1e0: bool,
}

/// Index of each flag in [`EventQteFields::flags`].
pub const D8: usize = 0;
pub const DC: usize = 1;
pub const E0: usize = 2;
pub const E4: usize = 3;
pub const E8: usize = 4;
pub const EC: usize = 5;
pub const F0: usize = 6;

/// The slow the enter starts for an event.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EnterSlow {
    /// No slow call (events 1, 0xB..0xE, 0x10, 0x11, 0x17, 0x18, or Raiden's
    /// action is not 0x46).
    None,
    /// Only the hold of the running slow's timer (`0x00BBC2A0`; event 3).
    Hold,
    /// The Blade Mode slow `0x00BBC0E0(0.3, 180, 1, ..)` then the hold.
    Blade,
    /// Event 9: `0x00B85350(180, Raiden +0x4068, +0x406C, 1, 0)` then the hold.
    Fixed9,
    /// Events 0x12 / 0x1E / 0x1F / 0x20: Raiden's slow timer `+0x341C` = 1,
    /// `0x00B85350(180, +0x4070, +0x40A0, 1, 0)`, `+0x3428` = 0, the hold.
    Fixed12,
}

/// The enter's per-event flags `[D8, DC, E0, E4, E8, EC, F0]`.
/// Original: 0x00BCDBC0 (the switch on Raiden's event `+0x3DF0`)
pub fn enter_flags(event_330: i32) -> [bool; 7] {
    let set = |l: &[usize]| {
        let mut f = [false; 7];
        for &i in l {
            f[i] = true;
        }
        f
    };
    match event_330 {
        1 => set(&[DC, E0, EC]),
        3..=5 => set(&[E0, F0]),
        6 | 0x13 => set(&[E4, E8]),
        7 => set(&[E0]),
        8 | 0x22 | 0x23 | 0x25 => set(&[DC, E0]),
        9 => set(&[DC]),
        0xA | 0xF | 0x19..=0x1C => set(&[DC, E0, EC, F0]),
        0xB | 0xD | 0xE | 0x10 | 0x17 | 0x18 => set(&[D8, DC, E0, EC, F0]),
        0xC => set(&[D8, DC, E4, E8, EC]),
        0x11 => set(&[D8, DC, E4, E8, EC, F0]),
        0x12 => set(&[E4, E8, F0]),
        0x14 | 0x15 => set(&[E0, F0]),
        0x16 => set(&[DC, E0, F0]),
        0x1D..=0x1F | 0x21 => set(&[DC, E4, E8, EC, F0]),
        0x20 => set(&[DC, E4, E8, EC]),
        0x24 => set(&[DC, E0, EC]),
        _ => [false; 7],
    }
}

/// The enter's slow call per event kind (`+0x330`).
/// Original: 0x00BCDBC0 (the slow calls of the switch)
pub fn enter_slow(event_330: i32) -> EnterSlow {
    match event_330 {
        3 => EnterSlow::Hold,
        9 => EnterSlow::Fixed9,
        0x12 | 0x1E..=0x20 => EnterSlow::Fixed12,
        4..=8 | 0xA | 0xF | 0x13..=0x16 | 0x19..=0x1D | 0x21..=0x25 => EnterSlow::Blade,
        _ => EnterSlow::None,
    }
}

/// The child the enter asks for (`0x00D82BF0`), unless `+0xD8` is set:
/// events 4 / 5 → 0x3D (`ZangekiIdle`), 0x1D → 0x3C, `+0xF0` (not for
/// events 10 / 3) → 0x36, else 0x3D with `+0xDC` (`0x00B93090`), 0x43
/// without.
/// Original: 0x00BCDBC0 (the request), 0x00B93090 (context `+0xDC`)
pub fn enter_child(f: &EventQteFields, event_330: i32) -> Option<u32> {
    if f.flags[D8] {
        return None;
    }
    Some(match event_330 {
        4 | 5 => 0x3D,
        0x1D => 0x3C,
        e if f.flags[F0] && e != 10 && e != 3 => 0x36,
        _ if f.flags[DC] => 0x3D,
        _ => 0x43,
    })
}

/// What the enter leaves for the caller.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EventEnter {
    /// Raiden's kind `+0x40C8` (always 8).
    pub kind_40c8: i32,
    pub slow: EnterSlow,
    pub child: Option<u32>,
}

/// Original: 0x00BCDBC0 (ZangekiEventQte enter, the context part): the
/// flag block and `+0x334` cleared, Raiden's kind `+0x40C8` = 8, the event
/// kind `+0x330` (0x26 unless Raiden's action is 0x46), the per-event
/// flags and slow, `DAT_01BEA060 |= 0x400`, and the child request.
pub fn event_enter(ctx: &mut ZangekiCtx, action_46: bool, event: u32) -> EventEnter {
    ctx.ev.flags = [false; 7];
    ctx.ev.f334 = false;
    ctx.f330 = event_kind_330(action_46, event);
    let slow = if action_46 {
        ctx.ev.flags = enter_flags(ctx.f330);
        enter_slow(ctx.f330)
    } else {
        EnterSlow::None
    };
    ctx.ev.bea060_400 = true;
    ctx.ev.once_1e0 = true;
    EventEnter { kind_40c8: 8, slow, child: enter_child(&ctx.ev, ctx.f330) }
}

/// Original: 0x00BCE980 (ZangekiEventQte exit, the context part): the flag
/// block cleared but `+0xE8` = 1, `+0xF4..+0x100` = 0, Raiden's kind
/// `+0x40C8` = 0 (returned), `+0x330` = 0x26, `+0x500` = 0,
/// `DAT_01BEA060 &= !0x408`. The proxy hand-back (when context `+0x5DC`
/// and the state's `+0x200` are 0) also sets `+0x32C`; it is the caller's.
pub fn event_exit(ctx: &mut ZangekiCtx) -> i32 {
    ctx.ev.flags = [false; 7];
    ctx.ev.flags[E8] = true;
    ctx.ev.f4_100 = [0; 4];
    ctx.f330 = 0x26;
    ctx.f500 = false;
    ctx.ev.bea060_400 = false;
    0
}

/// The event executes `0x00C05F10` dispatches to by `+0x330`
/// (`0x00BFF6B0` for any other kind).
/// Original: 0x00C05F10 (the switch)
pub fn exec_handler(event_330: i32) -> u32 {
    match event_330 {
        1 => 0x00BB_56A0,
        3 => 0x00BF_8BD0,
        4 => 0x00BF_8E60,
        5 => 0x00BF_90C0,
        6 => 0x00BF_9460,
        7 => 0x00BF_9730,
        8 => 0x00BF_9C40,
        9 => 0x00BF_A4F0,
        0xA => 0x00BF_A7C0,
        0xB => 0x00BF_AAC0,
        0xC => 0x00BF_AE40,
        0xD => 0x00BF_B220,
        0xE => 0x00BF_B5A0,
        0xF => 0x00BF_B920,
        0x10 => 0x00BF_BD60,
        0x11 => 0x00BF_C0C0,
        0x12 => 0x00BF_C480,
        0x13 => 0x00BF_C7B0,
        0x14 => 0x00BF_CA80,
        0x15 => 0x00BF_CE20,
        0x16 => 0x00BF_F080,
        0x17 => 0x00BF_D0E0,
        0x18 => 0x00BF_D4B0,
        0x19 => 0x00BF_D870,
        0x1A => 0x00BF_DF60,
        0x1B | 0x1C => 0x00BF_E2D0,
        0x1D => 0x00BF_0C10,
        0x1E => 0x00BF_E5E0,
        0x1F => 0x00BF_E970,
        0x20 => 0x00BF_ED00,
        0x21 => 0x00BF_F3B0,
        0x24 => 0x00BF_DBD0,
        _ => 0x00BF_F6B0,
    }
}

/// Original: 0x00C05F10 (the prelude before the switch): Raiden's
/// `+0x3E24` / `+0x3E40` = 0 and the quaternions `+0x3E30` / `+0x3E50` =
/// identity (the exit-field block), and `+0x500` = 1 when the state's
/// target `+0x30` exists and its `+0x878` is set: `PlayerNullCamera`'s
/// timed mode `0x00B80AC0` sets it at its start when its life `+0x870` is
/// not negative (the object then ends once the life runs out;
/// [`super::zangeki_writers::null_camera_mode2`]).
pub fn exec_prelude(ctx: &mut ZangekiCtx, raiden: &mut super::blade_states::ExitPlayerFields, target_timed: bool) {
    raiden.f3e24 = 0;
    raiden.q3e30 = [0.0, 0.0, 0.0, 1.0];
    raiden.f3e40 = 0;
    raiden.q3e50 = [0.0, 0.0, 0.0, 1.0];
    if target_timed {
        ctx.f500 = true;
    }
}

/// Original: 0x00C05F10 (the tail): with the context's blade length
/// `+0x10C` above 0 the cutter's blades `+0x38C` / `+0x390` that exist get
/// it (`0x005EDC60`). Returns the length per blade.
pub fn exec_tail_lengths(len_10c: f32, has_38c: bool, has_390: bool) -> [Option<f32>; 2] {
    if len_10c > 0.0 {
        [has_38c.then_some(len_10c), has_390.then_some(len_10c)]
    } else {
        [None, None]
    }
}

/// One frame of an event execute's shared flags: `DAT_01BEA9A0` = 1 while
/// it runs; its end path sets `+0x500` = 0, `DAT_01BEA9A0` = 0 and
/// `+0x32C` = 1 (with `0x00D82510(0xB, 100)`, the caller's).
/// Original: 0x00BF8E60, 0x00BF90C0, 0x00BF9C40, 0x00BFCA80, 0x00BFD870,
/// 0x00BFDBD0, 0x00BFDF60, 0x00BFE2D0, 0x00BFE970, 0x00BFED00, 0x00BFF3B0,
/// 0x00BFF6B0 (the `+0x500` / `DAT_01BEA9A0` / `+0x32C` writes)
pub fn exec_flags(ctx: &mut ZangekiCtx, ended: bool) {
    if ended {
        ctx.f500 = false;
        ctx.ev.running = false;
        ctx.ev.f32c = true;
    } else {
        ctx.ev.running = true;
    }
}

/// The hit-stop burst `0x00BFCA80` asks once (`0x00B85350(10, 0.05, 0.05,
/// 0, 0, 0.3)`, Raiden's `[0xD07]` = 1).
pub const BFCA80_BURST: (f32, f32, f32, f32) = (10.0, 0.05, 0.05, 0.3);

/// Original: 0x00BFCA80 (event 0x14 execute, the `+0x500` part): while
/// `+0x334` is set, `+0x500` = 1 and, the first time (the state's `+0x1E0`,
/// set by the enter), the burst is asked; then [`exec_flags`] (the end path
/// clears `+0x500` again). Returns the burst when due.
pub fn bfca80_frame(ctx: &mut ZangekiCtx, ended: bool) -> Option<(f32, f32, f32, f32)> {
    let mut burst = None;
    if ctx.ev.f334 {
        ctx.f500 = true;
        if ctx.ev.once_1e0 {
            ctx.ev.once_1e0 = false;
            burst = Some(BFCA80_BURST);
        }
    }
    exec_flags(ctx, ended);
    burst
}

/// Original: 0x00B89DF0 (Raiden's `+0x7D0` context `+0x334` = 1; called
/// only from `MonQteObj`'s hit check `0x00538A90`, whose decision is
/// [`super::zangeki_writers::mon_qte_hit`]).
pub fn mark_334(ctx: &mut ZangekiCtx) {
    ctx.ev.f334 = true;
}

/// Original: 0x00BB8000 (ZangekiReady enter, first entry: the state's
/// `+0x20` = 0): `ZangekiIdle` (0x3D, priority 100) is asked for Raiden's
/// kind 4 / 0x11 unless the event kind is 0x25, and for event kind 3.
pub fn ready_enter_idle(kind_40c8: i32, f330: i32) -> bool {
    ((kind_40c8 == 4 || kind_40c8 == 0x11) && f330 != 0x25) || f330 == 3
}

/// `ZangekiReady`'s air entry: context `+0x3EC` = 0xB (the fall to resume).
pub const READY_AIR_RESUME: u32 = 0xB;

/// Original: 0x00BD6CA0 (ZangekiMove request, 0x40): not with
/// `DAT_01BEA094 & 0x40000000`, Raiden's kind 8 / 9 / 0xF or a lock-on
/// target (`0x00A81330`); L3 held (`+0xCF8` bit 0x8000 / 0x1000 by the
/// layout `DAT_01B77E30`), standing (`0x00BBB570`) or not entered in the
/// air (`+0x188`), and |stick x + stick y| > 100.
pub fn move_request(bea094: u32, kind_40c8: i32, locked: bool, l3: bool, standing: bool, ctx_188: bool, stick_sum: f32) -> bool {
    bea094 & 0x4000_0000 == 0
        && !matches!(kind_40c8, 8 | 9 | 0xF)
        && !locked
        && l3
        && (standing || !ctx_188)
        && stick_sum.abs() > 100.0
}

/// The context fields `0x00BBB430` tests.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LandingGate {
    pub f2f4: bool,
    pub f2f8: bool,
    /// `+0x2FC`: [`super::blade_states::ZangekiCtx::f2fc`].
    pub f2fc: bool,
    pub f300: bool,
    /// `+0x304`: [`super::blade_states::ZangekiCtx::f304`].
    pub f304: i32,
    pub f5d8: f32,
    pub kind_40c8: i32,
    /// `+0x3C4`: touched down after an air entry.
    pub landed_3c4: bool,
}

/// Original: 0x00BBB430 (Zangeki landing request, 0x3F): every context
/// flag `+0x2F4..+0x300` clear, `+0x304` < 1, `+0x5D8` ≤ 0, Raiden's kind
/// not 8 / 0xF and `+0x3C4` set (cleared when it asks).
pub fn landing_request(g: &mut LandingGate) -> bool {
    let ok = !g.f2f4 && !g.f2f8 && !g.f2fc && !g.f300 && g.f304 < 1 && g.f5d8 <= 0.0 && g.kind_40c8 != 8 && g.kind_40c8 != 0xF && g.landed_3c4;
    if ok {
        g.landed_3c4 = false;
    }
    ok
}

/// The aim pitch limits of `ZangekiChance` / `ZangekiNormal` (`0x00BD5F40`):
/// up 35°, down −40°, or −65° under `ZangekiChance` when an object 0x2070A
/// exists, is of the class `DAT_01B351C0` and `0x00A8CBE0(0x20016)` holds.
/// Original: 0x00BF89B0, 0x00BF1190 (the `0x00BD5F40` arguments)
pub fn aim_limits(chance_2070a: bool) -> (f32, f32) {
    (35.0, if chance_2070a { -65.0 } else { -40.0 })
}

/// Original: 0x00BF89B0 (ZangekiChance execute, the state's `+0x30`
/// timer): at 0 with Raiden's `+0xCFC` bit 0x20 it restarts at 20; it
/// runs down by Raiden's frame step `+0x910` and stops at 0. Returns
/// whether it ran this frame before the step (`0x00BE6620`'s flag).
pub fn chance_timer(t: &mut f32, cfc_20: bool, step: f32) -> bool {
    let was = *t > 0.0;
    if *t == 0.0 && cfc_20 {
        *t = 20.0;
    }
    *t -= step;
    if *t < 0.0 {
        *t = 0.0;
    }
    was
}

/// What `ZangekiChance`'s exit writes on Raiden.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChanceExit {
    /// `+0x341C` (the slow's timer), `+0x40C8` (kind), `+0x4058` = 0.
    pub slow_timer: f32,
    pub kind_40c8: i32,
    pub f4058: u32,
    /// The velocity `+0x890..+0x898` cleared (entered in the air, `+0x188`).
    pub clear_velocity: bool,
}

/// Original: 0x00BCD2C0 (ZangekiChance exit, after its `0x00D82360` gate;
/// then the state hook `0x00BBC7F0`).
pub fn chance_exit(ctx_188: bool) -> ChanceExit {
    ChanceExit { slow_timer: 0.0, kind_40c8: 0, f4058: 0, clear_velocity: ctx_188 }
}

/// Raiden's kinds (`+0x40C8`) for which `Zangeki`'s enter skips the
/// Intercept query and keeps the kind.
pub const ENTER_KEEP_KINDS: [i32; 6] = [0xC, 0xE, 0x12, 0x13, 4, 8];

/// The Intercept query of `Zangeki`'s enter (`0x00C58E90` into `+0x5B8`):
/// half angle π/4, reach context `+0x574` × 1.2 × 30.
pub fn enter_intercept_reach(ctx_574: f32) -> f32 {
    ctx_574 * 1.2 * 30.0
}

/// Original: 0x00BF1210 (Zangeki enter, the child): for kinds outside
/// [`ENTER_KEEP_KINDS`] the Intercept query runs; a hit (`+0x5C4` ≥ 1) or
/// a lock-on target makes the kind 0x14, else `0x00416DB0()` or the slow
/// mode `+0x528` makes it 2. A lock-on target (`0x00A81330`) then forces
/// 0xC. The child by kind: 2 / 5 → 0x30 (`ZangekiChance`), 8 → 0x34
/// (`ZangekiEventQte`), 0xC → 0x42, 0x14 → 0x3E (`ZangekiIntercept`),
/// else 0x41 (`ZangekiNormal`).
pub fn zangeki_enter_child(kind_40c8: i32, intercept_hits: i32, locked: bool, f416db0: bool, ctx_528: bool) -> u32 {
    let mut kind = kind_40c8;
    if !ENTER_KEEP_KINDS.contains(&kind) {
        if intercept_hits >= 1 || locked {
            kind = 0x14;
        } else if f416db0 || ctx_528 {
            kind = 2;
        }
    }
    if locked {
        kind = 0xC;
    }
    match kind {
        2 | 5 => 0x30,
        8 => 0x34,
        0xC => 0x42,
        0x14 => 0x3E,
        _ => 0x41,
    }
}

/// Original: 0x00BF1210 (Zangeki enter, the slow-mode flags `+0x528` /
/// `+0x52C` / `+0x530`): a running slow (Raiden's `[0xD07]` > 0) with
/// `[0xD14]` set → (1, 1, 0); else a running slow or `0x0085C0E0()` = 2 →
/// (1, 0, 1); else (`0x0085C0E0()` = 1, 0, 0).
pub fn zangeki_enter_modes(d07: f32, d14: bool, f85c0e0: i32) -> [bool; 3] {
    if d07 > 0.0 && d14 {
        [true, true, false]
    } else if d07 > 0.0 || f85c0e0 == 2 {
        [true, false, true]
    } else {
        [f85c0e0 == 1, false, false]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_and_child() {
        let mut c = ZangekiCtx::new();
        c.ev.f334 = true;
        // RAY's arm (0x24): Idle via `+0xDC`.
        let e = event_enter(&mut c, true, 0x24);
        assert_eq!((e.kind_40c8, e.slow, e.child), (8, EnterSlow::Blade, Some(0x3D)));
        assert!(!c.ev.f334 && c.ev.bea060_400 && c.f330 == 0x24);
        // The jump (8) and the vault (9): Idle as well.
        assert_eq!(event_enter(&mut c, true, 8).child, Some(0x3D));
        assert_eq!(event_enter(&mut c, true, 9).slow, EnterSlow::Fixed9);
        // `+0xF0` → 0x36; 3 is excepted (`+0xDC` clear → 0x43).
        assert_eq!(event_enter(&mut c, true, 0x14).child, Some(0x36));
        assert_eq!(event_enter(&mut c, true, 3).child, Some(0x43));
        assert_eq!(event_enter(&mut c, true, 4).child, Some(0x3D));
        assert_eq!(event_enter(&mut c, true, 0x1D).child, Some(0x3C));
        // `+0xD8`: no request.
        assert_eq!(event_enter(&mut c, true, 0xB).child, None);
        assert_eq!(event_enter(&mut c, true, 0x1E).slow, EnterSlow::Fixed12);
        assert_eq!(event_enter(&mut c, true, 0xC).slow, EnterSlow::None);
        // Unknown event → 0x25 (flags DC, E0).
        let e = event_enter(&mut c, true, 2);
        assert_eq!((c.f330, e.child), (0x25, Some(0x3D)));
        // Not action 0x46: kind 0x26, no flags → 0x43.
        let e = event_enter(&mut c, false, 0x24);
        assert_eq!((c.f330, e.slow, e.child), (0x26, EnterSlow::None, Some(0x43)));
    }

    #[test]
    fn exit_and_500() {
        let mut c = ZangekiCtx::new();
        event_enter(&mut c, true, 0x14);
        let mut r = super::super::blade_states::ExitPlayerFields { f3e24: 5, q3e30: [1.0; 4], ..Default::default() };
        exec_prelude(&mut c, &mut r, false);
        assert!(!c.f500 && r.f3e24 == 0 && r.q3e30 == [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(bfca80_frame(&mut c, false), None);
        assert!(!c.f500 && c.ev.running);
        mark_334(&mut c);
        assert_eq!(bfca80_frame(&mut c, false), Some(BFCA80_BURST));
        assert!(c.f500 && !c.ev.once_1e0);
        assert_eq!(bfca80_frame(&mut c, false), None);
        assert!(c.f500);
        bfca80_frame(&mut c, true);
        assert!(!c.f500 && !c.ev.running && c.ev.f32c);
        exec_prelude(&mut c, &mut r, true);
        assert!(c.f500);
        assert_eq!(event_exit(&mut c), 0);
        assert!(!c.f500 && c.f330 == 0x26 && c.ev.flags == [false, false, false, false, true, false, false]);
        assert!(!c.ev.bea060_400);
    }

    #[test]
    fn handlers_and_lengths() {
        assert_eq!(exec_handler(0x14), 0x00BF_CA80);
        assert_eq!(exec_handler(0x1C), 0x00BF_E2D0);
        assert_eq!(exec_handler(0x24), 0x00BF_DBD0);
        assert_eq!(exec_handler(0x25), 0x00BF_F6B0);
        assert_eq!(exec_handler(2), 0x00BF_F6B0);
        assert_eq!(exec_tail_lengths(5.0, true, false), [Some(5.0), None]);
        assert_eq!(exec_tail_lengths(0.0, true, true), [None, None]);
    }

    #[test]
    fn gates() {
        assert!(ready_enter_idle(4, 0x26) && !ready_enter_idle(4, 0x25) && ready_enter_idle(0, 3) && !ready_enter_idle(0, 0x24));
        assert!(move_request(0, 0, false, true, true, true, 120.0));
        assert!(!move_request(0, 8, false, true, true, true, 120.0));
        assert!(!move_request(0x4000_0000, 0, false, true, true, true, 120.0));
        assert!(!move_request(0, 0, false, true, false, true, 120.0));
        assert!(move_request(0, 0, false, true, false, false, -120.0));
        assert!(!move_request(0, 0, false, true, true, false, 100.0));
        let mut g = LandingGate { landed_3c4: true, ..Default::default() };
        assert!(landing_request(&mut g) && !g.landed_3c4);
        let mut g = LandingGate { landed_3c4: true, f300: true, ..Default::default() };
        assert!(!landing_request(&mut g) && g.landed_3c4);
        let mut g = LandingGate { landed_3c4: true, kind_40c8: 0xF, ..Default::default() };
        assert!(!landing_request(&mut g));
        let mut g = LandingGate { landed_3c4: true, f5d8: 1.0, ..Default::default() };
        assert!(!landing_request(&mut g));
    }

    #[test]
    fn zangeki_enter() {
        assert_eq!(zangeki_enter_child(0, 0, false, false, true), 0x30);
        assert_eq!(zangeki_enter_child(0, 0, false, false, false), 0x41);
        assert_eq!(zangeki_enter_child(0, 1, false, false, true), 0x3E);
        assert_eq!(zangeki_enter_child(8, 3, false, false, true), 0x34);
        assert_eq!(zangeki_enter_child(8, 0, true, false, true), 0x42);
        assert_eq!(zangeki_enter_child(5, 0, false, false, false), 0x30);
        assert_eq!(enter_intercept_reach(1.0), 36.0);
        assert_eq!(zangeki_enter_modes(1.0, true, 0), [true, true, false]);
        assert_eq!(zangeki_enter_modes(1.0, false, 0), [true, false, true]);
        assert_eq!(zangeki_enter_modes(0.0, false, 2), [true, false, true]);
        assert_eq!(zangeki_enter_modes(0.0, false, 1), [true, false, false]);
        assert_eq!(zangeki_enter_modes(0.0, true, 0), [false, false, false]);
    }

    #[test]
    fn chance() {
        assert_eq!(aim_limits(false), (35.0, -40.0));
        assert_eq!(aim_limits(true), (35.0, -65.0));
        let mut t = 0.0;
        assert!(!chance_timer(&mut t, false, 1.0));
        assert_eq!(t, 0.0);
        assert!(!chance_timer(&mut t, true, 1.0));
        assert_eq!(t, 19.0);
        assert!(chance_timer(&mut t, false, 30.0));
        assert_eq!(t, 0.0);
        let e = chance_exit(true);
        assert_eq!((e.slow_timer, e.kind_40c8, e.clear_velocity), (0.0, 0, true));
    }
}
