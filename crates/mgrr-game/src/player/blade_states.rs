//! The Blade Mode state context's fields around the slash states
//! (`StateMachineContextPl0010`, the parts the Zangeki states write that the
//! older ports did not keep): the shared tail of the slash enters (Cut
//! `0x00BE1500`, Tate `0x00BE5280`, Yoko `0x00BE5C40`), Ready's enter flags
//! (`0x00BE4C10`), the Zandatsu window / speed-set counter / late re-arm of the
//! slash executes (Yoko `0x00BE6000`, Tate `0x00BE5640`, Cut `0x00BE18E0`),
//! the Zangeki exit's field resets (`0x00BD2F70`) and the effect-facing check
//! `0x00B8C400` (Idle / Hold / Ready executes).
//!
//! The context outlives one Blade Mode (the exe's context is permanent), so
//! [`ZangekiCtx`] lives on the controller, not on `Blade`. Fields whose
//! readers are not ported are still kept so later code can read them.

use super::blade::SlashKind;
use super::zangeki_helpers::{cut_sound_func, ring_drop_oldest};
use super::controller::blade_exits::CutGlobals;
use super::controller::blade_resets::{reset_work_fields, ResetFields, ResetGlobals, WorkBlock};
use super::controller::blade_work::Work;
use bevy::prelude::{Mat4, Vec2, Vec3};

/// The four listener slots every slash enter registers, in order
/// (`SlashFirstHit` 0x13, `DatsuTargetCreate` 0x14, `SlashKogekkoBall` 0x1D,
/// `EntryCutTarget` 0x12; `0x00D89EC0(event, slot)`).
pub const SLOT_EVENTS: [u32; 4] = [0x13, 0x14, 0x1D, 0x12];

/// The Intercept list query of the slash enters (`0x00C58E90` into context
/// `+0x5B8`): half angle π/4.
pub const INTERCEPT_HALF_ANGLE: f32 = std::f32::consts::FRAC_PI_4;

/// The query's extra reach: 100 for the free cut, 10 for Tate / Yoko.
pub fn intercept_extra(kind: SlashKind) -> f32 {
    match kind {
        SlashKind::Cut => 100.0,
        _ => 10.0,
    }
}

/// Raiden's kinds (`+0x40C8`) whose slashes open the Zandatsu window.
pub const ZANDATSU_KINDS: [i32; 3] = [2, 0xE, 8];
/// `DAT_01BEA090` bits that keep the window shut.
pub const ZANDATSU_BLOCK: u32 = 0x8000_0800;
/// The slash frame (`0x00A959F0`, whole frames) from which the window acts.
pub const ZANDATSU_FRAME: f32 = 12.0;
/// The late re-arm writes this to Raiden's work `+0x5D8` (`[0x176]`).
pub const LATE_WORK_VALUE: f32 = 10.0;

/// The Zangeki state context's fields (persistent across Blade Modes).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ZangekiCtx {
    /// `+0x2F8`: set by Ready's enter and every slash enter; cleared once a
    /// slash's chain gate opens (Yoko / Tate) or its frame windows pass
    /// (Cut, unless Raiden's kind is 9).
    pub f2f8: bool,
    /// `+0x300`: set by Ready's enter (`0x00BE4C10`).
    pub f300: bool,
    /// `+0x2F4`: a Zandatsu started (`0x0085C270`); cleared once Raiden's
    /// `+0x343C` (`[0xD0F]`) drops below 0.
    pub f2f4: bool,
    /// `+0x5C4`: cleared by the slash enters.
    pub f5c4: u32,
    /// `+0x500`: while set the slashes take no chained button cut and the
    /// free cut decides nothing in its window. Its only writer of 1 is the
    /// event QTE's execute `0x00BFCA80` (while the event's `+0x334` is
    /// set) and the dispatch `0x00C05F10` (the target's `+0x878`); every
    /// event execute's end path and the exit `0x00BCE980` clear it
    /// (`event_qte_state`).
    pub f500: bool,
    /// The event QTE's fields (`+0xD8..+0x100`, `+0x32C`, `+0x334`).
    pub ev: super::event_qte_state::EventQteFields,
    /// `+0x330`: the event kind, written by the event QTE's enter
    /// `0x00BCDBC0` (see [`event_kind_330`]) and its exit `0x00BCE980`
    /// (0x26). `0x00B92F30` tests 0x20, `0x00BBBEF0` 0x13.
    pub f330: i32,
    /// The work's slice (`+0x3C8` parked hit stop, `+0x3E0` first hit,
    /// `+0x3E4` Zandatsu target, `+0x3E8` Kogekko ball): Raiden's `+0x7D0`
    /// is this context.
    pub work: Work,
    /// The reset block of `0x00B8A1D0` (`+0x408` / `+0x40C`, the rotation
    /// pairs `+0x410..`, `+0x470..+0x484`, `+0x490..`).
    pub block: WorkBlock,
    /// `+0x5CC`: the Zandatsu slow's frames (`0x00BBBEF0`), counted down
    /// by 1 a frame by the root's execute `0x00BD2570` (−1 once out); the
    /// late re-arm waits for it below 0. −1 at exit.
    pub f5cc: f32,
    /// `+0x5D0`: the Zandatsu slow's world rate (0.3, `DAT_0163BAF8`, set by
    /// the context set-up `0x00BF1BA0`).
    pub f5d0: f32,
    /// `+0xD0`, `+0x520`, `+0x528` / `+0x52C` / `+0x530`: reset by the exit.
    pub fd0: u32,
    pub f520: u32,
    pub f528: [u32; 3],
    /// `+0x5D8` (the work's `[0x176]`): 10 while a late re-arm runs,
    /// counted down by 1 a frame (`0x00BD2570`, not below 0); 0 at exit.
    pub f5d8: f32,
    /// `DAT_01DC08BC`: a Zandatsu started (`0x0085C270`); 0 at exit.
    pub datsu_on: bool,
    /// Raiden's `+0xBFC`: set when Blade Mode is entered (`0x00B7E090`)
    /// and when the cutter makes a Zandatsu gut (`0x00C5F540`, the first
    /// time); [`face_check`] clears it.
    pub raiden_bfc: bool,
    /// Raiden's per-cut speed set (`+0x408C..+0x409C`, `[0x1023..0x1027]`):
    /// battle-parameter record 0x100, read at Raiden's set-up (`0x00C02660`).
    /// The slashes call Raiden's vtable `+0x214` (`0x00B87120`) with it once
    /// per entered cut; it was taken for a pad rumble before batch 14.
    pub cut_stop: CutStopParams,
    /// Raiden's `+0x730..+0x750` set state that vtable `+0x214`
    /// (`0x00B87120`) fills; its `0x00E04A00` target is Raiden's speed
    /// object (`player::raiden_speed`, his rate through `Controller::player_rate`).
    pub raiden_730: super::gates_b86::ColourSet,
    /// The root state's `+0x30` (set with the target manager's slot B) and
    /// that slot's target (the lock-on target's feet).
    pub lock_30: bool,
    pub lock_b: Option<Vec3>,
    /// The root execute's target-manager calls of this frame and the
    /// lock-on target they hand over; `combat.rs` applies them to
    /// `Combat::target_mgr` (`player::target_mgr_wire::apply_root_lock`).
    pub tm_root: Option<(crate::player::zangeki_ctx_fields::RootLockOut, Option<bevy::prelude::Entity>)>,
    /// The state before the current one (the machine's `+0x24`) was a
    /// slash (Cut 0x31 / Tate 0x45 / Yoko 0x46), and the current state.
    pub prev_slash: bool,
    pub cur_state: Option<u32>,
    /// The Intercept query the last slash enter asked for (half angle,
    /// extra reach; `0x00C58E90` → `+0x5B8`). The controller tick has no
    /// lock-on parts: the caller serves it (R-00 registers no flag-0x10
    /// part, so the list stays empty there).
    pub intercept_query: Option<(f32, f32)>,
    /// `+0x2FC`: set by `ZangekiOnParts`' enter `0x00BB75F0`, cleared by
    /// `ZangekiIntercept`'s init / no-target timer / exit (`0x00BCFB70`,
    /// `0x00BFF980`, `0x00BB6B30`); the landing request waits for it
    /// (`zangeki_writers`).
    pub f2fc: bool,
    /// `+0x304`: counted down and cleared by the root execute `0x00BD2570`
    /// (`zangeki_writers::root_304`); no writer of a positive value read.
    pub f304: i32,
    /// The listener slots the current slash registered.
    pub slots: Vec<u32>,
    /// The cut sound unit `0x00B92F30(ctx, 0)` picked at the last enter.
    pub cut_sound: Option<u32>,
    /// `+0x178`: the free cut's pending lines (oldest first).
    pub cut_lines: Vec<(Vec2, Vec2)>,
    /// The slash set-up's globals `DAT_01D61850..` (`0x00BB9F50`).
    pub cut_globals: CutGlobals,
    /// Raiden's cutter `Pl001c` (his `+0x38C`): the set-up's cut request
    /// (`0x00B93000` → `0x005EE330`) and the enter's cut unit
    /// (`0x00B92F30` → `0x005EE210`..`0x005EE300`). The port's cut is
    /// made from `blade::cut_command_line`; this keeps the object's state.
    pub cutter: crate::blade::cutter_object::CutterObject,
    /// `+0x30C` / `+0x314`: 1 from Yoko's / Tate's exit (`0x00BB88D0` /
    /// `0x00BB8640`), 0 at the Zangeki enter (`0x00BF1210`), counted down
    /// while non-zero by the root execute `0x00BD2570`
    /// (`zangeki_ctx_fields`). The slash line pick keeps its own chain test
    /// (`Blade::next_yoko` / `next_tate`).
    pub f30c: i32,
    pub f314: i32,
    /// The root enter's fields (`0x00BE5120`: `+0x504` / `+0x508`, `+0x3F4`,
    /// `+0x564`, `+0x570`), counted by the root execute.
    pub root: super::zangeki_root::ZangekiRootCtx,
    /// `+0x360..+0x36C`: a placement the jump Zandatsu's landing takes
    /// instead of its ray (`0x00BEF4C0`), then reset to (0, 0, 0, 1); the
    /// constructor's (0, 0, 0, 1). No writer of a non-zero xyz was read
    /// (`0x00BF9730` resets it).
    pub f360: [f32; 4],
    /// `+0x574`: the Intercept reach (2.6 from the constructor).
    pub f574: f32,
    /// Raiden's `+0x40C4` timer: the root execute takes the world delta
    /// (`0x00A93060`) off it while above 0, not below 0. No writer of a
    /// positive value ported.
    pub raiden_40c4: f32,
}

/// What the shared enter tail asks of the caller.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnterOut {
    /// `local[0xB01]` = 10: the cut-deflect window (`+0x2C04`).
    pub deflect: f32,
    /// `+0x3F8` = `+0x3C0` × 180/π − 90 (the held angle from the line).
    pub held_from_line: bool,
}

impl ZangekiCtx {
    /// A fresh context with the constructor's values
    /// ([`super::zangeki_context::context_defaults`]): `+0x5CC` = −1,
    /// `+0x5D0` = 0.3, `+0x32C` = 1, `+0x360` = (0, 0, 0, 1), `+0x574` =
    /// 2.6, the work block's `+0x408` / `+0x40C` = −1, the identity w's
    /// `+0x41C` / `+0x42C` / `+0x43C` / `+0x49C` = 1, `+0x470` / `+0x474` =
    /// 30° and `+0x478` = 1. `+0x330` = 0x26 as after an event exit
    /// (*inferred*: the constructor does not write it).
    /// Original: 0x00BF1BA0 (StateMachineContextPl0010 constructor)
    pub fn new() -> Self {
        let m = super::zangeki_context::context_defaults(0);
        let w = |off: u32| m.get(&off).copied().unwrap_or(0);
        let f = |off: u32| f32::from_bits(w(off));
        let q = |off: u32| [f(off), f(off + 4), f(off + 8), f(off + 12)];
        let mut block = WorkBlock::default();
        block.w102 = w(0x102 * 4) as i32;
        block.w103 = w(0x103 * 4) as i32;
        for (i, p) in block.pairs.iter_mut().enumerate() {
            let off = (0x104 + 8 * i as u32) * 4;
            p.a = q(off);
            p.b = q(off + 16);
        }
        block.w11c = w(0x11C * 4);
        block.w11d = w(0x11D * 4);
        block.w11e = w(0x11E * 4);
        block.v124 = q(0x124 * 4);
        let mut ev = super::event_qte_state::EventQteFields::default();
        ev.f32c = w(0x32C) != 0;
        ZangekiCtx { f5cc: f(0x5CC), f5d0: f(0x5D0), block, ev, f330: 0x26, f360: q(0x360), f574: f(0x574), ..Default::default() }
    }

    /// The state machine's state change: `id` is the new state's id
    /// (Cut 0x31, Tate 0x45, Yoko 0x46, ...). Keeps whether the one
    /// before it was a slash (`+0x24`, read by [`face_check_after`]).
    pub fn track_state(&mut self, id: u32) {
        if self.cur_state != Some(id) {
            // The slash exits: Tate `0x00BB8640` (`+0x314` = 1) and Yoko
            // `0x00BB88D0` (`+0x30C` = 1), both `+0x2F8` = 0.
            match self.cur_state {
                Some(0x45) => super::zangeki_ctx_fields::slash_exit(self, false),
                Some(0x46) => super::zangeki_ctx_fields::slash_exit(self, true),
                _ => {}
            }
            self.prev_slash = self.cur_state.is_some_and(face_check_after);
            self.cur_state = Some(id);
        }
    }

    /// Original: 0x00BE4C10 (ZangekiReady enter, the context flags).
    pub fn ready_enter(&mut self) {
        self.f2f8 = true;
        self.f300 = true;
    }

    /// Original: 0x00BE1500 (ZangekiCut enter, the list part): the free
    /// cut's line is the list's head; an empty list leaves the enter
    /// (request 0x3D, `ZangekiIdle`, at priority 100).
    pub fn cut_line(&self) -> Option<(Vec2, Vec2)> {
        self.cut_lines.first().copied()
    }

    /// Original: 0x00BE1500, 0x00BE5280, 0x00BE5C40 (the shared tail after
    /// the motion `0x00BD3AF0`): `+0x5C4` = 0, the Intercept query, the
    /// set-up `0x00BB9F50` (the caller's), the cut sound `0x00B92F30(0)`,
    /// for the free cut the list's head dropped (`0x00BB9840`), `+0x2F8`
    /// = 1, the four listener slots, the held angle and the deflect window.
    pub fn slash_enter(&mut self, kind: SlashKind) -> EnterOut {
        self.f5c4 = 0;
        self.intercept_query = Some((INTERCEPT_HALF_ANGLE, intercept_extra(kind)));
        let unit = cut_sound_func(0, self.f330);
        self.cut_sound = Some(unit);
        // The unit places the cutter at its cut matrix and plays its action
        // 1..6 (`0x005EE210` = 1, each next one 0x30 on).
        self.cutter.place_and_play((unit - 0x005E_E210) / 0x30 + 1);
        if kind == SlashKind::Cut && !self.cut_lines.is_empty() {
            ring_drop_oldest(&mut self.cut_lines);
        }
        self.f2f8 = true;
        self.slots = SLOT_EVENTS.to_vec();
        EnterOut { deflect: 10.0, held_from_line: true }
    }

    /// The slashes' `+0x2F4` clear: once Raiden's `[0xD0F]` is below 0.
    /// Original: 0x00BE6000 / 0x00BE5640 / 0x00BE18E0 (the `+0x2F4` part)
    pub fn clear_2f4(&mut self, d0f: f32) {
        if self.f2f4 && d0f < 0.0 {
            self.f2f4 = false;
        }
    }

    /// Original: 0x00BD2F70 (Zangeki exit, the context fields): the lists
    /// `+0x170..+0x17C` / `+0x318` / `+0x31C` emptied and freed (the port
    /// drops `Blade`, which holds the history and the angle indices),
    /// `+0xD0` / `+0x520` / `+0x528..+0x530` / `+0x5D8` = 0, `+0x408` = −1,
    /// `+0x5CC` = −1.
    pub fn exit(&mut self) {
        self.fd0 = 0;
        self.block.w102 = -1;
        self.cut_lines.clear();
        self.slots.clear();
        // `0x00B8A1D0` (the work reset, on this context). Raiden's `+0x764`
        // (the proxy call `0x008E6D00`) and the two globals are not kept.
        reset_work_fields(&mut self.block, &ResetFields::default(), &mut ResetGlobals::default());
        self.f520 = 0;
        self.f5cc = -1.0;
        self.f528 = [0; 3];
        // `DAT_01DC08BC` = 0.
        self.datsu_on = false;
        self.f5d8 = 0.0;
        self.cur_state = None;
        self.prev_slash = false;
    }
}

/// Raiden's vtable `+0x270` (`Pl0000` `0x00AC0D60`) returns his cut mode
/// `+0x392C`, which `0x00BB9F50` sets to 3 just before it asks.
pub const SETUP_CUT_MODE: u32 = 3;

/// The event kind `+0x330` the event QTE's enter (`0x00BCDBC0`) writes:
/// 0x26 when Raiden's action is not 0x46; else his event `+0x3DF0` itself
/// for 1 and 3..0x24, 0x25 for any other.
/// Original: 0x00BCDBC0 (the `+0x330` part)
pub fn event_kind_330(action_46: bool, event: u32) -> i32 {
    if !action_46 {
        return 0x26;
    }
    match event {
        1 | 3..=0x24 => event as i32,
        _ => 0x25,
    }
}

/// Raiden's kind `+0x40C8` during Blade Mode, by its writers: 8 for the
/// event QTE (`0x00BCDBC0`), 0xF on parts (`0x00BB75F0`), 2 under
/// `ZangekiChance` (its init `0x00BCD120`; its exit `0x00BCD2C0` writes
/// 0), else 0. No immediate writer of 0xE was found (0x00800000..
/// 0x00D00000); the event exit `0x00BCE980` writes a register value.
pub fn kind_40c8(event: bool, on_parts: bool, chance: bool) -> i32 {
    if event {
        8
    } else if on_parts {
        0xF
    } else if chance {
        2
    } else {
        0
    }
}

/// The cut's power `DAT_01D618A8` (`0x00BB9F50`): Raiden's vtable `+0x270`
/// (`vt270`, [`SETUP_CUT_MODE`]), 3 for Raiden's kind 4, 0 without the context's slow mode
/// `+0x528`, and 3 for kind 8 (event QTE) with event kind `+0x330` = 1.
/// Original: 0x00BB9F50 (the power part)
pub fn cut_power(vt270: u32, kind_40c8: i32, ctx_528: bool, ctx_330: i32) -> u32 {
    let mut p = if kind_40c8 == 4 { 3 } else { vt270 };
    if !ctx_528 {
        p = 0;
    }
    if kind_40c8 == 8 && ctx_330 == 1 {
        p = 3;
    }
    p
}

/// Original: 0x00BB9F50 (the globals): `DAT_01D61850` = 1, the plane frame
/// into `DAT_01D61860..9C`, `DAT_01D618A4` = the line angle (also context
/// `+0x3C0`), `A8` = the power, `AC` = 1, `B0` = −1. `DAT_01D618A0` is the
/// context's `+0x18C`: no writer of it was found (instruction search
/// 0x00A00000..0x00C80000; only the context copy `0x00A3E950`), so it is
/// left 0; `B4` / `B8` are `Et0006::slash_offset`.
pub fn fill_cut_globals(g: &mut CutGlobals, frame: Mat4, angle: f32, power: u32) {
    g.g1850 = 1;
    g.matrix = frame.to_cols_array();
    g.tail[1] = angle;
    g.tail[2] = power as f32;
    g.tail[3] = 1.0;
    g.tail[4] = -1.0;
}

/// Original: 0x00B93000 (the set-up's cut request to the blade): the
/// cutter `Pl001c` gets `0x005EE330(frame, 100, pitch, angle, power,
/// offset)` (the exe first tests the cutter's action `+0x618` = 0, with no
/// effect on the call).
pub fn cut_request(ctx: &mut ZangekiCtx, frame: Mat4, angle: f32, power: u32, offset: (f32, f32)) {
    ctx.cutter.cut_request(frame, CUT_REQUEST_REACH, angle, power, offset);
}

/// The reach `0x00BB9F50` passes to `0x00B93000`.
pub const CUT_REQUEST_REACH: f32 = 100.0;

/// Raiden's fields the Zangeki exit resets (`0x00BD2F70`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExitPlayerFields {
    /// `+0x10F4` (`[0x43D]`) = 1.
    pub f10f4: u32,
    /// `[0x4A4..0x4A6]` and `[0x4AA..0x4AC]` = 0.
    pub f1290: [u32; 3],
    pub f12a8: [u32; 3],
    /// `+0xBB8` = 0, `+0xBBC` = 2.
    pub fbb8: u32,
    pub fbbc: u32,
    /// `+0x40BC` (`[0x102F]`) = 0.
    pub f40bc: u32,
    /// `[0xF89]` = 0, `[0xF8C..0xF8F]` = (0, 0, 0, 1), `[0xF90]` = 0,
    /// `[0xF94..0xF97]` = (0, 0, 0, 1): two identity quaternions.
    pub f3e24: u32,
    pub q3e30: [f32; 4],
    pub f3e40: u32,
    pub q3e50: [f32; 4],
}

impl Default for ExitPlayerFields {
    fn default() -> Self {
        ExitPlayerFields {
            f10f4: 0,
            f1290: [0; 3],
            f12a8: [0; 3],
            fbb8: 0,
            fbbc: 0,
            f40bc: 0,
            f3e24: 0,
            q3e30: [0.0, 0.0, 0.0, 1.0],
            f3e40: 0,
            q3e50: [0.0, 0.0, 0.0, 1.0],
        }
    }
}

impl ExitPlayerFields {
    /// Original: 0x00BD2F70 (Zangeki exit, Raiden's fields).
    pub fn exit(&mut self) {
        *self = ExitPlayerFields { f10f4: 1, fbbc: 2, ..Default::default() };
    }
}

/// The exit's `bgm_Ripper_Exit3` test (`0x00BD2F70`): skipped when
/// `DAT_01BEA090 & 0x20` is clear, the phase's high byte (`0x00932720 >> 8`)
/// is 10 / 0xE or (with `DAT_01B75898` = 0) outside 4..7, and
/// `DAT_01BEA094 & 0x800` is clear; otherwise played when `0x00BC3230(0)`
/// is 0.
/// Original: 0x00BD2F70 (the `bgm_Ripper_Exit3` condition)
pub fn ripper_exit3(flags_090: u32, phase: i32, dat_1b75898: u32, flags_094: u32, bc3230: bool) -> bool {
    let hi = phase >> 8;
    if flags_090 & 0x20 == 0 {
        let skip_phase = hi == 10 || hi == 0xE || (dat_1b75898 == 0 && (hi - 4) as u32 > 3);
        if skip_phase && flags_094 & 0x800 == 0 {
            return false;
        }
    }
    !bc3230
}

/// The battle-parameter record of Raiden's per-cut speed set.
pub const CUT_STOP_ROW: u32 = 0x100;

/// The free cut's line list (context `+0x178`): `StaticArray<cVec4, 5>`
/// made by the Zangeki enter `0x00BF1210` (the second list `+0x17C` holds 10).
pub const CUT_LINES_CAP: usize = 5;

/// Raiden's per-cut speed set (`[0x1023]` switch, `[0x1024]` count per
/// slash, `[0x1025..0x1027]` floats).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CutStopParams {
    pub on: bool,
    pub max: i32,
    pub f: [f32; 3],
}

impl CutStopParams {
    /// Original: 0x00C02660 (Raiden's set-up, the record-0x100 reads): the
    /// `+0x754` table's vtable `+0x24` / `+0x2C` (`0x00D755E0` / `0x00D75660`:
    /// ints 4 / 5 by record id) and `+0x34` / `+0x3C` / `+0x44` (floats 0..2).
    /// A missing id reads the first record, as the getters do.
    pub fn from_table(t: &mgrr_formats::battle_param::BattleParams) -> CutStopParams {
        let Some(r) = t.get(CUT_STOP_ROW).or(t.records.first()) else { return CutStopParams::default() };
        CutStopParams { on: r.ints[4] != 0, max: r.ints[5], f: [r.floats[0], r.floats[1], r.floats[2]] }
    }

    /// The vtable `+0x214` arguments: `(ftol f0, f1, ftol f2)` (`0x00FDBC60`
    /// truncates), i.e. `0x00B87120(a, b, frames)`.
    pub fn call(&self) -> (i32, f32, i32) {
        (self.f[0] as i32, self.f[1], self.f[2] as i32)
    }
}

/// One slash's Zandatsu window, speed-set counter and late re-arm (Yoko /
/// Tate `+0x84` / `+0x80` / `+0x78` / `+0x7C` / `+0xB8` / `+0xB0` /
/// `+0xB4`; Cut `+0x1D8` / `+0x1D4` / `+0x7C` / `+0x80` / `+0x210` /
/// `+0x208` / `+0x20C`). Reset by the slash enters.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SlashExec {
    /// The window was armed this slash.
    pub armed: bool,
    /// A one-frame pulse set with `armed` (counted down to 0).
    pub pulse: i32,
    /// The Zandatsu started (`0x0085C270`).
    pub opened: bool,
    /// `0x00BBBEF0(ctx, 0)` is due.
    pub pending: bool,
    /// The late re-arm runs (set with `0x00BBBEF0`).
    pub late: bool,
    /// Speed sets sent this slash and whether one is due (`DAT_01D61AC4`).
    pub stops: i32,
    pub stop_due: bool,
}

/// What a window step asks of the caller.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WindowOut {
    /// `0x0085C270()` (the Zandatsu start).
    pub start: bool,
    /// `0x00BBBEF0(ctx, 0)`.
    pub bbbef0: bool,
}

/// A slow request `0x00BBC0E0(ctx, ease, frames, rate, ease_out)`.
pub type SlowReq = (f32, f32, f32, f32);

impl SlashExec {
    /// `DAT_01D61AC4` (a cut entered a target): one speed set is due.
    pub fn cut_entered(&mut self) {
        self.stop_due = true;
    }

    /// The per-cut speed set (Raiden's vtable `+0x214`): when Raiden's
    /// `[0x1023]` is set, one is due and fewer than `[0x1024]` were sent.
    /// Original: 0x00BE6000 / 0x00BE5640 / 0x00BE18E0 (the `+0xB4` / `+0xB0`
    /// part; Cut `+0x20C` / `+0x208`)
    pub fn cut_stop(&mut self, p: &CutStopParams) -> Option<(i32, f32, i32)> {
        if p.on && self.stop_due && self.stops < p.max {
            self.stops += 1;
            self.stop_due = false;
            return Some(p.call());
        }
        None
    }

    /// The Zandatsu window, after the slash's cut line (`0x00BD43F0`).
    pub fn window(&mut self, ctx: &mut ZangekiCtx, kind_40c8: i32, flags_090: u32, frame: f32) -> WindowOut {
        let mut out = WindowOut::default();
        if ZANDATSU_KINDS.contains(&kind_40c8) && flags_090 & ZANDATSU_BLOCK == 0 && (ctx.work.flag_f9 || ctx.work.flag_fa) && !self.armed {
            self.armed = true;
            self.pulse = 1;
        }
        self.pulse -= 1;
        if self.pulse < 0 {
            self.pulse = 0;
        }
        let at = frame.trunc() >= ZANDATSU_FRAME;
        if self.armed && !self.opened && at {
            self.opened = true;
            self.pending = true;
            out.start = true;
            ctx.work.flag_f9 = false;
            ctx.f2f4 = true;
        }
        if self.pending && at {
            self.pending = false;
            out.bbbef0 = true;
            self.late = true;
        }
        out
    }

    /// Frame 60 with the slash's first hit (Yoko / Tate `+0x88`, Cut
    /// `+0x1DC`): without the Zandatsu the deep slow re-armed when Raiden's
    /// `[0xD07]` > 0 and `[0xD08]` < 0.1 (`0x00BBC0E0(0.3, [0xD07] × 5,
    /// 0.8, 0.1)`); with it the parked hit stop restored (`0x00B8BD70`)
    /// when `+0x3C8` is set. Returns (slow, restore).
    pub fn frame60(&self, d07: f32, d08: f32, ctx_3c8: bool) -> (Option<SlowReq>, bool) {
        if !self.opened {
            let slow = (d07 > 0.0 && d08 < 0.1).then_some((0.3, d07 * 5.000_000_5, 0.8, 0.1));
            (slow, false)
        } else {
            (None, ctx_3c8)
        }
    }

    /// The free cut's `+0x500` = 0 branch (`0x00BE18E0`): once its next
    /// move is decided inside its stick window with the Zandatsu opened
    /// (`+0x7C`), the Zandatsu is called off (`+0x7C` / `+0x80` = 0) and
    /// the caller restores the hit stop (`0x00B8BD70`), ends the hit stop
    /// (`0x00B7AB80(0, 1)`) and asks `0x00BBC0E0(0.1, 180, 1, 0.1)`.
    pub fn cut_cancel(&mut self) -> Option<SlowReq> {
        if !self.opened {
            return None;
        }
        self.opened = false;
        self.pending = false;
        Some((0.1, 180.0, 1.0, 0.1))
    }

    /// The late re-arm: Raiden's work `[0x176]` = 10 while it runs; once
    /// context `+0x5CC` < 0 it ends with `0x00BBC0E0(ease, 180, 1, 0.1)`
    /// (ease 0.3 for Yoko / Tate, 0.1 for Cut).
    pub fn late_tick(&mut self, ctx_5cc: f32, kind: SlashKind) -> (Option<f32>, Option<SlowReq>) {
        if !self.late {
            return (None, None);
        }
        let work = Some(LATE_WORK_VALUE);
        if ctx_5cc < 0.0 {
            self.late = false;
            let ease = if kind == SlashKind::Cut { 0.1 } else { 0.3 };
            return (work, Some((ease, 180.0, 1.0, 0.1)));
        }
        (work, None)
    }
}

/// The effect objects `0x00B8C400` looks for (`0x00A7F7B0(id, pos)`).
pub const FACE_CHECK_IDS: [u32; 3] = [0xD0800, 0xD0801, 0xD0802];
/// Within this distance (inclusive) of Raiden.
pub const FACE_CHECK_RANGE: f32 = 5.0;
/// Raiden's forward (`0x00A925A0`) · the direction to it at least this.
pub const FACE_CHECK_DOT: f32 = 0.3;

/// Original: 0x00B8C400 (Idle / Hold / Ready executes, after a Cut / Tate /
/// Yoko): only with Raiden's `+0xBFC` set (cleared after; its setter was not
/// traced). For each found object of [`FACE_CHECK_IDS`] within 5 m that
/// Raiden faces (dot ≥ 0.3; a zero direction counts as +Y) the manager
/// `0x00C209F0` gets vtable `+0x14(0xB)`. Returns how many sends.
pub fn face_check(flag_bfc: &mut bool, pos: Vec3, forward: Vec3, found: [Option<Vec3>; 3]) -> usize {
    if !*flag_bfc {
        return 0;
    }
    let mut n = 0;
    for p in found.into_iter().flatten() {
        let d = p - pos;
        if d.length() > FACE_CHECK_RANGE {
            continue;
        }
        let dir = if d == Vec3::ZERO { Vec3::Y } else { d.normalize() };
        if forward.dot(dir) >= FACE_CHECK_DOT {
            n += 1;
        }
    }
    *flag_bfc = false;
    n
}

/// Idle / Hold / Ready run [`face_check`] when the state before them
/// (`+0x24`) was Cut 0x31, Tate 0x45 or Yoko 0x46.
pub fn face_check_after(prev_state: u32) -> bool {
    matches!(prev_state, 0x31 | 0x45 | 0x46)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_tail() {
        let mut c = ZangekiCtx::new();
        let l = (Vec2::new(0.0, 1.0), Vec2::new(0.0, -1.0));
        c.cut_lines = vec![l, (Vec2::ZERO, Vec2::X)];
        assert_eq!(c.cut_line(), Some(l));
        let o = c.slash_enter(SlashKind::Cut);
        assert_eq!(o.deflect, 10.0);
        assert_eq!(c.cut_lines.len(), 1);
        assert_eq!(c.intercept_query, Some((INTERCEPT_HALF_ANGLE, 100.0)));
        assert_eq!(c.slots, SLOT_EVENTS.to_vec());
        assert!(c.f2f8);
        assert_eq!(c.cut_sound, Some(0x005E_E210));
        assert_eq!(c.cutter.action, 1);
        c.slash_enter(SlashKind::Yoko);
        assert_eq!(c.cut_lines.len(), 1);
        assert_eq!(c.intercept_query.unwrap().1, 10.0);
        c.exit();
        assert_eq!(c.cut_line(), None);
        assert_eq!(c.f5cc, -1.0);
    }

    #[test]
    fn zandatsu_window() {
        let mut c = ZangekiCtx::new();
        let mut s = SlashExec::default();
        assert_eq!(s.window(&mut c, 2, 0, 20.0), WindowOut::default());
        c.work.flag_f9 = true;
        assert_eq!(s.window(&mut c, 0, 0, 20.0), WindowOut::default());
        assert_eq!(s.window(&mut c, 8, 0x800, 20.0), WindowOut::default());
        assert_eq!(s.window(&mut c, 8, 0, 11.9), WindowOut::default());
        assert!(s.armed && s.pulse == 0);
        let o = s.window(&mut c, 8, 0, 12.0);
        assert!(o.start && o.bbbef0 && s.late && c.f2f4 && !c.work.flag_f9);
        assert_eq!(s.cut_cancel(), Some((0.1, 180.0, 1.0, 0.1)));
        assert_eq!(s.cut_cancel(), None);
        s.opened = true;
        c.clear_2f4(0.0);
        assert!(c.f2f4);
        c.clear_2f4(-1.0);
        assert!(!c.f2f4);
        assert_eq!(s.frame60(1.0, 0.0, true), (None, true));
        assert_eq!(s.late_tick(1.0, SlashKind::Tate), (Some(10.0), None));
        assert_eq!(s.late_tick(-1.0, SlashKind::Cut), (Some(10.0), Some((0.1, 180.0, 1.0, 0.1))));
        assert!(!s.late);
    }

    #[test]
    fn cut_stop_and_slow() {
        let on = CutStopParams { on: true, max: 2, f: [3.9, 0.25, 2.0] };
        let off = CutStopParams { on: false, ..on };
        let mut s = SlashExec::default();
        assert_eq!(s.cut_stop(&on), None);
        s.cut_entered();
        assert_eq!(s.cut_stop(&off), None);
        assert_eq!(s.cut_stop(&on), Some((3, 0.25, 2)));
        s.cut_entered();
        assert!(s.cut_stop(&on).is_some());
        s.cut_entered();
        assert_eq!(s.cut_stop(&on), None);
        let (slow, r) = SlashExec::default().frame60(0.5, 0.05, true);
        assert_eq!(slow, Some((0.3, 0.5 * 5.000_000_5, 0.8, 0.1)));
        assert!(!r);
    }

    #[test]
    #[ignore]
    fn retail_cut_stop_row() {
        let vfs = mgrr_vfs::Vfs::open_default().expect("install");
        let bytes = vfs.read("pl/pl0010.dat").unwrap();
        let dat = mgrr_formats::dat::Dat::parse(&bytes).unwrap();
        let t = mgrr_formats::battle_param::BattleParams::parse(dat.get("pl0010_battleParameter.bin").unwrap()).unwrap();
        println!("0x100: {:?}", t.get(CUT_STOP_ROW));
        println!("{:?}", CutStopParams::from_table(&t));
    }

    #[test]
    fn exit_fields_and_bgm() {
        let mut p = ExitPlayerFields { f40bc: 7, fbb8: 3, ..Default::default() };
        p.exit();
        assert_eq!((p.f10f4, p.fbb8, p.fbbc, p.f40bc), (1, 0, 2, 0));
        assert_eq!(p.q3e30, [0.0, 0.0, 0.0, 1.0]);
        // R-00 (phase 0x0A00): skipped without the 0x20 bit.
        assert!(!ripper_exit3(0, 0x0A00, 0, 0, false));
        assert!(ripper_exit3(0x20, 0x0A00, 0, 0, false));
        assert!(!ripper_exit3(0x20, 0x0A00, 0, 0, true));
        assert!(ripper_exit3(0, 0x0500, 0, 0, false));
        assert!(ripper_exit3(0, 0x0A00, 0, 0x800, false));
    }

    #[test]
    fn cut_powers() {
        assert_eq!(cut_power(2, 0, true, 0), 2);
        assert_eq!(cut_power(2, 4, true, 0), 3);
        assert_eq!(cut_power(2, 4, false, 0), 0);
        assert_eq!(cut_power(0, 8, false, 1), 3);
        let mut g = CutGlobals::default();
        fill_cut_globals(&mut g, Mat4::IDENTITY, 0.5, 3);
        assert_eq!((g.g1850, g.tail[1], g.tail[2], g.tail[4]), (1, 0.5, 3.0, -1.0));
    }

    #[test]
    fn face_checks() {
        let mut f = true;
        let n = face_check(&mut f, Vec3::ZERO, Vec3::Z, [Some(Vec3::Z * 5.0), Some(Vec3::NEG_Z), Some(Vec3::Z * 6.0)]);
        assert_eq!(n, 1);
        assert!(!f);
        assert_eq!(face_check(&mut f, Vec3::ZERO, Vec3::Z, [Some(Vec3::Z); 3]), 0);
        assert!(face_check_after(0x45) && !face_check_after(0x3D));
        let mut c = ZangekiCtx::new();
        c.track_state(0x46);
        c.track_state(0x3D);
        assert!(c.prev_slash);
        c.track_state(0x3D);
        assert!(c.prev_slash);
        c.track_state(0x3C);
        assert!(!c.prev_slash);
        assert_eq!(kind_40c8(false, false, true), 2);
        assert_eq!(kind_40c8(true, false, true), 8);
        assert_eq!(event_kind_330(true, 0x16), 0x16);
        assert_eq!(event_kind_330(true, 2), 0x25);
        assert_eq!(event_kind_330(false, 1), 0x26);
        c.exit();
        assert_eq!((c.block.w102, c.block.w11e), (-1, 1));
    }
}
