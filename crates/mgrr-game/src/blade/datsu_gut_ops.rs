//! `BehaviorDatsu` (the gut object) life cycle: init, cleanup, release,
//! take, follow and the kind 1 / kind 2 updates. The gut's own fields live in
//! [`GutObj`]; every engine call is made through a caller-supplied
//! `call(GutOp) -> f32` in the exe's order. A call's result is only read
//! where the exe reads it: nonzero means present / succeeded, a random draw
//! returns the drawn value.

use crate::engine_math::asin_clamped;

/// Object id of the "mechanicalDatsu" gut (`0x40520`).
pub const MECHANICAL_DATSU_ID: i32 = 0x40520;
/// The other gut object id read by the init (`0x40521`).
pub const DATSU_ID_40521: i32 = 0x40521;
/// Bone the taken gut is attached to (`0x00AE45B0`).
pub const TAKE_BONE: i32 = 0x700;
/// Step `+0x874` value at which the kind 1 / 2 guts delete themselves.
pub const DELETE_STEP: i32 = 3;

const IDENTITY: [[f32; 4]; 4] = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

/// The fields of the gut these functions touch (byte offsets in the object).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GutObj {
    /// `+0x4B0`: object id.
    pub object_id: i32,
    /// `+0x61C`: stage of the update.
    pub stage: i32,
    /// `+0x76C` -> the cloth switch word; `None` when the pointer is null.
    pub cloth: Option<i32>,
    /// `+0x870`: kind.
    pub kind: i32,
    /// `+0x874`: step.
    pub step: i32,
    /// `+0x878`: 120 after init.
    pub f878: f32,
    /// `+0x87C`: colour.
    pub colour: i32,
    /// `+0x880`: glow cycle timer (0..30, `0x00AC6A70`).
    pub glow_timer: f32,
    /// `+0x884`.
    pub f884: i32,
    /// `+0x890..+0x89C`.
    pub quat: [f32; 4],
    /// `+0x8A0` (16 bits).
    pub w8a0: u16,
    /// `+0x8B0..+0x8EC`.
    pub mat8b0: [[f32; 4]; 4],
    /// `+0x8F0`: flag copied to the mechanical gut with `+0x8F4`.
    pub f8f0: i32,
    /// `+0x8F4`.
    pub f8f4: i32,
    /// `+0x8FC`: motion slot on the holder (-1 none).
    pub motion_slot: i32,
    /// `+0x900`: rise timer.
    pub rise_timer: f32,
    /// `+0x904`: frame counter.
    pub frames: f32,
    /// `+0x908`: frozen.
    pub frozen: i32,
    /// `+0x90C`.
    pub f90c: f32,
    /// `+0x910`: lifetime armed.
    pub armed: i32,
    /// `+0x914`.
    pub f914: i32,
    /// `+0x918`.
    pub f918: f32,
    /// `+0x930`.
    pub f930: i32,
    /// `+0x934`.
    pub f934: i32,
    /// `+0x940..+0x948`: tilt (radians), x / y and 0.
    pub tilt: [f32; 3],
    /// `+0x960`.
    pub f960: i32,
    /// `+0x964`: shown-and-set-up flag.
    pub shown: i32,
    /// `+0x96C`, `+0x970`, `+0x974`, `+0x978`: ids / colour words.
    pub ids: [i32; 4],
    /// `+0x97C`: attach id.
    pub attach_id: i32,
    /// `+0x980`.
    pub f980: i32,
    /// `+0x984`.
    pub f984: i32,
    /// `+0x988`: held.
    pub held: i32,
    /// `+0x98C`.
    pub f98c: i32,
    /// `+0x990..+0x998`.
    pub f990: [f32; 3],
    /// `+0x9A0..+0x9AC`.
    pub fx_9a0: [f32; 4],
    /// `+0x9B0`.
    pub fx_9b0: i32,
    /// `+0x9C0..+0x9FC`.
    pub fx_mat: [[f32; 4]; 4],
    /// `+0xA00`.
    pub fx_a00: i32,
    /// `+0xA04`.
    pub fa04: i32,
    /// `+0xA08` (16 bits).
    pub wa08: u16,
    /// `+0xA0C`, `+0xA10`.
    pub fa0c: i32,
    pub fa10: i32,
    /// `+0xA18`, `+0xA1C`.
    pub fa18: [f32; 2],
    /// `+0xA24`.
    pub fa24: i32,
}

impl Default for GutObj {
    fn default() -> Self {
        GutObj {
            object_id: 0,
            stage: 0,
            cloth: None,
            kind: 0,
            step: 0,
            f878: 0.0,
            colour: 0,
            glow_timer: 0.0,
            f884: 0,
            quat: [0.0; 4],
            w8a0: 0,
            mat8b0: [[0.0; 4]; 4],
            f8f0: 0,
            f8f4: 0,
            motion_slot: 0,
            rise_timer: 0.0,
            frames: 0.0,
            frozen: 0,
            f90c: 0.0,
            armed: 0,
            f914: 0,
            f918: 0.0,
            f930: 0,
            f934: 0,
            tilt: [0.0; 3],
            f960: 0,
            shown: 0,
            ids: [0; 4],
            attach_id: 0,
            f980: 0,
            f984: 0,
            held: 0,
            f98c: 0,
            f990: [0.0; 3],
            fx_9a0: [0.0; 4],
            fx_9b0: 0,
            fx_mat: [[0.0; 4]; 4],
            fx_a00: 0,
            fa04: 0,
            wa08: 0,
            fa0c: 0,
            fa10: 0,
            fa18: [0.0; 2],
            fa24: 0,
        }
    }
}

/// One engine call of the gut functions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GutOp {
    /// `0x00A91E90`: base init; nonzero = ok.
    BaseInit,
    /// `0x00AA3EB0`: second base init; nonzero = ok.
    BaseInit2,
    /// `0x00A7C970(0)`.
    A7C970,
    /// `0x00AA4980({1, 1, 0})`: effect work init; nonzero = ok.
    EffectWorkInit,
    /// `0x00A7F3B0(+0x4F0)`.
    A7F3B0,
    /// Object vfunc `+0x1C` (show).
    Vfunc1C,
    /// Object vfunc `+0x20` (hide).
    Vfunc20,
    /// `0x00DDE2A0(lo, hi)`: random int; returns the draw.
    RandInt(i32, i32),
    /// `0x00DDE300(lo, hi)`: random float; returns the draw.
    RandFloat(f32, f32),
    /// `0x00A7C950`.
    A7C950,
    /// `0x00910DA0()` vfunc `+0x2C(self + 0xA20)`: phantom removal.
    PhantomRemove,
    /// `0x00AC6FC0`: stop the gut's effects.
    StopEffects,
    /// `0x00A8C820`: drop attached objects.
    A8C820,
    /// `0x00A944D0`.
    A944D0,
    /// `0x00A9D130`: base cleanup.
    BaseCleanup,
    /// `0x00A9E0D0(+0x4F0)`: detach from the holder.
    Detach,
    /// `0x00A92F90`: Raiden; nonzero = present.
    GetRaiden,
    /// `0x00E26E90` then `0x00E35DE0(raiden + 0x98, slot, 0)`: clear the
    /// motion slot on Raiden.
    ClearRaidenMotionSlot(i32),
    /// `0x00A8CAF0(n, 0, 0, 0)` on the gut.
    EffectEnd(i32),
    /// `0x00A81330`: parent; nonzero = present.
    GetParent,
    /// `0x00A7C8A0`: resolve the parent / created object; nonzero = present.
    Resolve,
    /// `0x00A8CAF0(n, 0, 0, 0)` on the resolved object.
    ResolvedEffectEnd(i32),
    /// `0x00C1B9A0()` vfunc `+0x3C(n)`.
    HudVfunc3C(i32),
    /// `0x00C1B9A0()` vfunc `+0x48()`.
    HudVfunc48,
    /// `0x00A82090("mechanicalDatsu", 0x40520, 0)`: create; nonzero = ok.
    SpawnMechanicalDatsu,
    /// `0x00A7C7F0` then `0x00A7C960(handle)`.
    TakeHandle,
    /// `0x00A7C940(self + 0x968)` then `0x00A7C960(&self)`: link the
    /// created object to the gut.
    LinkSpawned,
    /// Field copy into the created object: `+0x96C` / `+0x974` / `+0x970` /
    /// `+0x978` (in that order) and, when the gut's `+0x8F0` is set,
    /// `+0x8F0` = 1 and `+0x8F4`.
    InitSpawned { ids: [i32; 4], f8f4: Option<i32> },
    /// `0x00A9E290(default motion, 0, blend, 1.0, 0, -1.0, 1.0)`.
    PlayDefaultMotion { blend: f32 },
    /// `0x00A81410(+0x4F0)`; nonzero = ok.
    A81410,
    /// `0x00DD5650(message)`: log line before the delete.
    Log,
    /// `0x009FDDE0`: delete the object.
    Delete,
    /// `0x00A94CE0(0)`.
    A94CE0,
    /// `0x00AE2430`: set-up.
    Setup,
    /// `0x00AE11F0`: ride the cut half.
    RideCutHalf,
    /// Parent vfunc `+0x7C(&pos, &angles)`.
    ParentSetPose { pos: [f32; 4], angles: [f32; 3] },
    /// `0x00A94BC0(slot, rate)`.
    MotionRate { slot: i32, rate: f32 },
    /// `0x00A8C5F0(target, holder + 0x4F0, self + 0x4F0, bone, attach id)`.
    Attach { bone: i32, attach_id: i32 },
    /// `0x00A959F0(0)`: current frame (rounded); returns it.
    CurrentFrame,
    /// `0x009FB990`: cloth on.
    ClothOn,
    /// `0x00A9E290(name, 0, blend, 1.0, 0, -1.0, 1.0)`: play a motion by name.
    PlayMotion { name: &'static str, blend: f32 },
    /// `0x00A9F2B0(name, 0, 0, 1.0, 0, -1.0, 1.0)`: play a motion, no blend.
    PlayMotionCut(&'static str),
    /// `0x00A9F710(name)`: nonzero while that motion plays.
    IsPlaying(&'static str),
    /// `0x00A94C20(name)`: the motion's index, -1 when missing.
    MotionIndex(&'static str),
    /// `0x00A96030(0, rate)`: slot 0's playback rate.
    SetRate(f32),
    /// `0x00E049B0` on the timer object at this address: its time scale.
    TimeScale(u32),
    /// `0x00DE4550("_1_0_clp.bxm", 0)`: the cloth parameters; nonzero = found.
    ClothParams,
    /// `0x00DD3500(0xBE0, ..)` + `0x009FAD80`: create the cloth; nonzero = ok
    /// (stored at `+0x76C`).
    CreateCloth,
    /// `0x00DD5650(DAT_01665048, +0x4B0)`: the cloth-creation failure log.
    ClothLog,
    /// `0x00A04230(params, 0x00A7C800(self, 0.5), self, 0.5)`: cloth set-up.
    ClothSetup,
    /// Cloth `+0xBAC` = 1.
    ClothBac,
    /// `0x004039A0(est, self, 0)` then `0x00A8C930(0x00E00B40(+0x4B0), ..)`:
    /// start EST `est` of the gut's pack at its object.
    StartEst(u32),
}

pub(crate) type Call<'a> = &'a mut dyn FnMut(GutOp) -> f32;

/// Original: 0x00ACDF10 (BehaviorDatsu init, vtable +0x40). Returns false
/// when one of the base inits fails (the fields set before it stay set).
pub fn gut_init(g: &mut GutObj, call: Call) -> bool {
    if call(GutOp::BaseInit) == 0.0 || call(GutOp::BaseInit2) == 0.0 {
        return false;
    }
    g.frames = 0.0;
    g.f90c = -1.0;
    g.armed = 1;
    g.f918 = 30.0;
    g.f914 = 0;
    g.motion_slot = 0;
    g.frozen = 0;
    g.shown = 0;
    call(GutOp::A7C970);
    g.ids[0] = 0;
    g.ids[1] = -1;
    g.f930 = 0;
    g.held = 0;
    if let Some(c) = g.cloth.as_mut() {
        *c = 0;
    }
    g.fx_9b0 = 0;
    g.fx_9a0 = [0.0, 0.0, 0.0, 1.0];
    g.fx_mat = IDENTITY;
    g.fx_a00 = 0;
    if call(GutOp::EffectWorkInit) == 0.0 {
        return false;
    }
    g.shown = 0;
    call(GutOp::A7F3B0);
    call(GutOp::Vfunc20);
    // The 0x40520 test is made twice (1, then 3): 0x40520 ends as kind 3.
    g.kind = 0;
    if g.object_id == MECHANICAL_DATSU_ID {
        g.kind = 1;
    }
    if g.object_id == DATSU_ID_40521 {
        g.kind = 2;
    }
    if g.object_id == MECHANICAL_DATSU_ID {
        g.kind = 3;
    }
    g.attach_id = 0;
    g.f980 = 0;
    let colour = call(GutOp::RandInt(0, 5)) as i32;
    g.f878 = 120.0;
    g.colour = colour & 0xFFFF;
    g.step = 0;
    g.f884 = 0;
    g.f934 = 0;
    let deg = 0.017453292f32;
    let tx = call(GutOp::RandFloat(0.0, 30.0));
    let ty = call(GutOp::RandFloat(0.0, 30.0));
    g.tilt = [tx * deg, ty * deg, 0.0];
    g.f960 = 0;
    g.quat = [0.0, 0.0, 0.0, 1.0];
    g.w8a0 = 0xFFFF;
    g.mat8b0 = IDENTITY;
    g.f98c = 0;
    g.f984 = 0;
    g.f990 = [100.0; 3];
    call(GutOp::A7C950);
    g.fa18 = [20.0; 2];
    g.fa04 = 1;
    g.wa08 = 0xFFFF;
    g.fa0c = -1;
    g.fa10 = -1;
    g.fa24 = 0;
    true
}

/// Original: 0x00ACE260 (BehaviorDatsu cleanup, vtable +0x44).
pub fn gut_cleanup(call: Call) {
    call(GutOp::PhantomRemove);
    call(GutOp::StopEffects);
    call(GutOp::A8C820);
    call(GutOp::A944D0);
    call(GutOp::BaseCleanup);
}

/// Original: 0x00ACE4A0 (release the held gut). Does nothing unless held.
pub fn gut_release(g: &mut GutObj, call: Call) {
    if g.held == 0 {
        return;
    }
    call(GutOp::Detach);
    if call(GutOp::GetRaiden) != 0.0 {
        call(GutOp::ClearRaidenMotionSlot(g.motion_slot));
    }
    g.motion_slot = -1;
    call(GutOp::Vfunc20);
    call(GutOp::EffectEnd(2));
    if call(GutOp::GetParent) != 0.0 {
        call(GutOp::Resolve);
        call(GutOp::ResolvedEffectEnd(2));
    }
    call(GutOp::HudVfunc3C(100));
    call(GutOp::HudVfunc48);
    call(GutOp::StopEffects);
    g.held = 0;
}

/// The tail of the kind 1 / 2 updates: at step 3 disarm and delete (with a
/// log line when `0x00A81410` fails).
pub(crate) fn delete_at_step3(g: &mut GutObj, call: Call) {
    if g.step != DELETE_STEP {
        return;
    }
    g.armed = 0;
    if call(GutOp::A81410) == 0.0 {
        call(GutOp::Log);
    }
    call(GutOp::Delete);
}

/// Original: 0x00AD2EA0 (BehaviorDatsu update, kind 2). Stage 0 creates the
/// mechanical gut carrying this one's ids, then plays the default motion;
/// stages 0 / 1 delete the gut at step 3.
pub fn gut_update_k2(g: &mut GutObj, call: Call) {
    if g.stage == 0 {
        let made = call(GutOp::SpawnMechanicalDatsu);
        call(GutOp::TakeHandle);
        if made != 0.0 && call(GutOp::Resolve) != 0.0 {
            call(GutOp::LinkSpawned);
            let f8f4 = if g.f8f0 != 0 { Some(g.f8f4) } else { None };
            call(GutOp::InitSpawned { ids: [g.ids[0], g.ids[2], g.ids[1], g.ids[3]], f8f4 });
            call(GutOp::ResolvedEffectEnd(0));
        }
        call(GutOp::Vfunc1C);
        call(GutOp::PlayDefaultMotion { blend: 0.2 });
        g.stage += 1;
    } else if g.stage != 1 {
        return;
    }
    delete_at_step3(g, call);
}

/// Original: 0x00AE4390 (BehaviorDatsu update, kind 1).
pub fn gut_update_k1(g: &mut GutObj, call: Call) {
    if g.stage == 0 {
        call(GutOp::Vfunc1C);
        call(GutOp::PlayDefaultMotion { blend: 0.2 });
        g.stage += 1;
    } else if g.stage != 1 {
        return;
    }
    call(GutOp::A94CE0);
    if g.shown == 0 {
        call(GutOp::Vfunc1C);
        g.shown = 1;
        call(GutOp::Setup);
    }
    delete_at_step3(g, call);
}

/// The position and angles `0x00AE4000` hands the parent, from the gut's root
/// bone matrix (`0x00A12210(-1)` + 0x10: rows x, y, z, position). The angle
/// terms mix the rows' lengths exactly as the exe does.
pub fn root_pose(m: &[[f32; 4]; 4]) -> ([f32; 4], [f32; 3]) {
    let len = |r: &[f32; 4]| (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
    let nz = (m[2][2] * m[2][2] + m[2][1] * m[2][1] + m[2][0] * m[2][0]).sqrt();
    let pitch = asin_clamped(-(m[0][2] / nz));
    let a0 = (m[1][2] / nz).atan2(m[2][2] / nz);
    let a2 = (m[0][1] / len(&m[1])).atan2(m[0][0] / len(&m[0]));
    (m[3], [a0, pitch, a2])
}

/// Original: 0x00AE4000 (gut follow). Kinds 0 / 3 ride the cut half while
/// not held; kind 2 always rides it and, when not held, moves its parent to
/// the root bone pose (`root` is only read then); other kinds do nothing.
pub fn gut_follow(g: &GutObj, root: &dyn Fn() -> [[f32; 4]; 4], call: Call) {
    match g.kind {
        0 | 3 => {
            if g.held == 0 {
                call(GutOp::RideCutHalf);
            }
        }
        2 => {
            call(GutOp::RideCutHalf);
            if g.held != 0 || call(GutOp::GetParent) == 0.0 || call(GutOp::Resolve) == 0.0 {
                return;
            }
            let (pos, angles) = root_pose(&root());
            call(GutOp::ParentSetPose { pos, angles });
        }
        _ => {}
    }
}

/// Original: 0x00AE45B0 (gut taken): attach to the holder's bone 0x700,
/// re-arm the rise timer, show, set up, cloth on, held. Kind 0 goes to
/// stage 1.
pub fn gut_take(g: &mut GutObj, call: Call) {
    call(GutOp::MotionRate { slot: g.motion_slot, rate: 1.0 });
    call(GutOp::Attach { bone: TAKE_BONE, attach_id: g.attach_id });
    g.rise_timer = 214.0;
    g.frames = call(GutOp::CurrentFrame) as i32 as f32;
    call(GutOp::Vfunc1C);
    call(GutOp::Setup);
    if let Some(c) = g.cloth.as_mut() {
        *c = 1;
        call(GutOp::ClothOn);
    }
    g.held = 1;
    if g.kind == 0 {
        g.stage = 1;
    }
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

    #[test]
    fn init_kinds_and_values() {
        let ret = |op: &GutOp| match op {
            GutOp::RandInt(..) => 4.0,
            GutOp::RandFloat(..) => 30.0,
            _ => 1.0,
        };
        for (id, kind) in [(0x40520, 3), (0x40521, 2), (0x1234, 0)] {
            let mut g = GutObj { object_id: id, cloth: Some(7), ..Default::default() };
            let log = run(&mut g, |g, c| assert!(gut_init(g, c)), ret);
            assert_eq!(g.kind, kind);
            assert_eq!(g.colour, 4);
            assert_eq!(g.cloth, Some(0));
            assert_eq!(g.armed, 1);
            assert_eq!(g.f878, 120.0);
            assert!((g.tilt[0] - 0.5235988).abs() < 1e-6);
            assert_eq!(g.ids[1], -1);
            assert_eq!(g.f990, [100.0; 3]);
            assert_eq!(log.last(), Some(&GutOp::A7C950));
        }
        let mut g = GutObj::default();
        let log = run(&mut g, |g, c| assert!(!gut_init(g, c)), |op| if *op == GutOp::BaseInit2 { 0.0 } else { 1.0 });
        assert_eq!(log, vec![GutOp::BaseInit, GutOp::BaseInit2]);
    }

    #[test]
    fn release_and_take() {
        let mut g = GutObj { motion_slot: 5, ..Default::default() };
        assert!(run(&mut g, gut_release, |_| 1.0).is_empty());
        let mut g = GutObj { motion_slot: 5, attach_id: 9, cloth: Some(0), ..Default::default() };
        let log = run(&mut g, gut_take, |op| if *op == GutOp::CurrentFrame { 42.0 } else { 1.0 });
        assert_eq!(log[1], GutOp::Attach { bone: 0x700, attach_id: 9 });
        assert_eq!((g.held, g.stage, g.frames, g.rise_timer, g.cloth), (1, 1, 42.0, 214.0, Some(1)));
        let log = run(&mut g, gut_release, |op| if *op == GutOp::GetParent { 0.0 } else { 1.0 });
        assert_eq!(log[2], GutOp::ClearRaidenMotionSlot(5));
        assert!(!log.contains(&GutOp::ResolvedEffectEnd(2)));
        assert_eq!((g.held, g.motion_slot), (0, -1));
    }

    #[test]
    fn kind_updates_delete_at_step3() {
        let mut g = GutObj { kind: 2, f8f0: 1, f8f4: 6, ids: [1, 2, 3, 4], ..Default::default() };
        let log = run(&mut g, gut_update_k2, |_| 1.0);
        assert!(log.contains(&GutOp::InitSpawned { ids: [1, 3, 2, 4], f8f4: Some(6) }));
        assert_eq!(g.stage, 1);
        assert!(!log.contains(&GutOp::Delete));
        g.step = 3;
        g.armed = 1;
        let log = run(&mut g, gut_update_k2, |op| if *op == GutOp::A81410 { 0.0 } else { 1.0 });
        assert_eq!(log, vec![GutOp::A81410, GutOp::Log, GutOp::Delete]);
        assert_eq!(g.armed, 0);

        let mut g = GutObj { kind: 1, ..Default::default() };
        let log = run(&mut g, gut_update_k1, |_| 1.0);
        assert_eq!(log.iter().filter(|o| **o == GutOp::Vfunc1C).count(), 2);
        assert_eq!((g.stage, g.shown), (1, 1));
        let log = run(&mut g, gut_update_k1, |_| 1.0);
        assert_eq!(log, vec![GutOp::A94CE0]);
        g.stage = 2;
        g.step = 3;
        assert!(run(&mut g, gut_update_k1, |_| 1.0).is_empty());
    }

    #[test]
    fn follow_by_kind() {
        let m = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [5.0, 6.0, 7.0, 1.0]];
        let (pos, ang) = root_pose(&m);
        assert_eq!(pos, [5.0, 6.0, 7.0, 1.0]);
        assert!(ang.iter().all(|a| a.abs() < 1e-6));
        let go = |kind, held| {
            let g = GutObj { kind, held, ..Default::default() };
            let mut log = Vec::new();
            gut_follow(&g, &|| m, &mut |op| {
                log.push(op);
                1.0
            });
            log
        };
        assert_eq!(go(0, 0), vec![GutOp::RideCutHalf]);
        assert!(go(3, 1).is_empty());
        assert!(go(1, 0).is_empty());
        assert_eq!(go(2, 1), vec![GutOp::RideCutHalf]);
        assert_eq!(go(2, 0).last(), Some(&GutOp::ParentSetPose { pos, angles: ang }));
    }
}
