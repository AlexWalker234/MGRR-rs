//! Decision parts of the Em0010 helper/action block `0x00B303B0..0x00B32BB0`.
//!
//! Engine calls (motion starts, effect spawns, vtable calls, traces) are not
//! made here: each function takes the values the original reads and returns
//! what it decides. Field names are object offsets.

/// A motion start (`0x00AA4080(id, 0, blend, 1.0, flags, f5, 1.0)`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionReq {
    pub id: i32,
    pub blend: f32,
    pub flags: u32,
    /// Sixth argument (`-1.0` or `0.0` depending on the caller).
    pub f5: f32,
}

const BLEND_FLAG: u32 = 0x0800_0000;

fn mreq(id: i32, blend: f32, flags: u32, f5: f32) -> MotionReq {
    MotionReq { id, blend, flags, f5 }
}

// ---------------------------------------------------------------- 0x00B303B0

#[derive(Clone, Copy, Debug, Default)]
pub struct B303b0In {
    /// `+0x61C` (`param_1[0x187]`).
    pub step: i32,
    /// `0x00A94CE0(0)` motion finished.
    pub motion_done: bool,
    /// Step 3: `0x0090B490(..) == 0` (path clear).
    pub trace_clear: bool,
    /// `0x00A8C760(0xC)`.
    pub a8c760_0c: bool,
    /// Step 3 inputs: `[0x14..0x16]`, the targets `[0x5B4]`/`[0x5B6]` and the
    /// engine-computed probe point.
    pub vel: [f32; 3],
    pub tgt_x: f32,
    pub tgt_z: f32,
    pub probe_x: f32,
    pub probe_z: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct B303b0Out {
    pub step: i32,
    pub motion: Option<MotionReq>,
    /// New `[0x14..0x16]` when step 3 ran.
    pub vel: Option<[f32; 3]>,
    /// vtable `+0x34C()` call.
    pub call_34c: bool,
    /// vtable `+0x318()` call.
    pub call_318: bool,
}

/// Original: 0x00B303B0 (Em0010 two-part motion with drift step)
pub fn b303b0(i: &B303b0In) -> B303b0Out {
    let mut o = B303b0Out { step: i.step, ..Default::default() };
    let mut s = i.step;
    if s == 0 {
        o.motion = Some(mreq(0x4FE, 1.0 / 6.0, BLEND_FLAG, -1.0));
        s = 1;
    }
    if s == 1 {
        if i.motion_done {
            s += 1;
        }
    } else {
        if s == 2 {
            o.motion = Some(mreq(0x4FF, 0.0, 0, -1.0));
            s = 3;
        }
        if s == 3 {
            let mut v = i.vel;
            v[1] += 0.1;
            if i.trace_clear {
                s += 1;
            }
            v[0] += (i.tgt_x - i.probe_x) * 0.1;
            v[2] += 0.1 * (i.tgt_z - i.probe_z);
            o.vel = Some(v);
        } else {
            if s == 4 {
                o.motion = Some(mreq(0x500, 1.0 / 12.0, BLEND_FLAG, -1.0));
                s = 5;
            }
            if s == 5 && i.motion_done {
                o.call_34c = true;
            }
        }
    }
    o.step = s;
    o.call_318 = i.a8c760_0c;
    o
}

// ---------------------------------------------------------------- 0x00B30650

#[derive(Clone, Copy, Debug, Default)]
pub struct B30650In {
    pub step: i32,
    /// `+0xA84` (`[0x2A1]`) target present.
    pub has_target: bool,
    pub motion_done: bool,
    /// `[0x639]`, multiplied by 60.
    pub w639: f32,
    /// `*(byte*)(+0x4A8) & 0x40`.
    pub flag_4a8_40: bool,
    pub a8c760_0a: bool,
    pub a8c760_00: bool,
    /// `[0x250]`.
    pub w250: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct B30650Out {
    pub step: i32,
    pub motion: Option<MotionReq>,
    /// Step 0 init ran.
    pub init: bool,
    pub call_308_init: bool,
    /// New `[0x422]`.
    pub w422: Option<f32>,
    pub call_34c: bool,
    /// `0x00AC80A0` update ran (steps 0/1).
    pub anim_update: bool,
    /// Follow block (`a8c760(10)` with a target).
    pub follow: bool,
    /// New `[0x250]`.
    pub w250: i32,
    /// `0x00B7AB80(15.0)` (first time only).
    pub call_b7ab80: bool,
    pub face_target: bool,
}

/// `init` also covers `vt+0x220(15.0)`, `0x00C27260([0x639])`,
/// `0x00A8D280()` and the offset `(-1.5, 0, 0.8)` transformed by the `+0x10`
/// matrix into `+0x1720`. The update is `0x00AC80A0(0, 1)`. `follow` lerps
/// toward target `+0x40` plus `+0x1720` via `0x00FDC1F0(0.01, dt * 0.1)` into
/// `0x00A980D0`. `face_target` is `0x00A8E880(target + 0x40)` then
/// `vt+0x308(0.1, ..)`; `call_b7ab80` is `0x00B7AB80(15.0, 0.1)`.
/// Original: 0x00B30650 (Em0010 timed pose with target follow)
pub fn b30650(i: &B30650In) -> B30650Out {
    let mut o = B30650Out { step: i.step, w250: i.w250, ..Default::default() };
    let mut run_mid = true;
    if i.step == 0 {
        o.motion = Some(mreq(0x1F1, 0.1, BLEND_FLAG, -1.0));
        o.step = 1;
        o.init = true;
        o.call_308_init = i.has_target;
        o.w250 = 0;
    } else if i.step != 1 {
        run_mid = false;
    }
    if run_mid {
        if i.motion_done {
            let mut t = i.w639 * 60.0;
            if i.flag_4a8_40 {
                t += 120.0;
            }
            o.w422 = Some(t);
            o.call_34c = true;
        }
        o.anim_update = true;
    }
    o.follow = i.a8c760_0a && i.has_target;
    if i.a8c760_00 && i.has_target {
        if o.w250 == 0 {
            o.w250 = 1;
            o.call_b7ab80 = true;
        }
        o.face_target = true;
    }
    o
}

// ---------------------------------------------------------------- 0x00B33010

#[derive(Clone, Copy, Debug, Default)]
pub struct B33010In {
    pub step: i32,
    /// `+0xA84` target present.
    pub has_target: bool,
    pub motion_done: bool,
    /// `[0x639]` delay in seconds.
    pub w639: f32,
    /// `*(byte*)(+0x4A8) & 0x40`.
    pub flag_4a8_40: bool,
    pub a8c760_00: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct B33010Out {
    pub step: i32,
    /// Step 0 start of motion `0x47F`.
    pub motion: Option<MotionReq>,
    /// Step 0 init: `0x00A8D280()`, vt+0x308 (with a target),
    /// `0x00C27260([0x639])`, `0x00A8D280()` again.
    pub init: bool,
    pub call_308_init: bool,
    /// New `[0x422]` (set together with the vt+0x34C finish).
    pub w422: Option<i32>,
    pub call_34c: bool,
    /// `0x00AC80A0(1, 1)` ran.
    pub anim_update: bool,
    /// vt+0x308(0.1, ..) after the step switch (`0x00A8C760(0)` with a target).
    pub turn: bool,
}

/// `+0xDB4` byte bit 2 is set on every tick before the step switch.
/// Original: 0x00B33010 (Em0010 short pose, motion `0x47F`)
pub fn b33010(i: &B33010In) -> B33010Out {
    let mut o = B33010Out { step: i.step, ..Default::default() };
    let mut run_mid = true;
    if i.step == 0 {
        o.motion = Some(mreq(0x47F, 0.1, BLEND_FLAG, -1.0));
        o.step = 1;
        o.init = true;
        o.call_308_init = i.has_target;
    } else if i.step != 1 {
        run_mid = false;
    }
    if run_mid {
        if i.motion_done {
            o.call_34c = true;
            o.w422 = Some(super::b3_helpers::attack_timer_b33010(
                i.w639,
                if i.flag_4a8_40 { 0x40 } else { 0 },
            ));
        }
        o.anim_update = true;
    }
    o.turn = i.a8c760_00 && i.has_target;
    o
}

// ---------------------------------------------------------------- 0x00B309C0

/// Result of 0x00B309C0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum B309c0 {
    /// Returns 0.
    Ignore,
    /// Returns 1 without taking a slot.
    Handled,
    /// Takes slot `id` on both objects (`vt+0x150(id, ..)`), returns 1.
    Take(i32),
}

/// Original: 0x00B309C0 (Em0010 pair-slot request, front/back choice)
///
/// `angle_diff` is the wrapped angle difference; both slot checks are the
/// vtable `+0x14C(id, ..)` results (true = free).
pub fn b309c0(
    param3: i32,
    kind: i32,
    angle_diff: f32,
    player_free: impl Fn(i32) -> bool,
    self_free: impl Fn(i32) -> bool,
) -> B309c0 {
    if param3 == 0 || kind != 0x9E {
        return B309c0::Ignore;
    }
    // x87 FCOMP + JP jumps when angle^2 > (pi/2)^2 (the 0x29 branch).
    let id = if angle_diff * angle_diff > 2.4674013 { 0x29 } else { 0x28 };
    if !player_free(id) || !self_free(id) {
        return B309c0::Handled;
    }
    B309c0::Take(id)
}

// ---------------------------------------------------------------- 0x00B30AB0

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    First,
    A,
    B,
}

/// Original: 0x00B30AB0 (Em0010 attach slots)
///
/// Returns the `0x00E03080(who, slot)` calls in order.
pub fn b30ab0(has_a: bool, has_b: bool, a_type_24: i32) -> Vec<(Who, i32)> {
    let mut v = vec![(Who::First, 0)];
    if has_a {
        if has_b {
            v.push((Who::A, 2));
            v.push((Who::B, 3));
        } else if a_type_24 == 0x30070 {
            v.push((Who::A, 4));
        } else if a_type_24 == 0x30080 {
            v.push((Who::A, 5));
        } else {
            v.push((Who::A, 1));
        }
    }
    v
}

// ---------------------------------------------------------------- 0x00B30CE0

/// Original: 0x00B30CE0 (Em0010 alive and idle predicate)
pub fn b30ce0(w870: i32, w4e4: i32, w1744: i32) -> bool {
    w870 > 0 && w4e4 == 0 && w1744 != 1
}

// ---------------------------------------------------------------- 0x00B30DE0

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct B30de0Out {
    pub call_ac8a80: bool,
    /// `+0x654 = 0`.
    pub w654: i32,
    /// `+0x12DC = 600.0`.
    pub w12dc: f32,
}

/// Original: 0x00B30DE0 (Em0010 reset timers, notify linked player)
pub fn b30de0(has_target: bool, player_present: bool, rtti_ok: bool) -> B30de0Out {
    B30de0Out {
        call_ac8a80: has_target && player_present && rtti_ok,
        w654: 0,
        w12dc: 600.0,
    }
}

// ---------------------------------------------------------------- 0x00B30EB0

#[derive(Clone, Copy, Debug, Default)]
pub struct B30eb0In {
    pub step: i32,
    pub linked: bool,
    pub motion_done: bool,
    /// Step 3: `0x00A8CAC0() == 4`.
    pub a8cac0_is_4: bool,
    pub a8c760_0a: bool,
    /// `0x00DDE2D0(0, 0x14)` random.
    pub rand: i16,
    pub a8c760_1c: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct B30eb0Out {
    pub step: i32,
    pub motion: Option<MotionReq>,
    /// `[0x376] |= 0x1000000` and call `0x00B2B450`.
    pub set_376: bool,
    /// New `[0x3EF]`.
    pub w3ef: Option<f32>,
    pub call_34c: bool,
    /// `0x00B2B350(linked)` runs (`a8c760(0x1C) == 0`).
    pub call_b2b350: bool,
}

/// Original: 0x00B30EB0 (Em0010 looping idle with linked object)
pub fn b30eb0(i: &B30eb0In) -> B30eb0Out {
    let mut o = B30eb0Out { step: i.step, ..Default::default() };
    let mut s = i.step;
    if s == 0 {
        o.motion = Some(mreq(0x2FF, 2.0 / 15.0, BLEND_FLAG, 0.0));
        s = 1;
    }
    if s == 1 {
        if i.motion_done {
            s = 2;
        }
    } else {
        if s == 2 {
            o.motion = Some(mreq(0x300, 0.0, 0, 0.0));
            s = 3;
        }
        if s == 3 {
            if i.linked && i.a8cac0_is_4 {
                s = 4;
            }
        } else {
            if s == 4 {
                o.motion = Some(mreq(0x301, 2.0 / 15.0, BLEND_FLAG, 0.0));
                s = 5;
            }
            if s == 5 {
                if i.a8c760_0a {
                    o.set_376 = true;
                    o.w3ef = Some(i.rand as f32 * 60.0 + 900.0);
                }
                if i.motion_done {
                    o.call_34c = true;
                }
            } else {
                if s == 6 {
                    o.motion = Some(mreq(0x302, 2.0 / 15.0, BLEND_FLAG, 0.0));
                    s = 7;
                }
                if s == 7 && i.motion_done {
                    s = 2;
                }
            }
        }
    }
    o.step = s;
    o.call_b2b350 = !i.a8c760_1c;
    o
}

// ---------------------------------------------------------------- 0x00B31530

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct B31530Dispatch {
    pub set_61c_one: bool,
    pub call_9f8ae0: bool,
    pub call_b2b970: bool,
    pub call_b2b9e0: bool,
}

/// Original: 0x00B31530 (Em0010 per-frame: mode dispatch)
pub fn b31530_dispatch(w618: i32, w61c: i32, has_player: bool) -> B31530Dispatch {
    let mut d = B31530Dispatch::default();
    match w618 {
        0 => {
            if w61c == 0 {
                d.set_61c_one = true;
                d.call_9f8ae0 = has_player;
            }
        }
        1 => d.call_b2b970 = true,
        2 => d.call_b2b9e0 = true,
        _ => {}
    }
    d
}

/// Fade timer of 0x00B31530.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct B31530Fade {
    /// `+0xA64`
    pub active: bool,
    /// `+0xA60` remaining delay.
    pub delay: f32,
    /// `+0xA68` fading started.
    pub fading: bool,
    /// `+0xA6C` alpha.
    pub alpha: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct B31530FadeOut {
    pub write_alpha: Option<f32>,
    /// `0x009FDDE0` (destroy) is called.
    pub destroy: bool,
}

/// Original: 0x00B31530 (Em0010 per-frame: fade-out timer)
pub fn b31530_fade(f: &mut B31530Fade, dt: f32) -> B31530FadeOut {
    let mut o = B31530FadeOut::default();
    if !f.active {
        return o;
    }
    f.delay -= dt;
    if !f.fading && f.delay < 0.0 {
        f.fading = true;
        f.alpha = 1.0;
    }
    if f.fading {
        o.write_alpha = Some(f.alpha);
        f.alpha -= 0.033333335;
        if f.alpha <= 0.0 {
            o.destroy = true;
        }
    }
    o
}

// ---------------------------------------------------------------- 0x00B316D0

/// Original: 0x00B316D0 (Em0010 end-of-action: notify player)
pub fn b316d0_notify(has_target: bool, owner_present: bool, rtti_ok: bool, w377: u32) -> bool {
    has_target && owner_present && rtti_ok && w377 & 0x2000 != 0
}

// ---------------------------------------------------------------- 0x00B320B0

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct B320b0Out {
    pub dd4: u32,
    pub dd8: u32,
    pub call_a8cab0: bool,
}

/// Original: 0x00B320B0 (Em0010 flag update)
pub fn b320b0(dd4: u32, dd8: u32, ddc: u32, a85630: i32) -> B320b0Out {
    let dd4 = (dd4 & !0x20) | 0x40;
    let dd8 = dd8 & !0x1_0000;
    let call = ddc & 0x3000 == 0 && dd8 & 0x2000_0000 == 0 && a85630 != 5;
    B320b0Out { dd4, dd8, call_a8cab0: call }
}

// ---------------------------------------------------------------- 0x00B32100

#[derive(Clone, Copy, Debug, Default)]
pub struct B32100In {
    pub dd8: u32,
    pub w618: i32,
    pub d44: u32,
    pub has_target: bool,
    /// `DAT_01D6426C`, `DAT_01D64270`.
    pub g6c: bool,
    pub g70: bool,
    pub c57d0: bool,
    pub c4730: bool,
    pub c4750: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct B32100Out {
    pub call_a884f0: bool,
    pub g6c: bool,
    pub g70: bool,
}

/// Original: 0x00B32100 (Em0010 first-time hint trigger)
pub fn b32100(i: &B32100In) -> B32100Out {
    let mut o = B32100Out { g6c: i.g6c, g70: i.g70, ..Default::default() };
    if i.dd8 & 0x8_0000 == 0 || i.w618 == 0xB0008 || i.w618 == 0xA0020 {
        return o;
    }
    if i.d44 & 0x80_0000 == 0 || !i.has_target {
        return o;
    }
    if !i.g6c && !i.g70 {
        if !i.c57d0 {
            return o;
        }
        if i.c4730 {
            o.g6c = true;
            o.call_a884f0 = true;
            return o;
        }
        if !i.c4750 {
            return o;
        }
        o.g70 = true;
    }
    o.call_a884f0 = true;
    o
}

// ---------------------------------------------------------------- 0x00B322B0

#[derive(Clone, Copy, Debug, Default)]
pub struct B322b0In {
    pub a999c0: bool,
    pub w4a0: i32,
    pub aa4980: bool,
    pub aa3eb0: bool,
    pub w4b0: i32,
    pub w7b0_active: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct B322b0Out {
    pub ret: bool,
    pub clear_8c0: bool,
    pub swap_30031: bool,
    pub swap_3004f: bool,
    pub clear_masks: bool,
    pub finish: bool,
}

/// Original: 0x00B322B0 (Em0010 action-end check)
pub fn b322b0(i: &B322b0In) -> B322b0Out {
    let mut o = B322b0Out::default();
    if !i.a999c0 {
        return o;
    }
    if i.w4a0 == 100 {
        o.ret = true;
        o.finish = true;
        return o;
    }
    if !i.aa4980 {
        return o;
    }
    o.clear_8c0 = true;
    if !i.aa3eb0 {
        return o;
    }
    o.swap_30031 = i.w4b0 == 0x30031;
    o.swap_3004f = i.w4b0 == 0x30040 || i.w4b0 == 0x30042;
    o.clear_masks = i.w7b0_active;
    o.ret = true;
    o.finish = true;
    o
}

// ---------------------------------------------------------------- 0x00B323F0

/// Original: 0x00B323F0 (Em0010 post-update gate)
pub fn b323f0(w4a0: i32) -> bool {
    w4a0 != 100
}

// ---------------------------------------------------------------- 0x00B32420

#[derive(Clone, Copy, Debug, Default)]
pub struct B32420In {
    pub w128: i32,
    pub w231: i32,
    pub step: i32,
    pub motion_done: bool,
    pub w230: i32,
    pub w232: i32,
    pub no_target: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct B32420Out {
    pub step: i32,
    pub w230: i32,
    pub w232: i32,
    pub start_table: Option<i32>,
    pub call_64: bool,
    pub call_25c: bool,
}

/// Original: 0x00B32420 (Em0010 queued-motion player)
pub fn b32420(i: &B32420In) -> B32420Out {
    let mut o = B32420Out { step: i.step, w230: i.w230, w232: i.w232, ..Default::default() };
    if i.w128 == 100 {
        return o;
    }
    if i.w231 != 0 {
        let mut check_done = false;
        match i.step {
            0 => {
                o.step = 1;
                check_done = true;
            }
            1 => check_done = true,
            2 => {
                if i.w230 != 0 {
                    o.start_table = Some(i.w230);
                    o.step = 0;
                }
                o.w230 = 0;
            }
            _ => {}
        }
        if check_done && i.motion_done {
            o.step += 1;
        }
        o.call_64 = true;
    }
    if i.w232 == 0 && i.no_target {
        o.call_25c = true;
        o.w232 = 1;
    }
    o
}

// ---------------------------------------------------------------- 0x00B327D0

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StepAct {
    pub step: i32,
    pub motion: Option<MotionReq>,
    pub call_b2d210: bool,
    pub update: bool,
}

fn kind_index(w618: i32, base: i32) -> usize {
    match w618 - base {
        0 => 1,
        1 => 2,
        2 => 3,
        _ => 0,
    }
}

/// Original: 0x00B327D0 (Em0010 draw/hold/holster action)
pub fn b327d0(w618: i32, step: i32, motion_done: bool) -> StepAct {
    const S0: [i32; 4] = [0x3BF, 0x3C3, 0x3C7, 0x3CB];
    const S2: [i32; 4] = [0x3C0, 0x3C4, 0x3C8, 0x3CC];
    const S4: [i32; 4] = [0x3C1, 0x3C5, 0x3C9, 0x3CD];
    let k = kind_index(w618, 0x1000_0007);
    let mut a = StepAct { step, ..Default::default() };
    match step {
        0 | 1 => {
            let mut s = step;
            if s == 0 {
                a.motion = Some(mreq(S0[k], 1.0 / 6.0, BLEND_FLAG, -1.0));
                a.call_b2d210 = true;
                s = 1;
            }
            a.update = true;
            if motion_done {
                s += 1;
            }
            a.step = s;
        }
        2 => {
            a.motion = Some(mreq(S2[k], 0.0, 0, -1.0));
            a.step = 3;
            a.update = true;
        }
        3 | 5 => a.update = true,
        4 => {
            a.motion = Some(mreq(S4[k], 0.0, 0, -1.0));
            a.step = 5;
            a.update = true;
        }
        _ => {}
    }
    a
}

// ---------------------------------------------------------------- 0x00B32950

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderMotion {
    pub id: i32,
    /// Fourth argument of `0x00A9F600` (1, 0 or -1).
    pub dir: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct B32950Out {
    pub act: StepAct,
    pub slider: Option<[SliderMotion; 3]>,
    pub call_a947e0: bool,
}

/// Original: 0x00B32950 (Em0010 aim/kamae action)
pub fn b32950(w618: i32, step: i32, motion_done: bool) -> B32950Out {
    const S0: [i32; 4] = [0x3D8, 0x3DC, 0x3E0, 0x3E4];
    const S2A: [i32; 4] = [0x3D9, 0x3DD, 0x3E1, 0x3E5];
    const SL1: [i32; 4] = [0x3AF, 0x3B2, 0x3B5, 0x3B8];
    const SL2: [i32; 4] = [0x3B0, 0x3B3, 0x3B6, 0x3B9];
    const S4: [i32; 4] = [0x3DA, 0x3DE, 0x3E2, 0x3E6];
    let k = kind_index(w618, 0x1000_000B);
    let mut o = B32950Out::default();
    o.act.step = step;
    match step {
        0 | 1 => {
            let mut s = step;
            if s == 0 {
                o.act.motion = Some(mreq(S0[k], 1.0 / 6.0, BLEND_FLAG, -1.0));
                o.act.call_b2d210 = true;
                s = 1;
            }
            o.act.update = true;
            if motion_done {
                s += 1;
            }
            o.act.step = s;
        }
        2 => {
            o.slider = Some([
                SliderMotion { id: SL1[k], dir: 1 },
                SliderMotion { id: S2A[k], dir: 0 },
                SliderMotion { id: SL2[k], dir: -1 },
            ]);
            o.act.step = 3;
            o.call_a947e0 = true;
            o.act.update = true;
        }
        3 => {
            o.call_a947e0 = true;
            o.act.update = true;
        }
        4 => {
            o.act.motion = Some(mreq(S4[k], 1.0 / 6.0, BLEND_FLAG, -1.0));
            o.act.step = 5;
            o.act.update = true;
        }
        5 => o.act.update = true,
        _ => {}
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b303b0_runs_through_steps() {
        let o = b303b0(&B303b0In { step: 0, motion_done: true, ..Default::default() });
        assert_eq!(o.step, 2);
        assert_eq!(o.motion.unwrap().id, 0x4FE);
        let o = b303b0(&B303b0In {
            step: 3,
            trace_clear: true,
            vel: [0.0, 1.0, 0.0],
            tgt_x: 10.0,
            ..Default::default()
        });
        assert_eq!(o.step, 4);
        assert!((o.vel.unwrap()[1] - 1.1).abs() < 1e-6);
        assert!((o.vel.unwrap()[0] - 1.0).abs() < 1e-6);
        let o = b303b0(&B303b0In { step: 5, motion_done: true, a8c760_0c: true, ..Default::default() });
        assert!(o.call_34c && o.call_318);
    }

    #[test]
    fn b33010_steps() {
        let o = b33010(&B33010In { step: 0, has_target: true, ..Default::default() });
        assert_eq!((o.step, o.motion.unwrap().id, o.call_308_init, o.anim_update), (1, 0x47F, true, true));
        let o = b33010(&B33010In { step: 1, motion_done: true, w639: 2.0, flag_4a8_40: true, ..Default::default() });
        assert_eq!((o.call_34c, o.w422), (true, Some(240)));
        let o = b33010(&B33010In { step: 2, has_target: true, a8c760_00: true, ..Default::default() });
        assert!(!o.anim_update && o.turn);
    }

    #[test]
    fn b30650_timer() {
        let o = b30650(&B30650In {
            step: 1,
            motion_done: true,
            w639: 2.0,
            flag_4a8_40: true,
            ..Default::default()
        });
        assert_eq!(o.w422, Some(240.0));
        assert!(o.call_34c && o.anim_update);
        let o = b30650(&B30650In { step: 0, has_target: true, a8c760_00: true, ..Default::default() });
        assert!(o.init && o.call_308_init && o.call_b7ab80 && o.face_target);
        assert_eq!(o.step, 1);
        let o = b30650(&B30650In { step: 2, ..Default::default() });
        assert!(!o.anim_update);
    }

    #[test]
    fn b309c0_slots() {
        let free = |_| true;
        assert_eq!(b309c0(1, 0x9E, 2.5, free, free), B309c0::Take(0x29));
        assert_eq!(b309c0(1, 0x9E, 0.5, free, free), B309c0::Take(0x28));
        assert_eq!(b309c0(1, 0x9E, 0.5, |_| false, free), B309c0::Handled);
        assert_eq!(b309c0(0, 0x9E, 0.5, free, free), B309c0::Ignore);
        assert_eq!(b309c0(1, 1, 0.5, free, free), B309c0::Ignore);
    }

    #[test]
    fn b30ab0_slots() {
        assert_eq!(b30ab0(true, true, 0), vec![(Who::First, 0), (Who::A, 2), (Who::B, 3)]);
        assert_eq!(b30ab0(true, false, 0x30080).last(), Some(&(Who::A, 5)));
        assert_eq!(b30ab0(false, false, 0), vec![(Who::First, 0)]);
    }

    #[test]
    fn b30eb0_steps() {
        let o = b30eb0(&B30eb0In { step: 3, linked: true, a8cac0_is_4: true, ..Default::default() });
        assert_eq!(o.step, 4);
        assert!(o.call_b2b350);
        let o = b30eb0(&B30eb0In { step: 5, a8c760_0a: true, rand: 3, a8c760_1c: true, ..Default::default() });
        assert_eq!(o.w3ef, Some(1080.0));
        assert!(o.set_376 && !o.call_b2b350);
        let o = b30eb0(&B30eb0In { step: 7, motion_done: true, ..Default::default() });
        assert_eq!(o.step, 2);
    }

    #[test]
    fn b31530_fade_runs() {
        let mut f = B31530Fade { active: true, delay: 0.01, ..Default::default() };
        let o = b31530_fade(&mut f, 0.02);
        assert_eq!(o.write_alpha, Some(1.0));
        assert!(!o.destroy);
        let mut last = o;
        for _ in 0..40 {
            last = b31530_fade(&mut f, 0.0);
            if last.destroy {
                break;
            }
        }
        assert!(last.destroy);
        assert!(b31530_dispatch(0, 0, true).call_9f8ae0);
        assert!(b31530_dispatch(2, 0, false).call_b2b9e0);
    }

    #[test]
    fn flag_and_gate_helpers() {
        let o = b320b0(0x20, 0x1_0000, 0, 0);
        assert_eq!((o.dd4, o.dd8, o.call_a8cab0), (0x40, 0, true));
        assert!(!b320b0(0, 0, 0x1000, 0).call_a8cab0);
        assert!(b30ce0(1, 0, 0));
        assert!(!b30ce0(1, 0, 1));
        assert!(b316d0_notify(true, true, true, 0x2000));
        assert!(!b323f0(100));
        assert!(b30de0(true, true, true).call_ac8a80);
    }

    #[test]
    fn b32100_hint_once() {
        let base = B32100In {
            dd8: 0x8_0000,
            d44: 0x80_0000,
            has_target: true,
            c57d0: true,
            c4730: true,
            ..Default::default()
        };
        let o = b32100(&base);
        assert!(o.call_a884f0 && o.g6c && !o.g70);
        assert!(b32100(&B32100In { g6c: true, ..base }).call_a884f0);
        assert!(!b32100(&B32100In { w618: 0xB0008, ..base }).call_a884f0);
        let o = b32100(&B32100In { c4730: false, c4750: true, ..base });
        assert!(o.g70 && o.call_a884f0);
    }

    #[test]
    fn b322b0_end() {
        assert_eq!(b322b0(&B322b0In::default()), B322b0Out::default());
        let o = b322b0(&B322b0In { a999c0: true, w4a0: 100, ..Default::default() });
        assert!(o.ret && o.finish && !o.clear_8c0);
        let o = b322b0(&B322b0In {
            a999c0: true,
            aa4980: true,
            aa3eb0: true,
            w4b0: 0x30042,
            w7b0_active: true,
            ..Default::default()
        });
        assert!(o.ret && o.swap_3004f && !o.swap_30031 && o.clear_masks);
    }

    #[test]
    fn b32420_queue() {
        let o = b32420(&B32420In { w231: 1, step: 2, w230: 2, no_target: true, ..Default::default() });
        assert_eq!(o.start_table, Some(2));
        assert_eq!((o.step, o.w230), (0, 0));
        assert!(o.call_64 && o.call_25c && o.w232 == 1);
        let o = b32420(&B32420In { w231: 1, step: 0, motion_done: true, w232: 1, ..Default::default() });
        assert_eq!(o.step, 2);
        assert_eq!(b32420(&B32420In { w128: 100, w231: 1, ..Default::default() }), B32420Out::default());
    }

    #[test]
    fn action_motions() {
        let a = b327d0(0x1000_0008, 0, false);
        assert_eq!(a.motion.unwrap().id, 0x3C7);
        assert!(a.call_b2d210 && a.update);
        assert_eq!(b327d0(0x1000_0007, 4, false).motion.unwrap().id, 0x3C5);
        assert_eq!(b327d0(0x1000_0007, 1, true).step, 2);
        let o = b32950(0x1000_000D, 2, false);
        let s = o.slider.unwrap();
        assert_eq!((s[0].id, s[1].id, s[2].id), (0x3B8, 0x3E5, 0x3B9));
        assert_eq!(o.act.step, 3);
        assert!(b32950(0x1000_000B, 3, false).call_a947e0);
        assert_eq!(b32950(0x1000_000C, 4, false).act.motion.unwrap().id, 0x3E2);
    }
}
