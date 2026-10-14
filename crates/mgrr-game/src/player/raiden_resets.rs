//! Raiden queued-event pop, attack-start reset, aerial attack `0x5E`, custom-weapon actions
//! `0x8F..0x93` and a few small predicates (`0x00B94B00`..`0x00BA1AF0`).
//!
//! Engine calls (motion starts, vtable slots, action changes) come back as values in the
//! result structs; the caller performs them in the listed order.

const PI: f32 = std::f32::consts::PI;

fn wrap(a: f32) -> f32 {
    // 0x00DDBA30: angle wrapped into -pi..pi
    let mut a = a;
    while a > PI {
        a -= 2.0 * PI;
    }
    while a < -PI {
        a += 2.0 * PI;
    }
    a
}

/// Queue fields of `Pl0000`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EventQueue {
    /// `+0x2970` queue active.
    pub active: bool,
    /// `+0x2858` entry count.
    pub count: u32,
    /// `+0x2860` timer.
    pub timer: f32,
    /// `+0x2864` timer reload.
    pub reload: f32,
    /// `+0x2974` "popped this frame".
    pub popped: bool,
}

/// Original: 0x00B94B00 (queued event pop)
///
/// Returns the index of the 0x120-byte entry the caller copies out and erases.
/// `count_after_erase` gives the entry count once it was erased; the queue deactivates
/// at zero.
pub fn queued_event_pop(q: &mut EventQueue, dt: f32, count_after_erase: impl FnOnce(u32) -> u32) -> Option<u32> {
    q.popped = false;
    if !q.active || q.count == 0 {
        return None;
    }
    q.timer -= dt;
    if q.timer >= 0.0 {
        return None;
    }
    q.popped = true;
    let idx = q.count - 1;
    q.count = count_after_erase(idx);
    q.timer = q.reload;
    if q.count == 0 {
        q.active = false;
    }
    Some(idx)
}

/// Original: 0x00B94D60 (Pl0000 slot 107)
///
/// The value handed to `0x00DDBAA0`: `-(y / |w|)` of the record (`+8` and `+0x20..+0x28`).
pub fn slot107_angle_arg(y: f32, w: [f32; 3]) -> f32 {
    -(y / (w[2] * w[2] + w[1] * w[1] + w[0] * w[0]).sqrt())
}

/// Fields the attack-start reset writes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AttackResetState {
    /// `DAT_01BEA090`.
    pub g_flags_90: u32,
    /// `DAT_01BEA060`.
    pub g_flags_60: u32,
    /// `+0x90` pitch.
    pub pitch: f32,
    /// Radius set through `0x008E4780`.
    pub free_run_radius: f32,
    /// `+0x5074`.
    pub f5074: u32,
    /// `+0x416C`.
    pub f416c: u32,
    /// `+0x5080`.
    pub f5080: u32,
    /// `+0x392C`.
    pub f392c: u32,
    /// `+0x3858`.
    pub f3858: u32,
}

/// Engine calls of the attack-start reset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AttackResetCalls {
    /// `0x00A9E120(3, 0x711, 0)` sheath (`DAT_01BEA090` bit 31).
    pub sheath_711: bool,
    /// Layers `first..=last` faded over the time (`0x00A94BC0`).
    pub fade_layers: (u32, u32, f32),
    /// Bone `0xF00` found: its new `+0xA2` flags.
    pub bone_f00_flags: Option<u16>,
}

/// Original: 0x00B94FC0 (attack-start reset)
pub fn attack_start_reset(s: &mut AttackResetState, bone_f00_flags: Option<u16>) -> AttackResetCalls {
    s.f3858 = 0;
    s.f392c = 3;
    let sheath = s.g_flags_90 & 0x8000_0000 != 0;
    s.pitch = 0.0;
    s.free_run_radius = 0.35;
    s.f5074 = 0;
    s.f416c = 0;
    s.f5080 = 1;
    s.g_flags_60 &= 0xFFBF_FFFF;
    s.g_flags_90 &= !0x40;
    AttackResetCalls {
        sheath_711: sheath,
        fade_layers: (2, 8, 1.0 / 60.0),
        bone_f00_flags: bone_f00_flags.map(|f| f | 0x1000),
    }
}

/// Original: 0x00B95330 (Pl0000 slot 203, "in Blade Mode")
///
/// `attached_field_175` is the attached work's `+0x5D4` when it casts (`None`: no object
/// or the cast fails).
pub fn in_blade_mode(attached_field_175: Option<u32>, g_flags_90: u32, action: u32, f40c8: u32) -> bool {
    if matches!(attached_field_175, Some(v) if v != 0) {
        return false;
    }
    if g_flags_90 & 0x2000_0000 != 0 || action == 0x45 {
        return true;
    }
    f40c8 != 0
}

/// Original: 0x00B953A0 (work `+0x528` gate, then `vtable +0x32C`)
pub fn work_528_gate(cast_field_14a: Option<u32>, vtable_32c: impl FnOnce() -> u32) -> u32 {
    match cast_field_14a {
        Some(v) if v != 0 => vtable_32c(),
        _ => 0,
    }
}

/// Original: 0x00B95E30 (stick past the dead zone)
///
/// `radius` is the dead-zone object's `+0x14C`, `stick_sq` is `+0xD28`.
pub fn stick_past_dead_zone(radius: f32, stick_sq: f32) -> bool {
    radius * radius < stick_sq
}

/// Original: 0x00B95E80 (wall action from the held button)
///
/// `held` is `+0xCF8 & +0xE48`; the probes are `0x00B8B920`, `0x00B8B9C0`, `0x00B8B840`
/// (run lazily in this order).
pub fn wall_action(
    held: bool,
    probe_b920: impl FnOnce() -> bool,
    probe_b9c0: impl FnOnce() -> bool,
    probe_b840: impl FnOnce() -> bool,
) -> u32 {
    if !held {
        return 0;
    }
    if probe_b920() {
        return 3;
    }
    if probe_b9c0() {
        return 4;
    }
    probe_b840() as u32
}

/// Result of the custom-weapon attack chooser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CustomAttackOut {
    pub action: u32,
    /// `+0x2790` = 0.
    pub clear_2790: bool,
    /// `+0x2620` = 0.
    pub clear_2620: bool,
}

/// Original: 0x00B9D610 (custom-weapon attack choice)
///
/// `weapon_89` is `0x00B876D0` (weapon 8/9), `weapon_ok` is `0x00B8F1B0`, `weapon` is the
/// current weapon id (`vtable +0x6C` of `0x00C13920`).
pub fn custom_weapon_attack(g_flags_90: u32, weapon_89: bool, weapon_ok: bool, weapon: u32) -> Option<CustomAttackOut> {
    if g_flags_90 & 0x40000 != 0 {
        return None;
    }
    if weapon_89 {
        return Some(CustomAttackOut { action: 0x8A, clear_2790: true, clear_2620: true });
    }
    if !weapon_ok {
        return None;
    }
    match weapon {
        1..=4 | 7 => Some(CustomAttackOut { action: 0x80, clear_2790: false, clear_2620: false }),
        5 | 6 => Some(CustomAttackOut { action: 0x86, clear_2790: false, clear_2620: true }),
        _ => None,
    }
}

/// Fields of actions `0x8F`..`0x93`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CustomActionState {
    /// `+0x61C` phase.
    pub phase: u32,
    /// `+0x940`.
    pub f940: u32,
    /// `+0x944` turn done.
    pub f944: u32,
    /// `+0x920` timer / turned angle.
    pub f920: f32,
    /// `+0x94` yaw.
    pub yaw: f32,
    /// `+0x1408`.
    pub f1408: u32,
    /// `+0x26DC`.
    pub f26dc: f32,
    /// `+0xB80`.
    pub fb80: u32,
    /// `+0x2790`.
    pub f2790: u32,
    /// `+0x2794`.
    pub f2794: u32,
    /// `+0x2798` cooldown.
    pub f2798: f32,
    /// `+0x279C` cooldown reload.
    pub f279c: f32,
}

/// Engine calls of the custom-weapon actions.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CustomActionOut {
    /// Motion (id, blend) on the player model.
    pub motion: Option<(u32, f32)>,
    /// Weapon 8/9 plays a second motion with this id.
    pub motion_weapon8: Option<u32>,
    /// `0x00B94FC0` attack-start reset.
    pub attack_reset: bool,
    /// `0x00B94790` (sound bits) every frame after the first.
    pub sound_bits: bool,
    /// Change action.
    pub next_action: Option<u32>,
}

fn start_common(s: &mut CustomActionState, motion: u32, extra: u32, blend: f32, weapon8: bool, o: &mut CustomActionOut) {
    s.phase += 1;
    o.motion = Some((motion, blend));
    if weapon8 {
        o.motion_weapon8 = Some(extra);
    }
    o.attack_reset = true;
    s.f1408 = 0x701;
    s.f940 = 0;
}

/// Original: 0x00B9F3C0 (action 0x8F)
pub fn action_8f(s: &mut CustomActionState, dt: f32, weapon8: bool, motion_end: bool) -> CustomActionOut {
    let mut o = CustomActionOut::default();
    s.fb80 = 1;
    match s.phase {
        0 => {
            start_common(s, 0xB, 0x1C, 1.0 / 15.0, weapon8, &mut o);
            s.f2794 = 0;
            s.f2798 = s.f279c;
            s.f944 = 0;
            s.f920 = 0.0;
        }
        1 => {}
        _ => return o,
    }
    s.f26dc = 3.0;
    o.sound_bits = true;
    if motion_end {
        o.next_action = Some(0x91);
    }
    if s.f944 == 0 {
        s.yaw = wrap(dt * 0.034_906_585 + s.yaw);
        s.f920 += dt * 0.034_906_585;
        if s.f920 >= 1.570_796_4 {
            s.f944 = 1;
        }
    }
    o
}

/// Original: 0x00B9F5B0 (action 0x90)
pub fn action_90(s: &mut CustomActionState, weapon8: bool, motion_end: bool) -> CustomActionOut {
    let mut o = CustomActionOut::default();
    s.fb80 = 1;
    match s.phase {
        0 => start_common(s, 0xF, 0x20, 1.0 / 15.0, weapon8, &mut o),
        1 => {}
        _ => return o,
    }
    s.f26dc = 3.0;
    o.sound_bits = true;
    if motion_end {
        o.next_action = Some(0x8B);
    }
    o
}

/// Original: 0x00B9F710 (action 0x91)
pub fn action_91(s: &mut CustomActionState, weapon8: bool) -> CustomActionOut {
    let mut o = CustomActionOut::default();
    s.fb80 = 1;
    match s.phase {
        0 => start_common(s, 0xC, 0x1D, 1.0 / 15.0, weapon8, &mut o),
        1 => {}
        _ => return o,
    }
    s.f26dc = 3.0;
    o.sound_bits = true;
    o
}

/// Original: 0x00B9F850 (actions 0x92 / 0x93)
///
/// `stick_sq` is the stick power (`+0xD28`), `stick_angle` the stick yaw (`+0xD30`). While
/// the stick is held past 300 (squared 90000) the yaw turns 0.5 degrees a second when the
/// stick is within about 60 degrees of the front or back (0x93 mirrors the signs).
pub fn action_92_93(
    s: &mut CustomActionState,
    action: u32,
    dt: f32,
    weapon8: bool,
    stick_sq: f32,
    stick_angle: f32,
) -> CustomActionOut {
    let mut o = CustomActionOut::default();
    s.f2798 -= dt;
    if s.f2798 < 0.0 {
        s.f2794 = 1;
        s.f2798 = -1.0;
        s.f2790 = 1;
    }
    s.fb80 = 1;
    match s.phase {
        0 => {
            let (m, m8) = if action == 0x93 { (0xE, 0x1F) } else { (0xD, 0x1E) };
            let _ = m8;
            start_common(s, m, m + 0x11, 1.0 / 30.0, weapon8, &mut o);
            s.f920 = 0.0;
        }
        1 => {}
        _ => return o,
    }
    s.f26dc = 3.0;
    o.sound_bits = true;
    s.f920 += dt;
    if stick_sq > 90000.0 {
        let step = dt * 0.008_726_646;
        let d1 = wrap(stick_angle - s.yaw);
        let d2 = wrap(stick_angle - wrap(s.yaw + PI));
        let lim = 1.096_622_8;
        let sign = if action == 0x92 { 1.0 } else { -1.0 };
        if d1 * d1 < lim {
            s.yaw = wrap(s.yaw + sign * step);
        }
        if d2 * d2 < lim {
            s.yaw = wrap(s.yaw - sign * step);
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_pops_when_timer_runs_out() {
        let mut q = EventQueue { active: true, count: 2, timer: 0.01, reload: 0.5, popped: false };
        assert_eq!(queued_event_pop(&mut q, 0.02, |i| i), Some(1));
        assert!(q.popped && q.count == 1 && q.timer == 0.5 && q.active);
        let mut q = EventQueue { active: true, count: 1, timer: 0.0, reload: 0.5, popped: false };
        assert_eq!(queued_event_pop(&mut q, 0.1, |_| 0), Some(0));
        assert!(!q.active);
        let mut q = EventQueue { active: true, count: 1, timer: 5.0, reload: 0.5, popped: false };
        assert_eq!(queued_event_pop(&mut q, 0.1, |_| 0), None);
    }

    #[test]
    fn custom_weapon_choice() {
        assert_eq!(custom_weapon_attack(0, true, false, 0).unwrap().action, 0x8A);
        assert_eq!(custom_weapon_attack(0, false, true, 7).unwrap().action, 0x80);
        assert_eq!(custom_weapon_attack(0, false, true, 6).unwrap().action, 0x86);
        assert!(custom_weapon_attack(0x40000, true, true, 1).is_none());
        assert!(custom_weapon_attack(0, false, true, 8).is_none());
    }

    #[test]
    fn blade_mode_predicate() {
        assert!(!in_blade_mode(Some(1), 0x2000_0000, 0, 1));
        assert!(in_blade_mode(None, 0x2000_0000, 0, 0));
        assert!(in_blade_mode(None, 0, 0x45, 0));
        assert!(!in_blade_mode(None, 0, 1, 0));
        assert!(in_blade_mode(None, 0, 1, 1));
    }

    #[test]
    fn wall_action_order() {
        assert_eq!(wall_action(false, || true, || true, || true), 0);
        assert_eq!(wall_action(true, || true, || true, || true), 3);
        assert_eq!(wall_action(true, || false, || true, || true), 4);
        assert_eq!(wall_action(true, || false, || false, || true), 1);
    }

    #[test]
    fn dead_zone_and_gate() {
        assert!(stick_past_dead_zone(2.0, 5.0));
        assert!(!stick_past_dead_zone(3.0, 5.0));
        assert_eq!(work_528_gate(Some(1), || 7), 7);
        assert_eq!(work_528_gate(None, || 7), 0);
        assert!((slot107_angle_arg(1.0, [0.0, 0.0, 2.0]) + 0.5).abs() < 1e-6);
    }

    #[test]
    fn attack_reset_sheath() {
        let mut s = AttackResetState {
            g_flags_90: 0x8000_0040,
            g_flags_60: 0xFFFF_FFFF,
            pitch: 1.0,
            free_run_radius: 0.0,
            f5074: 1,
            f416c: 1,
            f5080: 0,
            f392c: 0,
            f3858: 9,
        };
        let c = attack_start_reset(&mut s, Some(0));
        assert!(c.sheath_711);
        assert_eq!(s.g_flags_90, 0x8000_0000);
        assert_eq!(s.g_flags_60 & 0x40_0000, 0);
        assert_eq!(c.bone_f00_flags, Some(0x1000));
        assert_eq!((s.f392c, s.f3858, s.f5080), (3, 0, 1));
    }

    #[test]
    fn action_8f_starts_and_turns() {
        let mut s = CustomActionState::default();
        let o = action_8f(&mut s, 1.0 / 60.0, true, false);
        assert_eq!(o.motion, Some((0xB, 1.0 / 15.0)));
        assert_eq!(o.motion_weapon8, Some(0x1C));
        assert!(o.attack_reset && s.phase == 1 && s.f1408 == 0x701);
        assert!(s.yaw > 0.0);
        let o = action_8f(&mut s, 1.0 / 60.0, false, true);
        assert_eq!(o.next_action, Some(0x91));
    }

    #[test]
    fn action_92_turns_toward_stick() {
        let mut s = CustomActionState { phase: 1, ..Default::default() };
        action_92_93(&mut s, 0x92, 1.0, false, 100000.0, 0.1);
        assert!(s.yaw > 0.0);
        let mut s = CustomActionState { phase: 1, ..Default::default() };
        action_92_93(&mut s, 0x93, 1.0, false, 100000.0, 0.1);
        assert!(s.yaw < 0.0);
        let mut s = CustomActionState { phase: 1, f2798: 0.0, ..Default::default() };
        action_92_93(&mut s, 0x92, 1.0, false, 0.0, 0.0);
        assert_eq!((s.f2794, s.f2790, s.f2798), (1, 1, -1.0));
    }
}
