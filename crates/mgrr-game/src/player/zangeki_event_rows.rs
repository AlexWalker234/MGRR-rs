//! Raiden's Zangeki / event-QTE leftovers (batch 10, `b_zangeki`): the
//! small Zangeki state hooks, the Blade Mode idle / ready units, the huge-cut
//! direction classifier and the event-QTE executes 0x1F / 0x20 / 0x21 /
//! default. Pure decision ports; the engine calls they make (camera, slow,
//! layer, sound) are listed in the returned plans, not applied here.
//!
//! "Work" is the Blade Mode context (`StateMachineContextPl0010`, Raiden
//! `+0x7D0`); "Raiden" is the Pl0010 the context belongs to.
#![allow(dead_code)] // tested pure ports; the port's Zangeki drives these paths elsewhere

// ---- small helpers ----

/// Original: 0x00B92EA0 (work `+0x240` → vtable `+8`)
///
/// The arguments the call passes: (10.0, 0, 0).
pub const WORK_240_CALL: (f32, u32, u32) = (10.0, 0, 0);

/// Original: 0x00B930D0 (work `+0xE4` getter)
///
/// Reads `+0xE4` of the work when it is of class `DAT_01BE9EF4`, else `+0xE4`
/// of a null base (`None` here; the exe reads address 0xE4).
pub fn work_e4(is_context: bool, e4: u32) -> Option<u32> {
    is_context.then_some(e4)
}

/// The small Zangeki work built by `0x00B932B0` (24 dwords).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZangekiSmallWork {
    pub words: [u32; 0x18],
}

/// Original: 0x00B932B0 (constructor, called from `0x00C02660`)
///
/// Dword 0 = 1; dwords 1..=0xC and 0x10..=0x17 zeroed; dwords 0xD..=0xF hold
/// the two handles (`0x00A7C930` construct, `0x00A7C950` reset), empty = 0.
pub fn small_work_new() -> ZangekiSmallWork {
    let mut words = [0u32; 0x18];
    words[0] = 1;
    ZangekiSmallWork { words }
}

/// Original: 0x00B948D0 (sub weapon attach)
///
/// The object name and attach slot; the exe also points the proxy's
/// `+0x518` back at Raiden after its vtable `+0x20`.
pub const SUBWEP_NAME: &str = "Pl0010_SUBWEP1";
pub const SUBWEP_SLOT: u32 = 5;

/// Original: 0x00BBC7F0 (Zangeki state enter hook)
///
/// `DAT_01DC08BC` (the Zandatsu flag) is cleared unless the request `+0x24`
/// is 0x32 or 0x33.
pub fn zandatsu_flag_after_hook(request: i32, flag: u32) -> u32 {
    if request != 0x33 && request != 0x32 {
        0
    } else {
        flag
    }
}

/// Original: 0x00BD7600 (`Et0006` placement unless context `+0x2F4`)
pub fn places_et0006(c2f4: i32) -> bool {
    c2f4 == 0
}

// ---- BGM and the Zangeki inits ----

pub const BGM_ENTER: &str = "bgm_Zangeki_Enter";
pub const BGM_SP_ENTER: &str = "bgm_Zangeki_SP_Enter";

/// The SP-enter BGM switch shared by the set-ups `0x00BCED60`, `0x00BCEF40`
/// and `0x00BCF2B0`: when Raiden's `+0x4C4` is not 1, the previous BGM is
/// stopped (`0x00B92D70`), `+0x4C4` = 1 and "bgm_Zangeki_SP_Enter" starts.
pub fn sp_enter_bgm(bgm_4c4: &mut i32) -> Option<&'static str> {
    if *bgm_4c4 != 1 {
        *bgm_4c4 = 1;
        Some(BGM_SP_ENTER)
    } else {
        None
    }
}

/// What `0x00BCD120` writes once its `0x00D82210` gate passes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChanceInit {
    /// context `+0x30`
    pub ctx_30: u32,
    /// Raiden `+0x40C8` (event kind)
    pub kind_40c8: i32,
    /// Raiden `+0x4058`
    pub raiden_4058: u32,
    /// BGM started after stopping the previous one (`0x00B92D70`)
    pub bgm: Option<&'static str>,
    /// child state requested through work `+4` vtable `+0`
    pub child: u32,
}

/// Original: 0x00BCD120 (ZangekiChance init)
///
/// `special` = Raiden `+0x52C` or `+0x530` set. `+0x4C4` holds the BGM
/// variant playing (0 plain, 1 SP).
pub fn chance_init(special: bool, bgm_4c4: &mut i32) -> ChanceInit {
    let bgm = if !special {
        if *bgm_4c4 == 0 {
            None
        } else {
            *bgm_4c4 = 0;
            Some(BGM_ENTER)
        }
    } else if *bgm_4c4 == 1 {
        None
    } else {
        *bgm_4c4 = 1;
        Some(BGM_SP_ENTER)
    };
    ChanceInit { ctx_30: 0, kind_40c8: 2, raiden_4058: 0, bgm, child: 0x43 }
}

// ---- event-QTE set-ups (dispatch `0x00BE2090`) ----

/// The plan of the type 3 set-up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setup3 {
    /// context `+0x70` and `+0x80` (both end as Raiden `+0x540..+0x54C`)
    pub root: Option<[f32; 4]>,
    /// `_DAT_01BEA9A0`
    pub flag_01bea9a0: u32,
    /// slow `0x00DA8810` and shake `0x00DB3E80` strength
    pub slow: f32,
    pub shake: f32,
    /// layer `0x008E5C50`, then `0x008E0B70(0)`
    pub layer: u32,
    pub bgm: Option<&'static str>,
}

/// Original: 0x00BCED60 (event type 3 set-up)
///
/// With a target, the target's bone-0 root is copied to `+0x70` / `+0x80`
/// and then both are overwritten with Raiden `+0x540`.
pub fn setup_3(has_target: bool, raiden_540: [f32; 4], bgm_4c4: &mut i32) -> Setup3 {
    Setup3 {
        root: has_target.then_some(raiden_540),
        flag_01bea9a0: 1,
        slow: 8.0,
        shake: 8.0,
        layer: 6,
        bgm: sp_enter_bgm(bgm_4c4),
    }
}

/// Original: 0x00BCEF40 (event type 4 set-up)
///
/// Target handle kept, `_DAT_01BEA9A0` = 1, then the SP BGM.
pub fn setup_4(bgm_4c4: &mut i32) -> (u32, Option<&'static str>) {
    (1, sp_enter_bgm(bgm_4c4))
}

/// The plan of the type 0xF set-up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setup0f {
    /// layer `0x008E5C50`
    pub layer: u32,
    /// context `+0x1B4` = Raiden's motion (vtable `+0x84`) `+4`
    pub ctx_1b4: u32,
    pub bgm: Option<&'static str>,
    /// Raiden dword 0x43D (`+0x10F4`)
    pub raiden_10f4: u32,
}

/// Original: 0x00BCF2B0 (event type 0xF set-up)
pub fn setup_0f(motion_frame_word: u32, bgm_4c4: &mut i32) -> Setup0f {
    Setup0f { layer: 0x1F, ctx_1b4: motion_frame_word, bgm: sp_enter_bgm(bgm_4c4), raiden_10f4: 0 }
}

// ---- ZangekiIntercept / ZangekiOnParts ----

/// Original: 0x00BCFC90 (ZangekiIntercept enter, blade lengths)
///
/// Runs only with context `+0x20` = 0. Returns `(ctx_38 set, lengths)`:
/// each length goes to both blade effects (`+0x38C`, `+0x390`) through
/// `0x005EDC60`. Object `0x201A0` present gives 5; object `0x20020` gives
/// 0.9 x the distance from Raiden to the proxy's position (`+0x40`), or to
/// the point 3 m along `forward` when there is no proxy.
pub fn intercept_blade_lengths(
    has_201a0: bool,
    has_20020: bool,
    raiden_pos: [f32; 3],
    forward: [f32; 3],
    proxy_pos: Option<[f32; 3]>,
) -> (bool, Vec<f32>) {
    let mut set = false;
    let mut out = Vec::new();
    if has_201a0 {
        set = true;
        out.push(5.0);
    }
    if has_20020 {
        let ahead = [
            raiden_pos[0] + forward[0] * 3.0,
            raiden_pos[1] + forward[1] * 3.0,
            forward[2] * 3.0 + raiden_pos[2],
        ];
        let p = proxy_pos.unwrap_or(ahead);
        set = true;
        let d = [p[0] - raiden_pos[0], p[1] - raiden_pos[1], p[2] - raiden_pos[2]];
        out.push((d[1] * d[1] + d[0] * d[0] + d[2] * d[2]).sqrt() * 0.9);
    }
    (set, out)
}

/// The state `0x00BD0590` clears.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnPartsExitState {
    pub kind_40c8: i32,
    /// `DAT_01DC08BC`, `DAT_01DC08D4`
    pub zandatsu_flag: u32,
    pub flag_01dc08d4: u32,
    pub ctx_2fc: u32,
    pub ctx_300: u32,
    pub ctx_4a0: u32,
    /// `DAT_01BEA060`
    pub flags_01bea060: u32,
    /// `_DAT_01D61A90..A9C` and `_DAT_01D61AB0`
    pub cut_quat: [f32; 4],
    pub cut_01d61ab0: u32,
    /// `_DAT_01D61384`, `DAT_01D61A88`
    pub sel_01d61384: u32,
    pub flag_01d61a88: u32,
}

/// Original: 0x00BD0590 (ZangekiOnParts exit, after its `0x00D82360` gate)
///
/// The resets in exe order; the hook `0x00BBC7F0` runs with `request`.
/// Engine calls not applied: hit stop off `0x00B7AA80`, layer 6 /
/// `0x008E6C60(1)` / `0x008E0B70(1)`, handle resets, proxy `0x009FDDE0`.
pub fn on_parts_exit(s: &mut OnPartsExitState, request: i32) {
    s.kind_40c8 = 0;
    s.zandatsu_flag = 0;
    s.flag_01dc08d4 = 0;
    s.ctx_2fc = 0;
    s.ctx_300 = 0;
    s.flags_01bea060 &= 0xFFFF_FBFF;
    s.cut_quat = [0.0, 0.0, 0.0, 1.0];
    s.cut_01d61ab0 = 0;
    s.flags_01bea060 &= 0xFDFF_FFFF;
    s.sel_01d61384 = 0xFFFF_FFFF;
    s.zandatsu_flag = zandatsu_flag_after_hook(request, s.zandatsu_flag);
    s.flag_01d61a88 = 0;
    s.ctx_4a0 = 0;
}

// ---- Blade Mode idle / ready units ----

/// The blend constant `_LAB_0163B728` (0.1).
pub const BLADE_UNIT_BLEND: f32 = 0.1;

/// Original: 0x00BD6530 (Blade Mode idle unit)
///
/// Returns `(unit, blend)`: 0xED, or 0x141 in the air (`0x00BBC850`) unless
/// context `+0xE4`; blend 0.1, 0 with event kind 8, but 0.1 again in event
/// types 3 / 4 / 0x13 (`+0x330`). Played with (1.0, 0x0800_0000, -1, 1.0).
pub fn idle_unit(ctx_e4: i32, in_air: bool, kind_40c8: i32, event_330: i32) -> (u32, f32) {
    let unit = if ctx_e4 == 0 && in_air { 0xED + 0x54 } else { 0xED };
    let mut blend = BLADE_UNIT_BLEND;
    if kind_40c8 == 8 {
        blend = 0.0;
    }
    if event_330 == 3 || event_330 == 4 || event_330 == 0x13 {
        blend = BLADE_UNIT_BLEND;
    }
    (unit, blend)
}

/// The stance of `0x00BD6370`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StanceUnit {
    /// 0x13E in the air, else 0xEB.
    pub unit: u32,
    /// The blend in seconds; `None`: not played.
    pub blend: Option<f32>,
    /// The play speed (0.01 under event kind 8 with `+0x330` = 1, else 1).
    pub speed: f32,
    /// `0x00E36AC0(0, 1.0)` first (event kind 8, `+0x330` = 1).
    pub sound_speed_reset: bool,
}

/// Original: 0x00BD6370 (Blade Mode stance unit)
///
/// The unit is 0x13E without the context's `+0xE4` when `air` (`0x00BBC850`)
/// or when not standing (`0x00BBB570`) with `+0x188`; else 0xEB. Outside
/// event kind 8 it plays with blend 0.1. Under kind 8: with `+0x330` = 1 at
/// blend 0.1 / speed 0.01 after the sound node's speed reset; otherwise only
/// when `air` or `+0xE4` (`0x00B930D0`), blend 0.2 from Hold (the state's
/// `+0x2C` = 0x36) else 0. Played with (1.0, 0, -1, 1.0); the second
/// argument is `0x00BBC5F0` (the caller's).
pub fn stance_unit(ctx_e4: i32, air: bool, standing: bool, ctx_188: bool, kind_40c8: i32, event_330: i32, prev_2c: i32) -> StanceUnit {
    let unit = if ctx_e4 == 0 && (air || (!standing && ctx_188)) { 0x13E } else { 0xEB };
    let mut u = StanceUnit { unit, blend: Some(BLADE_UNIT_BLEND), speed: 1.0, sound_speed_reset: false };
    if kind_40c8 == 8 {
        if event_330 == 1 {
            u.speed = 0.01;
            u.sound_speed_reset = true;
        } else if air || ctx_e4 != 0 {
            u.blend = Some(if prev_2c == 0x36 { 0.2 } else { 0.0 });
        } else {
            u.blend = None;
        }
    }
    u
}

/// The ready plan of `0x00BD6680`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReadyUnits {
    /// the body unit, `None` when it is not played
    pub body: Option<u32>,
    /// event type 1 under kind 8: stop the sound (`0x00E36AC0`)
    pub stop_sound: bool,
    /// the layer unit, always (1.0, 0x10, -1, 1.0)
    pub layer: u32,
}

/// Original: 0x00BD6680 (Blade Mode ready units)
///
/// Body 0x13E in the air (`0x00BBC850`), or on the ground with
/// `0x00BBB570` = 0 and context `+0x188` set, both only without context
/// `+0xE4`; else 0xEB. Played with (0, 0.1) and motion `0x00A96030`.
pub fn ready_units(ctx_e4: i32, in_air: bool, bbb570: bool, ctx_188: i32, kind_40c8: i32, event_330: i32) -> ReadyUnits {
    let unit = if ctx_e4 == 0 && (in_air || (!bbb570 && ctx_188 != 0)) { 0x13E } else { 0xEB };
    let (body, stop_sound) = if kind_40c8 == 8 {
        let play = event_330 == 3 || event_330 == 4 || event_330 == 5;
        (play.then_some(unit), event_330 == 1)
    } else {
        (Some(unit), false)
    };
    ReadyUnits { body, stop_sound, layer: 0x143 }
}

// ---- huge cut direction ----

/// Original: 0x00BD6F70 (huge-cut direction, the angle classifier)
///
/// `angle` is the cut line's angle in degrees (acos of the cut against +X,
/// negated when the line runs down, plus 90, wrapped to -180..180). Returns
/// the request sent with `0x00D82510(req, 100)`.
pub fn huge_cut_request(mut angle: f32) -> Option<u32> {
    if 180.0 < angle {
        angle -= 360.0;
    }
    if angle < -180.0 {
        angle += 360.0;
    }
    if (angle - 180.0).abs() < 15.0 || (angle - -180.0).abs() < 15.0 {
        return Some(0x37);
    }
    let w = 30.0;
    if (angle - 90.0).abs() < w {
        return Some(0x39);
    }
    if w <= (angle - -90.0).abs() {
        if (angle - 45.0).abs() < w {
            return Some(0x39);
        }
        if (angle - -135.0).abs() < w {
            return Some(0x3A);
        }
        if w <= (angle - -45.0).abs() {
            if w <= (angle - 135.0).abs() {
                return None;
            }
            return Some(0x38);
        }
    }
    Some(0x3B)
}

/// Original: 0x00BD6F70 (the early outs)
///
/// Nothing runs with context `+0x500` set or with no pad bit
/// (Raiden `+0xCF8 & +0xE50`).
pub fn huge_cut_runs(ctx_500: i32, pad_cf8: u32, pad_e50: u32) -> bool {
    ctx_500 == 0 && (pad_cf8 & pad_e50) != 0
}

// ---- event-QTE executes (dispatch `0x00C05F10`) ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecKind {
    /// `0x00BFE970`
    T1F,
    /// `0x00BFED00`
    T20,
    /// `0x00BFF3B0`
    T21,
    /// `0x00BFF6B0`
    Default,
}

/// The tests the executes read.
#[derive(Clone, Copy, Debug, Default)]
pub struct ExecInputs {
    /// `0x00A81330` and context `+0x30` both set
    pub has_target: bool,
    /// target `+0x87C`
    pub target_87c: i32,
    /// `0x005AD6C0` (0x1F only)
    pub chk_5ad6c0: bool,
    /// `0x005AD690` (0x1F only)
    pub chk_5ad690: bool,
    /// `DAT_01DC08B8` (0x20 only)
    pub flag_01dc08b8: u32,
    /// Raiden dwords 0x33F & 0x38E (0x20 only)
    pub pad_33f: u32,
    pub pad_38e: u32,
    /// context `+0x2F4`
    pub c2f4: i32,
    /// the proxy is of class `DAT_01B35260` (0x21 end)
    pub proxy_b35260: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ExecOutcome {
    /// The event goes on: aim `0x00BCF3E0(1, aim_arg, 30, 30)`, context
    /// `+0xCC` += 1, Raiden vtable `+0x220(2.0)`, `0x00BF24F0(1.0)`,
    /// `0x00BE6620(100)`, Raiden `[500]+0x378` cleared.
    Continue {
        aim_arg: u32,
        /// `0x00BB5830`
        look_ahead: bool,
        /// `0x00BD5F40(35, -40)` (0x1F / 0x20) or `0x00B8BB40(0)` (others)
        offset_35_40: bool,
        place_et0006: bool,
        /// `0x00C5BBB0(0x10)`
        c5bbb0: bool,
    },
    /// The event ends: context `+0x500` = 0, `_DAT_01BEA9A0` = 0, motion
    /// frame reset, hit stop off, layer 6, request (0xB, 100), `+0x32C` = 1.
    End {
        /// context offset copied to Raiden `+0x3DF4` / `+0x3DF8`
        /// (`+0xFC` or `+0xF4`, the next dword after it)
        copy_from: Option<u32>,
        /// slow and shake set to 0
        slow_off: bool,
        /// 0x21 only: `0x005CA330(1.0)` on a `DAT_01B35260` proxy
        camera_one: bool,
        /// `0x00B92CC0` at the end (0x1F / 0x20)
        b92cc0: bool,
    },
}

/// The step plan of one execute.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExecStep {
    /// bones -1 and 0 get `+0xA2 |= 0x1000` (0x21 only)
    pub bones_1000: bool,
    /// with a target: `0x00E22F10(0)` on the sound object (all but 0x21)
    pub sound_e22f10: bool,
    pub outcome: ExecOutcome,
}

/// Original: 0x00BFE970, 0x00BFED00, 0x00BFF3B0, 0x00BFF6B0
/// (event-QTE executes 0x1F, 0x20, 0x21 and the default)
///
/// All set `_DAT_01BEA9A0` = 1 and call `0x00BBC310` first.
pub fn execute_step(kind: ExecKind, i: ExecInputs) -> ExecStep {
    let alive = i.has_target && i.target_87c == 0;
    let place = places_et0006(i.c2f4);
    let sound_e22f10 = kind != ExecKind::T21 && i.has_target;
    let bones_1000 = kind == ExecKind::T21;
    let outcome = match kind {
        ExecKind::T1F | ExecKind::T20 => {
            let ended = if kind == ExecKind::T1F { !alive || i.chk_5ad6c0 } else { !alive };
            let mut copy_from = ended.then_some(0xFC);
            let alt = if kind == ExecKind::T1F {
                i.chk_5ad690
            } else {
                i.flag_01dc08b8 != 0 && (i.pad_33f & i.pad_38e) != 0
            };
            if alt {
                copy_from = Some(0xF4);
            }
            if !alt && !ended {
                ExecOutcome::Continue {
                    aim_arg: 0,
                    look_ahead: true,
                    offset_35_40: true,
                    place_et0006: place,
                    c5bbb0: true,
                }
            } else {
                ExecOutcome::End {
                    copy_from,
                    slow_off: if kind == ExecKind::T1F { ended } else { true },
                    camera_one: false,
                    b92cc0: true,
                }
            }
        }
        ExecKind::T21 | ExecKind::Default => {
            if alive {
                ExecOutcome::Continue {
                    aim_arg: 1,
                    look_ahead: false,
                    offset_35_40: false,
                    place_et0006: place,
                    c5bbb0: false,
                }
            } else {
                ExecOutcome::End {
                    copy_from: None,
                    slow_off: false,
                    camera_one: kind == ExecKind::T21 && i.has_target && i.proxy_b35260,
                    b92cc0: false,
                }
            }
        }
    };
    ExecStep { bones_1000, sound_e22f10, outcome }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stance_units() {
        assert_eq!(stance_unit(0, false, true, false, 0, 0, 0), StanceUnit { unit: 0xEB, blend: Some(0.1), speed: 1.0, sound_speed_reset: false });
        assert_eq!(stance_unit(0, true, false, true, 0, 0, 0).unit, 0x13E);
        assert_eq!(stance_unit(1, true, false, true, 0, 0, 0).unit, 0xEB);
        assert_eq!(stance_unit(0, true, true, false, 8, 9, 0x36).blend, Some(0.2));
        assert_eq!(stance_unit(0, true, true, false, 8, 9, 0x3D).blend, Some(0.0));
        assert_eq!(stance_unit(0, false, true, false, 8, 0x24, 0).blend, None);
        let e = stance_unit(0, false, true, false, 8, 1, 0);
        assert!(e.sound_speed_reset && e.speed == 0.01 && e.blend == Some(0.1));
    }

    #[test]
    fn small_helpers() {
        assert_eq!(WORK_240_CALL, (10.0, 0, 0));
        assert_eq!(work_e4(true, 7), Some(7));
        assert_eq!(work_e4(false, 7), None);
        let w = small_work_new();
        assert_eq!(w.words[0], 1);
        assert!(w.words[1..].iter().all(|&x| x == 0));
        assert_eq!((SUBWEP_NAME, SUBWEP_SLOT), ("Pl0010_SUBWEP1", 5));
        assert_eq!(zandatsu_flag_after_hook(0x32, 1), 1);
        assert_eq!(zandatsu_flag_after_hook(0x33, 1), 1);
        assert_eq!(zandatsu_flag_after_hook(0x31, 1), 0);
        assert!(places_et0006(0));
        assert!(!places_et0006(1));
    }

    #[test]
    fn chance_init_bgm_switch() {
        let mut b = 1;
        let c = chance_init(false, &mut b);
        assert_eq!((c.bgm, b, c.kind_40c8, c.child), (Some(BGM_ENTER), 0, 2, 0x43));
        assert_eq!(chance_init(false, &mut b).bgm, None);
        assert_eq!(chance_init(true, &mut b).bgm, Some(BGM_SP_ENTER));
        assert_eq!(b, 1);
        assert_eq!(chance_init(true, &mut b).bgm, None);
    }

    #[test]
    fn setups() {
        let mut b = 0;
        let s = setup_3(true, [1.0, 2.0, 3.0, 4.0], &mut b);
        assert_eq!(s.root, Some([1.0, 2.0, 3.0, 4.0]));
        assert_eq!((s.slow, s.shake, s.layer, s.bgm), (8.0, 8.0, 6, Some(BGM_SP_ENTER)));
        assert_eq!(setup_3(false, [0.0; 4], &mut b).root, None);
        assert_eq!(setup_4(&mut b), (1, None));
        let f = setup_0f(42, &mut b);
        assert_eq!((f.layer, f.ctx_1b4, f.bgm, f.raiden_10f4), (0x1F, 42, None, 0));
    }

    #[test]
    fn intercept_lengths() {
        let (s, l) = intercept_blade_lengths(true, false, [0.0; 3], [0.0, 0.0, 1.0], None);
        assert!(s);
        assert_eq!(l, vec![5.0]);
        let (_, l) = intercept_blade_lengths(false, true, [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], None);
        assert!((l[0] - 2.7).abs() < 1e-5);
        let (_, l) = intercept_blade_lengths(true, true, [0.0; 3], [0.0, 0.0, 1.0], Some([0.0, 10.0, 0.0]));
        assert_eq!(l.len(), 2);
        assert!((l[1] - 9.0).abs() < 1e-5);
        assert_eq!(intercept_blade_lengths(false, false, [0.0; 3], [0.0; 3], None), (false, vec![]));
    }

    #[test]
    fn on_parts_exit_resets() {
        let mut s = OnPartsExitState {
            kind_40c8: 8,
            zandatsu_flag: 1,
            flag_01dc08d4: 1,
            ctx_2fc: 1,
            ctx_300: 1,
            ctx_4a0: 1,
            flags_01bea060: 0xFFFF_FFFF,
            cut_quat: [1.0; 4],
            cut_01d61ab0: 1,
            sel_01d61384: 3,
            flag_01d61a88: 1,
        };
        on_parts_exit(&mut s, 0x32);
        assert_eq!(s.kind_40c8, 0);
        assert_eq!(s.zandatsu_flag, 0);
        assert_eq!(s.flags_01bea060, !0x0200_0400);
        assert_eq!(s.cut_quat, [0.0, 0.0, 0.0, 1.0]);
        assert_eq!((s.sel_01d61384, s.flag_01d61a88, s.ctx_4a0), (0xFFFF_FFFF, 0, 0));
    }

    #[test]
    fn idle_and_ready_units() {
        assert_eq!(idle_unit(0, true, 0, 0), (0x141, 0.1));
        assert_eq!(idle_unit(1, true, 0, 0), (0xED, 0.1));
        assert_eq!(idle_unit(0, false, 8, 0), (0xED, 0.0));
        assert_eq!(idle_unit(0, false, 8, 0x13), (0xED, 0.1));
        assert_eq!(ready_units(0, true, true, 0, 0, 0).body, Some(0x13E));
        assert_eq!(ready_units(0, false, false, 1, 0, 0).body, Some(0x13E));
        assert_eq!(ready_units(0, false, true, 1, 0, 0).body, Some(0xEB));
        assert_eq!(ready_units(1, true, false, 1, 0, 0).body, Some(0xEB));
        assert_eq!(ready_units(0, false, false, 0, 8, 2).body, None);
        assert_eq!(ready_units(0, false, false, 0, 8, 5).body, Some(0xEB));
        let r = ready_units(0, false, false, 0, 8, 1);
        assert!(r.stop_sound && r.body.is_none());
        assert_eq!(r.layer, 0x143);
    }

    #[test]
    fn huge_cut_directions() {
        assert_eq!(huge_cut_request(175.0), Some(0x37));
        assert_eq!(huge_cut_request(-170.0), Some(0x37));
        assert_eq!(huge_cut_request(90.0), Some(0x39));
        assert_eq!(huge_cut_request(45.0), Some(0x39));
        assert_eq!(huge_cut_request(-90.0), Some(0x3B));
        assert_eq!(huge_cut_request(-45.0), Some(0x3B));
        assert_eq!(huge_cut_request(-135.0), Some(0x3A));
        assert_eq!(huge_cut_request(135.0), Some(0x38));
        assert_eq!(huge_cut_request(0.0), None);
        assert_eq!(huge_cut_request(370.0 - 360.0), None);
        assert_eq!(huge_cut_request(450.0 - 360.0), Some(0x39));
        assert!(huge_cut_runs(0, 1, 1));
        assert!(!huge_cut_runs(1, 1, 1));
        assert!(!huge_cut_runs(0, 1, 2));
    }

    #[test]
    fn executes() {
        let alive = ExecInputs { has_target: true, ..Default::default() };
        let s = execute_step(ExecKind::T1F, alive);
        assert!(matches!(s.outcome, ExecOutcome::Continue { aim_arg: 0, look_ahead: true, place_et0006: true, .. }));
        assert!(s.sound_e22f10 && !s.bones_1000);
        let s = execute_step(ExecKind::T1F, ExecInputs { chk_5ad6c0: true, ..alive });
        assert_eq!(
            s.outcome,
            ExecOutcome::End { copy_from: Some(0xFC), slow_off: true, camera_one: false, b92cc0: true }
        );
        let s = execute_step(ExecKind::T1F, ExecInputs { chk_5ad690: true, ..alive });
        assert_eq!(
            s.outcome,
            ExecOutcome::End { copy_from: Some(0xF4), slow_off: false, camera_one: false, b92cc0: true }
        );
        let s = execute_step(ExecKind::T20, ExecInputs { flag_01dc08b8: 1, pad_33f: 2, pad_38e: 2, ..alive });
        assert_eq!(
            s.outcome,
            ExecOutcome::End { copy_from: Some(0xF4), slow_off: true, camera_one: false, b92cc0: true }
        );
        let s = execute_step(ExecKind::T21, ExecInputs { c2f4: 1, ..alive });
        assert!(s.bones_1000 && !s.sound_e22f10);
        assert!(matches!(s.outcome, ExecOutcome::Continue { aim_arg: 1, place_et0006: false, .. }));
        let s = execute_step(ExecKind::T21, ExecInputs { target_87c: 1, proxy_b35260: true, ..alive });
        assert!(matches!(s.outcome, ExecOutcome::End { camera_one: true, .. }));
        let s = execute_step(ExecKind::Default, ExecInputs::default());
        assert!(matches!(s.outcome, ExecOutcome::End { camera_one: false, copy_from: None, .. }));
    }
}
