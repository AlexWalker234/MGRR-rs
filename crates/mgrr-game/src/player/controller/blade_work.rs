//! The Raiden "Blade Mode work" helpers of the `raiden pass` (`0x00B89630`
//! .. `0x00B8C730`): pure decisions and small state on the work handle that
//! Raiden keeps at `+0x7D0`, plus the QTE safe-cast rays and the codec-walk
//! checks. Engine calls (ray casts, virtual setters, events) are injected as
//! closures or returned as values; the callers that own them wire these in.
//!
//! `0x00B89800`, `0x00B8A1D0`, `0x00B8A620`, `0x00B8C170`, `0x00B8C2B0`,
//! `0x00B8C600` and `0x00B8C630` (engine-call sequences) are in
//! `controller/blade_resets.rs`; `0x00B7E090`, `0x00B8A040`, `0x00B8A140` and the
//! host form of `0x00B89E20` in `controller/blade_in_out.rs`. Not ported: `0x00B8AF00`
//! (stick yaw, needs the camera matrix builder).

/// A cast request for `0x0090B130`: segment start/end, mask and flags.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CastRay {
    pub from: [f32; 3],
    pub to: [f32; 3],
    /// Hit mask `0xFFFF0006`.
    pub mask: u32,
    /// Cast flags `0x60`.
    pub flags: u32,
}

pub const CAST_MASK: u32 = 0xFFFF_0006;
pub const CAST_FLAGS: u32 = 0x60;

/// Lift of the cast above Raiden's root and of the target (metres).
pub const CAST_LIFT: f32 = 1.5;

/// `0x00B89850` / `0x00B89A20`: the pending QTE position slot (`+0x3E60`
/// and `+0x3E70`): xyz plus w. Taking it always resets it to (0, 0, 0, 1).
pub fn take_pending(slot: &mut [f32; 4]) -> Option<[f32; 4]> {
    let t = *slot;
    *slot = [0.0, 0.0, 0.0, 1.0];
    if t[0] != 0.0 || t[1] != 0.0 || t[2] != 0.0 {
        Some(t)
    } else {
        None
    }
}

/// The forward ray (Raiden, 1.5 m up, to the target lifted 1.5 m) and the
/// return ray (the same segment reversed).
pub fn qte_safe_rays(player: [f32; 3], target: [f32; 4]) -> (CastRay, CastRay) {
    let a = [player[0], player[1] + CAST_LIFT, player[2]];
    let b = [target[0], target[1] + CAST_LIFT, target[2]];
    (
        CastRay { from: a, to: b, mask: CAST_MASK, flags: CAST_FLAGS },
        CastRay { from: b, to: a, mask: CAST_MASK, flags: CAST_FLAGS },
    )
}

/// Original: 0x00B89850 (Pl0000 qteSafeCheckForward / qteSafeCheckReturn)
/// and 0x00B89A20 (qteZangekiSafeCheckForward, slot `+0x3E70`; same body).
/// Takes the pending slot, casts forward and, only if that misses, back; a
/// hit on either returns the position to move Raiden to (the caller runs the
/// virtual setter `+0x7C` with that and `+0x84`'s flag).
pub fn qte_safe_check(
    slot: &mut [f32; 4],
    player: [f32; 3],
    mut cast: impl FnMut(&CastRay) -> bool,
) -> Option<[f32; 4]> {
    let t = take_pending(slot)?;
    let (fwd, back) = qte_safe_rays(player, t);
    if cast(&fwd) || cast(&back) {
        Some(t)
    } else {
        None
    }
}

/// Inputs of `0x00B89630`.
#[derive(Clone, Copy, Debug, Default)]
pub struct QteGateIn {
    /// `+0x4E4` non-zero.
    pub busy_4e4: bool,
    /// `DAT_01BEA060`.
    pub flags_060: u32,
    /// `0x00416910(0x15)` non-zero.
    pub check_15: bool,
    /// `0x0099A2E0()` and `0x00D466F0()` both non-zero.
    pub both_a2e0_d466f0: bool,
    /// `+0x618`.
    pub mode_618: i32,
}

/// Original: 0x00B89630 (QTE start gate). False while `+0x4E4`, any of the
/// bits 0x2000000, 0x40000000, 0x8000000, 0x20000000 of `DAT_01BEA060`, the
/// check 0x15 or the `0x0099A2E0` plus `0x00D466F0` pair hold; otherwise true
/// when `+0x618` is 0 or 2, and for any other value only when it is 3.
pub fn qte_gate(i: &QteGateIn) -> bool {
    const BITS: u32 = 0x2000000 | 0x40000000 | 0x8000000 | 0x20000000;
    if i.busy_4e4 || (i.flags_060 & BITS) != 0 || i.check_15 || i.both_a2e0_d466f0 {
        return false;
    }
    match i.mode_618 {
        0 | 2 => true,
        m => m == 3,
    }
}

/// Inputs of `0x00B89E20` (the Blade Mode allowed test).
#[derive(Clone, Copy, Debug, Default)]
pub struct AllowedIn {
    pub flags_090: u32,
    pub flags_094: u32,
    pub flags_060: u32,
    /// `+0x341C` (hit-stop frames) and `+0x3450`.
    pub hit_frames: f32,
    pub v3450: i32,
    /// State-machine mode (`0x00C13920` vfunc `+0x68`) and `+0x1400`.
    pub mode: i32,
    pub v1400: i32,
    /// The work's `+0x2F0` check came back set (after the `0x00B7A500`
    /// clear); `None` when the work object is missing.
    pub work_busy: Option<bool>,
    pub v3860: i32,
    /// `+0x405C`, `+0x40B8`.
    pub v405c: f32,
    pub v40b8: i32,
    /// `0x00B7A500()` non-zero.
    pub b7a500: bool,
}

/// Original: 0x00B89E20 (Blade Mode allowed; partial: the work's `+0x2F0`
/// side effects, `0x00D82980(0xB)` / `0x00D82DE0`, are the caller's, and
/// `work_busy` is their result).
pub fn blade_allowed(i: &AllowedIn) -> bool {
    if (i.flags_090 & 0x8000) != 0 || (i.flags_090 & 0x10) != 0 {
        return false;
    }
    if (i.flags_094 & 0x20) != 0 && (i.hit_frames <= 0.0 || i.v3450 == 0) {
        return false;
    }
    if i.mode == 5 && i.v1400 != 0 {
        return false;
    }
    if i.work_busy == Some(true) {
        return false;
    }
    if (i.flags_090 & 0x2000_0000) != 0 {
        return true;
    }
    if (i.flags_060 & 0x2000000) == 0 && i.v3860 == 0 && i.v405c <= 0.0 && i.v40b8 == 0 {
        return i.b7a500;
    }
    false
}

/// Original: 0x00B896B0 (partial: the caller then runs the virtual
/// `+0x388(0)`). In mode 5 with the `+0x1400` flag `+0xB74` (index 0x2DD)
/// becomes 1; returns the new value, or `None` when unchanged.
pub fn set_b74_in_mode5(mode: i32, flag_1400: bool) -> Option<i32> {
    if mode == 5 && flag_1400 {
        Some(1)
    } else {
        None
    }
}

/// Original: 0x00B8AAE0 (walk animation id at `+0x1424`): 0x701, 0x730 in
/// mode 2, 0x50C in mode 4, 0x703 while check 0x15 holds (later wins).
pub fn walk_anim_id(mode: i32, check_15: bool) -> u32 {
    let mut id = 0x701;
    if mode == 2 {
        id = 0x730;
    }
    if mode == 4 {
        id = 0x50C;
    }
    if check_15 {
        id = 0x703;
    }
    id
}

/// Original: 0x00B8B5D0 (stick active). Past the dead zone (`+0xD28`
/// against the squared radius `0x14C` of the table at `+0x40D4`) and the two
/// input masks `+0xE48` / `+0xCF8` overlap.
pub fn stick_active(len_sq: f32, dead_radius: f32, mask_e48: u32, mask_cf8: u32) -> bool {
    len_sq > dead_radius * dead_radius && (mask_e48 & mask_cf8) != 0
}

/// Which foot leads in `0x00B8AFD0`: 2 = bone `0x16`, 3 = bone `0x12`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FootPhase {
    Left = 2,
    Right = 3,
}

/// Original: 0x00B8AFD0 (foot phase). Picks the foot from the two foot
/// normals (`n_a` = `+0x40F0`, `n_b` = `+0x4110`). The unit-length copies the
/// original builds are not used by the choice, which reads the raw normals.
pub fn foot_phase(n_a: [f32; 3], n_b: [f32; 3]) -> FootPhase {
    let (az, ay) = (n_a[2], n_a[1]);
    let (bz, by) = (n_b[2], n_b[1]);
    let by_y = || if by.abs() <= ay.abs() { FootPhase::Right } else { FootPhase::Left };
    if bz <= 0.0 || az <= 0.0 {
        if bz <= az {
            if bz >= 0.5 {
                return FootPhase::Left;
            }
        } else if az >= 0.5 {
            return FootPhase::Right;
        }
        by_y()
    } else if by < ay {
        FootPhase::Right
    } else {
        FootPhase::Left
    }
}

/// The foot position `0x00B8AFD0` returns: the chosen bone's position with the
/// height replaced by the root's.
pub fn foot_point(phase: FootPhase, bone16: [f32; 3], bone12: [f32; 3], root_y: f32) -> [f32; 3] {
    let b = match phase {
        FootPhase::Left => bone16,
        FootPhase::Right => bone12,
    };
    [b[0], root_y, b[2]]
}

/// The five hit-stop registers `+0x341C`, `+0x3424`, `+0x3420`, `+0x342C`,
/// `+0x3428`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitStopRegs {
    pub frames: f32,
    pub r3424: f32,
    pub r3420: f32,
    pub r342c: f32,
    pub r3428: f32,
}

/// The slice of the work handle these helpers touch. The work (Raiden's
/// `+0x7D0`) is the Zangeki state context itself
/// (`StateMachineContextPl0010`): index 0xF2 is the context's `+0x3C8`,
/// 0xF8..0xFA its `+0x3E0..+0x3E8`, 0x176 its `+0x5D8`. It lives on
/// [`crate::player::blade_states::ZangekiCtx::work`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Work {
    /// Index 0xF2 (`+0x3C8`): the hit stop is parked.
    pub parked: bool,
    /// Index 0xF8 (`+0x3E0`): a slash's first hit (`SlashFirstHitSlot`,
    /// event 0x13, `0x00B913D0` / `0x00B91AD0`, or `0x00B8BDF0`).
    pub flag_f8: bool,
    /// Indices 0xF3..0xF7.
    pub saved: Option<HitStopRegs>,
    /// Index 0xF9 (`+0x3E4`): a Zandatsu target was created
    /// (`DatsuTargetCreateSlot`, event 0x14, `0x00B91420` / `0x00B91B20`).
    pub flag_f9: bool,
    /// Index 0xFA (`+0x3E8`) and its vector (0x144..0x147, `+0x510`): a
    /// Kogekko ball was slashed (`SlashKogekkoBallSlot`, event 0x1D,
    /// `0x00B91470` / `0x00B91B70` → `0x00B8BE50`).
    pub flag_fa: bool,
    pub vec_fa: [f32; 4],
    /// Indices 0xBD, 0x14A, 0x14B, 0x14C.
    pub v_bd: u32,
    pub v_14a: u32,
    pub v_14b: u32,
    pub v_14c: u32,
}

/// Original: 0x00B8BCD0 (park hit stop). Saves Raiden's five hit-stop
/// registers into the work and sets them to the frozen values (5 frames,
/// rates 1.0). Not re-entrant: a second call overwrites the saved set.
pub fn park_hit_stop(work: &mut Work, regs: &mut HitStopRegs) {
    work.parked = true;
    work.saved = Some(*regs);
    *regs = HitStopRegs { frames: 5.0, r3424: 1.0, r3420: 1.0, r342c: 1.0, r3428: 1.0 };
}

/// Original: 0x00B8BD70 (restore hit stop). Puts the parked registers back,
/// only if parked.
pub fn restore_hit_stop(work: &mut Work, regs: &mut HitStopRegs) {
    if work.parked {
        work.parked = false;
        if let Some(s) = work.saved {
            *regs = s;
        }
    }
}

/// Original: 0x00B8BDF0 (set flag 0xF8, context `+0x3E0`; the same shape
/// as `0x00B8BE20`).
pub fn set_flag_f8(work: &mut Work) {
    work.flag_f8 = true;
}

/// Original: 0x00B8BE20 (set flag 0xF9).
pub fn set_flag_f9(work: &mut Work) {
    work.flag_f9 = true;
}

/// Original: 0x00B8BE50 (set flag 0xFA and copy the 4-float vector).
pub fn set_flag_fa(work: &mut Work, v: [f32; 4]) {
    work.flag_fa = true;
    work.vec_fa = v;
}

/// Original: 0x00B8BB10 (read index 0xBD; 0 without a work).
pub fn read_bd(work: Option<&Work>) -> u32 {
    work.map_or(0, |w| w.v_bd)
}

/// Original: 0x00B8C050 (read index 0x14A, the cut gate input).
pub fn read_14a(work: Option<&Work>) -> u32 {
    work.map_or(0, |w| w.v_14a)
}

/// Original: 0x00B8C220 (either of indices 0x14B / 0x14C is set).
pub fn read_14b_or_14c(work: Option<&Work>) -> bool {
    work.map_or(false, |w| w.v_14c != 0 || w.v_14b != 0)
}

/// Original: 0x00B8C350 (partial: the request itself, `0x005EDC60`, is the
/// caller's). How many times the cutter radius request runs: once per set
/// flag at indices 0xE3 and 0xE4, and only when the virtual `+0x32C` says so.
pub fn cutter_request_count(vf32c: bool, e3: bool, e4: bool) -> u32 {
    if !vf32c {
        return 0;
    }
    e3 as u32 + e4 as u32
}

/// What the codec-walk checks ask for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WalkEvent {
    /// Event 0x22: walk not allowed any more.
    Stop,
    /// Event 0x23.
    Enter,
    /// Event 0x24: too far away.
    TooFar,
    /// Event 0x25: stick lane beyond +200.
    Right,
    /// Event 0x26: stick lane beyond -200.
    Left,
}

/// Original: 0x00B8C660 (codec walk check, after its two virtual calls).
/// `ok` is the `+0x34C` result, `dist_sq` is `+0x568` (index 0x34A), `lane`
/// is index 0x344.
pub fn codec_walk_c660(ok: bool, flags_094: u32, dist_sq: f32, lane: f32) -> Option<WalkEvent> {
    if !ok {
        return Some(WalkEvent::Stop);
    }
    if (flags_094 & 0x4000_0000) == 0 && dist_sq > 90000.0 {
        return Some(WalkEvent::TooFar);
    }
    if (flags_094 & 0x100000) != 0 {
        if lane > 200.0 {
            return Some(WalkEvent::Right);
        }
        if lane < -200.0 {
            return Some(WalkEvent::Left);
        }
    }
    None
}

/// Original: 0x00B8C730 (codec walk check, second variant). Returns the new
/// mode at index 0x187 and the event. Modes 1, 3 and 5 inside 250 m (62 500
/// squared) go to 6 and send 0x23; mode 5 between that and 850 m (722 500
/// squared) goes to 2.
pub fn codec_walk_c730(ok: bool, mode: i32, dist_sq: f32) -> (i32, Option<WalkEvent>) {
    if !ok {
        return (mode, Some(WalkEvent::Stop));
    }
    if matches!(mode, 1 | 3 | 5) && dist_sq < 62500.0 {
        return (6, Some(WalkEvent::Enter));
    }
    if mode == 5 && dist_sq < 722500.0 {
        return (2, None);
    }
    (mode, None)
}

/// Original: 0x00B8A670 (partial: the state resets and event 0xC4 are the
/// caller's). Within 5 m (25 squared) of the partner, the virtual `+0x380`
/// set and the two masks (indices 0x33F / 0x38E) overlapping: the walk ends.
pub fn codec_walk_arrive(dist_sq: f32, vf380: bool, mask_a: u32, mask_b: u32) -> bool {
    dist_sq < 25.0 && vf380 && (mask_a & mask_b) != 0
}

/// Result of `0x00B8A740`'s decisions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SheathVis {
    /// First partner virtual: `+0x1C` when true, `+0x20` when false.
    pub partner_a_on: bool,
    /// Second partner virtual: `+0x1C` when true.
    pub partner_b_on: bool,
    /// Bit 0 of the "saya_arm" part's flags (set = hidden).
    pub saya_arm_flag: bool,
    /// Bit 0 of the partner's "connect" part flags.
    pub connect_flag: bool,
}

/// Original: 0x00B8A740 (partial: the part walk and virtual calls are the
/// caller's). Sheath and arm part visibility from `+0x4C0` bit 0, `+0x13FC`,
/// `+0x1400`, `+0xB74`, anims 0x26 / 0x27 / 0x29 and `DAT_01BEA090` bit 31.
#[allow(clippy::too_many_arguments)]
pub fn sheath_visibility(
    flag_4c0: bool,
    v13fc: i32,
    v1400: i32,
    vb74: i32,
    anim26: bool,
    anim27: bool,
    anim29: bool,
    flags_090: u32,
) -> SheathVis {
    let hidden = !flag_4c0;
    let mut a = v13fc == 0;
    if anim26 && vb74 == 0 {
        a = false;
    }
    if anim27 && vb74 == 1 {
        a = false;
    }
    if v1400 == 1 || hidden {
        a = false;
    }
    let swap = hidden || anim29 || anim27;
    let mut saya = !swap;
    if (flags_090 & 0x8000_0000) != 0 {
        saya = false;
    }
    SheathVis {
        partner_a_on: a,
        partner_b_on: !(hidden || anim27),
        saya_arm_flag: saya,
        connect_flag: swap,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_resets() {
        let mut s = [1.0, 2.0, 3.0, 0.5];
        assert!(take_pending(&mut s).is_some());
        assert_eq!(s, [0.0, 0.0, 0.0, 1.0]);
        assert!(take_pending(&mut s).is_none());
    }

    #[test]
    fn safe_check_short_circuits() {
        let mut s = [4.0, 0.0, 0.0, 1.0];
        let mut n = 0;
        let r = qte_safe_check(&mut s, [0.0; 3], |_| {
            n += 1;
            true
        });
        assert_eq!(r, Some([4.0, 0.0, 0.0, 1.0]));
        assert_eq!(n, 1);
        let mut s = [4.0, 0.0, 0.0, 1.0];
        let mut n = 0;
        assert!(qte_safe_check(&mut s, [0.0; 3], |_| {
            n += 1;
            false
        })
        .is_none());
        assert_eq!(n, 2);
        let (f, b) = qte_safe_rays([0.0; 3], [4.0, 1.0, 0.0, 1.0]);
        assert_eq!(f.to, [4.0, 2.5, 0.0]);
        assert_eq!(b.from, f.to);
    }

    #[test]
    fn gate_and_anim() {
        let mut g = QteGateIn { mode_618: 1, ..Default::default() };
        assert!(!qte_gate(&g));
        g.mode_618 = 0;
        assert!(qte_gate(&g));
        g.flags_060 = 0x2000000;
        assert!(!qte_gate(&g));
        assert_eq!(walk_anim_id(4, false), 0x50C);
        assert_eq!(walk_anim_id(2, true), 0x703);
    }

    #[test]
    fn allowed() {
        let base = AllowedIn { b7a500: true, ..Default::default() };
        assert!(blade_allowed(&base));
        assert!(!blade_allowed(&AllowedIn { flags_090: 0x10, ..base }));
        assert!(blade_allowed(&AllowedIn { flags_090: 0x2000_0000, v3860: 1, ..base }));
        assert!(!blade_allowed(&AllowedIn { work_busy: Some(true), ..base }));
        assert!(!blade_allowed(&AllowedIn { flags_094: 0x20, ..base }));
    }

    #[test]
    fn foot() {
        assert_eq!(foot_phase([0.0, 0.8, 0.6], [0.0, 0.2, 0.6]), FootPhase::Right);
        assert_eq!(foot_phase([0.0, 0.2, 0.6], [0.0, 0.8, 0.6]), FootPhase::Left);
        assert_eq!(foot_phase([0.0, 0.1, 0.0], [0.0, 0.1, 0.9]), FootPhase::Right);
        assert_eq!(foot_phase([0.0, 0.1, 0.0], [0.0, 0.9, 0.9]), FootPhase::Left);
        assert_eq!(foot_point(FootPhase::Left, [1.0, 9.0, 2.0], [3.0, 9.0, 4.0], 0.5), [1.0, 0.5, 2.0]);
    }

    #[test]
    fn hit_stop_park() {
        let mut w = Work::default();
        let mut r = HitStopRegs { frames: 2.0, r3424: 0.3, r3420: 0.4, r342c: 0.5, r3428: 0.6 };
        let orig = r;
        park_hit_stop(&mut w, &mut r);
        assert_eq!(r.frames, 5.0);
        restore_hit_stop(&mut w, &mut r);
        assert_eq!(r, orig);
        r.frames = 9.0;
        restore_hit_stop(&mut w, &mut r);
        assert_eq!(r.frames, 9.0);
    }

    #[test]
    fn codec_walk() {
        assert_eq!(codec_walk_c660(false, 0, 0.0, 0.0), Some(WalkEvent::Stop));
        assert_eq!(codec_walk_c660(true, 0, 100000.0, 0.0), Some(WalkEvent::TooFar));
        assert_eq!(codec_walk_c660(true, 0x100000 | 0x4000_0000, 1e9, -300.0), Some(WalkEvent::Left));
        assert_eq!(codec_walk_c730(true, 5, 100000.0), (2, None));
        assert_eq!(codec_walk_c730(true, 3, 100.0), (6, Some(WalkEvent::Enter)));
        assert!(codec_walk_arrive(24.0, true, 1, 3));
    }

    #[test]
    fn sheath() {
        let v = sheath_visibility(true, 0, 0, 0, false, false, false, 0);
        assert!(v.partner_a_on && v.saya_arm_flag && !v.connect_flag);
        let v = sheath_visibility(false, 0, 0, 0, false, false, false, 0);
        assert!(!v.partner_a_on && !v.saya_arm_flag && v.connect_flag);
        let v = sheath_visibility(true, 0, 0, 0, false, false, false, 0x8000_0000);
        assert!(!v.saya_arm_flag && !v.connect_flag);
    }
}
