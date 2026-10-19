//! Raiden (pl0010) Zangeki-side AI reset (`0x00BF26F0`), pre-update (`0x00BF2740`) and
//! post-update (`0x00BF2CC0`). Fields are named by byte offset on the player; engine
//! calls are inputs or request flags.

/// `DAT_01BEA060` bits that block [`ai_reset_request`].
pub const AI_RESET_BLOCK: u32 = 0x4A00_0400;
/// Raiden vtable `+0x220` argument after the reset (`DAT_0163B618`).
pub const AI_RESET_ARG: f32 = 10.0;

/// Original: 0x00BF26F0 (Pl0010 AI reset)
///
/// True when `flags_1bea060 & 0x4A000400 == 0` and `+0x4E4` is 0; the caller then runs
/// `0x00BE86F0` (to neutral), `0x00A8CAF0(0xDA, 0, 0, 0)`, `0x00B7C9C0(0)` and vtable
/// `+0x220(10.0)`.
pub fn ai_reset_request(flags_1bea060: u32, f4e4: u32) -> bool {
    flags_1bea060 & AI_RESET_BLOCK == 0 && f4e4 == 0
}

/// Window for clearing `+0x3BA4` (`DAT_0163D194`).
pub const PROXY_WINDOW: f32 = 0.05;
/// `+0x31AC` reload value (`DAT_0163B740`).
pub const REGEN_PERIOD: f32 = 2.0;
/// Debug speed-rate steps: normal (`DAT_0163CCE0`) and with `+0xCF8 & 0x2000`
/// (`DAT_0163B728`).
pub const RATE_STEP: f32 = 0.01;
pub const RATE_STEP_FAST: f32 = 0.1;
/// Debug page id (`0x00F96420`) that shows / edits the run speed rates.
pub const RATE_DEBUG_PAGE: i32 = 0x25;

/// Float timers counted down by the frame step while >= 0 (byte offsets, in order;
/// `+0xB90` is an int and `+0x31A0` / `+0x31A4` follow it).
pub const DT_TIMERS: [u32; 10] =
    [0x2BF0, 0x2BF4, 0x3418, 0x10D4, 0x10D8, 0x2C3C, 0x31A8, 0x39E4, 0x3854, 0x2C10];
pub const DT_TIMERS_2: [u32; 2] = [0x31A0, 0x31A4];

/// The player fields the pre / post updates touch.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlFrame {
    /// `+0x40..+0x4C` position; `+0x50..+0x5C` (`+0x54` is snapped by the post update).
    pub pos_40: [f32; 4],
    pub v50: [f32; 4],
    /// `+0x90..+0x9C`, copied to `+0x41B0`.
    pub v90: [f32; 4],
    pub v41b0: [f32; 4],
    /// `+0x4F0` / `+0x1188` / `+0x118C`.
    pub f4f0: u32,
    pub f1188: u32,
    pub f118c: u32,
    /// `+0x7B0`: non-zero makes the post update call `0x008F3CB0`.
    pub f7b0: u32,
    /// `+0x910` frame step.
    pub dt_910: f32,
    /// `+0xB90` int countdown.
    pub fb90: i32,
    /// `+0xBF0` one-frame "snap to ground" request.
    pub fbf0: u32,
    /// `+0xCF8`, `+0xE48` masks; `+0xD04` debug buttons.
    pub fcf8: u32,
    pub fe48: u32,
    pub fd04: u32,
    /// `+0xD08` / `+0xD0C` planar velocity; `+0xD28` its squared length.
    pub fd08: f32,
    pub fd0c: f32,
    pub fd28: f32,
    /// `+0x10E4`, `+0x10F4` (push-out enables of the post update).
    pub f10e4: u32,
    pub f10f4: u32,
    /// `+0x27C0`, `+0x27D4`, `+0x27E8` cleared each pre update.
    pub f27c0: u32,
    pub f27d4: u32,
    pub f27e8: u32,
    /// `+0x27E0` cleared when the `+0x27E4` timer runs out.
    pub f27e0: u32,
    pub t27e4: f32,
    /// `+0x31AC` regen countdown.
    pub t31ac: f32,
    /// `+0x3858` cleared when `+0xCF8 & +0xE48` is 0.
    pub f3858: u32,
    /// `+0x392C`: 0, or 3 when `0x00B7A600`.
    pub f392c: u32,
    /// `+0x3BA0`, `+0x3BA4`, `+0x3BA8` flags; `+0x3BAC` / `+0x3BB0` heights.
    pub f3ba0: u32,
    pub f3ba4: u32,
    pub f3ba8: u32,
    pub f3bac: f32,
    pub f3bb0: f32,
    /// Bone history pairs (previous <- current): `+0x40E0 <- +0x40F0`,
    /// `+0x4100 <- +0x4110`, `+0x4120 <- +0x4130`, `+0x4140 <- +0x4150`.
    pub bones_prev: [[f32; 4]; 4],
    pub bones_cur: [[f32; 4]; 4],
    /// `+0x53E0` ninja-run and `+0x53E4` wall-run speed rates.
    pub ninja_run_rate: f32,
    pub wall_run_rate: f32,
    /// The float timers of [`DT_TIMERS`] then [`DT_TIMERS_2`].
    pub timers: [f32; 10],
    pub timers_2: [f32; 2],
}

/// Engine results the pre update reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PreInputs {
    pub flags_1bea094: u32,
    pub flags_1bea070: u32,
    /// Raiden vtable `+0x32C`.
    pub vt_32c: bool,
    /// The `+0x764` object's `+0xF8` (None: no object).
    pub obj_764_f8: Option<f32>,
    /// `0x00A92F90`.
    pub a92f90: u32,
    /// `0x00E049B0`.
    pub frame_dt: f32,
    /// `0x00416D50`, `0x00A8C760`, `0x00B7A600`, `0x0057E970`.
    pub f416d50: bool,
    pub a8c760: bool,
    pub b7a600: bool,
    pub f57e970: bool,
    /// `0x00F96420` debug page.
    pub debug_page: i32,
}

/// How far the pre update got and the conditional engine calls it asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PreOut {
    /// Stopped at `DAT_01BEA094 & 0x20000` (nothing else ran; `0x00B94B00` and
    /// `0x00BC3690` still run first).
    pub stopped_094: bool,
    /// Stopped at `DAT_01BEA070 & 0x40000000` after `0x00BC2BD0`.
    pub stopped_070: bool,
    /// `0x008E0B70`; `0x008E49E0` after it.
    pub call_8e0b70: bool,
    pub call_8e49e0: bool,
    /// Stopped because `+0x4F0` is 0 (after `0x00AA0C90`).
    pub stopped_4f0: bool,
    /// `0x00B877B0(1, 1)` (regen tick).
    pub regen: bool,
    /// `0x00A8D280` ran; `0x0041CC40` too when `+0x118C` is set.
    pub call_a8d280: bool,
    pub call_41cc40: bool,
    /// `0x005912B0` (else Raiden vtable `+0x3CC`).
    pub call_5912b0: bool,
    /// The debug rates were shown ("ninjaRunSpeedRate" / "wallRunSpeedRate").
    pub debug_rates: bool,
}

fn tick(t: &mut f32, dt: f32) {
    if *t >= 0.0 {
        *t -= dt;
    }
}

/// Original: 0x00BF2740 (Pl0010 pre-update)
///
/// The field work in the exe's order; the unconditional engine calls (`0x00B94B00`,
/// `0x00BC3690`, `0x00B95720`, `0x00BC3DC0`, `0x00BC2BD0`, `0x00B93680`, `0x00B7A090`,
/// `0x00AA0C90`, `0x00A92FB0`, vtable `+0x3D0` / `+0x3D4`, `0x00B8F340`, `0x00BE7F50`,
/// `0x00B7F530`) are the caller's, around this.
pub fn pl_pre_update(p: &mut PlFrame, inp: &PreInputs) -> PreOut {
    let mut o = PreOut::default();
    if inp.flags_1bea094 & 0x2_0000 != 0 {
        o.stopped_094 = true;
        return o;
    }
    p.v41b0 = p.v90;
    p.fd28 = p.fd0c * p.fd0c + p.fd08 * p.fd08;
    p.f27c0 = 0;
    p.f27d4 = 0;
    if inp.flags_1bea070 & 0x4000_0000 != 0 {
        o.stopped_070 = true;
        return o;
    }
    if inp.vt_32c {
        p.f3ba8 = 0;
        p.f3ba4 = 1;
    }
    if let (Some(h), true) = (inp.obj_764_f8, p.f3ba8 != 0) {
        p.f3bac = h;
        o.call_8e0b70 = true;
        if p.f3ba0 == 0 {
            if p.f3ba4 != 0 {
                let near = if p.f3bb0 <= p.f3bac {
                    p.f3bac - PROXY_WINDOW <= p.f3bb0
                } else {
                    p.f3bb0 <= p.f3bac + PROXY_WINDOW
                };
                if near {
                    p.f3ba4 = 0;
                }
                o.call_8e49e0 = true;
            }
        } else {
            p.f3ba4 = 1;
        }
    }
    p.f3ba0 = 0;
    p.f3ba8 = 1;
    p.f1188 = p.f4f0;
    if p.f4f0 == 0 {
        o.stopped_4f0 = true;
        return o;
    }
    p.f118c = inp.a92f90;
    p.dt_910 = inp.frame_dt;
    let dt = p.dt_910;
    for t in p.timers.iter_mut() {
        tick(t, dt);
    }
    if p.fb90 > 0 {
        p.fb90 -= 1;
    }
    for t in p.timers_2.iter_mut() {
        tick(t, dt);
    }
    if p.t27e4 >= 0.0 {
        p.t27e4 -= dt;
        if p.t27e4 < 0.0 {
            p.f27e0 = 0;
        }
    }
    if p.f3858 != 0 && p.fcf8 & p.fe48 == 0 {
        p.f3858 = 0;
    }
    // `+0x31A8` is DT_TIMERS[6].
    if inp.f416d50 && p.timers[6] < 0.0 {
        p.t31ac -= dt;
        if p.t31ac < 0.0 {
            p.t31ac = REGEN_PERIOD;
            o.regen = true;
        }
    }
    if inp.a8c760 {
        o.call_a8d280 = true;
        p.f392c = if inp.b7a600 { 3 } else { 0 };
        o.call_41cc40 = p.f118c != 0;
    }
    p.f27e8 = 0;
    o.call_5912b0 = inp.f57e970;
    if inp.debug_page != RATE_DEBUG_PAGE {
        return o;
    }
    let step = if p.fcf8 & 0x2000 != 0 { RATE_STEP_FAST } else { RATE_STEP };
    let b = p.fd04;
    if b & 4 != 0 {
        p.ninja_run_rate -= step;
    } else if b & 8 != 0 {
        p.ninja_run_rate += step;
    }
    if b & 1 != 0 {
        p.wall_run_rate -= step;
    } else if b & 2 != 0 {
        p.wall_run_rate += step;
    }
    o.debug_rates = true;
    o
}

/// Engine results the post update reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PostInputs {
    pub flags_1bea060: u32,
    pub flags_1bea070: u32,
    /// The `+0x764` object exists and its `+0x114` is set.
    pub obj_764_114: bool,
    /// `0x008EAF70` ground probe from `+0x40` along (0, -0.5, 0), radius 0.01: hit y.
    pub ground_hit_y: Option<f32>,
    /// `0x00860F40` bones 0x12, 0x16, 9, 0xD (into `+0x4110`, `+0x40F0`, `+0x4150`,
    /// `+0x4130`).
    pub bone_12: [f32; 4],
    pub bone_16: [f32; 4],
    pub bone_9: [f32; 4],
    pub bone_d: [f32; 4],
    /// `0x00A92F90`.
    pub a92f90: u32,
}

/// Post-update requests.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PostOut {
    /// The contact push-out block ran (`+0x10F4`, `+0x10E4`, the `+0x764` object, no
    /// `0x4A000000` flags). NOT PORTED: its per-contact ×0.7 push (`0x00900350`
    /// contacts, local-frame transforms); the caller applies none.
    pub push_out: bool,
    /// `DAT_01BEA060 & 0x48000000`: object `0x00A8C760(0x38)` `+0x870` = 1, then
    /// `0x00B954D0`, `0x00BE9130`.
    pub flags_48: bool,
    /// Returned early inside the `0x48000000` block.
    pub stopped_070: bool,
    /// Bones were shifted.
    pub bones: bool,
    /// Raiden vtable `+0x128` (with `+0x4F0` set); `0x008F3CB0` when `+0x7B0` too.
    pub call_128: bool,
    pub call_8f3cb0: bool,
}

/// Original: 0x00BF2CC0 (Pl0010 post-update)
///
/// Partial: the `+0x10E4` attach matrix (`0x00A12210(5)`, `0x00901900`) and the
/// contact push-out are engine-side; only the ground snap of that block is ported.
/// `0x00B88E20`, `0x004066F0`, `0x00B93330`, `0x00B7AC20`, `0x00AA0CB0` are the caller's.
pub fn pl_post_update(p: &mut PlFrame, inp: &PostInputs) -> PostOut {
    let mut o = PostOut::default();
    if p.f10f4 != 0 && inp.flags_1bea060 & 0x4A00_0000 == 0 && p.f10e4 != 0 && inp.obj_764_114 {
        o.push_out = true;
        if p.fbf0 != 0 {
            if let Some(y) = inp.ground_hit_y {
                p.v50[1] = y;
            }
        }
    }
    p.fbf0 = 0;
    let stop = inp.flags_1bea070 & 0x4000_0000 != 0;
    if inp.flags_1bea060 & 0x4800_0000 != 0 {
        if stop {
            o.stopped_070 = true;
            return o;
        }
        o.flags_48 = true;
    }
    if stop {
        return o;
    }
    p.bones_prev = p.bones_cur;
    p.bones_cur = [inp.bone_16, inp.bone_12, inp.bone_d, inp.bone_9];
    o.bones = true;
    p.f1188 = p.f4f0;
    if p.f4f0 != 0 {
        p.f118c = inp.a92f90;
        o.call_128 = true;
        o.call_8f3cb0 = p.f7b0 != 0;
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ai_reset() {
        assert!(ai_reset_request(0x1, 0));
        assert!(!ai_reset_request(0x400, 0));
        assert!(!ai_reset_request(0, 1));
    }

    #[test]
    fn pre_gates() {
        let mut p = PlFrame { v90: [1.0; 4], fd08: 3.0, fd0c: 4.0, ..Default::default() };
        let o = pl_pre_update(&mut p, &PreInputs { flags_1bea094: 0x2_0000, ..Default::default() });
        assert!(o.stopped_094 && p.v41b0 == [0.0; 4]);
        let o = pl_pre_update(&mut p, &PreInputs { flags_1bea070: 0x4000_0000, ..Default::default() });
        assert!(o.stopped_070);
        assert_eq!((p.v41b0, p.fd28), ([1.0; 4], 25.0));
        let o = pl_pre_update(&mut p, &PreInputs::default());
        assert!(o.stopped_4f0 && p.f1188 == 0 && p.f3ba8 == 1);
    }

    #[test]
    fn pre_proxy_window() {
        let mut p = PlFrame { f3ba8: 1, f3ba4: 1, f3bb0: 1.04, ..Default::default() };
        let o = pl_pre_update(&mut p, &PreInputs { obj_764_f8: Some(1.0), ..Default::default() });
        assert!(o.call_8e0b70 && o.call_8e49e0);
        assert_eq!((p.f3bac, p.f3ba4), (1.0, 0));
        let mut p = PlFrame { f3ba8: 1, f3ba4: 1, f3bb0: 1.2, ..Default::default() };
        pl_pre_update(&mut p, &PreInputs { obj_764_f8: Some(1.0), ..Default::default() });
        assert_eq!(p.f3ba4, 1);
        let mut p = PlFrame { f3ba8: 1, f3ba0: 1, ..Default::default() };
        let o = pl_pre_update(&mut p, &PreInputs { obj_764_f8: Some(1.0), ..Default::default() });
        assert!(o.call_8e0b70 && !o.call_8e49e0 && p.f3ba4 == 1 && p.f3ba0 == 0);
        // vtable +0x32C clears +0x3BA8 so the block is skipped.
        let mut p = PlFrame { f3ba8: 1, ..Default::default() };
        let o = pl_pre_update(&mut p, &PreInputs { vt_32c: true, obj_764_f8: Some(1.0), ..Default::default() });
        assert!(!o.call_8e0b70 && p.f3ba4 == 1);
    }

    #[test]
    fn pre_timers_and_debug() {
        let mut p = PlFrame {
            f4f0: 5,
            fb90: 2,
            timers: [1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -0.5, 0.0, 0.0, 0.0],
            timers_2: [0.25, -2.0],
            t27e4: 0.1,
            f27e0: 9,
            t31ac: 0.2,
            f3858: 1,
            fcf8: 0x2000,
            fd04: 4 | 2,
            ninja_run_rate: 1.0,
            wall_run_rate: 1.0,
            ..Default::default()
        };
        let inp = PreInputs {
            frame_dt: 0.5,
            a92f90: 7,
            f416d50: true,
            a8c760: true,
            b7a600: true,
            debug_page: RATE_DEBUG_PAGE,
            ..Default::default()
        };
        let o = pl_pre_update(&mut p, &inp);
        assert_eq!((p.f1188, p.f118c, p.dt_910, p.fb90), (5, 7, 0.5, 1));
        assert_eq!(p.timers[0], 0.5);
        assert_eq!(p.timers[1], -1.0);
        assert_eq!(p.timers[2], -0.5);
        assert_eq!(p.timers_2, [-0.25, -2.0]);
        assert_eq!(p.f27e0, 0);
        assert_eq!(p.f3858, 0);
        assert!(o.regen && p.t31ac == REGEN_PERIOD);
        assert!(o.call_a8d280 && o.call_41cc40 && p.f392c == 3);
        assert!(o.debug_rates);
        assert!((p.ninja_run_rate - 0.9).abs() < 1e-6);
        assert!((p.wall_run_rate - 1.1).abs() < 1e-6);
    }

    #[test]
    fn post() {
        let mut p = PlFrame {
            f10f4: 1,
            f10e4: 1,
            fbf0: 1,
            f4f0: 1,
            f7b0: 1,
            bones_cur: [[1.0; 4]; 4],
            ..Default::default()
        };
        let inp = PostInputs {
            obj_764_114: true,
            ground_hit_y: Some(3.0),
            bone_12: [2.0; 4],
            bone_16: [3.0; 4],
            bone_9: [4.0; 4],
            bone_d: [5.0; 4],
            a92f90: 8,
            ..Default::default()
        };
        let o = pl_post_update(&mut p, &inp);
        assert!(o.push_out && o.bones && o.call_128 && o.call_8f3cb0);
        assert_eq!((p.v50[1], p.fbf0, p.f118c), (3.0, 0, 8));
        assert_eq!(p.bones_prev, [[1.0; 4]; 4]);
        assert_eq!(p.bones_cur, [[3.0; 4], [2.0; 4], [5.0; 4], [4.0; 4]]);
        let o = pl_post_update(&mut p, &PostInputs { flags_1bea060: 0x0800_0000, flags_1bea070: 0x4000_0000, ..inp });
        assert!(o.stopped_070 && !o.push_out && !o.bones);
        let o = pl_post_update(&mut p, &PostInputs { flags_1bea060: 0x4000_0000, ..inp });
        assert!(o.flags_48 && o.bones);
    }
}
