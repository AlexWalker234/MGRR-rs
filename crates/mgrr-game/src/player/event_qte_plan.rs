//! Per-frame effect plans of the Zangeki event-QTE execute states
//! (0x00BF9460..0x00BFE5E0, event types 6..0x1E).
//!
//! Each execute state runs the same skeleton: a "target still present" test,
//! an optional first phase (wait for the motion, then slow motion), the live
//! block (camera, cut handler, target list, prompt) or the end block (face
//! Raiden, clear the slow / shake state, hand control back). The engine calls
//! are not performed here: every function returns the ordered [`Effect`]s the
//! original issues so the controller can apply the ones it has ported.

use super::event_qte_exec::{calls_default_tail, target_alive, TargetCheck};

/// One engine action requested by an execute state, in original order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    /// 0x00A92F90 hold released on the target HUD
    HudHoldRelease,
    /// 0x00E26E90 marker cleared
    HudMarkerClear,
    /// 0x00BCF3E0(1, flag, 30, 30): camera setup (flag is the third argument)
    Camera(bool),
    /// 0x00BB5830: follow camera
    FollowCamera,
    /// state +0xCC += 1.0
    StateTimerTick,
    /// Raiden vtable +0x220(2.0)
    RaidenSlot220,
    /// 0x00BE6620(100): cut handler
    CutHandler,
    /// 0x00BF24F0(1.0): Zangeki_drainEnergy
    DrainEnergy,
    /// 0x00BD5F40(35, -40): target list
    TargetList,
    /// 0x00B8BB40(0): blade length reset
    BladeLengthZero,
    /// 0x00B8BBB0(0) variant (type 0x12)
    BladeLengthZeroB8bbb0,
    /// 0x00B83EA0(4.0): blade length 4
    BladeLength4,
    /// 0x005EDC60(5.0): blade length 5
    BladeLength5,
    /// the target proxy's +0x378 flag cleared
    ClearTargetProxyFlag,
    /// 0x00BD7600: target camera
    TargetCamera,
    /// 0x00BBB050 (only while ctx +0x2F4 == 0)
    DefaultTail,
    /// 0x00C5BBB0(flags): prompt
    Prompt(u32),
    /// 0x00BBC0E0(0.3, 180, 1, 0.1) then 0x00BBC2A0: slow motion
    SlowMotion,
    /// Raiden child state id, then 0x00D82BF0
    ChildState(u32),
    /// 0x00E25500(0)
    E25500,
    /// ctx +0x5D4 = 0
    ClearCtx5d4,
    /// state +0x40 += 1
    PhaseAdvance,
    /// the target follows Raiden while the motion runs
    TargetFollowsRaiden,
    /// start of the end block (ctx +0x500 = 0, QTE flag cleared)
    EndBegin,
    /// Raiden vtable +0x88: face this yaw
    FaceYaw(EndYaw),
    /// 0x00B7AA80
    EndB7aa80,
    /// 0x00B85350(0, 1, 1, 0, 0, 0.1): hit stop cleared
    HitStopClear,
    /// 0x008E6D00, 0x008E5C50(6), 0x008E0B70(1): time scale / shake off
    TimeScaleShakeOff,
    /// 0x00D82510(0xB, 100)
    EndD82510,
    /// ctx +0x32C = 1 and the state switch default
    EndHandOver,
    /// 0x00DA8810 with the given mode
    EndDa8810(u32),
    /// 0x00DA0D70
    EndDa0d70,
    /// 0x005CA330(1.0) on the target
    BladeCameraOne,
    /// Blade Mode camera +0x8D0 = 0
    BladeCameraReset,
    /// 0x00B92CC0
    EndB92cc0,
    /// HUD button set from ctx (`true`: +0xFC/+0x100, else +0xF4/+0xF8)
    HudButtons(bool),
    /// 0x00B85350(10, 0.05, 0.05, 0, 0, 0.3) with Raiden +0x341C = 1
    HitStopBurst,
    /// ctx +0x500 = 1
    Ctx500One,
    /// 0x00A8CB60(4) on the target (type 7, after a cut)
    TargetCut4,
    /// ctx +0x2F4 = 1
    SetCtx2f4One,
    /// Raiden placed 1.5 m up along his up vector (type 0xF)
    RaidenLiftedPlace,
    /// Raiden put 0.5 m in front of the target (type 0xF)
    PlaceInFrontOfTarget,
    /// Blade Mode camera +0x10F4 set (type 0xF)
    BladeCameraSet10f4,
    /// 0x00546E40 (type 0x12)
    HudReset546e40,
    /// proxy teleported to Raiden (types 0x19 / 0x1A)
    ProxyTeleportToRaiden,
    /// target placed on Raiden at the end (types 0x19 / 0x1A)
    TargetPlacedOnRaiden,
}

/// Yaw handed to Raiden's vtable +0x88 in the end block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EndYaw {
    /// state +0x1B4
    State1b4,
    /// Raiden's current yaw
    Current,
    /// toward the look direction 0x00A925A0 from Raiden's position
    LookDir,
    /// current yaw + pi, wrapped
    CurrentPlusPi,
}

/// What the controller feeds an execute state each frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct ExecInput {
    /// target exists and state +0x30 != 0
    pub target_present: bool,
    /// target +0x87C != 0
    pub target_gone: bool,
    /// state +0x40
    pub phase: i32,
    /// 0x00A94CE0(0): the motion has ended
    pub motion_ended: bool,
    /// 0x00A92F90() != 0
    pub hud_hold: bool,
    /// 0x00E26E90() != 0
    pub hud_marker: bool,
    /// button 0xB pressed
    pub button_b: bool,
    /// the cut handler returned nonzero
    pub cut_fired: bool,
    /// ctx +0x2F4
    pub ctx_2f4: i32,
    /// the target's kind (+0x4B4) is 0x20170
    pub target_kind_20170: bool,
    /// ctx +0x38C != 0
    pub ctx_38c: bool,
    /// ctx +0x390 != 0
    pub ctx_390: bool,
}

impl ExecInput {
    fn alive(&self) -> bool {
        target_alive(TargetCheck {
            target_valid: true,
            has_target: self.target_present,
            target_gone_flag: self.target_gone as i32,
        })
    }
}

/// First-phase behaviour of the two-phase executes.
#[derive(Clone, Copy, Debug)]
pub struct FirstPhase {
    /// child state id after the slow motion
    pub child: u32,
    /// the slow motion is started by button 0xB instead of the motion end
    pub by_button: bool,
    /// the target follows Raiden while the motion runs
    pub follow_target: bool,
    /// 0x00E25500(0) after the child state
    pub e25500: bool,
}

/// End block extras and yaw of a generic execute.
#[derive(Clone, Copy, Debug)]
pub struct EndSpec {
    pub yaw: EndYaw,
    pub clear_hit_stop: bool,
    /// issued before the common tail
    pub pre: &'static [Effect],
    /// issued after the common tail
    pub post: &'static [Effect],
}

/// Static description of a generic execute state.
#[derive(Clone, Copy, Debug)]
pub struct Profile {
    pub first: Option<FirstPhase>,
    pub camera_flag: bool,
    pub follow_camera: bool,
    /// 0x00BF24F0 runs before the cut handler
    pub drain_before_cut: bool,
    pub target_list: bool,
    pub blade_zero: bool,
    pub target_camera: bool,
    pub default_tail: bool,
    pub prompt: Option<u32>,
    /// blade length 4 when the target kind is 0x20170 (0x00BFAE40)
    pub kind_blade4: bool,
    /// blade length 5 from ctx +0x38C / +0x390 (0x00BFE2D0)
    pub blade5: bool,
    /// second prompt after the first (0x00BFC7B0)
    pub prompt2: Option<u32>,
    pub end: EndSpec,
}

const NONE: &[Effect] = &[];
const DA8810_0: &[Effect] = &[Effect::EndDa8810(0)];
const DA0D70: &[Effect] = &[Effect::EndDa0d70];
const BLADE_CAM: &[Effect] = &[Effect::BladeCameraOne];

const fn first(child: u32) -> Option<FirstPhase> {
    Some(FirstPhase { child, by_button: false, follow_target: false, e25500: false })
}

const fn end(yaw: EndYaw, clear_hit_stop: bool, pre: &'static [Effect], post: &'static [Effect]) -> EndSpec {
    EndSpec { yaw, clear_hit_stop, pre, post }
}

const fn base(end: EndSpec) -> Profile {
    Profile {
        first: None,
        camera_flag: true,
        follow_camera: false,
        drain_before_cut: false,
        target_list: false,
        blade_zero: true,
        target_camera: false,
        default_tail: false,
        prompt: Some(2),
        kind_blade4: false,
        blade5: false,
        prompt2: None,
        end,
    }
}

/// Original: 0x00BF9460 (Zangeki event-QTE execute, type 6)
pub const EXEC_BF9460: Profile = Profile {
    camera_flag: false,
    follow_camera: true,
    target_list: true,
    blade_zero: false,
    default_tail: true,
    prompt: Some(0x2000),
    ..base(end(EndYaw::State1b4, false, NONE, NONE))
};

/// Original: 0x00BFA7C0 (event-QTE execute, type 0xA)
pub const EXEC_BFA7C0: Profile = Profile {
    drain_before_cut: true,
    default_tail: true,
    ..base(end(EndYaw::Current, false, NONE, DA8810_0))
};

/// Original: 0x00BFAAC0 (event-QTE execute, type 0xB)
pub const EXEC_BFAAC0: Profile = Profile {
    first: first(0x36),
    drain_before_cut: true,
    target_camera: true,
    ..base(end(EndYaw::LookDir, true, NONE, NONE))
};

/// Original: 0x00BFAE40 (event-QTE execute, type 0xC)
pub const EXEC_BFAE40: Profile = Profile {
    first: first(0x3D),
    camera_flag: false,
    follow_camera: true,
    target_list: true,
    blade_zero: false,
    target_camera: true,
    kind_blade4: true,
    ..base(end(EndYaw::LookDir, true, NONE, NONE))
};

/// Original: 0x00BFB220 (event-QTE execute, type 0xD)
pub const EXEC_BFB220: Profile = Profile {
    first: first(0x36),
    target_camera: true,
    ..base(end(EndYaw::LookDir, true, NONE, NONE))
};

/// Original: 0x00BFB5A0 (event-QTE execute, type 0xE)
pub const EXEC_BFB5A0: Profile = EXEC_BFB220;

/// Original: 0x00BFBD60 (event-QTE execute, type 0x10)
pub const EXEC_BFBD60: Profile = Profile {
    first: first(0x36),
    target_camera: true,
    ..base(end(EndYaw::LookDir, false, NONE, DA0D70))
};

/// Original: 0x00BFC0C0 (event-QTE execute, type 0x11)
pub const EXEC_BFC0C0: Profile = Profile {
    first: Some(FirstPhase { child: 0x36, by_button: true, follow_target: true, e25500: true }),
    camera_flag: false,
    follow_camera: true,
    target_list: true,
    blade_zero: false,
    target_camera: true,
    ..base(end(EndYaw::LookDir, false, NONE, NONE))
};

/// Original: 0x00BFC7B0 (event-QTE execute, type 0x13)
pub const EXEC_BFC7B0: Profile = Profile {
    camera_flag: false,
    follow_camera: true,
    target_list: true,
    blade_zero: false,
    default_tail: true,
    prompt: Some(2),
    prompt2: Some(0x10),
    ..base(end(EndYaw::Current, false, NONE, NONE))
};

/// Original: 0x00BFCE20 (event-QTE execute, type 0x15)
pub const EXEC_BFCE20: Profile = Profile {
    default_tail: true,
    prompt: None,
    ..base(end(EndYaw::State1b4, false, DA8810_0, NONE))
};

/// Original: 0x00BFD0E0 (event-QTE execute, type 0x17)
pub const EXEC_BFD0E0: Profile = Profile {
    first: Some(FirstPhase { child: 0x36, by_button: false, follow_target: true, e25500: true }),
    target_camera: true,
    ..base(end(EndYaw::LookDir, true, NONE, DA0D70))
};

/// Original: 0x00BFD4B0 (event-QTE execute, type 0x18)
pub const EXEC_BFD4B0: Profile = EXEC_BFD0E0;

/// Original: 0x00BFE2D0 (event-QTE execute, types 0x1B / 0x1C)
pub const EXEC_BFE2D0: Profile = Profile {
    drain_before_cut: true,
    default_tail: true,
    prompt: None,
    blade5: true,
    ..base(end(EndYaw::Current, false, NONE, BLADE_CAM))
};

fn hud_release(i: &ExecInput, out: &mut Vec<Effect>) {
    if i.target_present && i.hud_hold {
        out.push(Effect::HudHoldRelease);
    }
}

fn hud_marker(i: &ExecInput, out: &mut Vec<Effect>) {
    if i.hud_marker {
        out.push(Effect::HudMarkerClear);
    }
}

/// The common end block: begin, yaw, extras, tail.
fn end_block(spec: &EndSpec, out: &mut Vec<Effect>) {
    out.push(Effect::EndBegin);
    out.push(Effect::FaceYaw(spec.yaw));
    out.extend_from_slice(spec.pre);
    out.push(Effect::EndB7aa80);
    if spec.clear_hit_stop {
        out.push(Effect::HitStopClear);
    }
    out.push(Effect::TimeScaleShakeOff);
    out.push(Effect::EndD82510);
    out.push(Effect::EndHandOver);
    out.extend_from_slice(spec.post);
}

fn live_block(p: &Profile, i: &ExecInput, out: &mut Vec<Effect>) {
    hud_marker(i, out);
    out.push(Effect::Camera(p.camera_flag));
    if p.follow_camera {
        out.push(Effect::FollowCamera);
    }
    out.push(Effect::StateTimerTick);
    out.push(Effect::RaidenSlot220);
    if p.drain_before_cut {
        out.push(Effect::DrainEnergy);
        out.push(Effect::CutHandler);
    } else {
        out.push(Effect::CutHandler);
        out.push(Effect::DrainEnergy);
    }
    if p.target_list {
        out.push(Effect::TargetList);
    }
    if p.blade_zero {
        out.push(Effect::BladeLengthZero);
    }
    out.push(Effect::ClearTargetProxyFlag);
    if p.target_camera {
        out.push(Effect::TargetCamera);
    }
    if p.default_tail && calls_default_tail(i.ctx_2f4) {
        out.push(Effect::DefaultTail);
    }
    if p.blade5 {
        if i.ctx_38c {
            out.push(Effect::BladeLength5);
        }
        if i.ctx_390 {
            out.push(Effect::BladeLength5);
        }
    }
    if let Some(f) = p.prompt {
        out.push(Effect::Prompt(f));
    }
    if let Some(f) = p.prompt2 {
        out.push(Effect::Prompt(f));
    }
    if p.kind_blade4 && i.target_kind_20170 {
        out.push(Effect::BladeLength4);
    }
}

/// Runs one frame of a generic execute state and lists its effects.
/// Original: 0x00BF9460, 0x00BFA7C0, 0x00BFAAC0, 0x00BFAE40, 0x00BFB220,
/// 0x00BFB5A0, 0x00BFBD60, 0x00BFC0C0, 0x00BFC7B0, 0x00BFCE20, 0x00BFD0E0,
/// 0x00BFD4B0, 0x00BFE2D0 (the shared skeleton)
pub fn run_generic(p: &Profile, i: &ExecInput) -> Vec<Effect> {
    let mut out = Vec::new();
    if let Some(f) = p.first {
        if i.phase == 0 {
            hud_release(i, &mut out);
            if f.by_button && i.button_b {
                out.push(Effect::SlowMotion);
                out.push(Effect::ChildState(f.child));
                out.push(Effect::E25500);
            }
            if !i.motion_ended {
                if f.follow_target && i.target_present {
                    out.push(Effect::TargetFollowsRaiden);
                }
                return out;
            }
            out.push(Effect::PhaseAdvance);
            if !f.by_button {
                out.push(Effect::SlowMotion);
                out.push(Effect::ChildState(f.child));
                if f.e25500 {
                    out.push(Effect::E25500);
                }
            }
            out.push(Effect::ClearCtx5d4);
        } else if i.phase != 1 {
            return out;
        }
        if i.alive() {
            live_block(p, i, &mut out);
        } else {
            end_block(&p.end, &mut out);
        }
        return out;
    }
    hud_release(i, &mut out);
    if i.alive() {
        live_block(p, i, &mut out);
    } else {
        end_block(&p.end, &mut out);
    }
    out
}

/// Original: 0x00BF9730 (event-QTE execute, type 7)
/// Like type 6 without the follow camera; a cut makes the target
/// `0x00A8CB60(4)`.
pub fn run_bf9730(i: &ExecInput, target_proxy_ok: bool) -> Vec<Effect> {
    let mut out = Vec::new();
    hud_release(i, &mut out);
    if i.alive() {
        hud_marker(i, &mut out);
        out.push(Effect::Camera(true));
        out.push(Effect::StateTimerTick);
        out.push(Effect::RaidenSlot220);
        out.push(Effect::CutHandler);
        if i.cut_fired && target_proxy_ok {
            out.push(Effect::TargetCut4);
        }
        out.push(Effect::DrainEnergy);
        out.push(Effect::BladeLengthZero);
        out.push(Effect::ClearTargetProxyFlag);
        if calls_default_tail(i.ctx_2f4) {
            out.push(Effect::DefaultTail);
        }
        out.push(Effect::Prompt(0x2000));
        return out;
    }
    out.push(Effect::EndBegin);
    out.push(Effect::FaceYaw(EndYaw::State1b4));
    out.push(Effect::EndDa8810(0));
    out.push(Effect::EndB7aa80);
    out.push(Effect::TimeScaleShakeOff);
    out.push(Effect::EndD82510);
    out.push(Effect::EndHandOver);
    out.push(Effect::BladeCameraOne);
    out
}

/// Where Raiden lands at the end of type 7 when the pair frame is set.
/// Original: 0x00BF9730 (end block, em0080Qte2SafeCheck ray)
pub fn bf9730_end_offset(safe_check_hit: bool) -> [f32; 3] {
    [0.4339, 0.0, if safe_check_hit { -1.5 } else { -4.52384 }]
}

/// Original: 0x00BFB920 (event-QTE execute, type 0xF, one frame)
pub fn run_bfb920(i: &ExecInput) -> Vec<Effect> {
    let mut out = Vec::new();
    hud_release(i, &mut out);
    if i.alive() {
        hud_marker(i, &mut out);
        out.push(Effect::Camera(true));
        out.push(Effect::StateTimerTick);
        out.push(Effect::RaidenSlot220);
        out.push(Effect::CutHandler);
        if i.cut_fired {
            out.push(Effect::SetCtx2f4One);
            out.push(Effect::RaidenLiftedPlace);
        }
        out.push(Effect::DrainEnergy);
        out.push(Effect::BladeLengthZero);
        out.push(Effect::ClearTargetProxyFlag);
        if calls_default_tail(if i.cut_fired { 1 } else { i.ctx_2f4 }) {
            out.push(Effect::DefaultTail);
        }
        out.push(Effect::Prompt(2));
        return out;
    }
    out.push(Effect::EndBegin);
    out.push(if i.target_present {
        Effect::PlaceInFrontOfTarget
    } else {
        Effect::FaceYaw(EndYaw::State1b4)
    });
    out.push(Effect::EndB7aa80);
    out.push(Effect::HitStopClear);
    out.push(Effect::TimeScaleShakeOff);
    out.push(Effect::EndD82510);
    out.push(Effect::EndHandOver);
    out.push(Effect::EndDa8810(1));
    out.push(Effect::EndB92cc0);
    out.push(Effect::BladeCameraSet10f4);
    out
}

/// Original: 0x00BFC480 (event-QTE execute, type 0x12, one frame)
/// `held_alt`: object 0x20020 holds button 0xB; `target_frame` is the
/// target's motion frame (0x00A959F0); `target_action_5` its action == 5.
pub fn run_bfc480(i: &ExecInput, held_alt: bool, target_frame: i32, target_action_5: bool) -> Vec<Effect> {
    let mut out = vec![Effect::HudButtons(held_alt)];
    let runs = i.target_present && target_frame < 28 && !i.target_gone && !target_action_5 && !held_alt;
    if runs {
        out.push(Effect::HudReset546e40);
        out.push(Effect::Camera(false));
        out.push(Effect::FollowCamera);
        out.push(Effect::StateTimerTick);
        out.push(Effect::RaidenSlot220);
        out.push(Effect::DrainEnergy);
        out.push(Effect::CutHandler);
        out.push(Effect::TargetList);
        out.push(Effect::BladeLengthZeroB8bbb0);
        out.push(Effect::TargetCamera);
        out.push(Effect::Prompt(0x10));
        return out;
    }
    end_block(&end(EndYaw::CurrentPlusPi, false, NONE, DA0D70), &mut out);
    out
}

/// Original: 0x00BFCA80 (event-QTE execute, type 0x14, one frame)
/// `ctx_334` is ctx +0x334, `once_1e0` is state +0x1E0 != 0, `target_idle`
/// is 0x00B83E50's result.
pub fn run_bfca80(i: &ExecInput, ctx_334: bool, once_1e0: bool, target_idle: bool) -> Vec<Effect> {
    let mut out = Vec::new();
    if ctx_334 {
        out.push(Effect::Ctx500One);
        if once_1e0 {
            out.push(Effect::HitStopBurst);
        }
    }
    let ended = i.target_gone || (ctx_334 && target_idle);
    if ended {
        out.push(Effect::HudButtons(ctx_334));
        if ctx_334 {
            out.push(Effect::EndDa8810(1));
        }
    }
    if i.target_present && !ended {
        hud_marker(i, &mut out);
        out.push(Effect::Camera(true));
        out.push(Effect::StateTimerTick);
        out.push(Effect::RaidenSlot220);
        out.push(Effect::CutHandler);
        out.push(Effect::DrainEnergy);
        out.push(Effect::BladeLengthZero);
        out.push(Effect::ClearTargetProxyFlag);
        if calls_default_tail(i.ctx_2f4) {
            out.push(Effect::DefaultTail);
        }
        out.push(Effect::Prompt(0x10));
        return out;
    }
    out.push(Effect::EndBegin);
    out.push(Effect::FaceYaw(EndYaw::Current));
    out.push(Effect::EndB7aa80);
    out.push(Effect::EndD82510);
    out.push(Effect::EndHandOver);
    out
}

/// Original: 0x00BFD870 (type 0x19) and 0x00BFDF60 (type 0x1A), one frame.
/// `is_1a` selects the blade length 5 and the proxy teleport at the end.
pub fn run_bfd870_bfdf60(i: &ExecInput, is_1a: bool) -> Vec<Effect> {
    let mut out = Vec::new();
    hud_release(i, &mut out);
    out.push(Effect::ProxyTeleportToRaiden);
    if i.alive() {
        hud_marker(i, &mut out);
        out.push(Effect::Camera(true));
        out.push(Effect::StateTimerTick);
        out.push(Effect::RaidenSlot220);
        out.push(Effect::CutHandler);
        out.push(Effect::DrainEnergy);
        out.push(Effect::BladeLengthZero);
        out.push(Effect::ClearTargetProxyFlag);
        if calls_default_tail(i.ctx_2f4) {
            out.push(Effect::DefaultTail);
        }
        if is_1a {
            if i.ctx_38c {
                out.push(Effect::BladeLength5);
            }
            if i.ctx_390 {
                out.push(Effect::BladeLength5);
            }
        }
        out.push(Effect::Prompt(0));
        return out;
    }
    out.push(Effect::EndBegin);
    if i.target_present {
        out.push(Effect::TargetPlacedOnRaiden);
        if is_1a {
            out.push(Effect::ProxyTeleportToRaiden);
        }
    }
    out.push(Effect::EndB7aa80);
    out.push(Effect::HitStopClear);
    out.push(Effect::TimeScaleShakeOff);
    out.push(Effect::EndD82510);
    out.push(Effect::EndHandOver);
    out.push(Effect::EndDa8810(1));
    out.push(Effect::BladeCameraReset);
    out.push(Effect::EndDa0d70);
    out
}

/// Original: 0x00BFE5E0 (event-QTE execute, type 0x1E, one frame)
/// `ends_005ad6c0` / `alt_005ad690` are the results of 0x005AD6C0 / 0x005AD690.
pub fn run_bfe5e0(i: &ExecInput, ends_005ad6c0: bool, alt_005ad690: bool) -> Vec<Effect> {
    let mut out = Vec::new();
    hud_release(i, &mut out);
    let mut ended = false;
    if !i.target_present || i.target_gone || ends_005ad6c0 {
        out.push(Effect::HudButtons(true));
        out.push(Effect::EndDa8810(1));
        ended = true;
    }
    if alt_005ad690 {
        out.push(Effect::HudButtons(false));
    } else if !ended {
        hud_marker(i, &mut out);
        out.push(Effect::Camera(false));
        out.push(Effect::FollowCamera);
        out.push(Effect::StateTimerTick);
        out.push(Effect::RaidenSlot220);
        out.push(Effect::DrainEnergy);
        out.push(Effect::CutHandler);
        out.push(Effect::TargetList);
        out.push(Effect::ClearTargetProxyFlag);
        if calls_default_tail(i.ctx_2f4) {
            out.push(Effect::DefaultTail);
        }
        out.push(Effect::Prompt(0x10));
        return out;
    }
    out.push(Effect::EndBegin);
    out.push(Effect::FaceYaw(EndYaw::Current));
    out.push(Effect::EndB7aa80);
    out.push(Effect::TimeScaleShakeOff);
    out.push(Effect::EndD82510);
    out.push(Effect::EndHandOver);
    out.push(Effect::EndB92cc0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live() -> ExecInput {
        ExecInput { target_present: true, ..Default::default() }
    }

    #[test]
    fn type6_live_and_end() {
        let e = run_generic(&EXEC_BF9460, &live());
        assert_eq!(e[0], Effect::Camera(false));
        assert!(e.contains(&Effect::FollowCamera) && e.contains(&Effect::TargetList));
        assert_eq!(*e.last().unwrap(), Effect::Prompt(0x2000));
        let g = run_generic(&EXEC_BF9460, &ExecInput { target_gone: true, target_present: true, ..Default::default() });
        assert_eq!(g[0], Effect::EndBegin);
        assert_eq!(g[1], Effect::FaceYaw(EndYaw::State1b4));
    }

    #[test]
    fn default_tail_only_without_2f4() {
        let mut i = live();
        assert!(run_generic(&EXEC_BFA7C0, &i).contains(&Effect::DefaultTail));
        i.ctx_2f4 = 1;
        assert!(!run_generic(&EXEC_BFA7C0, &i).contains(&Effect::DefaultTail));
    }

    #[test]
    fn drain_order() {
        let pos = |v: &[Effect], e: Effect| v.iter().position(|x| *x == e).unwrap();
        let a = run_generic(&EXEC_BFA7C0, &live());
        assert!(pos(&a, Effect::DrainEnergy) < pos(&a, Effect::CutHandler));
        let b = run_generic(&EXEC_BF9460, &live());
        assert!(pos(&b, Effect::CutHandler) < pos(&b, Effect::DrainEnergy));
    }

    #[test]
    fn two_phase_waits_for_motion() {
        assert!(run_generic(&EXEC_BFAAC0, &live()).is_empty());
        let e = run_generic(&EXEC_BFAAC0, &ExecInput { motion_ended: true, ..live() });
        assert_eq!(
            &e[..4],
            &[Effect::PhaseAdvance, Effect::SlowMotion, Effect::ChildState(0x36), Effect::ClearCtx5d4]
        );
        assert_eq!(*e.last().unwrap(), Effect::Prompt(2));
        assert_eq!(run_generic(&EXEC_BFAAC0, &ExecInput { phase: 1, ..live() })[0], Effect::Camera(true));
        assert!(run_generic(&EXEC_BFAAC0, &ExecInput { phase: 2, ..live() }).is_empty());
    }

    #[test]
    fn type_c_blade4_only_for_kind() {
        let i = ExecInput { phase: 1, target_kind_20170: true, ..live() };
        assert_eq!(*run_generic(&EXEC_BFAE40, &i).last().unwrap(), Effect::BladeLength4);
        let i = ExecInput { phase: 1, ..live() };
        assert_eq!(*run_generic(&EXEC_BFAE40, &i).last().unwrap(), Effect::Prompt(2));
    }

    #[test]
    fn button_start_type_11() {
        let e = run_generic(&EXEC_BFC0C0, &ExecInput { button_b: true, ..live() });
        assert_eq!(
            e,
            vec![Effect::SlowMotion, Effect::ChildState(0x36), Effect::E25500, Effect::TargetFollowsRaiden]
        );
    }

    #[test]
    fn type_7_offset_and_cut() {
        assert_eq!(bf9730_end_offset(true)[2], -1.5);
        let e = run_bf9730(&ExecInput { cut_fired: true, ..live() }, true);
        assert!(e.contains(&Effect::TargetCut4));
    }

    #[test]
    fn type_14_ends_on_idle() {
        let e = run_bfca80(&live(), true, true, true);
        assert_eq!(e[0], Effect::Ctx500One);
        assert!(e.contains(&Effect::HitStopBurst) && e.contains(&Effect::HudButtons(true)));
        assert!(e.contains(&Effect::EndBegin));
    }

    #[test]
    fn type_12_gates() {
        let e = run_bfc480(&live(), false, 10, false);
        assert_eq!(*e.last().unwrap(), Effect::Prompt(0x10));
        let e = run_bfc480(&live(), false, 40, false);
        assert!(e.contains(&Effect::FaceYaw(EndYaw::CurrentPlusPi)));
    }

    #[test]
    fn type_1e_ends() {
        let e = run_bfe5e0(&live(), true, false);
        assert_eq!(e[0], Effect::HudButtons(true));
        assert_eq!(*e.last().unwrap(), Effect::EndB92cc0);
    }
}
