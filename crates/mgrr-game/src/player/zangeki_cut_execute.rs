//! Zangeki cut execute (`0x00BF0C10`): one step of the Blade Mode cut state, run with
//! the `StateMachineContextPl0010` node (RTTI `01BE9EF4`). Engine calls become
//! request flags in [`CutExecuteOut`]; their inputs (handles, camera type, stick) are
//! passed in.

/// The context fields the step touches.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CutContext {
    /// `+0x2F4`: when 0, `0x00BBB050` runs.
    pub f2f4: u32,
    /// `+0x2F8`: when 0, the cut angle follows the stick.
    pub f2f8: u32,
    /// `+0x32C`.
    pub f32c: u32,
    /// `+0x3A0..+0x3A8`.
    pub v3a0: [f32; 3],
    /// `+0x3AC`.
    pub f3ac: f32,
    /// `+0x3B0..+0x3B8`.
    pub v3b0: [f32; 3],
    /// `+0x3BC`.
    pub f3bc: f32,
    /// `+0x3F8` cut angle in degrees, [0, 360).
    pub angle_3f8: f32,
    /// `+0x500`.
    pub f500: u32,
    /// `+0x528`: `0x005CA1A0` receives `f528 == 0`.
    pub f528: u32,
}

/// The state object's fields (`this`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CutState {
    /// `+0x1E0` one-shot: set means "restart" (cleared, ctx `+0x190` vtable `+8(10, 0, 0)`).
    pub f1e0: u32,
    /// `+0xCC` step counter (+1.0 per live step).
    pub fcc: f32,
}

/// Engine-side facts the step reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CutInputs {
    /// `0x00A81330` returned a camera / partner handle and the state `+0x30` target is set.
    pub alive: bool,
    /// Target `+0x87C` (it is already finished).
    pub target_87c: bool,
    /// The `0x00A7C8A0` object is an `Et0006` camera (RTTI `01B35260`).
    pub camera_et0006: bool,
    /// `0x00860B50` on the `0x00A7C8A0` object.
    pub camera_860b50: bool,
    /// `0x00E26E90` (a sound is active).
    pub sound_e26e90: bool,
    /// Raiden vtable `+0x84` rotation.
    pub raiden_rot: [f32; 3],
    /// Raiden `+0x7D0` holds an object of the context type (its `+0x378` is cleared).
    pub blade_obj_ctx_type: bool,
    /// Stick (`0x00BBC9F0`), read after `0x00BBB050`.
    pub stick: [f32; 2],
}

/// The engine work the step asks for, in the exe's order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CutExecuteOut {
    /// Raiden `+0x13F8` cleared (state `+0x1E0` was 0).
    pub clear_raiden_13f8: bool,
    /// ctx `+0x190` vtable `+8(10.0, 0, 0)` (state `+0x1E0` was set).
    pub restart_190: bool,
    /// `DAT_01BEA9A0` final value (set to 1 before `0x00BBC310`, back to 0 when ending).
    pub dat_1bea9a0: u32,
    /// The cut ended: Raiden rotation set (vtable `+0x88`) to this, then `0x00B7AA80`,
    /// `0x008E6D00`, `0x008E5C50(6)`, `0x008E0B70(1)`, `0x00D82510(0xB, 100)`.
    pub end_rotation: Option<[f32; 3]>,
    /// Ending with an `Et0006` camera: `0x005CA330(1.0)`, `0x005CA1F0(0)`, `0x005CA220(0)`.
    pub end_camera_reset: bool,
    /// Live step: `0x00E36AC0(0, 0)`.
    pub sound_e36ac0: bool,
    /// Live step: `0x00BCF3E0(node, 1, 0, 20, 20)`, `0x00BB5830`, Raiden vtable
    /// `+0x220(2.0)`, `0x00BE6620(node, ?, 100, 0, 0)`, `0x00BD5F40(node, 5, -5, 0, 0)`.
    pub live: bool,
    /// Blade Mode object `+0x378` cleared.
    pub clear_blade_obj_378: bool,
    /// `0x00BBB050` runs.
    pub call_bbb050: bool,
    /// `0x005CA1A0(arg)`.
    pub camera_5ca1a0: Option<bool>,
}

/// Original: 0x00BF0C10 (Zangeki cut execute)
///
/// See the module comment. The angle step is [`cut_angle_step`].
pub fn cut_execute(
    st: &mut CutState,
    ctx: &mut CutContext,
    inp: &CutInputs,
) -> CutExecuteOut {
    let mut o = CutExecuteOut::default();
    if st.f1e0 == 0 {
        o.clear_raiden_13f8 = true;
    } else {
        st.f1e0 = 0;
        o.restart_190 = true;
    }
    o.dat_1bea9a0 = 1;
    if !inp.alive || inp.target_87c {
        ctx.f500 = 0;
        o.dat_1bea9a0 = 0;
        o.end_rotation = Some([0.0, inp.raiden_rot[1], 0.0]);
        ctx.f32c = 1;
        o.end_camera_reset = inp.camera_et0006;
        ctx.v3a0 = [0.0; 3];
        ctx.f3ac = 1.0;
        ctx.f3bc = 1.0;
        ctx.v3b0 = [0.0; 3];
        return o;
    }
    o.sound_e36ac0 = inp.sound_e26e90;
    o.live = true;
    st.fcc += 1.0;
    o.clear_blade_obj_378 = inp.blade_obj_ctx_type;
    o.call_bbb050 = ctx.f2f4 == 0;
    if ctx.f2f8 == 0 {
        if inp.camera_860b50 {
            o.camera_5ca1a0 = Some(ctx.f528 == 0);
        }
        ctx.angle_3f8 = cut_angle_step(ctx.angle_3f8, inp.stick);
    }
    o
}

/// The stick-driven cut angle of `0x00BF0C10` (degrees).
///
/// The target is |180 − atan2(x, y − 1)·57.29578| (operands as the exe loads them);
/// with |x| + |y| under 100 it stays at `cur`. The shortest step towards it is taken,
/// the result wrapped into [0, 360] (only values above 360 / below 0 wrap), then
/// (180, 270) snaps to 270 and [90, 180] snaps to 90.
pub fn cut_angle_step(cur: f32, stick: [f32; 2]) -> f32 {
    let [x, y] = stick;
    let mut target = (180.0 - (x as f64).atan2(y as f64 - 1.0) * 57.29578f32 as f64).abs();
    if (y.abs() + x.abs()) < 100.0 {
        target = cur as f64;
    }
    let c = cur as f64;
    let mut d = target - c;
    if 180.0 < d {
        d = target - (c + 360.0);
    }
    if d < -180.0 {
        d = target - (c - 360.0);
    }
    let mut a = (d + c) as f32;
    while 360.0 < a {
        a -= 360.0;
    }
    while a < 0.0 {
        a += 360.0;
    }
    if a < 270.0 && 180.0 < a {
        a = 270.0;
    }
    if a <= 180.0 && 90.0 <= a {
        a = 90.0;
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ending_resets_context() {
        let mut st = CutState { f1e0: 1, fcc: 0.0 };
        let mut ctx = CutContext { f500: 5, v3a0: [1.0; 3], ..Default::default() };
        let inp = CutInputs { alive: false, camera_et0006: true, raiden_rot: [1.0, 2.0, 3.0], ..Default::default() };
        let o = cut_execute(&mut st, &mut ctx, &inp);
        assert!(o.restart_190 && !o.clear_raiden_13f8);
        assert_eq!(st.f1e0, 0);
        assert_eq!(o.dat_1bea9a0, 0);
        assert_eq!(o.end_rotation, Some([0.0, 2.0, 0.0]));
        assert!(o.end_camera_reset && !o.live);
        assert_eq!((ctx.f500, ctx.f32c, ctx.f3ac, ctx.f3bc, ctx.v3a0), (0, 1, 1.0, 1.0, [0.0; 3]));
        let inp = CutInputs { alive: true, target_87c: true, ..Default::default() };
        assert!(cut_execute(&mut st, &mut ctx, &inp).end_rotation.is_some());
    }

    #[test]
    fn live_step() {
        let mut st = CutState::default();
        let mut ctx = CutContext { angle_3f8: 10.0, f2f4: 1, ..Default::default() };
        let inp = CutInputs { alive: true, sound_e26e90: true, camera_860b50: true, ..Default::default() };
        let o = cut_execute(&mut st, &mut ctx, &inp);
        assert!(o.clear_raiden_13f8 && o.live && o.sound_e36ac0 && !o.call_bbb050);
        assert_eq!(o.dat_1bea9a0, 1);
        assert_eq!(o.camera_5ca1a0, Some(true));
        assert_eq!(st.fcc, 1.0);
        assert_eq!(ctx.angle_3f8, 10.0); // small stick keeps the angle
        ctx.f2f8 = 1;
        ctx.angle_3f8 = 3.0;
        let o = cut_execute(&mut st, &mut ctx, &CutInputs { stick: [500.0, 0.0], ..inp });
        assert_eq!(o.camera_5ca1a0, None);
        assert_eq!(ctx.angle_3f8, 3.0);
    }

    #[test]
    fn angle_math() {
        // Small stick: unchanged (outside the snap bands).
        assert_eq!(cut_angle_step(300.0, [10.0, 10.0]), 300.0);
        // x = 0, y large: atan2(0, +) = 0 -> 180, inside [90, 180] -> 90.
        assert_eq!(cut_angle_step(0.0, [0.0, 1000.0]), 90.0);
        // x large: atan2(+, ~0) = 90 deg -> 90 -> snaps to 90.
        assert_eq!(cut_angle_step(0.0, [1000.0, 1.0]), 90.0);
        // y large negative: atan2(0, -) = 180 deg -> 0.
        let a = cut_angle_step(350.0, [0.0, -1000.0]);
        assert!(a.abs() < 1e-3 || (a - 360.0).abs() < 1e-3);
        // Snap (180, 270) -> 270.
        assert_eq!(cut_angle_step(200.0, [1.0, 1.0]), 270.0);
        // Wrap below 0.
        let a = cut_angle_step(10.0, [-1000.0, -1000.0]);
        assert!((0.0..=360.0).contains(&a));
    }
}
