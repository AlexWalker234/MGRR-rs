//! Raiden weapon / state-node initialisers, small predicates and hit-stop starters.
//!
//! State nodes are modelled as a word array indexed by byte offset / 4.
//! Every `init_*` mirrors the exe: the base init result (`base_ok`) gates the
//! field resets, and the function reports whether the node was initialised.

const ONE: u32 = 0x3f80_0000; // 1.0f

/// Flag bits of the global flag word (exe DAT_01BEA060).
pub mod gflag {
    pub const F_0400: u32 = 0x400;
    pub const F_0800_0000: u32 = 0x0800_0000;
    pub const F_0200_0000: u32 = 0x0200_0000;
    pub const F_4000_0000: u32 = 0x4000_0000;
}

fn reset(n: &mut [u32], base_ok: bool, sets: &[(usize, u32)]) -> bool {
    if !base_ok {
        return false;
    }
    for &(off, v) in sets {
        n[off / 4] = v;
    }
    true
}

macro_rules! init_fn {
    ($(#[$m:meta])* $name:ident, $($off:expr => $v:expr),+) => {
        $(#[$m])*
        pub fn $name(n: &mut [u32], base_ok: bool) -> bool {
            reset(n, base_ok, &[$(($off, $v)),+])
        }
    };
}

init_fn!(/// Original: 0x00B80E20 (state init)
    init_b80e20, 0x38 => 0, 0x34 => 0);
init_fn!(/// Original: 0x00B80EC0 (state init)
    init_b80ec0, 0x34 => 0, 0x38 => 0);
init_fn!(/// Original: 0x00B810A0 (state init)
    init_b810a0, 0x40 => 0, 0x48 => 0, 0x44 => 0);
init_fn!(/// Original: 0x00B81350 (state init)
    init_b81350, 0x30 => ONE);
init_fn!(/// Original: 0x00B813F0 (state init)
    init_b813f0, 0x48 => 0, 0x40 => 0, 0x38 => 0, 0x44 => 0, 0x54 => 0, 0x3c => 0);
init_fn!(/// Original: 0x00B81490 (state init)
    init_b81490, 0x34 => 0, 0x50 => ONE);
init_fn!(/// Original: 0x00B816D0 (state init)
    init_b816d0, 0x34 => 0xffff_ffff);
init_fn!(/// Original: 0x00B81970 (state init)
    init_b81970, 0x48 => 0, 0x40 => 0, 0x44 => 0, 0x5c => 0, 0x54 => 0, 0x58 => 0, 0x6c => 0, 0x70 => 0);
init_fn!(/// Original: 0x00B81A10 (state init)
    init_b81a10, 0x34 => 0, 0x3c => 0, 0x38 => 0, 0x48 => 0, 0x4c => 0);
init_fn!(/// Original: 0x00B82030 (state init)
    init_b82030, 0x34 => 0);
init_fn!(/// Original: 0x00B820E0 (state init)
    init_b820e0, 0x34 => 0, 0x3c => 0, 0x38 => 0, 0x48 => 0, 0x4c => 0);
init_fn!(/// Original: 0x00B82190 (state init)
    init_b82190, 0x40 => 0, 0x48 => 0, 0x50 => 0, 0x54 => 0, 0x74 => 0);
init_fn!(/// Original: 0x00B82250 (state init)
    init_b82250, 0x34 => 0, 0x30 => 0);
init_fn!(/// Original: 0x00B82410 (state init)
    init_b82410, 0x30 => 0xffff_ffff, 0x34 => 0, 0x38 => 0);
init_fn!(/// Original: 0x00B82540 (state init)
    init_b82540, 0x34 => 0xffff_ffff);
init_fn!(/// Original: 0x00B825E0 (state init)
    init_b825e0, 0x34 => 0, 0x30 => ONE);
init_fn!(/// Original: 0x00B82900 (state init)
    init_b82900, 0x38 => 0, 0x40 => 0, 0x3c => 0);
init_fn!(/// Original: 0x00B82A30 (state init)
    init_b82a30, 0x34 => 0, 0x38 => 0, 0x3c => 0);
init_fn!(/// Original: 0x00B82AD0 (state init)
    init_b82ad0, 0x34 => 0, 0x38 => 0, 0x3c => 0);

/// Original: 0x00B81F60 (state init that also raises global flag 0x8000000)
pub fn init_b81f60(n: &mut [u32], base_ok: bool, global_flags: &mut u32) -> bool {
    if !reset(n, base_ok, &[(0x30, 0), (0x38, 0)]) {
        return false;
    }
    *global_flags |= gflag::F_0800_0000;
    true
}

/// Original: 0x00B80700 (is either of the two handles at +0x980/+0x984 set)
pub fn has_weapon_handle(h980: u32, h984: u32) -> bool {
    h984 != 0 || h980 != 0
}

/// Original: 0x00B80980 (manager mode == 5 and +0x1400 set)
pub fn manager_mode5_active(mode: i32, v1400: u32) -> bool {
    mode == 5 && v1400 != 0
}

/// Inputs of the free-action test (each is the result of one exe query).
#[derive(Clone, Copy, Default)]
pub struct FreeActionQuery {
    pub global_flags: u32,
    pub c17700_nonzero: bool,
    pub vt368_nonzero: bool,
    pub vt36c_nonzero: bool,
    pub q416910_6_nonzero: bool,
    pub param_3d4_zero: bool,
    pub vt32c_nonzero: bool,
    pub vt354_nonzero: bool,
}

/// Original: 0x00B80840 (free action allowed)
pub fn free_action_allowed(q: &FreeActionQuery) -> bool {
    let blocked = gflag::F_0200_0000 | gflag::F_4000_0000 | gflag::F_0800_0000 | gflag::F_0400;
    !(q.global_flags & blocked != 0
        || q.c17700_nonzero
        || q.vt368_nonzero
        || q.vt36c_nonzero
        || q.q416910_6_nonzero
        || q.param_3d4_zero
        || q.vt32c_nonzero
        || q.vt354_nonzero)
}

/// Original: 0x00B83E50 (idle-state test on the fields +0x2F4..+0x304 and +0x5D8)
pub fn idle_state(f2f4: u32, f2f8: u32, f2fc: u32, f300: u32, f304: i32, f5d8: f32) -> bool {
    f2f4 == 0 && f2f8 == 0 && f2fc == 0 && f300 == 0 && f304 < 1 && f5d8 <= 0.0
}

/// Fields written by the action-request starters (0x00B80920).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ActionParams {
    pub f110c: u32,
    pub f1110: u32,
    pub f1114: u32,
    pub f1118: u32,
    pub f111c: u32,
    pub f1134: u32,
}

/// Original: 0x00B80920 (store action parameters; returns whether the
/// current-action reset must run first)
pub fn set_action_params(p: &mut ActionParams, flag: bool, a: u32, b: u32, c: u32, d: u32) -> bool {
    p.f110c = a;
    p.f1118 = 0;
    p.f1110 = b;
    p.f1134 = d;
    p.f111c = 1;
    p.f1114 = c;
    flag
}

/// Original: 0x00B80760 (Some(handle) is stored at +0xB84 and action (2,0,0,0)
/// is requested; None when flag is 0)
pub fn set_b84_handle(flag: bool, handle: u32) -> Option<u32> {
    if flag {
        Some(handle)
    } else {
        None
    }
}

/// Original: 0x00B80720 (action phase +0x618 is 1 or 2 -> request action (1,4,0,0))
pub fn wants_action_1_4(phase: i32) -> bool {
    phase == 1 || phase == 2
}

/// Original: 0x00B81590 (global state phase 6 setter; the child objects get
/// their vtable+0x1C call first). Returns the exe result (1).
pub fn global_state_phase6(phase: &mut u32) -> u32 {
    *phase = 6;
    1
}

/// Original: 0x00B82D90 (ZangekiCut enter: reset the cut-target list when +0x20 == 0)
pub fn zangeki_cut_needs_list_reset(f20: u32) -> bool {
    f20 == 0
}

/// Original: 0x00B83EA0 (call 0x5EDC60 for each non-null of the two handles)
pub fn handles_to_flush(h38c: u32, h390: u32) -> [bool; 2] {
    [h38c != 0, h390 != 0]
}

/// Tunnelling guard decision.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TunnelGuard {
    /// No ray; just store the new roots.
    Skip,
    /// Cast the "Nuke " ray old -> new (flags 0x80).
    CastRay,
}

/// Original: 0x00B84BF0 (tunnelling guard, decision part; the timer drops by +0x910)
pub fn tunnel_guard(timer: &mut f32, step: f32, global_flags: u32, old: [f32; 3], new: [f32; 3]) -> TunnelGuard {
    if *timer > 0.0 {
        *timer -= step;
    }
    let blocked = gflag::F_0400 | gflag::F_4000_0000 | gflag::F_0800_0000 | gflag::F_0200_0000;
    if *timer > 0.0 || global_flags & blocked != 0 {
        return TunnelGuard::Skip;
    }
    let d: f32 = (0..3).map(|i| (old[i] - new[i]) * (old[i] - new[i])).sum();
    if d >= 1.0 {
        TunnelGuard::CastRay
    } else {
        TunnelGuard::Skip
    }
}

/// On a ray hit the position is pulled back to the stored position (+0x3B80).
/// Original: 0x00B84BF0 (hit branch)
pub fn tunnel_hit_position(pos: [f32; 3], stored: [f32; 3]) -> [f32; 3] {
    [
        pos[0] + (stored[0] - pos[0]),
        pos[1] + (stored[1] - pos[1]),
        pos[2] + (stored[2] - pos[2]),
    ]
}

/// Original: 0x00B852E0 (stagger decrement: +0x920 -= reduction * 15, only in phase 3)
pub fn stagger_decrement(f920: &mut f32, phase: i32, f_cfc: u32, f_2600: u32) {
    if phase == 3 {
        let reduction = (f_cfc != 0) as i32 + (f_2600 != 0) as i32;
        *f920 -= reduction as f32 * 15.0;
    }
}

/// Parameters set by the Ripper-mode start.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct RipperStart {
    pub f31a4: f32,
    pub f3184: u32,
    pub f31a0: u32,
    /// (frames, scale) hit stop, when started.
    pub hit_stop: Option<(f32, f32)>,
    pub play_se_voice: bool,
}

/// Original: 0x00B85190 (Ripper start; the BGM and vt+0x3E0 calls are the caller's)
pub fn ripper_start(g094: u32, g064: u32, f3454: f32) -> RipperStart {
    let mut r = RipperStart {
        f31a4: 20.0,
        f3184: 1,
        f31a0: 0,
        ..Default::default()
    };
    if g094 & 0x800 == 0 && f3454 <= 0.0 {
        r.hit_stop = Some((45.0, 0.1));
    }
    r.play_se_voice = g064 & 0x1000 == 0;
    r
}

/// Rumble request (0xDDA360 arguments after the pad index).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rumble {
    pub l: f32,
    pub r: f32,
    pub frames: u32,
}

/// Original: 0x00B84A40 (GetMoneySlotPl0010, event 0xE): owner money +1 and rumble.
pub fn get_money_event(event: u32, has_owner: bool, money: &mut u32) -> Option<Rumble> {
    if event == 0xE && has_owner {
        *money += 1;
        return Some(Rumble { l: 1.0, r: 1.0, frames: 10 });
    }
    None
}

/// Original: 0x00B84AC0 (SlashStartSlot): event 0x11 copies item[1] to owner +0x41A8; 0xE rumbles.
pub fn slash_start_event(event: u32, item1: u32, owner_41a8: &mut u32) -> Option<Rumble> {
    match event {
        0x11 => {
            *owner_41a8 = item1;
            None
        }
        0xE => Some(Rumble { l: 1.0, r: 1.0, frames: 2 }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_gated_by_base() {
        let mut n = [7u32; 32];
        assert!(!init_b81350(&mut n, false));
        assert_eq!(n[0x30 / 4], 7);
        assert!(init_b81350(&mut n, true));
        assert_eq!(f32::from_bits(n[0x30 / 4]), 1.0);
        assert!(init_b82410(&mut n, true));
        assert_eq!(n[0x30 / 4], u32::MAX);
        let mut g = 0;
        assert!(init_b81f60(&mut n, true, &mut g));
        assert_eq!(g, 0x0800_0000);
    }

    #[test]
    fn free_action() {
        let mut q = FreeActionQuery::default();
        assert!(free_action_allowed(&q));
        q.global_flags = 0x400;
        assert!(!free_action_allowed(&q));
    }

    #[test]
    fn tunnel() {
        let mut t = 0.0;
        assert_eq!(tunnel_guard(&mut t, 1.0, 0, [0.0; 3], [2.0, 0.0, 0.0]), TunnelGuard::CastRay);
        assert_eq!(tunnel_guard(&mut t, 1.0, 0, [0.0; 3], [0.5, 0.0, 0.0]), TunnelGuard::Skip);
    }

    #[test]
    fn stagger_and_ripper() {
        let mut f = 100.0;
        stagger_decrement(&mut f, 3, 1, 1);
        assert_eq!(f, 70.0);
        let r = ripper_start(0, 0, 0.0);
        assert_eq!(r.hit_stop, Some((45.0, 0.1)));
        assert!(r.play_se_voice);
    }
}
