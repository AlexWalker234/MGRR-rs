//! When a Blade Mode cut severs an enemy and when it only hurts it *(exe,
//! traced 2026-10-12; `docs/blademode.md` "Cut or blow")*.
//!
//! Blade Mode's cutter `Pl001c` sweeps its `AttackTrack` shape 3 (No
//! [`CUTTER_ATTACK_NO`]); its record is Raiden's own attack record for that
//! number (`Pl001c` vtable +0x130 `0x005EE420` forwards to Raiden's builder
//! `0x00BE6E90`), and `0x005EFBF0` adds the cut request (`+0x94` = 1, the
//! plane). The victim's hit intake hands it to its cut entry first; when the
//! entry refuses, the same record goes to the ordinary damage handler like
//! any sword blow:
//!
//! * soldiers (`Em0010` intake `0x00B5CCC0` → `0x00B35B80`, refused →
//!   `0x00B53330` → `Em0010_onHit` `0x00B4DDD0`);
//! * Gekko (`Em0030` intake `0x00B6FDE0` → `0x00B6C7B0`, refused →
//!   `0x00B6BE30`).

/// The cutter's `AttackTrack` number (`pl001c` motion `0000`, shape 3).
pub const CUTTER_ATTACK_NO: u32 = 0x34;

/// Record `+0x8C` bits that make any hit sever: 0x200 (every record in
/// Ripper Mode, `0x0085C0E0` = 2) and 0x400 (attack numbers 0x8E, 0xB2,
/// 0xB6, 0xBA, 0xBE, 0xE6; `0x00BE6E90`).
pub const F8C_SEVER: u32 = 0x600;
/// Record `+0x90` 0x40000: severs (weapon mode 6 strong blows,
/// `0x00BE6E90`).
pub const F90_SEVER: u32 = 0x4_0000;
/// Record `+0x90` 0x20000: severs and strips armour (weapon mode 6, or
/// `DAT_01BEA010 % 4` = 3 in Blade Mode with a slow, `0x00BE6E90`).
pub const F90_ARMOUR_BREAK: u32 = 0x2_0000;

/// What the cut entry did with the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CutGate {
    /// Cut (`0x00AC8D00` and the cut handler vtable +0x198 with 0x100).
    Sever,
    /// Refused: the record lands as an ordinary blow.
    Blow,
}

/// The cut request as the entries read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CutRequest {
    /// Record `+0x8C` / `+0x90`.
    pub f8c: u32,
    pub f90: u32,
    /// `+0x94`: the record carries a cut plane (always 1 from the cutter).
    pub plane: bool,
    /// `0x00AC8CD0` (`0x00A9F890`): the plane reaches a cuttable box of the
    /// model's cut control (`+0x370`).
    pub reaches: bool,
}

impl CutRequest {
    fn sever_flags(&self) -> bool {
        self.f8c & F8C_SEVER != 0 || self.f90 & F90_SEVER != 0
    }
}

/// The soldiers' cut-control mode (`+0x370` `+0xC`): the soldier init
/// (`0x00B53390`) sets 1 and no Em0010 code (`0x00B29220`..`0x00B60310`)
/// writes it again, so a soldier is never freely cuttable (0).
pub const SOLDIER_CUT_MODE: u32 = 1;

/// Soldier `+0x810` (the forced-cut fallback of `0x00B35B80`): zeroed by
/// `BehaviorAppBase`'s init (`0x00A91E90`), no other writer in the exe.
pub const SOLDIER_FORCED_CUT: bool = false;

/// The soldier's cut entry.
///
/// `cut_mode` = cut-control `+0xC` ([`SOLDIER_CUT_MODE`]); `blade_slow` =
/// Raiden is in Blade Mode (`0x00AC82F0`: vtable +0x32C) with a slow mode
/// (`0x00AC8350` → `0x00B8C050`: `StateMachineContextPl0010 +0x528`, set at
/// Zangeki entry for the normal, strong and chance modes — energy, Ripper
/// Mode, or a running slow such as the perfect parry's); `forced` = soldier
/// `+0x810` ([`SOLDIER_FORCED_CUT`]).
///
/// Not ported: the armoured soldiers' (`0x20150` / `0x20152` / `0x20170`)
/// refusal and armour stripping, and the `+0xDDC` 0x8000 facing refusal
/// (`+0xAA0` under 120°, 90° with `+0xDD8` 0x2000000); with `forced` the
/// plane is moved onto bone 0 with a full turn (`0x00A8E680`).
///
/// Original: 0x00B35B80
pub fn soldier(req: &CutRequest, cut_mode: u32, blade_slow: bool, forced: bool) -> CutGate {
    let allowed = cut_mode == 0 || blade_slow || req.sever_flags() || req.f90 & F90_ARMOUR_BREAK != 0;
    if !req.reaches || !req.plane {
        return CutGate::Blow;
    }
    if allowed || forced {
        CutGate::Sever
    } else {
        CutGate::Blow
    }
}

/// The Gekko's cut entry: only with a piece of armour off (`+0xE6C`
/// 0x380000) and either a running slow (`0x00A8E520`: Raiden's `+0x341C`
/// frames above 0) or the record's sever flags; the armour-break flag
/// (which strips both legs' armour first) cuts even where the plane
/// misses.
///
/// Original: 0x00B6C7B0
pub fn gekko(req: &CutRequest, armour_off: bool, slow_running: bool) -> CutGate {
    let breaks = req.f90 & F90_ARMOUR_BREAK != 0;
    if !(armour_off || breaks) {
        return CutGate::Blow;
    }
    let ok = slow_running || req.sever_flags() || breaks;
    if !breaks && !req.reaches {
        return CutGate::Blow;
    }
    if req.plane && ok {
        CutGate::Sever
    } else {
        CutGate::Blow
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(f8c: u32, f90: u32, reaches: bool) -> CutRequest {
        CutRequest { f8c, f90, plane: true, reaches }
    }

    #[test]
    fn healthy_soldier_without_slow_takes_a_blow() {
        let r = req(0x4000_0000, 0x800, true);
        assert_eq!(soldier(&r, SOLDIER_CUT_MODE, false, SOLDIER_FORCED_CUT), CutGate::Blow);
    }

    #[test]
    fn soldier_severs_in_slow_blade_mode() {
        let r = req(0x4000_0000, 0x800, true);
        assert_eq!(soldier(&r, SOLDIER_CUT_MODE, true, false), CutGate::Sever);
        // The plane must still reach the body.
        assert_eq!(soldier(&req(0, 0, false), SOLDIER_CUT_MODE, true, false), CutGate::Blow);
    }

    #[test]
    fn soldier_sever_flags() {
        assert_eq!(soldier(&req(0x200, 0, true), 1, false, false), CutGate::Sever);
        assert_eq!(soldier(&req(0x400, 0, true), 1, false, false), CutGate::Sever);
        assert_eq!(soldier(&req(0, F90_SEVER, true), 1, false, false), CutGate::Sever);
        assert_eq!(soldier(&req(0, F90_ARMOUR_BREAK, true), 1, false, false), CutGate::Sever);
        assert_eq!(soldier(&req(0x100, 0, true), 1, false, false), CutGate::Blow);
        // Freely cuttable models (+0xC = 0) and the forced fallback.
        assert_eq!(soldier(&req(0, 0, true), 0, false, false), CutGate::Sever);
        assert_eq!(soldier(&req(0, 0, true), 1, false, true), CutGate::Sever);
        let mut no_plane = req(0, 0, true);
        no_plane.plane = false;
        assert_eq!(soldier(&no_plane, 0, true, false), CutGate::Blow);
    }

    #[test]
    fn gekko_needs_armour_off_and_slow() {
        let r = req(0x4000_0000, 0x800, true);
        assert_eq!(gekko(&r, false, true), CutGate::Blow);
        assert_eq!(gekko(&r, true, false), CutGate::Blow);
        assert_eq!(gekko(&r, true, true), CutGate::Sever);
        assert_eq!(gekko(&req(0x400, 0, true), true, false), CutGate::Sever);
        assert_eq!(gekko(&req(0, 0, false), true, true), CutGate::Blow);
        // The armour-break flag strips the armour and cuts without reach.
        assert_eq!(gekko(&req(0, F90_ARMOUR_BREAK, false), false, false), CutGate::Sever);
    }
}
