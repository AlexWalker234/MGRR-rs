//! The effect object enable test (`0x009D5B00`): whether an object updates
//! and draws this step, from its `+0x30..+0x44` flag words against the
//! global effect state, and the pause test it calls (`0x009D58F0`). The
//! engine state they read is passed in ([`EnableEnv`], [`PauseIn`]);
//! `sim::step` runs the whole test on every object (`EffectInstance::enable`
//! holds the owner-set part of the state).

/// The global state `0x009D5B00` reads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EnableEnv {
    /// `DAT_01BEA060` (bit 0x4000000 picks the pair of `+0x40` bits 31/30
    /// and lets an object with `+0x40` bit 0x400000 latch on).
    pub g060: u32,
    /// `DAT_01B78874` word 0: the effect flag bits `0x009D4800(n)` reads
    /// as `0x8000_0000 >> n` (n = 0..7 here).
    pub fx_flags: u32,
    /// AR Mode (`0x00416D50(0x19)`, `DAT_01BEA090` bit 0x40).
    pub ar: bool,
    /// The pause test `0x009D58F0`.
    pub paused: bool,
    /// The manager's `+0x1F78` (`0x00F41070`).
    pub mgr_1f78: bool,
    /// The player exists and `0x00B953A0` (its work `+0x7D0` → `+0x528`
    /// set, then `vtable +0x32C`) is true.
    pub player_b953a0: bool,
    /// The player exists and its `+0xB74` is non-zero.
    pub player_b74: bool,
    /// The player handle `0x01EE11F4` resolves to an object whose `+0x364`
    /// has bit 0x40000.
    pub player_364_40000: bool,
    /// `DAT_01BEA024`.
    pub g024: u32,
}

/// The flag words of one object the test reads (`+0x44` it writes).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EnableFlags {
    pub f30: u32,
    pub f34: u32,
    pub f38: u32,
    pub f3c: u32,
    pub f40: u32,
    pub f44: u32,
}

/// The result of one test.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Enable {
    pub enabled: bool,
    /// `+0x34` bit 0x800000 made the test bump the manager counter
    /// (`0x00F40F40`: `+0x1E70` → `+0xCC`, interlocked).
    pub counted: bool,
}

/// The effect flag `0x009D58F0` reads (`DAT_01B78874` bit 0x800000, flag
/// 8): it picks how a missing speed handle counts.
pub const FLAG_PAUSE_HANDLE: u32 = 0x80_0000;

/// What the pause test `0x009D58F0` reads of the engine and the object.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PauseIn {
    /// `DAT_01BEAA60 != 0`.
    pub g_aa60: bool,
    /// The object's owner handle (`+0x8C`) is not the player's
    /// (`0x01EE11F4`, `0x00A7C990`), resolves (`0x00A81330`), and the
    /// owner's `+0x48` (`0x00A7C8A0`) has `+0x6C0` set.
    pub owner_6c0: bool,
    /// `DAT_01B78874` word 0 (the effect flags).
    pub fx_flags: u32,
    /// The object's speed handle `+0x7C`: its value `+0xC`
    /// (`0x00E04A50` / `0x00E04A60`), `None` without a handle.
    pub speed: Option<f32>,
    /// The manager's `+0x1F7C` (`0x00F410C0`, manager `DAT_01B78870`).
    pub mgr_1f7c: bool,
}

/// The pause test: true with `DAT_01BEAA60`, or an owner (not the player)
/// whose work has `+0x6C0`; else true while the object's speed is below 1
/// (without a handle the speed reads 0, unless effect flag 8 is set, then a
/// missing handle counts as full speed); at full speed the manager's
/// `+0x1F7C` decides.
///
/// Original: 0x009D58F0
pub fn pause_test(p: &PauseIn) -> bool {
    if p.g_aa60 || p.owner_6c0 {
        return true;
    }
    let slow = if p.fx_flags & FLAG_PAUSE_HANDLE == 0 { p.speed.unwrap_or(0.0) < 1.0 } else { p.speed.is_some_and(|s| s < 1.0) };
    slow || p.mgr_1f7c
}

fn flag(env: &EnableEnv, n: u32) -> bool {
    env.fx_flags & (0x8000_0000 >> n) != 0
}

/// `on` picks which of the two `+0x40` bits refuses the object.
fn refuses(f40: u32, on: bool, if_on: u32, if_off: u32) -> bool {
    f40 & if on { if_on } else { if_off } != 0
}

/// The enable test.
/// * `+0x30` bit 0x400000 refuses; `+0x34` bit 0x800000 bumps the manager
///   counter and then refuses with `+0x34` bit 0x1000000;
/// * an object with `+0x40` bit 0x400000 not yet latched (`+0x44` bit 31)
///   latches and passes once `DAT_01BEA060` bit 0x4000000 is set, else
///   fails;
/// * otherwise `+0x38` bit 4 (paused) / 8 (running) refuses; `+0x38` bit
///   0x800 needs `+0x30` bit 2; the manager's `+0x1F78` refuses with
///   `+0x3C` bit 0x4000;
/// * then pairs of `+0x40` bits, the first refusing while the condition
///   holds, the second while it does not: `DAT_01BEA060` 0x4000000
///   (0x40000000 / 0x80000000), effect flag 0 (0x10000000 / 0x20000000),
///   1 (0x2000000 / 0x4000000), AR (0x100000 / 0x200000), `0x00B953A0`
///   (0x800000 / 0x1000000), `+0xB74` (0x10000 / 0x20000);
/// * `+0x40` bit 0x40000 refuses while the player's `+0x364` has 0x40000;
/// * flags 2..7: (0x4000 / 0x8000), (0x1000 / 0x2000), (0x400 / 0x800),
///   (0x100 / 0x200), (0x40 / 0x80), (0x10 / 0x20);
/// * last, `+0x40` bit 8 refuses while `DAT_01BEA024` is 9.
///
/// Original: 0x009D5B00
pub fn enable_test(o: &mut EnableFlags, env: &EnableEnv) -> Enable {
    let mut r = Enable::default();
    if o.f30 & 0x40_0000 != 0 {
        return r;
    }
    if o.f34 & 0x80_0000 != 0 {
        r.counted = true;
        if o.f34 & 0x100_0000 != 0 {
            return r;
        }
    }
    let g_bit = env.g060 & 0x400_0000 != 0;
    if o.f44 & 0x8000_0000 == 0 && o.f40 & 0x40_0000 != 0 {
        if g_bit {
            o.f44 |= 0x8000_0000;
            r.enabled = true;
        }
        return r;
    }
    if o.f38 & if env.paused { 4 } else { 8 } != 0 {
        return r;
    }
    if o.f38 & 0x800 != 0 && o.f30 & 2 == 0 {
        return r;
    }
    if env.mgr_1f78 && o.f3c & 0x4000 != 0 {
        return r;
    }
    let f = o.f40;
    let pairs = [
        (g_bit, 0x4000_0000, 0x8000_0000),
        (flag(env, 0), 0x1000_0000, 0x2000_0000),
        (flag(env, 1), 0x200_0000, 0x400_0000),
        (env.ar, 0x10_0000, 0x20_0000),
        (env.player_b953a0, 0x80_0000, 0x100_0000),
        (env.player_b74, 0x1_0000, 0x2_0000),
    ];
    if pairs.iter().any(|&(on, a, b)| refuses(f, on, a, b)) {
        return r;
    }
    if f & 0x4_0000 != 0 && env.player_364_40000 {
        return r;
    }
    let flags = [(2, 0x4000, 0x8000), (3, 0x1000, 0x2000), (4, 0x400, 0x800), (5, 0x100, 0x200), (6, 0x40, 0x80), (7, 0x10, 0x20)];
    if flags.iter().any(|&(n, a, b)| refuses(f, flag(env, n), a, b)) {
        return r;
    }
    r.enabled = !(f & 8 != 0 && env.g024 == 9);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_object_passes_and_bits_refuse() {
        let env = EnableEnv::default();
        let mut o = EnableFlags::default();
        assert_eq!(enable_test(&mut o, &env), Enable { enabled: true, counted: false });
        // Condition off: the second bit of each pair refuses.
        for b in [0x8000_0000, 0x2000_0000, 0x400_0000, 0x20_0000, 0x100_0000, 0x2_0000, 0x8000, 0x20] {
            let mut o = EnableFlags { f40: b, ..Default::default() };
            assert!(!enable_test(&mut o, &env).enabled, "{b:#x}");
        }
        // AR on: 0x100000 refuses, 0x200000 passes.
        let ar = EnableEnv { ar: true, ..env };
        assert!(!enable_test(&mut EnableFlags { f40: 0x10_0000, ..Default::default() }, &ar).enabled);
        assert!(enable_test(&mut EnableFlags { f40: 0x20_0000, ..Default::default() }, &ar).enabled);
        // Effect flag 7 (bit 24): 0x10 refuses, 0x20 passes.
        let f7 = EnableEnv { fx_flags: 0x0100_0000, ..env };
        assert!(!enable_test(&mut EnableFlags { f40: 0x10, ..Default::default() }, &f7).enabled);
        assert!(enable_test(&mut EnableFlags { f40: 0x20, ..Default::default() }, &f7).enabled);
        // Bit 8 with DAT_01BEA024 == 9.
        let g = EnableEnv { g024: 9, ..env };
        assert!(!enable_test(&mut EnableFlags { f40: 8, ..Default::default() }, &g).enabled);
    }

    #[test]
    fn counter_latch_and_pause() {
        let env = EnableEnv::default();
        let mut o = EnableFlags { f34: 0x180_0000, ..Default::default() };
        assert_eq!(enable_test(&mut o, &env), Enable { enabled: false, counted: true });
        // The latch: refused until DAT_01BEA060 bit 0x4000000, then set.
        let mut o = EnableFlags { f40: 0x40_0000, ..Default::default() };
        assert!(!enable_test(&mut o, &env).enabled);
        let g = EnableEnv { g060: 0x400_0000, ..env };
        assert!(enable_test(&mut o, &g).enabled);
        assert_eq!(o.f44, 0x8000_0000);
        // Paused: +0x38 bit 4 refuses, bit 8 does not.
        let p = EnableEnv { paused: true, ..env };
        assert!(!enable_test(&mut EnableFlags { f38: 4, ..Default::default() }, &p).enabled);
        assert!(enable_test(&mut EnableFlags { f38: 8, ..Default::default() }, &p).enabled);
        assert!(!enable_test(&mut EnableFlags { f38: 8, ..Default::default() }, &env).enabled);
        // +0x38 0x800 needs +0x30 bit 2.
        assert!(!enable_test(&mut EnableFlags { f38: 0x800, ..Default::default() }, &env).enabled);
        assert!(enable_test(&mut EnableFlags { f38: 0x800, f30: 2, ..Default::default() }, &env).enabled);
    }

    #[test]
    fn pause_test_paths() {
        let full = PauseIn { speed: Some(1.0), ..Default::default() };
        assert!(!pause_test(&full));
        assert!(pause_test(&PauseIn { g_aa60: true, ..full }));
        assert!(pause_test(&PauseIn { owner_6c0: true, ..full }));
        assert!(pause_test(&PauseIn { mgr_1f7c: true, ..full }));
        assert!(pause_test(&PauseIn { speed: Some(0.5), ..full }));
        // No handle: speed 0 (paused) unless flag 8, then the manager.
        assert!(pause_test(&PauseIn { speed: None, ..full }));
        assert!(!pause_test(&PauseIn { speed: None, fx_flags: FLAG_PAUSE_HANDLE, ..full }));
        assert!(pause_test(&PauseIn { speed: Some(0.25), fx_flags: FLAG_PAUSE_HANDLE, ..full }));
    }
}
