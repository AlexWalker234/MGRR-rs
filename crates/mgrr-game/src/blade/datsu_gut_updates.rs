//! `BehaviorDatsu` (the gut): the kind 0 / kind 3 updates, the glow set-up and the
//! per-frame dispatcher. Same call convention as [`super::datsu_gut_ops`]: every
//! engine call goes through `call(GutOp) -> f32` in the exe's order.

use super::datsu_gut_ops::{delete_at_step3, Call, GutObj, GutOp};

/// Motion `0000` (`DAT_0163B5F4`).
pub const MOTION_0000: &str = "0000";
/// Motion `0001` (`DAT_0163B604`): the appear motion.
pub const MOTION_0001: &str = "0001";
/// Motion `0002` (`DAT_0163BBB8`).
pub const MOTION_0002: &str = "0002";
/// The appear motion's rate (`DAT_0163B740`).
pub const APPEAR_RATE: f32 = 2.0;
/// The timer object whose scale divides kind 3's appear rate (`0x01BE939C`).
pub const TIMER_A: u32 = 0x01BE_939C;
/// The timer object whose scale is the rate after the appear (`0x01BE9450`).
pub const TIMER_B: u32 = 0x01BE_9450;
/// The blend of the motion changes (`0.2`).
const BLEND: f32 = 0.2;

/// EST of the gut's pack by colour `+0x87C`: 0 → 0, 1 → 1, 2 → 2, 3 → 4, 4 → 3,
/// any other → 0.
pub fn setup_est(colour: i32) -> u32 {
    match colour {
        1 => 1,
        2 => 2,
        3 => 4,
        4 => 3,
        _ => 0,
    }
}

/// Original: 0x00AE2430 (BehaviorDatsu glow effect set-up)
///
/// Starts EST [`setup_est`] of the gut's pack at its object's matrix.
pub fn gut_setup(g: &GutObj, call: Call) {
    call(GutOp::StartEst(setup_est(g.colour)));
}

/// The shown / set-up step and the step-3 tail shared by kinds 0 and 3.
fn show_once(g: &mut GutObj, call: Call) {
    if g.shown == 0 {
        call(GutOp::Vfunc1C);
        g.shown = 1;
        call(GutOp::Setup);
    }
}

/// Original: 0x00AE4160 (BehaviorDatsu update, kind 0)
///
/// Stage 0 waits for the parent (`0x00A81330`); stage 1 arms `+0x960`, cuts to
/// `0001` and shows; stage 2: rate 2.0 while `0001` plays, else timer B's scale;
/// with `+0x960` armed and the motion ended: `0002` (blend 0.2) and the cloth
/// (`_1_0_clp.bxm`: created at `+0x76C` when missing, logged when that fails, set
/// up), then cloth on (`*cloth` = 1, `+0xBAC` = 1) and `+0x960` = 0. Then the
/// shown / set-up step; at step 3 the gut disarms and hides (`vtable +0x20`, a log
/// line first when `0x00A81410` fails); it is not deleted.
pub fn gut_update_k0(g: &mut GutObj, call: Call) {
    match g.stage {
        0 => {
            if call(GutOp::GetParent) != 0.0 {
                g.stage += 1;
            }
            return;
        }
        1 => {
            g.f960 = 1;
            call(GutOp::PlayMotionCut(MOTION_0001));
            g.stage += 1;
            call(GutOp::Vfunc1C);
            return;
        }
        2 => {}
        _ => return,
    }
    let rate = if call(GutOp::IsPlaying(MOTION_0001)) != 0.0 { APPEAR_RATE } else { call(GutOp::TimeScale(TIMER_B)) };
    call(GutOp::SetRate(rate));
    if g.f960 != 0 && call(GutOp::A94CE0) != 0.0 {
        call(GutOp::PlayMotion { name: MOTION_0002, blend: BLEND });
        if call(GutOp::ClothParams) != 0.0 {
            let mut ready = g.cloth.is_some();
            if !ready {
                if call(GutOp::CreateCloth) != 0.0 {
                    g.cloth = Some(0);
                    ready = true;
                } else {
                    call(GutOp::ClothLog);
                }
            }
            if ready {
                call(GutOp::ClothSetup);
            }
        }
        if let Some(c) = g.cloth.as_mut() {
            *c = 1;
            call(GutOp::ClothOn);
            call(GutOp::ClothBac);
            g.f960 = 0;
        }
    }
    show_once(g, call);
    if g.step != super::datsu_gut_ops::DELETE_STEP {
        return;
    }
    g.armed = 0;
    if call(GutOp::A81410) == 0.0 {
        call(GutOp::Log);
    }
    call(GutOp::Vfunc20);
}

/// Original: 0x00AE4460 (BehaviorDatsu update, kind 3)
///
/// Stage 0 shows and plays `0001` (blend 0.2); stages 0 / 1: rate 2.0 / timer A's
/// scale while `0001` plays, else timer B's scale; once the motion has ended and
/// `0001` exists, `0000` (blend 0.2); the shown / set-up step; deleted at step 3.
pub fn gut_update_k3(g: &mut GutObj, call: Call) {
    if g.stage == 0 {
        call(GutOp::Vfunc1C);
        call(GutOp::PlayMotion { name: MOTION_0001, blend: BLEND });
        g.stage += 1;
    } else if g.stage != 1 {
        return;
    }
    let rate = if call(GutOp::IsPlaying(MOTION_0001)) != 0.0 {
        APPEAR_RATE / call(GutOp::TimeScale(TIMER_A))
    } else {
        call(GutOp::TimeScale(TIMER_B))
    };
    call(GutOp::SetRate(rate));
    if call(GutOp::A94CE0) != 0.0 && call(GutOp::MotionIndex(MOTION_0001)) != -1.0 {
        call(GutOp::PlayMotion { name: MOTION_0000, blend: BLEND });
    }
    show_once(g, call);
    delete_at_step3(g, call);
}

/// The calls of the per-frame dispatcher, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DispatchCall {
    /// `0x00A8B7F0`.
    Pre,
    /// `0x00AE4E30`: the update by kind (mode 0).
    UpdateByKind,
    /// `0x00ACE2A0` (mode 1).
    Mode1,
    /// `0x00AD3010`: the delete by kind (mode 2).
    DeleteByKind,
    /// `vtable +0x64`.
    Vfunc64,
    /// `0x00ACE440`.
    Ace440,
    /// `0x00AC6A70`: the glow tint.
    Glow,
    /// `0x00AE1C40`.
    Ae1c40,
    /// `0x00AE4000`: follow / ride the cut half.
    Follow,
    /// `0x00EAA6E0(1.0, 0)` then `0x009FDDE0`: delete.
    Delete,
    /// `0x00D9FA80(.., self + 0x50)`.
    D9fa80,
}

/// Original: 0x00AE8B50 (BehaviorDatsu update dispatcher)
///
/// `mode` is `+0x618`; `f934` `+0x934`, `flag_4c0` bit 0 of `+0x4C0`, `fac8`
/// `+0xAC8`, `armed` `+0x910`.
pub fn dispatch(mode: i32, f934: i32, flag_4c0: bool, fac8: i32, armed: i32) -> Vec<DispatchCall> {
    use DispatchCall::*;
    let mut v = vec![Pre];
    match mode {
        0 => v.push(UpdateByKind),
        1 => v.push(Mode1),
        2 => v.push(DeleteByKind),
        _ => {}
    }
    v.extend([Vfunc64, Ace440, Glow, Ae1c40, Follow]);
    if f934 != 0 && !flag_4c0 && fac8 == 0 {
        v.push(Delete);
    }
    if mode != 1 && armed != 0 {
        v.push(D9fa80);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(g: &mut GutObj, f: fn(&mut GutObj, Call), ret: impl Fn(&GutOp) -> f32) -> Vec<GutOp> {
        let mut log = Vec::new();
        f(g, &mut |op| {
            let r = ret(&op);
            log.push(op);
            r
        });
        log
    }

    fn gut() -> GutObj {
        GutObj { stage: 0, step: 0, shown: 0, f960: 0, cloth: None, armed: 1, colour: 0, ..GutObj::default() }
    }

    #[test]
    fn est_by_colour() {
        assert_eq!([0, 1, 2, 3, 4, 7].map(setup_est), [0, 1, 2, 4, 3, 0]);
    }

    #[test]
    fn k0_stages_and_cloth() {
        let mut g = gut();
        assert_eq!(run(&mut g, gut_update_k0, |_| 0.0), [GutOp::GetParent]);
        assert_eq!(g.stage, 0);
        run(&mut g, gut_update_k0, |_| 1.0);
        assert_eq!(g.stage, 1);
        let log = run(&mut g, gut_update_k0, |_| 1.0);
        assert_eq!(log, [GutOp::PlayMotionCut(MOTION_0001), GutOp::Vfunc1C]);
        assert_eq!((g.stage, g.f960), (2, 1));
        // Ended, cloth created.
        let log = run(&mut g, gut_update_k0, |op| match op {
            GutOp::IsPlaying(_) => 0.0,
            GutOp::TimeScale(_) => 0.5,
            _ => 1.0,
        });
        assert_eq!(log[2], GutOp::SetRate(0.5));
        assert!(log.contains(&GutOp::CreateCloth) && log.contains(&GutOp::ClothBac));
        assert_eq!((g.cloth, g.f960, g.shown), (Some(1), 0, 1));
        g.step = 3;
        let log = run(&mut g, gut_update_k0, |_| 0.0);
        assert_eq!(&log[log.len() - 2..], [GutOp::Log, GutOp::Vfunc20]);
        assert_eq!(g.armed, 0);
    }

    #[test]
    fn k3_rate_and_delete() {
        let mut g = gut();
        let log = run(&mut g, gut_update_k3, |op| match op {
            GutOp::TimeScale(TIMER_A) => 0.5,
            GutOp::MotionIndex(_) => -1.0,
            _ => 1.0,
        });
        assert!(log.contains(&GutOp::SetRate(4.0)));
        assert!(!log.contains(&GutOp::PlayMotion { name: MOTION_0000, blend: 0.2 }));
        g.step = 3;
        let log = run(&mut g, gut_update_k3, |_| 1.0);
        assert_eq!(*log.last().unwrap(), GutOp::Delete);
    }

    #[test]
    fn dispatcher_order() {
        use DispatchCall::*;
        assert_eq!(dispatch(1, 1, false, 0, 1), [Pre, Mode1, Vfunc64, Ace440, Glow, Ae1c40, Follow, Delete]);
        assert_eq!(dispatch(0, 0, false, 0, 1), [Pre, UpdateByKind, Vfunc64, Ace440, Glow, Ae1c40, Follow, D9fa80]);
    }
}
