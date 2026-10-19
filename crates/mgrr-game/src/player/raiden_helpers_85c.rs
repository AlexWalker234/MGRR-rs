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

// ---------------------------------------------------------------------------
// Small state-work helpers, the idle / move dispatcher and the Zandatsu start.
// ---------------------------------------------------------------------------

/// Motion map id `0x0085DCF0` plays on the paired object.
pub const PAIRED_MOTION: u32 = 0x11405;

/// What `0x0085DCF0` asks the engine for: play `motion` on the handle's object
/// (`FUN_00AA45F0(motion, p3, p2, 0, 0, blend, p4, 0, speed)`) and set `+0xB9C`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PairedMotion {
    pub motion: u32,
    pub blend: f32,
    pub speed: f32,
    /// New `+0xB9C`.
    pub fb9c: u32,
}

/// Original: 0x0085DCF0 (paired motion). `obj_exists` = the handle (`FUN_00A81330`)
/// and its object (`FUN_00A7C8A0`) both exist; otherwise nothing happens.
#[allow(dead_code)] // tested pure port; the paired-object motion player is not ported
pub fn paired_motion(obj_exists: bool) -> Option<PairedMotion> {
    obj_exists.then_some(PairedMotion { motion: PAIRED_MOTION, blend: 1.0, speed: 1.0, fb9c: 4 })
}

/// Original: 0x00860F40 (bone position in the root frame). `bone` is the bone row
/// of the bone matrix, `root` the object's root matrix. xyz goes through the inverse
/// root (rotation plus translation); w is copied unchanged.
#[allow(dead_code)] // tested pure port; no bone-matrix caller is wired to this helper yet
pub fn bone_in_root_frame(bone: [f32; 4], root: &crate::camera_core::Mat) -> [f32; 4] {
    use crate::camera_core::{inverse, transform_normal, translation};
    let inv = inverse(root);
    let p = transform_normal(bevy::prelude::Vec3::new(bone[0], bone[1], bone[2]), &inv)
        + translation(&inv);
    [p.x, p.y, p.z, bone[3]]
}

/// Class id `0x00864400` requires of the attached object (`DAT_01BE9D80`).
pub const ATTACHED_MOTION_CLASS: u32 = 0x01BE_9D80;

/// Original: 0x00864400 (attached-object motion). When the attached object exists
/// and is of class [`ATTACHED_MOTION_CLASS`], `FUN_00AA4080` is called with the
/// caller's five arguments plus the two returned trailing floats.
#[allow(dead_code)] // tested pure port; the attached-object motion player is not ported
pub fn attached_motion(class_ok: bool) -> Option<(f32, f32)> {
    class_ok.then_some((-1.0, 1.0))
}

/// Idle / move dispatch: run request `0x100001` (walk/run) and `0x100002` (sprint).
pub const ACT_RUN: u32 = 0x10_0001;
pub const ACT_SPRINT: u32 = 0x10_0002;
/// Airborne requests and the idle fallback of `0x0086F370`.
pub const ACT_AIR_ATTACK: u32 = 0x10_0004;
pub const ACT_AIR_C: u32 = 0x10_000C;
pub const ACT_AIR_LIGHT: u32 = 0x10_0017;
pub const ACT_AIR_STRONG: u32 = 0x10_0019;
pub const ACT_IDLE: u32 = 0x10_0007;
/// Squared stick magnitude (`+0xD28`) above which the stick counts, and above which
/// it sprints.
pub const STICK_MOVE_SQ: f32 = 90000.0;
pub const STICK_SPRINT_SQ: f32 = 810000.0;

/// Inputs of `0x0086F370` beyond [`AttackCtx`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct IdleMoveCtx {
    /// `+0x870` (nothing happens below 1).
    pub f870: i32,
    /// vfunc +0x1D8 returned zero (on the ground).
    pub ground: bool,
    /// `0x0086EFB0(track(0x1C), track(0x11), 1)` non-zero.
    pub jump_ok: bool,
    /// `+0xD28` squared stick magnitude.
    pub fd28: f32,
    /// `+0xE18` / `+0xE48` input masks.
    pub e18: u32,
    pub e48: u32,
    /// `FlagsTrack(0x1C)`.
    pub track_1c: bool,
}

/// Actor fields `0x0086F370` writes outside [`AttackState`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct IdleMoveState {
    /// `+0x261C` air attacks used.
    pub f261c: i32,
    /// `+0x2C5C`.
    pub f2c5c: f32,
    /// `+0x25B4` / `+0x25B8`.
    pub f25b4: u32,
    pub f25b8: u32,
}

/// Result of `0x0086F370`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IdleMoveOut {
    /// Returned action (the pending action read after the last taken branch).
    pub ret: u32,
    /// Actions this function requests itself, in order (`FUN_00A8CAF0`).
    pub requests: Vec<u32>,
    /// Times vfunc +0x39C ran.
    pub calls_39c: u32,
}

fn run_action(flags: u32, fd28: f32) -> u32 {
    if flags & 0x100_0000 != 0 || flags & 0x10 != 0 || fd28 <= STICK_SPRINT_SQ {
        ACT_RUN
    } else {
        ACT_SPRINT
    }
}

/// Original: 0x0086F370 (`Pl0000` idle / move dispatch). `attack` is the request
/// dispatcher ([`attack_dispatch`]); `call_39c` runs vfunc +0x39C and returns the
/// action it requested, if any. `pending` is the engine's pending action on entry;
/// it follows every request made here.
#[allow(dead_code)] // tested pure port; the controller drives its own idle / move states
pub fn idle_move_dispatch(
    s: &mut AttackState,
    m: &mut IdleMoveState,
    c: &AttackCtx,
    i: &IdleMoveCtx,
    mut attack: impl FnMut(&mut AttackState, &AttackRequest) -> AttackOut,
    mut call_39c: impl FnMut() -> Option<u32>,
    mut pending: u32,
) -> IdleMoveOut {
    let mut out = IdleMoveOut { ret: ACT_IDLE, ..Default::default() };
    if i.f870 < 1 {
        return out;
    }
    let request = |out: &mut IdleMoveOut, pending: &mut u32, a: u32| {
        out.requests.push(a);
        *pending = a;
    };
    let full = AttackRequest { p0: 1, p1: 1, p2: 1, p3: 1, p4: 1, p8: 1, p9: 1, ..Default::default() };
    let no_p4 = AttackRequest { p4: 0, ..full };
    let mut skip_tail = false;
    if i.ground {
        let mut try_attack = |s: &mut AttackState, pending: &mut u32, r: &AttackRequest| {
            let o = attack(s, r);
            if let Some(a) = o.action {
                *pending = a;
            }
            o.handled
        };
        let first = try_attack(s, &mut pending, &full)
            || (c.track_0 && try_attack(s, &mut pending, &no_p4))
            || (c.track_0 && i.fd28 > STICK_MOVE_SQ && {
                request(&mut out, &mut pending, run_action(c.flags, i.fd28));
                true
            });
        if first {
            out.ret = pending;
        }
        if i.jump_ok {
            if let Some(a) = call_39c() {
                pending = a;
            }
            out.calls_39c += 1;
            out.ret = pending;
        }
        let second = c.track_0 && try_attack(s, &mut pending, &no_p4);
        if !second {
            if !c.track_0 || i.fd28 <= STICK_MOVE_SQ {
                skip_tail = true;
            } else {
                request(&mut out, &mut pending, run_action(c.flags, i.fd28));
            }
        }
        if !skip_tail {
            if let Some(a) = call_39c() {
                pending = a;
            }
            out.calls_39c += 1;
        }
    } else {
        if c.flags & FLAG_ATTACK_OFF == 0 && c.track_1 {
            let act = if s.f5430 == 0 || s.f542c == 0 || s.f2654 & 8 != 0 {
                if s.f2654 & 2 != 0 || (c.cfc & c.e20 == 0 && s.f2568 == 0) {
                    None
                } else {
                    s.f2568 = 0;
                    Some(ACT_AIR_LIGHT)
                }
            } else {
                s.f256c = 0;
                Some(ACT_AIR_STRONG)
            };
            if let Some(a) = act {
                s.f2620 = 0;
                request(&mut out, &mut pending, a);
                out.ret = pending;
            }
        }
        let air_track = c.track_0 || i.track_1c;
        if air_track {
            if c.flags & 0x400 == 0 && c.cfc & i.e18 != 0 && m.f261c < 2 {
                m.f2c5c = -1.0;
                m.f261c += 1;
                m.f25b4 = 0;
                s.f25bc = 0;
                request(&mut out, &mut pending, ACT_AIR_ATTACK);
                out.ret = pending;
            } else {
                m.f25b4 = 0;
                s.f25bc = 0;
                m.f25b8 = 0;
            }
        }
        if !air_track || s.f2654 & 0x80 != 0 || c.flags & 0x400 != 0 || c.cfc & i.e48 == 0 {
            skip_tail = true;
        } else {
            request(&mut out, &mut pending, ACT_AIR_C);
        }
    }
    if !skip_tail {
        out.ret = pending;
    }
    request(&mut out, &mut pending, ACT_IDLE);
    out
}

/// Original: 0x00876530 (Pl0000 state work, airborne check): owner vfunc +0x320 with
/// 1/60 (`v320`) non-zero.
#[allow(dead_code)] // tested pure port; the owner vfunc +0x320 is engine state
pub fn raiden_airborne(v320: bool) -> bool {
    v320
}

/// Original: 0x008B7810 (Pl1500 state work): false while `FlagsTrack(0x2B)`, `+0x6C8`
/// or `+0x6BC` is set; otherwise vfunc +0x320 (1/60) or `FUN_008E2740`.
#[allow(dead_code)] // tested pure port; the owner vfunc +0x320 / 0x008E2740 are engine state
pub fn proxy_airborne(track_2b: bool, f6c8: u32, f6bc: u32, v320: bool, e2740: bool) -> bool {
    !track_2b && f6c8 == 0 && f6bc == 0 && (v320 || e2740)
}

/// Original: 0x00877AD0 / 0x008B8CC0: the owner vector (vfunc +0x84) reduced to its
/// y component, written back through vfunc +0x88.
#[allow(dead_code)] // tested pure port; the vfunc +0x84 / +0x88 pair is engine state
pub fn y_only(v: [f32; 3]) -> [f32; 3] {
    [0.0, v[1], 0.0]
}

/// Field `0x008774A0` / `0x008B86A0` hand to `FUN_00B7AB30` (`+0x524`).
pub const STATE_WORK_FIELD: u32 = 0x524;
/// Fade time `0x008AAA30` passes to the effect controller `+0x190` (vfunc +8,
/// `DAT_0163B618`).
pub const EFFECT_FADE: f32 = 10.0;

/// Original: 0x008AAA30: effect controller `+0x190` vfunc +8 with `(10.0, 0, 0)`.
#[allow(dead_code)] // tested pure port; the effect controller is not ported
pub fn effect_fade_args() -> (f32, u32, u32) {
    (EFFECT_FADE, 0, 0)
}

/// What `0x008A66B0` (leave the current action) does after vfunc +0x314.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LeaveOut {
    /// `FUN_008E5C50(+0x544C)` releases the held object.
    pub release_held: bool,
    /// `FUN_00E26E90` plus the fader's `+0xE4/+0xE8/+0xEC` set to these values.
    pub fader: Option<[f32; 3]>,
}

/// Original: 0x008A66B0 (leave the current action). `f5450` is `+0x5450` (held
/// flag, cleared here), `f764` `+0x764`, `has_fader` = `FUN_00A92F90()` non-null.
#[allow(dead_code)] // tested pure port; the action-change path does not run leave hooks yet
pub fn leave_action(f5450: &mut u32, f764: u32, has_fader: bool) -> LeaveOut {
    let release_held = *f5450 != 0 && f764 != 0;
    if release_held {
        *f5450 = 0;
    }
    LeaveOut { release_held, fader: has_fader.then_some([1.0; 3]) }
}

/// Ray filter of the Zandatsu collision checks.
pub const DATSU_RAY_FILTER: u32 = 0xFFFF_0006;
/// `+0x4C0` object bits that make `0x0089D610` / `0x008D1370` ignore a hit.
pub const DATSU_RAY_MASK_PL0000: u32 = 0x40;
pub const DATSU_RAY_MASK_PL1500: u32 = 0x60;

/// One hit of the all-hits ray.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DatsuRayHit {
    /// The hit has a collidable body.
    pub body: bool,
    /// Body type byte.
    pub kind: u8,
    /// `FUN_008F8CF0(body, 1)` non-zero.
    pub excluded: bool,
    /// For type 1: the body's object `+0x4C0`, when the object exists.
    pub obj_4c0: Option<u32>,
    /// Hit fraction along the ray.
    pub frac: f32,
}

/// Original: 0x0089D610 (`DatsuJump::CollisionCheck`, mask 0x40) / 0x008D1370 (Pl1500,
/// mask 0x60): nearest accepted hit of an all-hits ray `from` -> `to`. `hits` is
/// `None` when the ray query itself failed. Returns (any accepted hit, point); the
/// point starts at (0,0,0,1).
#[allow(dead_code)] // tested pure port; the physics ray query is engine-side
pub fn datsu_ray_nearest(
    from: [f32; 4],
    to: [f32; 4],
    hits: Option<&[DatsuRayHit]>,
    mask: u32,
) -> (bool, [f32; 4]) {
    let mut out = [0.0, 0.0, 0.0, 1.0];
    let mut any = false;
    let dist = |p: [f32; 4]| {
        ((p[0] - from[0]).powi(2) + (p[1] - from[1]).powi(2) + (p[2] - from[2]).powi(2)).sqrt()
    };
    for h in hits.unwrap_or(&[]) {
        if !h.body || h.kind == 2 || h.excluded {
            continue;
        }
        if h.kind == 1 && h.obj_4c0.is_some_and(|f| f & mask != 0) {
            continue;
        }
        any = true;
        let t = h.frac;
        let lerp = |k: usize| (to[k] - from[k]) * t + from[k];
        let p = [lerp(0), lerp(1), lerp(2), lerp(3)];
        if (out[0] == 0.0 && out[1] == 0.0 && out[2] == 0.0) || dist(p) < dist(out) {
            out = p;
        }
    }
    (any, out)
}

/// Gut search radius of the Zandatsu start (`dist² <= 100`).
pub const DATSU_GUT_RADIUS_SQ: f32 = 100.0;
/// Class the selected gut's object must be (`DAT_01BE9CA8`).
pub const DATSU_GUT_CLASS: u32 = 0x01BE_9CA8;
/// Height above Raiden up to which a height-tested start picks kind 6.
pub const DATSU_SHORT_PL0000: f32 = 1.8;
pub const DATSU_SHORT_PL1500: f32 = 2.3;

/// Which Zandatsu start (`0x0089C390` or `0x008CE550`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatsuVariant {
    Pl0000,
    Pl1500,
}

/// Fields the Zandatsu start reads and writes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DatsuStartState {
    /// `+0x358` prompt shown.
    pub f358: u32,
    /// Owner `+0xBB8` / `+0xBBC`.
    pub fbb8: f32,
    pub fbbc: u32,
    /// `+0x2F4` started.
    pub f2f4: u32,
}

/// Engine answers the Zandatsu start consults.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DatsuStartIn {
    /// `DAT_01BEA090`.
    pub flags: u32,
    /// Owner `+0xCFC` (bit 0x20 = Zandatsu input).
    pub cfc: u32,
    /// `param_4` (start without the input).
    pub forced: bool,
    /// Guts list count.
    pub gut_count: i32,
    /// A gut within [`DATSU_GUT_RADIUS_SQ`] was selected, its object is of class
    /// [`DATSU_GUT_CLASS`] and the handle recheck held.
    pub target_ok: bool,
    /// `+0x330` (8 = kind 5).
    pub f330: u32,
    /// Pl1500: `param_2 + 0x2C` (5 = kind 5).
    pub request_kind: u32,
    /// `+0x188`.
    pub f188: u32,
    /// Pl0000: owner vfunc +0x320 (1/60) true; Pl1500: `0x008B8BB0` false.
    pub height_test: bool,
    /// Raiden's y and the gut's y.
    pub raiden_y: f32,
    pub gut_y: f32,
    /// Pl0000 ray branch: source y (the gut's when its object passes `0x00860B80`,
    /// else Raiden's), the downward ray's hit y and whether the 1.5 m ray hit.
    pub src_y: f32,
    pub hit1_y: Option<f32>,
    pub ray2_hit: bool,
    /// Pl1500 `+0x6B8` (prompt sound enabled).
    pub f6b8: u32,
}

/// Outcome of the Zandatsu start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatsuStart {
    /// Returns 0. `clear_prompt`: `DAT_01DC08BC` and `+0x358` were cleared.
    Off { clear_prompt: bool },
    /// Returns 0 after arming the prompt; `play_se` = the Datsu-in sound plays and
    /// the globals of [`datsu_in_globals`] are written.
    Prompt { play_se: bool },
    /// Returns 1: `FUN_00D82510(kind, param_3)` ran and `+0x2F4` = 1.
    Start(u32),
}

/// Original: 0x0089C390 (Pl0000) / 0x008CE550 (Pl1500): Zandatsu start. The guts list
/// iteration, the nearest-gut selection and the rays are engine work; their results
/// come in through `i`.
#[allow(dead_code)] // tested pure port; the controller enters Zandatsu through reactions::enter_zandatsu
pub fn datsu_start(v: DatsuVariant, st: &mut DatsuStartState, i: &DatsuStartIn) -> DatsuStart {
    if (i.flags as i32) < 0 || i.flags & 0x800 != 0 {
        return DatsuStart::Off { clear_prompt: false };
    }
    if i.gut_count < 1 {
        let clear = st.f358 != 0;
        st.f358 = 0;
        return DatsuStart::Off { clear_prompt: clear };
    }
    if i.cfc & 0x20 == 0 && !i.forced {
        let play_se = st.f358 == 0 && (v == DatsuVariant::Pl0000 || i.f6b8 != 0);
        st.f358 = 1;
        st.fbb8 = 2.0;
        st.fbbc = 2;
        return DatsuStart::Prompt { play_se };
    }
    if !i.target_ok {
        return DatsuStart::Off { clear_prompt: false };
    }
    st.fbb8 = 0.0;
    let kind = match v {
        DatsuVariant::Pl0000 if i.f330 == 8 => 5,
        DatsuVariant::Pl1500 if i.f330 == 8 || i.request_kind == 5 => 5,
        DatsuVariant::Pl0000 if i.height_test && i.f188 == 0 => {
            st.f358 = 0;
            if i.gut_y - i.raiden_y <= DATSU_SHORT_PL0000 { 6 } else { 5 }
        }
        DatsuVariant::Pl1500 if i.height_test && i.f188 == 0 => {
            st.f358 = 0;
            if i.gut_y - i.raiden_y <= DATSU_SHORT_PL1500 { 6 } else { 5 }
        }
        DatsuVariant::Pl0000 => {
            st.f358 = 0;
            let hit1_y = i.hit1_y.unwrap_or(i.raiden_y);
            if i.ray2_hit && i.src_y < i.raiden_y + 1.5 && i.src_y - hit1_y < 1.5 { 6 } else { 5 }
        }
        // The Pl1500 ray is cast but its result is not used.
        DatsuVariant::Pl1500 => {
            st.f358 = 0;
            5
        }
    };
    st.f2f4 = 1;
    DatsuStart::Start(kind)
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

    #[test]
    fn small_state_helpers() {
        let m = paired_motion(true).unwrap();
        assert_eq!((m.motion, m.fb9c, m.blend, m.speed), (0x11405, 4, 1.0, 1.0));
        assert!(paired_motion(false).is_none());
        assert_eq!(attached_motion(true), Some((-1.0, 1.0)));
        assert_eq!(attached_motion(false), None);
        assert!(raiden_airborne(true) && !raiden_airborne(false));
        assert!(proxy_airborne(false, 0, 0, false, true));
        assert!(!proxy_airborne(true, 0, 0, true, true));
        assert!(!proxy_airborne(false, 1, 0, true, true));
        assert!(!proxy_airborne(false, 0, 1, true, true));
        assert!(!proxy_airborne(false, 0, 0, false, false));
        assert_eq!(y_only([3.0, -2.5, 7.0]), [0.0, -2.5, 0.0]);
        assert_eq!(effect_fade_args(), (10.0, 0, 0));
        assert_eq!(STATE_WORK_FIELD, 0x524);
    }

    #[test]
    fn leave_releases_held() {
        let mut f = 1;
        let o = leave_action(&mut f, 1, true);
        assert!(o.release_held);
        assert_eq!(f, 0);
        assert_eq!(o.fader, Some([1.0; 3]));
        let mut f = 1;
        let o = leave_action(&mut f, 0, false);
        assert!(!o.release_held);
        assert_eq!((f, o.fader), (1, None));
    }

    #[test]
    fn bone_root_frame() {
        let mut root = crate::camera_core::IDENTITY;
        root[12] = 1.0;
        root[13] = 2.0;
        root[14] = 3.0;
        let p = bone_in_root_frame([5.0, 5.0, 5.0, 1.0], &root);
        assert!((p[0] - 4.0).abs() < 1e-5 && (p[1] - 3.0).abs() < 1e-5 && (p[2] - 2.0).abs() < 1e-5);
        assert_eq!(p[3], 1.0);
        let mut root = crate::camera_core::IDENTITY;
        root[0] = 2.0;
        root[5] = 2.0;
        root[10] = 2.0;
        root[12] = 2.0;
        let p = bone_in_root_frame([4.0, 6.0, 8.0, 0.5], &root);
        assert!((p[0] - 1.0).abs() < 1e-5 && (p[1] - 3.0).abs() < 1e-5 && (p[2] - 4.0).abs() < 1e-5);
        assert_eq!(p[3], 0.5);
    }

    #[test]
    fn datsu_ray_filters_and_nearest() {
        let from = [0.0, 10.0, 0.0, 1.0];
        let to = [0.0, 0.0, 0.0, 1.0];
        let hit = |frac| DatsuRayHit { body: true, kind: 0, frac, ..Default::default() };
        let hits = [
            DatsuRayHit { kind: 2, ..hit(0.1) },
            DatsuRayHit { excluded: true, ..hit(0.1) },
            DatsuRayHit { body: false, ..hit(0.1) },
            DatsuRayHit { kind: 1, obj_4c0: Some(0x40), ..hit(0.2) },
            hit(0.8),
            hit(0.5),
        ];
        let (any, p) = datsu_ray_nearest(from, to, Some(&hits), DATSU_RAY_MASK_PL0000);
        assert!(any);
        assert_eq!(p, [0.0, 5.0, 0.0, 1.0]);
        // The Pl1500 mask also skips bit 5.
        let h2 = [DatsuRayHit { kind: 1, obj_4c0: Some(0x20), ..hit(0.3) }];
        assert_eq!(datsu_ray_nearest(from, to, Some(&h2), DATSU_RAY_MASK_PL0000).1[1], 7.0);
        assert!(!datsu_ray_nearest(from, to, Some(&h2), DATSU_RAY_MASK_PL1500).0);
        assert_eq!(datsu_ray_nearest(from, to, None, 0x40), (false, [0.0, 0.0, 0.0, 1.0]));
    }

    fn datsu_in() -> DatsuStartIn {
        DatsuStartIn { cfc: 0x20, gut_count: 1, target_ok: true, ..Default::default() }
    }

    #[test]
    fn datsu_start_prompt_and_off() {
        let mut st = DatsuStartState { f358: 1, ..Default::default() };
        let i = DatsuStartIn { gut_count: 0, ..datsu_in() };
        assert_eq!(datsu_start(DatsuVariant::Pl0000, &mut st, &i), DatsuStart::Off { clear_prompt: true });
        assert_eq!(st.f358, 0);
        let i = DatsuStartIn { cfc: 0, ..datsu_in() };
        assert_eq!(datsu_start(DatsuVariant::Pl0000, &mut st, &i), DatsuStart::Prompt { play_se: true });
        assert_eq!((st.f358, st.fbb8, st.fbbc), (1, 2.0, 2));
        assert_eq!(datsu_start(DatsuVariant::Pl0000, &mut st, &i), DatsuStart::Prompt { play_se: false });
        let mut st = DatsuStartState::default();
        assert_eq!(datsu_start(DatsuVariant::Pl1500, &mut st, &i), DatsuStart::Prompt { play_se: false });
        let mut st = DatsuStartState::default();
        let i15 = DatsuStartIn { f6b8: 1, ..i };
        assert_eq!(datsu_start(DatsuVariant::Pl1500, &mut st, &i15), DatsuStart::Prompt { play_se: true });
        let i = DatsuStartIn { flags: 0x8000_0000, ..datsu_in() };
        assert_eq!(datsu_start(DatsuVariant::Pl0000, &mut st, &i), DatsuStart::Off { clear_prompt: false });
        let i = DatsuStartIn { flags: 0x800, ..datsu_in() };
        assert_eq!(datsu_start(DatsuVariant::Pl0000, &mut st, &i), DatsuStart::Off { clear_prompt: false });
    }

    #[test]
    fn datsu_start_kinds() {
        let mut st = DatsuStartState { f358: 1, fbb8: 2.0, ..Default::default() };
        let air = DatsuStartIn { height_test: true, gut_y: 1.8, ..datsu_in() };
        assert_eq!(datsu_start(DatsuVariant::Pl0000, &mut st, &air), DatsuStart::Start(6));
        assert_eq!((st.f358, st.fbb8, st.f2f4), (0, 0.0, 1));
        let high = DatsuStartIn { gut_y: 2.0, ..air };
        assert_eq!(datsu_start(DatsuVariant::Pl0000, &mut st, &high), DatsuStart::Start(5));
        assert_eq!(datsu_start(DatsuVariant::Pl1500, &mut st, &high), DatsuStart::Start(6));
        let mut st = DatsuStartState { f358: 1, ..Default::default() };
        let k8 = DatsuStartIn { f330: 8, ..air };
        assert_eq!(datsu_start(DatsuVariant::Pl0000, &mut st, &k8), DatsuStart::Start(5));
        assert_eq!(st.f358, 1);
        let rk5 = DatsuStartIn { request_kind: 5, ..air };
        assert_eq!(datsu_start(DatsuVariant::Pl1500, &mut st, &rk5), DatsuStart::Start(5));
        assert_eq!(st.f358, 1);
        let ground = DatsuStartIn { ray2_hit: true, src_y: 1.0, hit1_y: Some(0.0), ..datsu_in() };
        assert_eq!(datsu_start(DatsuVariant::Pl0000, &mut st, &ground), DatsuStart::Start(6));
        assert_eq!(st.f358, 0);
        let far = DatsuStartIn { src_y: 1.5, ..ground };
        assert_eq!(datsu_start(DatsuVariant::Pl0000, &mut st, &far), DatsuStart::Start(5));
        assert_eq!(datsu_start(DatsuVariant::Pl1500, &mut st, &ground), DatsuStart::Start(5));
        let none = DatsuStartIn { target_ok: false, ..ground };
        assert_eq!(datsu_start(DatsuVariant::Pl0000, &mut st, &none), DatsuStart::Off { clear_prompt: false });
    }

    fn no_attack(_: &mut AttackState, _: &AttackRequest) -> AttackOut {
        AttackOut::default()
    }

    #[test]
    fn idle_move_ground_run() {
        let mut s = AttackState::default();
        let mut m = IdleMoveState::default();
        let c = AttackCtx { track_0: true, ..Default::default() };
        let i = IdleMoveCtx { f870: 1, ground: true, fd28: 900000.0, ..Default::default() };
        let o = idle_move_dispatch(&mut s, &mut m, &c, &i, no_attack, || None, 0);
        assert_eq!(o.requests, vec![ACT_SPRINT, ACT_SPRINT, ACT_IDLE]);
        assert_eq!((o.ret, o.calls_39c), (ACT_SPRINT, 1));
        let c2 = AttackCtx { flags: 0x10, ..c };
        let o = idle_move_dispatch(&mut s, &mut m, &c2, &i, no_attack, || None, 0);
        assert_eq!(o.ret, ACT_RUN);
        // Stick idle: only the idle fallback is requested and returned.
        let still = IdleMoveCtx { fd28: 90000.0, ..i };
        let o = idle_move_dispatch(&mut s, &mut m, &c, &still, no_attack, || None, 0);
        assert_eq!((o.ret, o.requests.clone(), o.calls_39c), (ACT_IDLE, vec![ACT_IDLE], 0));
        // Jump: vfunc +0x39C's action is returned.
        let jump = IdleMoveCtx { jump_ok: true, ..still };
        let o = idle_move_dispatch(&mut s, &mut m, &c, &jump, no_attack, || Some(0x10_0005), 0);
        assert_eq!((o.ret, o.calls_39c), (0x10_0005, 1));
        let off = IdleMoveCtx { f870: 0, ..i };
        assert!(idle_move_dispatch(&mut s, &mut m, &c, &off, no_attack, || None, 0).requests.is_empty());
    }

    #[test]
    fn idle_move_ground_attack() {
        let mut s = AttackState::default();
        let mut m = IdleMoveState::default();
        let c = AttackCtx::default();
        let i = IdleMoveCtx { f870: 1, ground: true, ..Default::default() };
        let mut seen = Vec::new();
        let o = idle_move_dispatch(
            &mut s,
            &mut m,
            &c,
            &i,
            |_, r| {
                seen.push(r.p4);
                AttackOut { handled: true, action: Some(0x10_0010), call_a7c8a0: false }
            },
            || None,
            0,
        );
        assert_eq!(seen, vec![1]);
        assert_eq!((o.ret, o.requests.clone()), (0x10_0010, vec![ACT_IDLE]));
    }

    #[test]
    fn idle_move_air() {
        let mut s = AttackState { f2568: 1, f2620: 3, ..Default::default() };
        let mut m = IdleMoveState { f25b8: 9, ..Default::default() };
        let c = AttackCtx { track_1: true, track_0: true, cfc: 0x7, e20: 1, ..Default::default() };
        let i = IdleMoveCtx { f870: 1, e18: 2, e48: 4, ..Default::default() };
        let o = idle_move_dispatch(&mut s, &mut m, &c, &i, no_attack, || None, 0);
        assert_eq!(o.requests, vec![ACT_AIR_LIGHT, ACT_AIR_ATTACK, ACT_AIR_C, ACT_IDLE]);
        assert_eq!(o.ret, ACT_AIR_C);
        assert_eq!((s.f2568, s.f2620, m.f261c, m.f2c5c, m.f25b8), (0, 0, 1, -1.0, 9));
        // Strong press when both latches are set; air attacks capped at two.
        let mut s = AttackState { f256c: 1, f5430: 1, f542c: 1, ..Default::default() };
        let mut m = IdleMoveState { f261c: 2, f25b8: 9, ..Default::default() };
        let c2 = AttackCtx { cfc: 0x2, ..c };
        let o = idle_move_dispatch(&mut s, &mut m, &c2, &i, no_attack, || None, 0);
        assert_eq!(o.requests, vec![ACT_AIR_STRONG, ACT_IDLE]);
        assert_eq!((o.ret, s.f256c, m.f25b8), (ACT_AIR_STRONG, 0, 0));
    }
}
