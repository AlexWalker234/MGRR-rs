//! Raiden: Zangeki helpers, knocked-down input handlers, damage apply and sub-weapon
//! fields (`0x00B92A30`..`0x00B949B0`). Each function is a pure function over the
//! few fields it reads or writes; engine calls (handles, vtable slots, model attach)
//! stay with the caller.

use bevy::prelude::Vec2;

/// Original: 0x00B92A30 (button-cut plane from an angle)
///
/// The segment (0, 1000) -> (0, -1000) rotated about Z by `angle_deg` degrees.
pub fn cut_plane_line(angle_deg: f32) -> (Vec2, Vec2) {
    let (s, c) = angle_deg.to_radians().sin_cos();
    let rot = |y: f32| Vec2::new(-s * y, c * y);
    (rot(1000.0), rot(-1000.0))
}

/// Original: 0x00B92C60 (held handle `+0x878` test)
///
/// `held` is the resolved handle's `+0x878` (None when the handle does not resolve).
pub fn held_has_878(held: Option<u32>) -> bool {
    matches!(held, Some(v) if v != 0)
}

/// Original: 0x00B92CC0 (held handle `+0x8D0` clear)
///
/// When the handle resolves and is of class `DAT_01B35260`, `+0x8D0` is cleared.
pub fn clear_held_8d0(class_ok: bool, f8d0: &mut u32) {
    if class_ok {
        *f8d0 = 0;
    }
}

/// Original: 0x00B92E00 (work `+0x524` += 240)
pub fn add_240(f524: &mut f32) {
    *f524 += 240.0;
}

/// The units `0x00B92F30` calls by cut count.
pub const CUT_SOUND_FUNCS: [u32; 6] = [
    0x005E_E210,
    0x005E_E240,
    0x005E_E270,
    0x005E_E2A0,
    0x005E_E2D0,
    0x005E_E300,
];

/// Original: 0x00B92F30 (cut sound by count)
///
/// Counts above 5 always play the first sound unless work `+0x330` = 0x20; otherwise
/// the count picks 0..4 and anything above 4 the last.
pub fn cut_sound_func(count: u32, work_330: i32) -> u32 {
    if work_330 != 0x20 && count > 5 {
        return CUT_SOUND_FUNCS[0];
    }
    CUT_SOUND_FUNCS[(count as usize).min(5)]
}

/// Original: 0x00B93110 (erase entry n of a 0x120-byte array)
///
/// Shifts later entries down by one, decrements the count and returns `n`, or -1
/// when `n` is out of range or was the last entry. DEVIATION: a negative `n` returns
/// -1 (the original would index before the array).
pub fn erase_entry<T>(entries: &mut Vec<T>, n: i32) -> i32 {
    if n < 0 || n as usize >= entries.len() {
        return -1;
    }
    entries.remove(n as usize);
    if (n as usize) < entries.len() {
        n
    } else {
        -1
    }
}

/// Original: 0x00B93680 (area flag `+0x3BB8`)
///
/// `hit` is the area query result at Raiden's position (`0x00C3D9D0`) and `bits`
/// the result's word 2; the flag is bit 0x400000 of it.
pub fn area_flag(hit: bool, bits: u32) -> u32 {
    (hit && bits & 0x40_0000 != 0) as u32
}

/// Original: 0x00B94200 (input 0xCB, the 0xCF part)
///
/// Returns the new facing (`+0x94`, wrapped by the caller via `0x00DDBA30`) when the
/// state switches to 0xCF: phase `+0x61C` non-zero, parry check (`0x00B8CD60`)
/// false, sub-state 1, button 0xB pressed and `+0x2694` set; facing = `+0x2698` + pi.
pub fn input_cb_to_cf(
    phase: u32,
    parry_hit: bool,
    sub_state: u32,
    button_b: bool,
    f2694: u32,
    f2698: f32,
) -> Option<f32> {
    if phase != 0 && !parry_hit && sub_state == 1 && button_b && f2694 != 0 {
        Some(f2698 + std::f32::consts::PI)
    } else {
        None
    }
}

/// Original: 0x00B94280 (input 0xCF)
///
/// Phase 3 -> 4 when the step ends; returns whether the parry check runs
/// (`0x00B8CD60`, whenever the phase is non-zero).
pub fn input_cf(phase: &mut u32, step_done: bool) -> bool {
    if *phase == 0 {
        return false;
    }
    if *phase == 3 && step_done {
        *phase = 4;
    }
    true
}

/// What `0x00B942C0` asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KnockFlyInput {
    /// Call `vtable +0x1D4(1)` (after 3 frames).
    pub set_wide: bool,
    /// Then, if `vtable +0x1D8()` is non-zero, run the parry check `0x00B8CD60`.
    pub parry_if_wide: bool,
}

/// Original: 0x00B942C0 (input 0xD1, knock-flying)
///
/// `phase` is `+0x61C`, `timer` the frame counter at `+0x920`.
pub fn input_d1(phase: u32, timer: f32) -> KnockFlyInput {
    if phase == 0 {
        return KnockFlyInput::default();
    }
    KnockFlyInput {
        set_wide: timer > 3.0,
        parry_if_wide: true,
    }
}

/// Original: 0x00B943D0 (input 0xD4), 0x00B944B0 (input 0xD7)
///
/// Runs the parry check whenever the phase `+0x61C` is non-zero.
pub fn input_parry_only(phase: u32) -> bool {
    phase != 0
}

/// Original: 0x00B944E0 (Blade Mode check only)
///
/// `blade_mode` is `0x00B89E20`; true runs `0x00B7E090(0)`.
pub fn blade_mode_check(blade_mode: bool) -> bool {
    blade_mode
}

/// Original: 0x00B94640 (take damage, scaling part)
///
/// Positive damage is replaced by the scaled value (`vtable +0x3B4` then `0x00FDBC60`)
/// with a minimum of 1; other values pass through to `0x00B87840`.
pub fn damage_applied(damage: i32, scaled: i32) -> i32 {
    if damage > 0 {
        scaled.max(1)
    } else {
        damage
    }
}

/// What the second half of `0x00B94640` does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DamagePost {
    /// Use the auto-use item (`vtable +0x3E0(199)`, `0x00C209F0 -> +0x14(0xF)`).
    pub use_auto_item: bool,
    /// Restore life through `0x00B877B0(n, 0)` (n = 1 - life).
    pub restore: Option<i32>,
    /// `+0xB8C` = 1.
    pub set_b8c: bool,
}

/// `+0x31A8` after a hit (stored as 180.0).
pub const DAMAGE_COOLDOWN: f32 = 180.0;

/// Original: 0x00B94640 (take damage, after `0x00B87840` and `+0x31A8` = 180)
///
/// `life` is `+0x870` after the damage; `flags_90` / `flags_94` are `DAT_01BEA090` /
/// `DAT_01BEA094`; `param3` the second argument; `auto_item_ready` the whole
/// auto-use test (manager `+0x78` = 1, item `0x23A6F56D` present, flag
/// `0x00D45A70` clear, its `+0x34` non-zero).
pub fn damage_post(
    life: i32,
    flags_90: u32,
    flags_94: u32,
    param3: bool,
    auto_item_ready: bool,
) -> DamagePost {
    let mut out = DamagePost::default();
    let forced = flags_90 & 0x100 != 0 || param3;
    if flags_94 & 8 == 0 && !forced {
        if life < 1 && auto_item_ready {
            out.use_auto_item = true;
        }
    } else if life < 1 {
        out.restore = Some(1 - life);
        out.set_b8c = flags_94 & 8 != 0;
    }
    out
}

/// Original: 0x00B94770 (heal unless `+0x4E4`)
///
/// Returns the amount passed to `0x00B877B0(n, 1)`, or None when `+0x4E4` is set.
pub fn heal_amount(f4e4: u32, n: i32) -> Option<i32> {
    if f4e4 == 0 {
        Some(n)
    } else {
        None
    }
}

/// Original: 0x00B94790 (sound object bits, the `+0x280` part)
///
/// `cast_ok` is the class check `0x00E26E90` on the object at `+0x118C` (false when
/// the pointer is null); bit 0 is set, bit 1 cleared, and bit 0 cleared again in
/// Ripper Mode (`+0x3184` = 1).
pub fn sound_object_bits(bits: &mut u32, cast_ok: bool, ripper_mode: bool) {
    if cast_ok {
        *bits |= 1;
        *bits &= !2;
        if ripper_mode {
            *bits &= !1;
        }
    }
}

/// Fields `0x00B949B0` writes directly (besides the model attach).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SubWeapon2Fields {
    /// `+0x26DC`.
    pub f26dc: f32,
    /// `+0x1420`.
    pub f1420: u32,
    /// `+0x1424`.
    pub f1424: u32,
    /// `+0x1428`.
    pub f1428: u32,
}

/// Original: 0x00B949B0 (sub-weapon 2 model, the field writes)
pub fn sub_weapon2_fields() -> SubWeapon2Fields {
    SubWeapon2Fields {
        f26dc: -1.0,
        f1420: 0x701,
        f1424: 0x701,
        f1428: 0,
    }
}

// ---- Zangeki states `0x00BB60B0`..`0x00BB98C0` ----

/// The motion object the Zangeki enters play their units from.
#[allow(dead_code)] // tested pure port; the port's Zangeki has no per-direction enter states
pub const ZANGEKI_MOTION_OBJECT: u32 = 0x20600;

/// One Zangeki enter: the unit played and the cut angle (degrees) written to
/// work `+0x3F8`.
#[allow(dead_code)] // tested pure port; the port's Zangeki has no per-direction enter states
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZangekiEnter {
    pub unit: u32,
    pub cut_angle: f32,
}

/// Original: 0x00BB60B0, 0x00BB6260, 0x00BB6420, 0x00BB65E0, 0x00BB67A0
/// Original: 0x00BB60C3, 0x00BB6273, 0x00BB6433, 0x00BB65F3, 0x00BB67B3 (the +0x13 enter bodies)
/// (Zangeki state enters, gated by `0x00D82210`)
///
/// In address order. Each also sets work `+0x2F8` = 1 and plays its unit with
/// `ZANGEKI_ENTER_PLAY` and `zangeki_play_speed`.
#[allow(dead_code)] // tested pure port; the port's Zangeki has no per-direction enter states
pub const ZANGEKI_ENTERS: [ZangekiEnter; 5] = [
    ZangekiEnter { unit: 0xF2, cut_angle: 0.0 },
    ZangekiEnter { unit: 0xF4, cut_angle: 315.0 },
    ZangekiEnter { unit: 0xF6, cut_angle: 270.0 },
    ZangekiEnter { unit: 0xF3, cut_angle: 45.0 },
    ZangekiEnter { unit: 0xF5, cut_angle: 90.0 },
];

/// The play arguments shared by the five enters: blend (`_DAT_0163BB98`),
/// rate, flags and start frame (`DAT_0163B73C`).
#[allow(dead_code)] // tested pure port; the port's Zangeki has no per-direction enter states
pub const ZANGEKI_ENTER_PLAY: (f32, f32, u32, f32) = (1.0 / 60.0, 1.0, 0x0800_0000, -1.0);

/// Original: 0x00BB60B0 (enter play speed)
///
/// `0x0059FA90()` for an owner of class `DAT_01B351A0`, else 1.
#[allow(dead_code)] // tested pure port; the port's Zangeki has no per-direction enter states
pub fn zangeki_play_speed(owner_speed: Option<f32>) -> f32 {
    owner_speed.unwrap_or(1.0)
}

/// Original: 0x00BB6A70 (Zangeki idle exit, gated by `0x00D82360`)
///
/// With a motion player and Raiden's event kind `+0x40C8` = 8, slot `+0x34`
/// is stopped with fade 10 and set to -1; the fade is returned. Always returns 1
/// to the state machine.
#[allow(dead_code)] // tested pure port; the port's Zangeki has no idle exit state
pub fn zangeki_idle_exit(has_player: bool, event_kind: i32, slot_34: &mut i32) -> Option<f32> {
    if has_player && event_kind == 8 {
        *slot_34 = -1;
        Some(10.0)
    } else {
        None
    }
}

/// Which slash exit (`0x00BB8640` Tate / `0x00BB88D0` Yoko).
#[allow(dead_code)] // tested pure port; Blade Mode's slashes end in blade.rs without exit states
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlashKind {
    Tate,
    Yoko,
}

/// The work fields a slash exit touches.
#[allow(dead_code)] // tested pure port; Blade Mode's slashes end in blade.rs without exit states
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SlashExitWork {
    pub f3c0: u32,
    pub f2f8: u32,
    pub f30c: u32,
    pub f314: u32,
    pub f3e4: u32,
}

/// The fade both motion slots (`+0x30`, `+0x34`) stop with (`DAT_0163D194`).
#[allow(dead_code)] // tested pure port; Blade Mode's slashes end in blade.rs without exit states
pub const SLASH_EXIT_FADE: f32 = 0.05;

/// Original: 0x00BB8640 (Tate exit), 0x00BB88D0 (Yoko exit)
///
/// Writes the work fields (`+0x3C0`, `+0x2F8`, `+0x3E4` = 0; `+0x314` (Tate)
/// or `+0x30C` (Yoko) = 1) and returns whether the hit stop is restored
/// (`0x00B8BD70`: ctx `+0x78` and work `+0x3C8` both set). The listener
/// offsets freed are `slash_exit_listeners`; then `0x00A8CAF0(0, 0, 0, 0)`
/// twice. Returns 1 to the state machine.
#[allow(dead_code)] // tested pure port; Blade Mode's slashes end in blade.rs without exit states
pub fn slash_exit(kind: SlashKind, w: &mut SlashExitWork, ctx_78: u32, work_3c8: u32) -> bool {
    w.f3c0 = 0;
    match kind {
        SlashKind::Tate => w.f314 = 1,
        SlashKind::Yoko => w.f30c = 1,
    }
    w.f2f8 = 0;
    let restore = ctx_78 != 0 && work_3c8 != 0;
    w.f3e4 = 0;
    restore
}

/// Original: 0x00BB8640 / 0x00BB88D0 (listeners freed)
///
/// The ctx offsets of the listeners for events 0x13, 0x14, 0x1D, 0x12, in order.
#[allow(dead_code)] // tested pure port; Blade Mode's slashes end in blade.rs without exit states
pub fn slash_exit_listeners(kind: SlashKind) -> [(u32, u32); 4] {
    let base = match kind {
        SlashKind::Tate => 0x94,
        SlashKind::Yoko => 0x9C,
    };
    [(base, 0x13), (base + 4, 0x14), (base + 8, 0x1D), (base + 0xC, 0x12)]
}

/// Original: 0x00BB91F0 (HighJump early end)
///
/// Clears the collision-off flag (Raiden `+0x764 -> +0x104`); lands
/// (state 0x13) when the ground probe (`+0x41E0` hit, `+0x41E4` distance) is
/// within 0.36 m or the proxy is grounded (`0x008E2740`), else FreeFall (0xE)
/// with the current velocity copied to work `+0x20` and work `+0x14` = 1.
pub fn early_end_lands(probe: Option<f32>, grounded: bool) -> bool {
    probe.is_some_and(|d| d <= 0.36) || grounded
}

/// Original: 0x00BB9840 (ring list: drop the oldest)
///
/// Shifts the 16-byte entries of the list at work `+0x178` down by one and
/// lowers the count. The exe's loop underflows on an empty list; here that is
/// a no-op. Used by the free cut's enter (`blade_states`).
pub fn ring_drop_oldest<T>(list: &mut Vec<T>) {
    if !list.is_empty() {
        list.remove(0);
    }
}

/// Original: 0x00BB98C0 (ring list: push, dropping the oldest when full)
///
/// The cap is the list's capacity word `+0xC` (context `+0x178`: 5,
/// `+0x17C`: 10, set by the Zangeki enter `0x00BF1210`).
pub fn ring_push_capped<T>(list: &mut Vec<T>, cap: usize, item: T) {
    if cap <= list.len() {
        ring_drop_oldest(list);
    }
    list.push(item);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zangeki_states() {
        let angles: Vec<f32> = ZANGEKI_ENTERS.iter().map(|e| e.cut_angle).collect();
        assert_eq!(angles, [0.0, 315.0, 270.0, 45.0, 90.0]);
        let units: Vec<u32> = ZANGEKI_ENTERS.iter().map(|e| e.unit).collect();
        assert_eq!(units, [0xF2, 0xF4, 0xF6, 0xF3, 0xF5]);
        assert_eq!(ZANGEKI_MOTION_OBJECT, 0x20600);
        assert_eq!(ZANGEKI_ENTER_PLAY, (0.016_666_668, 1.0, 0x0800_0000, -1.0));
        assert_eq!(zangeki_play_speed(None), 1.0);
        assert_eq!(zangeki_play_speed(Some(0.5)), 0.5);
        let mut s = 3;
        assert_eq!(zangeki_idle_exit(true, 7, &mut s), None);
        assert_eq!(s, 3);
        assert_eq!(zangeki_idle_exit(true, 8, &mut s), Some(10.0));
        assert_eq!(s, -1);
    }

    #[test]
    fn slash_exits() {
        let mut w = SlashExitWork { f3c0: 5, f2f8: 1, f3e4: 2, ..Default::default() };
        assert!(slash_exit(SlashKind::Tate, &mut w, 1, 1));
        assert_eq!(w, SlashExitWork { f314: 1, ..Default::default() });
        let mut w = SlashExitWork::default();
        assert!(!slash_exit(SlashKind::Yoko, &mut w, 1, 0));
        assert_eq!(w.f30c, 1);
        assert_eq!(SLASH_EXIT_FADE, 0.05);
        assert_eq!(slash_exit_listeners(SlashKind::Tate)[0], (0x94, 0x13));
        assert_eq!(slash_exit_listeners(SlashKind::Yoko)[3], (0xA8, 0x12));
    }

    #[test]
    fn early_end_and_ring() {
        assert!(early_end_lands(Some(0.36), false));
        assert!(!early_end_lands(Some(0.37), false));
        assert!(!early_end_lands(None, false));
        assert!(early_end_lands(None, true));
        let mut l = vec![1, 2, 3];
        ring_push_capped(&mut l, 3, 4);
        assert_eq!(l, [2, 3, 4]);
        ring_push_capped(&mut l, 5, 5);
        assert_eq!(l, [2, 3, 4, 5]);
        let mut e: Vec<i32> = Vec::new();
        ring_drop_oldest(&mut e);
        assert!(e.is_empty());
    }

    #[test]
    fn plane_matches_tate_line() {
        for a in [0.0f32, 30.0, -45.0, 90.0] {
            let (p, q) = cut_plane_line(a);
            let (p2, q2) = crate::player::blade::screen_line(a, true);
            assert!((p - p2).length() < 1e-2 && (q - q2).length() < 1e-2);
        }
    }

    #[test]
    fn cut_sounds() {
        assert_eq!(cut_sound_func(2, 0), 0x005E_E270);
        assert_eq!(cut_sound_func(5, 0), 0x005E_E300);
        assert_eq!(cut_sound_func(9, 0), 0x005E_E210);
        assert_eq!(cut_sound_func(9, 0x20), 0x005E_E300);
    }

    #[test]
    fn erase() {
        let mut v = vec![1, 2, 3];
        assert_eq!(erase_entry(&mut v, 0), 0);
        assert_eq!(v, [2, 3]);
        assert_eq!(erase_entry(&mut v, 1), -1);
        assert_eq!(erase_entry(&mut v, 5), -1);
    }

    #[test]
    fn damage() {
        assert_eq!(damage_applied(10, 0), 1);
        assert_eq!(damage_applied(-5, 9), -5);
        let p = damage_post(-3, 0, 8, false, false);
        assert_eq!(p.restore, Some(4));
        assert!(p.set_b8c);
        assert!(damage_post(0, 0, 0, false, true).use_auto_item);
        assert_eq!(damage_post(0, 0x100, 0, false, true).restore, Some(1));
    }

    #[test]
    fn phases() {
        let mut ph = 3;
        assert!(input_cf(&mut ph, true));
        assert_eq!(ph, 4);
        assert!(input_d1(1, 4.0).set_wide);
        assert!(!input_d1(0, 4.0).parry_if_wide);
    }
}
