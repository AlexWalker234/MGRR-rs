//! The Blade Mode context's remaining writers (`docs/blademode.md`, "Event
//! QTE context and the `+0x500` handshake"):
//!
//! * `+0x2FC` (a lock the landing request `0x00BBB430` waits for):
//!   `ZangekiOnParts` enter `0x00BB75F0` sets it; `ZangekiIntercept` init
//!   `0x00BCFB70`, its execute's timer `0x00BFF980` and its exit
//!   `0x00BB6B30` clear it.
//! * `+0x304`: the root execute `0x00BD2570` counts it down and then clears
//!   it every frame; no writer of a positive value was read.
//! * `+0x334` (the event QTE's hit handshake): `MonQteObj`'s hit check
//!   `0x00538A90` calls `0x00B89DF0` on the player.
//! * `+0x878` of the event's target: `PlayerNullCamera`'s timed mode
//!   `0x00B80AC0`.
//! * The per-event fixed slows of the event QTE enter `0x00BCDBC0`
//!   (`0x00B85350`, events 9 / 0x12 / 0x1E..0x20).
//! * `ZangekiHold`'s exit `0x00BB5E40` (which slots stop, with which fade).
//!
//! Engine calls (camera, BGM, effects, the proxy) are returned as plan
//! values; the caller performs them.

use super::blade::{Blade, BladeParams};
use super::blade_states::ZangekiCtx;
use super::event_qte_state::EnterSlow;
use crate::blade::slow::Slow;

// ---------------------------------------------------------------------------
// Event QTE enter slows
// ---------------------------------------------------------------------------

/// `_LAB_0163B728`: the ease of the enter's fixed slows.
pub const FIXED_EASE: f32 = 0.1;
/// The fixed slows' length (frames).
pub const FIXED_FRAMES: f32 = 180.0;

/// Starts the event QTE enter's slow for its event kind.
///
/// * `Blade`: the Blade Mode slow (`0x00BBC0E0`, the port's
///   [`Blade::arm_slow`] with `blade_ease`).
/// * `Fixed9`: `0x00B85350(180, +0x4068, +0x406C, 1, 0, 0.1)`: the strong
///   rates, the chance flag, no 斬 display.
/// * `Fixed12` (0x12, 0x1E..0x20): the slow's timer `+0x341C` = 1 first (so
///   the start always replaces the running slow), `0x00B85350(180, +0x4070,
///   +0x40A0, 1, 0, 0.1)` (the chance player rate, the event window's rate
///   as the world rate), then the current world rate `+0x3428` = 0.
/// * `Hold` / `None`: no start. The hold of the running slow's timer
///   (`0x00BBC2A0`, also after `Blade` / `Fixed*`) is not modelled on the
///   event path.
///
/// Original: 0x00BCDBC0 (the slow calls), 0x00B85350
pub fn apply_enter_slow(kind: EnterSlow, blade: &Blade, params: &BladeParams, slow: &mut Slow, blade_ease: f32) {
    match kind {
        EnterSlow::Blade => blade.arm_slow(params, slow, blade_ease),
        EnterSlow::Fixed9 => {
            let (player, world) = params.rates[1];
            slow.start(FIXED_FRAMES, player, world, true, FIXED_EASE);
        }
        EnterSlow::Fixed12 => {
            slow.timer = 1.0;
            slow.start(FIXED_FRAMES, params.rates[2].0, params.event_window.rate, true, FIXED_EASE);
            slow.world = 0.0;
        }
        EnterSlow::Hold | EnterSlow::None => {}
    }
}

// ---------------------------------------------------------------------------
// +0x334: MonQteObj's hit check
// ---------------------------------------------------------------------------

/// `ba00d8` (`+0x4B0`): its cut sets the event's `+0x334`.
pub const MON_QTE_CUT_ID: u32 = 0xF_00D8;
/// Ids that do not break on a flag-0x10000 hit (`ba5010`, `em01b7`).
pub const MON_QTE_NO_BREAK: [u32; 2] = [0xF_5010, 0x2_01B7];
/// Hit kinds (the record's first word) that deal no damage.
pub const MON_QTE_SKIP_KINDS: [u32; 5] = [0, 1, 2, 0x1B0, 0x147];
/// The hit info's flag that breaks the object (`local_1d0 & 0x10000`).
pub const MON_QTE_BREAK_FLAG: u32 = 0x1_0000;

/// One hit record of the object's list (stride 0x150).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MonQteRecord {
    /// `+4`: the record's priority.
    pub priority: i32,
    /// The copied record's first word (`0x0043E160`).
    pub kind: u32,
    /// `0x00A98220` found the attack's info.
    pub has_info: bool,
    /// The info's cut word (`local_1CC`) is set.
    pub cut_word: bool,
    /// The info's flags (`local_1D0`).
    pub flags: u32,
}

/// What `0x00538A90` does with the chosen record.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MonQteHit {
    /// The index of the record taken (the last one of the highest priority
    /// at or above −1).
    pub record: Option<usize>,
    /// The damage call (`vtable +0x198`) with its flag word: 1, or 0x101
    /// when the hit cuts. `+0x914` gets the hit's yaw (caller).
    pub damage: Option<u32>,
    /// The cut request `0x00A8E5D0`.
    pub cut: bool,
    /// The break: `0x005349D0(10, ..)`, `vtable +0x20`, `+0x4E4` = 1.
    pub broken: bool,
    /// `0x00B89DF0` on the player: the Blade Mode context's `+0x334` = 1
    /// (when the player's `+0x7D0` is a `StateMachineContextPl0010`).
    pub mark_334: bool,
}

/// `MonQteObj`'s hit check (its vtable `0x0167E7D4` slot `+0x48`,
/// `0x0053B050`): `+0x684` = 0, the hit list is collected (`0x00AC2080`),
/// and unless the object is broken (`+0x4E4`) the record with the highest
/// priority is taken. Its kind (unless 0 / 1 / 2 / 0x1B0 / 0x147) deals
/// damage, flagged 0x101 when the attack info has the cut word without
/// the break flag; such a cut asks the cut request and, for `ba00d8`, the
/// player's `+0x334`. A break-flag hit (not `ba5010` / `em01b7`) breaks
/// the object and also sets `+0x334`. Returns the plan; the return value
/// of the exe is `damage.is_some()`.
///
/// For a skipped kind the exe reads the info's flags without having
/// asked for them (a stale local); the port takes the record's flags
/// (*inferred*).
///
/// Original: 0x00538A90, 0x00B89DF0
pub fn mon_qte_hit(id: u32, broken_4e4: bool, records: &[MonQteRecord], player: bool) -> MonQteHit {
    let mut out = MonQteHit::default();
    if broken_4e4 {
        return out;
    }
    let mut best = -1;
    for (i, r) in records.iter().enumerate() {
        if best <= r.priority {
            out.record = Some(i);
            best = r.priority;
        }
    }
    let Some(i) = out.record else { return out };
    let r = records[i];
    let mut cuts = false;
    if !MON_QTE_SKIP_KINDS.contains(&r.kind) {
        cuts = r.has_info && r.cut_word && r.flags & MON_QTE_BREAK_FLAG == 0;
        out.damage = Some(if cuts { 0x101 } else { 1 });
    }
    if r.cut_word && cuts {
        out.cut = true;
        if id == MON_QTE_CUT_ID && player {
            out.mark_334 = true;
        }
    }
    if !MON_QTE_NO_BREAK.contains(&id) && r.flags & MON_QTE_BREAK_FLAG != 0 {
        out.broken = true;
        if player {
            out.mark_334 = true;
        }
    }
    out
}

// ---------------------------------------------------------------------------
// +0x878: PlayerNullCamera's timed mode
// ---------------------------------------------------------------------------

/// `PlayerNullCamera`'s fields read by its mode 2.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct NullCamTimed {
    /// `+0x61C`: 0 not started, 1 running.
    pub phase_61c: u32,
    /// `+0x870`: life in frames (negative: endless).
    pub life_870: f32,
    /// `+0x878`: the life counts (set at the start when the life is not
    /// negative). The event QTE dispatch `0x00C05F10` sets the context's
    /// `+0x500` while its target has it.
    pub timed_878: bool,
}

/// What a frame of mode 2 asks for.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct NullCamStep {
    /// `0x00A9E290(DAT_01641BDC, 0, 0, 1, 0, −1, 1)` at the start.
    pub start_motion: bool,
    /// The frame ran (motion step `0x00E26E90` / `0x00E22F10(0)` when a
    /// model exists, `vtable +0x64`).
    pub ran: bool,
    /// The life ran out: `0x00A8CAF0(0, 0, 0, 0)` (the object ends).
    pub end: bool,
}

/// `PlayerNullCamera`'s update (vtable `0x01666E34` slot `+0x4C`,
/// `0x00BA86D0`: the head `0x00A8B7F0`, then by `+0x618` mode 1
/// `0x00B80A20`, mode 2 this). The first frame starts the motion and sets
/// `+0x878` unless the life is negative; every frame of phase 0 / 1 the
/// life drops by the frame time (`DAT_01BE942C`) and a timed object ends
/// once it is below 0.
///
/// Original: 0x00B80AC0
pub fn null_camera_mode2(s: &mut NullCamTimed, frame: f32) -> NullCamStep {
    let mut out = NullCamStep::default();
    match s.phase_61c {
        0 => {
            out.start_motion = true;
            s.phase_61c = 1;
            s.timed_878 = s.life_870 >= 0.0;
        }
        1 => {}
        _ => return out,
    }
    out.ran = true;
    s.life_870 -= frame;
    out.end = s.timed_878 && s.life_870 < 0.0;
    out
}

// ---------------------------------------------------------------------------
// +0x2FC / +0x304
// ---------------------------------------------------------------------------

/// `ZangekiIntercept`'s state fields.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct InterceptState {
    /// `+0x30`: the no-target timer (300 frames at the init).
    pub timer_30: f32,
    /// `+0x34`: manual aim (a right-stick push past 100).
    pub manual_34: bool,
    /// `+0x38`: the exit's blade-length reset (0 at the init).
    pub f38: bool,
}

/// The init's engine calls.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct InterceptInit {
    /// Raiden's kind `+0x40C8`.
    pub kind_40c8: i32,
    /// `0x00B92D70` and "bgm_Zangeki_SP_Enter" (context `+0x4C4` was not 1;
    /// it becomes 1).
    pub sp_bgm: bool,
    /// The child asked (`0x00D82BF0`).
    pub child: u32,
}

/// `0x00BCFB70`'s Blade Mode slow: `0x00BBC0E0(0.1, 180, 1, 0.1)` then the
/// hold `0x00BBC2A0`.
pub const INTERCEPT_SLOW: (f32, f32) = (0.1, 180.0);
/// The init's timer.
pub const INTERCEPT_TIMER: f32 = 300.0;

/// Original: 0x00BCFB70 (ZangekiIntercept init): kind 0x14, the SP BGM
/// unless already playing (`+0x4C4` = 1), the slow ([`INTERCEPT_SLOW`]),
/// child 0x43, context `+0x2FC` = 0, `+0x34` = 0, `+0x30` = 300, `+0x38` = 0.
pub fn intercept_init(ctx: &mut ZangekiCtx, s: &mut InterceptState, bgm_4c4: &mut u32) -> InterceptInit {
    let sp_bgm = *bgm_4c4 != 1;
    if sp_bgm {
        *bgm_4c4 = 1;
    }
    ctx.f2fc = false;
    *s = InterceptState { timer_30: INTERCEPT_TIMER, manual_34: false, f38: false };
    InterceptInit { kind_40c8: 0x14, sp_bgm, child: 0x43 }
}

/// Original: 0x00BFF980 (the no-target branch): with no held target, no
/// listed one and no kept point the pitch goes to −10° (`0x00B8BB40`,
/// caller) and, unless `DAT_01D61924` is set, the timer drops by Raiden's
/// frame time `+0x910`; below 0 the context's `+0x2FC` = 0.
pub fn intercept_no_target(ctx: &mut ZangekiCtx, s: &mut InterceptState, d61924: bool, frame_910: f32) {
    if d61924 {
        return;
    }
    s.timer_30 -= frame_910;
    if s.timer_30 < 0.0 {
        ctx.f2fc = false;
    }
}

/// The exit's engine calls.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct InterceptExit {
    /// `Et0006`'s effect scale 1 (`0x005CA330`, when Raiden's `+0x4BC` is
    /// an `Et0006`).
    pub et0006_scale: f32,
    /// `0x005EDC60(3.0)` on the cutters `+0x38C` / `+0x390` (with `+0x38`).
    pub blade_len: Option<f32>,
}

/// Original: 0x00BB6B30 (ZangekiIntercept exit): Raiden's kind 0 and slow
/// timer `+0x341C` = 0, context `+0x2FC` = 0.
pub fn intercept_exit(ctx: &mut ZangekiCtx, s: &InterceptState, kind_40c8: &mut i32, slow: &mut Slow) -> InterceptExit {
    *kind_40c8 = 0;
    slow.timer = 0.0;
    ctx.f2fc = false;
    InterceptExit { et0006_scale: 1.0, blade_len: s.f38.then_some(3.0) }
}

/// `ZangekiOnParts` enter's slow: `0x00B85350(180, 1, 1, 0, 0, 0.1)`, then
/// `0x00B7AA80` stops it at once.
pub const ON_PARTS_SLOW: (f32, f32, f32, f32) = (180.0, 1.0, 1.0, 0.1);

/// Original: 0x00BB75F0 (ZangekiOnParts enter, the context part):
/// `DAT_01BEA060 |= 0x400`, Raiden's kind 0xF, context `+0x2FC` = 1; the
/// slow started at rate 1 and stopped at once (`0x00B7AA80`; returns its
/// slow-out sound). The part type by bone (`+0x38`), the proxy off
/// (`0x008E6D00`, layer 6, gravity off) and Raiden's `+0x3E18..+0x3E20` = 0
/// are the caller's.
pub fn on_parts_enter(ctx: &mut ZangekiCtx, kind_40c8: &mut i32, bea060: &mut u32, slow: &mut Slow) -> bool {
    *bea060 |= 0x400;
    *kind_40c8 = 0xF;
    ctx.f2fc = true;
    let (t, p, w, e) = ON_PARTS_SLOW;
    slow.start(t, p, w, false, e);
    slow.end()
}

/// Original: 0x00BB75F0 (ZangekiOnParts enter, the part type `+0x38`)
///
/// The state's `+0x38` from the context's part bone `+0x408` (written by
/// `0x00BE8F50` from `0x00BF5600`'s bone argument) and the target's object
/// id (`+0x4B0`); 0 without a target or for any other bone. Phase 0xC of the
/// execute (`0x00BFFF20`) reads it: 0xC (no bone) gives the 5-frame camera
/// return, any other type 25; 0xF / 0x10 skip `0x00DA8EA0`.
pub fn on_parts_type(bone_408: i32, target_object: u32) -> u32 {
    match bone_408 {
        -1 => 0xC,
        6 => 1,
        0xE => 0xD,
        0x18 => 0xE,
        0x20 => 6,
        0x26 => 5,
        0x2B => 4,
        0x3A => 8,
        0x110 => match target_object {
            0x20200 => 3,
            0x2020A => 0xB,
            _ => 0,
        },
        0x111 => match target_object {
            0x20200 => 2,
            0x2020A => 10,
            _ => 0,
        },
        0x112 => 7,
        0x114 => 9,
        0x409 => 0xF,
        0x509 | 0x609 => 0x10,
        _ => 0,
    }
}

#[cfg(test)]
mod on_parts_type_tests {
    use super::on_parts_type;

    #[test]
    fn ray01_parts() {
        // RAY's part bones (`boss::part_target`) never give type 0xC.
        let got: Vec<u32> = [6, 0x110, 0x111, 0x3A, 0x20, 0x112, 0x2B, 0x26]
            .iter()
            .map(|&b| on_parts_type(b, 0x20200))
            .collect();
        assert_eq!(got, [1, 3, 2, 8, 6, 7, 4, 5]);
        assert_eq!(on_parts_type(0x110, 0x2020A), 0xB);
        assert_eq!(on_parts_type(-1, 0), 0xC);
        assert_eq!(on_parts_type(0x609, 0), 0x10);
        assert_eq!(on_parts_type(0x111, 0x10010), 0);
    }
}

/// Original: 0x00BD2570 (the `+0x304` part): counted down while above 0,
/// then cleared (the exe writes 0 right after the decrement every frame).
pub fn root_304(ctx: &mut ZangekiCtx) {
    if ctx.f304 > 0 {
        ctx.f304 -= 1;
    }
    ctx.f304 = 0;
}

// ---------------------------------------------------------------------------
// ZangekiHold exit
// ---------------------------------------------------------------------------

/// How the Hold exit stops one of its motion slots.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SlotStop {
    /// `0x00E35DE0(player +0x98, slot, fade)`.
    Fade(f32),
    /// `0x00808650(slot, 10)` (kind 8, event 0xC).
    Event(f32),
    /// Left running.
    Keep,
}

/// Original: 0x00BB5E40 (ZangekiHold exit): with a model, slot `+0x3C`
/// fades over 10 (in Raiden's kind 8 only for event 0xC, through
/// `0x00808650(10)`; other events leave it), `+0x40` stops at once,
/// `+0x44` fades over 10; all three ids become −1.
pub fn hold_exit_plan(kind_40c8: i32, f330: i32) -> [SlotStop; 3] {
    let s3c = if kind_40c8 == 8 {
        if f330 == 0xC {
            SlotStop::Event(10.0)
        } else {
            SlotStop::Keep
        }
    } else {
        SlotStop::Fade(10.0)
    };
    [s3c, SlotStop::Fade(0.0), SlotStop::Fade(10.0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(priority: i32, kind: u32, cut: bool, flags: u32) -> MonQteRecord {
        MonQteRecord { priority, kind, has_info: true, cut_word: cut, flags }
    }

    #[test]
    fn mon_qte_cut_marks_334_for_ba00d8_only() {
        let r = [rec(0, 5, true, 0)];
        let h = mon_qte_hit(MON_QTE_CUT_ID, false, &r, true);
        assert_eq!((h.damage, h.cut, h.mark_334, h.broken), (Some(0x101), true, true, false));
        let h = mon_qte_hit(0x2_0010, false, &r, true);
        assert_eq!((h.cut, h.mark_334), (true, false));
        assert!(!mon_qte_hit(MON_QTE_CUT_ID, true, &r, true).mark_334);
    }

    #[test]
    fn mon_qte_break_and_priority() {
        let r = [rec(3, 5, false, 0), rec(3, 1, false, MON_QTE_BREAK_FLAG), rec(-2, 5, true, 0)];
        let h = mon_qte_hit(0x2_0010, false, &r, true);
        assert_eq!(h.record, Some(1));
        assert_eq!(h.damage, None);
        assert!(h.broken && h.mark_334);
        assert!(!mon_qte_hit(0x2_01B7, false, &r, true).broken);
        assert_eq!(mon_qte_hit(0x2_0010, false, &[], true), MonQteHit::default());
    }

    #[test]
    fn null_camera_timed_life() {
        let mut s = NullCamTimed { life_870: 2.0, ..Default::default() };
        let st = null_camera_mode2(&mut s, 1.0);
        assert!(st.start_motion && st.ran && !st.end && s.timed_878);
        assert!(!null_camera_mode2(&mut s, 1.0).end);
        assert!(null_camera_mode2(&mut s, 1.0).end);
        let mut e = NullCamTimed { life_870: -1.0, ..Default::default() };
        null_camera_mode2(&mut e, 1.0);
        assert!(!e.timed_878 && !null_camera_mode2(&mut e, 1.0).end);
        let mut x = NullCamTimed { phase_61c: 2, ..Default::default() };
        assert_eq!(null_camera_mode2(&mut x, 1.0), NullCamStep::default());
    }

    #[test]
    fn lock_2fc_writers() {
        let mut c = ZangekiCtx::new();
        let mut kind = 0;
        let mut bea = 0;
        let mut slow = Slow::default();
        on_parts_enter(&mut c, &mut kind, &mut bea, &mut slow);
        assert!(c.f2fc && kind == 0xF && bea == 0x400 && slow.timer < 0.0);
        let mut s = InterceptState::default();
        let mut bgm = 0;
        let i = intercept_init(&mut c, &mut s, &mut bgm);
        assert!(!c.f2fc && i.sp_bgm && bgm == 1 && i.child == 0x43 && s.timer_30 == 300.0);
        assert!(!intercept_init(&mut c, &mut s, &mut bgm).sp_bgm);
        c.f2fc = true;
        intercept_no_target(&mut c, &mut s, true, 400.0);
        assert!(c.f2fc);
        intercept_no_target(&mut c, &mut s, false, 299.0);
        assert!(c.f2fc);
        intercept_no_target(&mut c, &mut s, false, 2.0);
        assert!(!c.f2fc);
        c.f2fc = true;
        slow.start(50.0, 0.5, 0.5, false, 0.1);
        let x = intercept_exit(&mut c, &InterceptState { f38: true, ..s }, &mut kind, &mut slow);
        assert!(!c.f2fc && kind == 0 && slow.timer == 0.0 && x.blade_len == Some(3.0));
        c.f304 = 4;
        root_304(&mut c);
        assert_eq!(c.f304, 0);
    }

    #[test]
    fn hold_exit_slots() {
        assert_eq!(hold_exit_plan(0, 0), [SlotStop::Fade(10.0), SlotStop::Fade(0.0), SlotStop::Fade(10.0)]);
        assert_eq!(hold_exit_plan(8, 0xC)[0], SlotStop::Event(10.0));
        assert_eq!(hold_exit_plan(8, 0x24)[0], SlotStop::Keep);
    }

    #[test]
    fn fixed_slows() {
        let p = BladeParams::default();
        let b = Blade::enter(&Slow::default(), &super::super::blade::Energy::new(false, &p, 0));
        let mut s = Slow::default();
        apply_enter_slow(EnterSlow::Fixed9, &b, &p, &mut s, 0.3);
        assert_eq!((s.timer, s.target_player, s.target_world, s.flag, s.ease), (180.0, p.rates[1].0, p.rates[1].1, true, 0.1));
        let mut s = Slow::default();
        s.start(500.0, 0.2, 0.2, false, 0.1);
        apply_enter_slow(EnterSlow::Fixed12, &b, &p, &mut s, 0.3);
        assert_eq!((s.timer, s.target_player, s.target_world, s.world), (180.0, p.rates[2].0, p.event_window.rate, 0.0));
        let mut s = Slow::default();
        apply_enter_slow(EnterSlow::None, &b, &p, &mut s, 0.3);
        assert_eq!(s, Slow::default());
    }
}
