//! Raiden-side helpers from the `0x0085C270` .. `0x00DA97E0` group: the attack-input
//! dispatchers (ground and Blade-Mode-adjacent), sub-weapon use, Zandatsu-guts
//! candidate filter and a few small flag/field helpers.
//!
//! Every function is a pure decision over a small state struct whose fields are named
//! after the actor offset they mirror. Engine calls (action change, vibration, effect
//! stop, sound) come back as values in the result instead of being performed.

use super::controller::wrap_angle;

/// `DAT_01BEA090` bit 23: attack input disabled.
pub const FLAG_ATTACK_OFF: u32 = 0x80_0000;
/// `DAT_01BEA090` bit 18: sub-weapon use disabled.
pub const FLAG_SUBWEAPON_OFF: u32 = 0x4_0000;
/// `DAT_01BEA094` bit 30.
pub const FLAG2_BIT30: u32 = 0x4000_0000;

/// Actor fields the attack dispatchers read and write.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AttackState {
    /// `+0x2568` latched light-attack press.
    pub f2568: u32,
    /// `+0x256C` latched strong-attack press.
    pub f256c: u32,
    /// `+0x25AC` latched sub-weapon press.
    pub f25ac: u32,
    /// `+0x25BC` latched jump press.
    pub f25bc: u32,
    /// `+0x25F4`.
    pub f25f4: u32,
    /// `+0x25F8`.
    pub f25f8: u32,
    /// `+0x2620` combo step.
    pub f2620: i32,
    /// `+0x2628`.
    pub f2628: i32,
    /// `+0x2630`.
    pub f2630: u32,
    /// `+0x263C`.
    pub f263c: i32,
    /// `+0x2644`.
    pub f2644: u32,
    /// `+0x2654` attack-capability bits.
    pub f2654: u32,
    /// `+0x2680`.
    pub f2680: u32,
    /// `+0x2790`.
    pub f2790: u32,
    /// `+0x3350`.
    pub f3350: u32,
    /// `+0x5428`.
    pub f5428: u32,
    /// `+0x542C`.
    pub f542c: u32,
    /// `+0x5430`.
    pub f5430: u32,
    /// `+0x5700` effect-active flag (effect 0x34).
    pub f5700: u32,
    /// `+0xB74`.
    pub fb74: u32,
    /// `+0xE70` dodge / item request counter.
    pub fe70: i32,
}

/// Input words and engine answers the dispatchers consult.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AttackCtx {
    /// `DAT_01BEA090`.
    pub flags: u32,
    /// `DAT_01BEA094`.
    pub flags2: u32,
    /// `+0xCF8` / `+0xCFC` input words.
    pub cf8: u32,
    pub cfc: u32,
    /// `+0xE3C` sub-weapon, `+0xE20` light, `+0xE24` strong masks.
    pub e3c: u32,
    pub e20: u32,
    pub e24: u32,
    /// `+0x39E0`.
    pub f39e0: u32,
    /// Script-running check (`FUN_00e7a6e0` over `FUN_00e678d0(2,0x444,-1)`).
    pub script_blocking: bool,
    /// `FlagsTrack(0)`, `(1)`, `(0x18)`, `(0x22)` (`FUN_00a8c760`).
    pub track_0: bool,
    pub track_1: bool,
    pub track_18: bool,
    pub track_22: bool,
    /// `FUN_00b876d0` non-zero (a held object exists).
    pub has_held: bool,
    /// Sub-weapon kind (`FUN_00b7f610`) when a sub-weapon exists (`FUN_00b8f1b0`).
    pub sub_kind: Option<u32>,
    /// `FUN_00b865a0(0)` and the handle check both held (gates the `0x00A7C8A0` call).
    pub held_ok: bool,
}

/// One engine action change, plus the side requests that travel with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActionRequest {
    /// Requested action id (`FUN_00a8caf0`).
    pub action: u32,
    /// Controller vibration `(a, b)` (`FUN_00ba6810`).
    pub vibrate: Option<(u32, u32)>,
    /// `+0x5414` is set to the current action and `0x008A66B0` runs first.
    pub save_prev: bool,
    /// Effect 0x34 is stopped (`FUN_00a8c9b0(0,0x34,0,0)`).
    pub stop_effect_34: bool,
    /// `0x008A5FC0` (attach the sub-weapon) follows.
    pub attach_sub_weapon: bool,
}

/// Result of the `0x008635C0` request dispatcher.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttackOut {
    pub handled: bool,
    /// Action requested through `FUN_00a8caf0(.., 0, 0, 0)`.
    pub action: Option<u32>,
    /// `FUN_00a7c8a0()` is called (light attack with a held handle).
    pub call_a7c8a0: bool,
}

/// The 10-word request struct passed to `0x008635C0`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttackRequest {
    pub p0: u32,
    pub p1: u32,
    pub p2: u32,
    pub p3: u32,
    pub p4: u32,
    pub p6: u32,
    pub p7: u32,
    pub p8: u32,
    pub p9: u32,
}

/// `0x0085C270`: globals the Datsu-in sound helper writes (`DAT_01DC08BC`, `DAT_01DC08C0`);
/// it also plays `core_se_btl_char_datsu_in`.
pub fn datsu_in_globals() -> (u32, u32) {
    (1, 0)
}

/// Fields `0x0085C300` writes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TimerArm {
    /// `+0x2BA8`.
    pub f2ba8: u32,
    /// `+0x2BAC`.
    pub f2bac: f32,
    /// `+0x2BB0`.
    pub f2bb0: u32,
}

/// Original: 0x0085C300 (arm the 300-unit timer). Returns true when the
/// virtual call `+0x3E0` (id 0xB5, object at `+0x2AF0`) must be made first.
pub fn arm_timer(t: &mut TimerArm) -> bool {
    let call = t.f2ba8 == 0;
    t.f2ba8 = 1;
    t.f2bac = 300.0;
    t.f2bb0 = 0;
    call
}

/// Original: 0x0085C530 (both `+0x5430` and `+0x542C` set).
pub fn both_attack_slots_set(s: &AttackState) -> bool {
    s.f5430 != 0 && s.f542c != 0
}

/// Original: 0x0085C910 (use the held object or sub-weapon). `None` means 0 returned.
pub fn sub_weapon_use(s: &mut AttackState, c: &AttackCtx) -> Option<u32> {
    if c.flags & FLAG_SUBWEAPON_OFF != 0 {
        return None;
    }
    if c.has_held {
        s.f2790 = 0;
        s.f2620 = 0;
        return Some(0x10_0043);
    }
    match c.sub_kind? {
        1 | 2 | 3 | 4 | 7 => Some(0x10_003A),
        5 | 6 => {
            s.f2620 = 0;
            Some(0x10_0040)
        }
        _ => None,
    }
}

/// Original: 0x0085D910 (start the light attack). `clear_2620` is the call's
/// second argument. `None` means 0 returned.
pub fn light_attack_start(
    s: &mut AttackState,
    c: &AttackCtx,
    clear_2620: bool,
) -> Option<(u32, bool)> {
    if (c.cfc & c.e20) == 0 && s.f2568 == 0 {
        return None;
    }
    let call = c.held_ok;
    s.f2568 = 0;
    if clear_2620 {
        s.f2620 = 0;
    }
    if s.f2620 > 3 {
        s.f2620 = 0;
    }
    s.f2628 = 0;
    s.fb74 = 0;
    Some((0x10_000F, call))
}

/// Original: 0x008635C0 (attack-input dispatch).
pub fn attack_dispatch(s: &mut AttackState, c: &AttackCtx, p: &AttackRequest) -> AttackOut {
    const NONE: AttackOut = AttackOut { handled: false, action: None, call_a7c8a0: false };
    s.f2680 = 0;
    if c.flags & FLAG_ATTACK_OFF != 0 || c.script_blocking {
        return NONE;
    }
    let mut can = true;
    if p.p4 != 0 || p.p6 != 0 {
        can = c.track_1;
        if c.track_18 && c.f39e0 != 0 {
            can = true;
        }
    }
    let b5 = p.p7 == 0;
    let done = |action: Option<u32>, call: bool| AttackOut { handled: true, action, call_a7c8a0: call };

    // Sub-weapon / item branch.
    if p.p3 != 0 && can && (((c.cf8 & c.e3c) != 0 || s.f25ac != 0) && b5) {
        if let Some(a) = sub_weapon_use(s, c) {
            s.f2644 = 0;
            s.f25ac = 0;
            s.f256c = 0;
            s.f2568 = 0;
            s.f2628 = 0;
            s.f263c = -1;
            return done(Some(a), false);
        }
    }
    // Dodge.
    if (can || c.track_22) && s.fe70 != 0 {
        s.fe70 = 0;
        s.f2644 = 0;
        return done(Some(0x10_001B), false);
    }
    // Strong forms.
    if can {
        let strong_in = (c.cfc & c.e24) != 0 || s.f256c != 0;
        let act = if s.f25f8 != 0 && strong_in {
            Some(0x10_0012)
        } else if s.f25f4 != 0 && strong_in {
            Some(0x10_0013)
        } else {
            None
        };
        if let Some(a) = act {
            s.f263c = -1;
            s.f2628 = 0;
            s.f2620 = 0;
            s.f2568 = 0;
            s.f25f4 = 0;
            s.f25f8 = 0;
            s.f2644 = 0;
            return done(Some(a), false);
        }
    }
    // Light attack.
    if p.p9 != 0 && can && both_attack_slots_set(s) && b5 {
        if p.p1 != 0 {
            s.f2628 = 0;
        }
        s.f256c = 0;
        s.f2630 = 0;
        if p.p2 != 0 {
            s.f263c = -1;
            if s.f2628 > 3 {
                s.f2628 = 0;
                s.f263c = -1;
            }
        }
        s.f5430 = 0;
        s.f3350 = 0;
        s.f2644 = 0;
        return done(Some(0x10_0011), false);
    }
    if p.p8 != 0 {
        if !can {
            return NONE;
        }
        if b5 {
            if let Some((a, call)) = light_attack_start(s, c, p.p0 != 0) {
                s.f2628 = 0;
                s.f263c = -1;
                return done(Some(a), call);
            }
        }
    }
    if can && s.f5428 != 0 {
        s.f2620 = 0;
        s.f5428 = 0;
        s.f2568 = 0;
        s.f256c = 0;
        return done(Some(0x10_001C), false);
    }
    NONE
}

/// Blade Mode exit BGM event name for `+0x4C4`, and the new `+0x4C4` (always 5).
/// Original: 0x00869630 (Raiden side) / 0x008AA950 (same body, other class).
pub fn blade_exit_bgm(f4c4: u32) -> (Option<&'static str>, u32) {
    let ev = match f4c4 {
        0 => Some("bgm_Zangeki_Exit"),
        1 => Some("bgm_Zangeki_SP_Exit"),
        2 => Some("bgm_Zangeki_SP_Ray1_Exit"),
        3 => Some("bgm_Zangeki_SP_Ray2_Exit"),
        4 => Some("bgm_Datsu_Exit"),
        _ => None,
    };
    (ev, 5)
}

/// Original: 0x008696C0 / 0x008AA9E0 (`+0x524` += 240).
pub fn add_240(f524: f32) -> f32 {
    f524 + 240.0
}

/// Original: 0x008779B0 / 0x008B8BB0. `owner_kind` is `+0x40C8` of the owner,
/// `handle_set` is `FUN_00a81330 != 0`, `airborne` is 0x00876530 / 0x008B7810 and
/// `fe0` is `+0xE0`. Returns true unless the actor is airborne with `+0xE0 == 0`.
pub fn owner_allows(owner_kind: i32, handle_set: bool, airborne: bool, fe0: u32) -> bool {
    if matches!(owner_kind, 9 | 0xC | 0xD | 0xF) || handle_set {
        return true;
    }
    !(airborne && fe0 == 0)
}

/// Fields of `0x0086E930`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NeckBlend {
    /// `+0x1078` (byte).
    pub f1078: u8,
    /// `+0xB74`.
    pub fb74: u32,
    /// `+0x5450` (byte).
    pub f5450: u8,
}

/// Original: 0x0086E930. Returns true when the three motion blends are issued
/// (motion 0xBA layer 1, 0xB9 layer 2, then 0xB9 on the attached object via
/// 0x00864400; blend 1/15).
pub fn neck_blend_update(n: &mut NeckBlend) -> bool {
    if n.f1078 > 3 {
        n.f5450 = 0;
        return false;
    }
    if n.fb74 == 0 && n.f5450 < 2 {
        n.f5450 = 2;
        return true;
    }
    false
}

/// Original: 0x008A20E0. Attach `(offset, rotation)` for a sub-weapon kind.
pub fn sub_weapon_attach(kind: u32) -> ([f32; 3], [f32; 3]) {
    match kind {
        1 | 4 => ([0.0, -0.03, 0.0], [0.0; 3]),
        7 => ([0.0, 0.0, -0.1], [0.0, 0.0, -1.570_796_4]),
        10 => ([0.0, 0.0, -0.2], [-3.141_592_7, 0.0, 0.0]),
        _ => ([0.0; 3], [0.0; 3]),
    }
}

/// Original: 0x008A2740 (light input held or latched).
pub fn light_input(s: &AttackState, c: &AttackCtx) -> bool {
    (c.cfc & c.e20) != 0 || s.f2568 != 0
}

/// Original: 0x008A2760 (strong input held or latched).
pub fn strong_input(s: &AttackState, c: &AttackCtx) -> bool {
    (c.cfc & c.e24) != 0 || s.f256c != 0
}

/// Builds the request `0x008ABC80` issues: saves the previous action, requests
/// `action`, and stops effect 0x34 when it is active and the action is not in
/// the 0x80000 family. Clears `+0x5700` accordingly.
/// Original: 0x008ABC80.
pub fn change_action(s: &mut AttackState, action: u32, vibrate: Option<(u32, u32)>) -> ActionRequest {
    let stop = (action & 0xFFFF_0000) != 0x8_0000 && s.f5700 != 0;
    if stop {
        s.f5700 = 0;
    }
    ActionRequest { action, vibrate, save_prev: true, stop_effect_34: stop, attach_sub_weapon: false }
}

/// Original: 0x008ABE00 (attack from a move). `vib` is the call's argument.
pub fn attack_from_move(s: &mut AttackState, c: &AttackCtx, vib: bool) -> Option<ActionRequest> {
    let v = if vib { Some((1, 1)) } else { None };
    if ((s.f2654 & 2) == 0 || s.f2620 < 3) && light_input(s, c) {
        s.f2568 = 0;
        return Some(change_action(s, 0x2_0002, v));
    }
    if strong_input(s, c) && (s.f2654 & 1) == 0 {
        s.f256c = 0;
        return Some(change_action(s, 0x2_0003, v));
    }
    None
}

/// Original: 0x008ABF00 (light first, else strong).
pub fn attack_from_move_b(s: &mut AttackState, c: &AttackCtx, vib: bool) -> Option<ActionRequest> {
    let v = if vib { Some((1, 1)) } else { None };
    if light_input(s, c) {
        s.f2568 = 0;
        Some(change_action(s, 0x2_0004, v))
    } else if strong_input(s, c) {
        s.f256c = 0;
        Some(change_action(s, 0x2_0005, v))
    } else {
        None
    }
}

/// Original: 0x008ABFD0 (needs `+0x25F8`; strong gives 0x20005, light 0x20006
/// without vibration).
pub fn attack_from_move_c(s: &mut AttackState, c: &AttackCtx, vib: bool) -> Option<ActionRequest> {
    if s.f25f8 == 0 {
        return None;
    }
    if strong_input(s, c) {
        s.f25f8 = 0;
        s.f256c = 0;
        let v = if vib { Some((1, 1)) } else { None };
        return Some(change_action(s, 0x2_0005, v));
    }
    if light_input(s, c) {
        s.f25f8 = 0;
        s.f2568 = 0;
        return Some(change_action(s, 0x2_0006, None));
    }
    None
}

/// Engine answers for `0x008AC1F0`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SubDraw {
    /// `FUN_008a6450`.
    pub ready: bool,
    /// `FUN_00b7f610 != 0`.
    pub has_sub_weapon: bool,
    /// Current action is `0x80003` (`FUN_00a8cbe0`).
    pub in_80003: bool,
}

/// Original: 0x008AC1F0 (draw the sub-weapon: action 0x80004 + attach).
pub fn sub_weapon_draw(s: &mut AttackState, c: &AttackCtx, d: &SubDraw, vib: bool) -> Option<ActionRequest> {
    if c.flags & FLAG_SUBWEAPON_OFF != 0 || !d.ready || !d.has_sub_weapon || d.in_80003 {
        return None;
    }
    let v = if vib { Some((1, 0)) } else { None };
    let mut r = change_action(s, 0x8_0004, v);
    r.attach_sub_weapon = true;
    Some(r)
}

/// Extra engine answers for `0x008B9DA0`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AirAttackCtx {
    pub draw: SubDraw,
    /// Current action is `0x20001` (`FUN_00a8cbe0`).
    pub in_20001: bool,
}

/// Original: 0x008B9DA0 (attack dispatch while attacking / from moves).
pub fn attack_in_move(
    s: &mut AttackState,
    c: &AttackCtx,
    x: &AirAttackCtx,
    force_b: bool,
    force_a: bool,
    vib: bool,
) -> Option<ActionRequest> {
    if c.flags & FLAG_ATTACK_OFF != 0 {
        return None;
    }
    if force_b {
        return attack_from_move_b(s, c, vib);
    }
    if force_a {
        return attack_from_move(s, c, vib);
    }
    if (c.cf8 & c.e3c) != 0 {
        if let Some(r) = sub_weapon_draw(s, c, &x.draw, vib) {
            return Some(r);
        }
    }
    let chain_ok = !x.in_20001 || c.track_0;
    if chain_ok {
        if let Some(r) = attack_from_move_c(s, c, vib) {
            return Some(r);
        }
        if light_input(s, c) {
            let v = if vib { Some((1, 1)) } else { None };
            s.f2568 = 0;
            return Some(change_action(s, 0x2_0000, v));
        }
    }
    if strong_input(s, c) {
        let v = if vib { Some((1, 1)) } else { None };
        s.f256c = 0;
        return Some(change_action(s, 0x2_0001, v));
    }
    None
}

/// Outcome of the ground-state dispatcher `0x008C8C50`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroundOutcome {
    /// Returns `0xE0000` without changing action.
    Stay,
    /// `0x008B9DA0` handled it; the current action is returned and `0xE0000` requested.
    AttackHandled,
    /// Changed to the action (via 0x008ABC80), then `0xE0000` requested.
    Act(ActionRequest),
}

/// Extra engine answers for `0x008C8C50`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GroundCtx {
    /// `FlagsTrack(0x11)`, `(0x1C)`.
    pub track_11: bool,
    pub track_1c: bool,
    /// `+0x764 != 0` and `0x008E2740` (proxy airborne).
    pub proxy_airborne: bool,
    /// `+0x40CC`.
    pub f40cc: u32,
    /// `+0xD28` squared stick magnitude.
    pub fd28: f32,
    /// `+0xE18` jump mask.
    pub e18: u32,
}

/// Original: 0x008C8C50. `attack` stands for `0x008B9DA0(0,0,0)` (evaluated
/// lazily, only when `FlagsTrack(1)` holds).
pub fn ground_dispatch<F: FnOnce(&mut AttackState) -> bool>(
    s: &mut AttackState,
    c: &AttackCtx,
    g: &GroundCtx,
    attack: F,
) -> GroundOutcome {
    if c.flags2 & FLAG2_BIT30 == 0 && c.track_22 && s.fe70 > 0 {
        s.fe70 = 0;
        return GroundOutcome::Act(change_action(s, 0x9_0000, None));
    }
    if c.track_1 && attack(s) {
        return GroundOutcome::AttackHandled;
    }
    let ledge_input = (c.cfc & g.e18) != 0 || s.f25bc != 0;
    if g.track_1c && g.proxy_airborne && ledge_input && c.flags & 0x400 == 0 {
        s.f25bc = 0;
        return GroundOutcome::Act(change_action(s, 0x1_0005, None));
    }
    if c.flags2 & FLAG2_BIT30 != 0 {
        return GroundOutcome::Stay;
    }
    let auto_run = c.flags & 0x4000 == 0 && g.track_11 && g.f40cc != 0;
    let action = if auto_run {
        0x1_0004
    } else {
        if !c.track_0 || g.fd28 <= 90000.0 {
            return GroundOutcome::Stay;
        }
        if c.flags & 0x100_0000 != 0 || c.flags & 0x10 != 0 || g.f40cc == 0 {
            0x1_0002
        } else {
            0x1_0004
        }
    };
    GroundOutcome::Act(change_action(s, action, None))
}

/// Original: 0x00DA9610 (clear `+0x4C` / `+0x54` of the attached object).
pub fn clear_attached(f4c: &mut u32, f54: &mut u32) {
    *f4c = 0;
    *f54 = 0;
}

/// Original: 0x00DA97C0 / 0x00DA97E0: the field at `+0x340` / `+0x344` of the
/// object at `+0x6E8` is zero, or there is no such object.
pub fn linked_field_clear(linked: Option<u32>) -> bool {
    linked.map_or(true, |v| v == 0)
}

/// One guts candidate for `0x0088FAA0` / `0x008C23E0`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GutCandidate {
    /// Entity hidden bit (`flags28 & 2`).
    pub hidden: bool,
    /// Entity is the excluded one.
    pub excluded: bool,
    /// Owner `+0x44` (height) and candidate `+0x44`.
    pub owner_y: f32,
    pub cand_y: f32,
    /// Candidate `+0x910`.
    pub f910: u32,
    /// Candidate `+0x988` (only `0x0088FAA0` requires it zero).
    pub f988: u32,
    /// Squared distance owner reference to candidate.
    pub dist_sq: f32,
    /// Candidate yaw minus requested yaw (wrapped here).
    pub yaw_delta: f32,
}

/// Original: 0x008C23E0 (`require_f988_zero = false`) / 0x0088FAA0 (`true`):
/// candidate filter. `any_height` is the call's `param_7`, `radius` `param_5`,
/// `window` `param_4`. The entity iteration and list append are engine state.
pub fn gut_candidate_ok(
    g: &GutCandidate,
    any_height: bool,
    radius: f32,
    window: f32,
    require_f988_zero: bool,
) -> bool {
    if g.hidden || g.excluded {
        return false;
    }
    let height_ok = any_height || g.owner_y <= g.cand_y || (g.owner_y - g.cand_y).abs() <= 3.0;
    height_ok
        && g.f910 != 0
        && (!require_f988_zero || g.f988 == 0)
        && g.dist_sq <= radius * radius
        && wrap_angle(g.yaw_delta).abs() <= window
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> AttackCtx {
        AttackCtx { cfc: 1, e20: 1, e24: 2, e3c: 4, ..Default::default() }
    }

    #[test]
    fn sub_weapon_kinds() {
        let mut s = AttackState { f2620: 5, ..Default::default() };
        let mut c = AttackCtx { sub_kind: Some(7), ..Default::default() };
        assert_eq!(sub_weapon_use(&mut s, &c), Some(0x10_003A));
        assert_eq!(s.f2620, 5);
        c.sub_kind = Some(5);
        assert_eq!(sub_weapon_use(&mut s, &c), Some(0x10_0040));
        assert_eq!(s.f2620, 0);
        c.sub_kind = Some(9);
        assert_eq!(sub_weapon_use(&mut s, &c), None);
        c.flags = FLAG_SUBWEAPON_OFF;
        c.has_held = true;
        assert_eq!(sub_weapon_use(&mut s, &c), None);
    }

    #[test]
    fn light_start_wraps_combo() {
        let mut s = AttackState { f2568: 1, f2620: 4, ..Default::default() };
        let r = light_attack_start(&mut s, &ctx(), false);
        assert_eq!(r, Some((0x10_000F, false)));
        assert_eq!(s.f2620, 0);
        assert_eq!(s.f2568, 0);
    }

    #[test]
    fn dispatch_dodge_and_blocked() {
        let mut s = AttackState { fe70: 1, ..Default::default() };
        let r = attack_dispatch(&mut s, &ctx(), &AttackRequest::default());
        assert_eq!(r.action, Some(0x10_001B));
        assert_eq!(s.fe70, 0);
        let mut c = ctx();
        c.flags = FLAG_ATTACK_OFF;
        s.fe70 = 1;
        assert!(!attack_dispatch(&mut s, &c, &AttackRequest::default()).handled);
        assert_eq!(s.fe70, 1);
    }

    #[test]
    fn dispatch_light_needs_slots() {
        let req = AttackRequest { p9: 1, ..Default::default() };
        let mut s = AttackState::default();
        assert!(!attack_dispatch(&mut s, &ctx(), &req).handled);
        s.f5430 = 1;
        s.f542c = 1;
        let r = attack_dispatch(&mut s, &ctx(), &req);
        assert_eq!(r.action, Some(0x10_0011));
        assert_eq!(s.f5430, 0);
    }

    #[test]
    fn move_attack_stops_effect() {
        let mut s = AttackState { f2568: 1, f5700: 1, ..Default::default() };
        let r = attack_from_move(&mut s, &ctx(), true).unwrap();
        assert_eq!(r.action, 0x2_0002);
        assert_eq!(r.vibrate, Some((1, 1)));
        assert!(r.stop_effect_34);
        assert_eq!(s.f5700, 0);
        let r = sub_weapon_draw(&mut s, &ctx(), &SubDraw { ready: true, has_sub_weapon: true, in_80003: false }, false);
        assert!(r.unwrap().attach_sub_weapon);
    }

    #[test]
    fn ground_run_choice() {
        let mut s = AttackState::default();
        let mut c = ctx();
        c.track_0 = true;
        let g = GroundCtx { fd28: 100_000.0, f40cc: 1, ..Default::default() };
        match ground_dispatch(&mut s, &c, &g, |_| false) {
            GroundOutcome::Act(r) => assert_eq!(r.action, 0x1_0004),
            o => panic!("{:?}", o),
        }
        c.flags = 0x10;
        match ground_dispatch(&mut s, &c, &g, |_| false) {
            GroundOutcome::Act(r) => assert_eq!(r.action, 0x1_0002),
            o => panic!("{:?}", o),
        }
        let slow = GroundCtx { fd28: 10.0, ..g };
        assert_eq!(ground_dispatch(&mut s, &c, &slow, |_| false), GroundOutcome::Stay);
    }

    #[test]
    fn small_helpers() {
        assert_eq!(blade_exit_bgm(4), (Some("bgm_Datsu_Exit"), 5));
        assert_eq!(blade_exit_bgm(5), (None, 5));
        assert_eq!(sub_weapon_attach(7).1[2], -1.570_796_4);
        assert!(owner_allows(9, false, true, 0));
        assert!(!owner_allows(1, false, true, 0));
        let mut n = NeckBlend { f5450: 0, ..Default::default() };
        assert!(neck_blend_update(&mut n));
        assert!(!neck_blend_update(&mut n));
        let mut t = TimerArm::default();
        assert!(arm_timer(&mut t));
        assert!(!arm_timer(&mut t));
        assert!(linked_field_clear(None));
        let g = GutCandidate { f910: 1, dist_sq: 4.0, owner_y: 10.0, cand_y: 0.0, ..Default::default() };
        assert!(!gut_candidate_ok(&g, false, 3.0, 1.0, false));
        assert!(gut_candidate_ok(&g, true, 3.0, 1.0, false));
    }
}
