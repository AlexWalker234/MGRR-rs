//! Em0010 legless / armless / partner / shield functions in `0x00B4AE90..0x00B4C3F0`:
//! the recover step, the crouch / stand / hit steps, the partner and shield thinks and the
//! shield hit gate. Engine calls and field writes come back as `Eff` values in call order;
//! engine results are inputs.

use super::eff::*;

/// Original: 0x00B4AE90. `state_dc8` = `+0xDC8`; `held_yaw` = `+0x94` of the held object
/// (`0x00A81330` handle then `0x00A7C8A0`), when both exist; `w764` = `+0x764 != 0`;
/// `obj_7b0` = the object at `+0x7B0` exists and its vt+8 returns nonzero.
pub fn recover_b4ae90(state_dc8: i32, held_yaw: Option<f32>, w764: bool, obj_7b0: bool) -> Vec<Eff> {
    let mut v = vec![Eff::VtI(0x1D4, 1)];
    if state_dc8 == 0x10 {
        v.push(Eff::Call(0x00B3_B110));
    }
    if let Some(y) = held_yaw {
        v.push(Eff::SetF(0x94, y));
    }
    v.push(Eff::Copy4 { from: 0x40, to: 0x50 });
    v.push(Eff::Call(0x00A7_C950));
    v.push(Eff::And(0xDDC, 0xFFFF_DFFF));
    v.push(Eff::CallI(0x00A9_3090, 6));
    v.push(Eff::Call(0x009F_8B10));
    v.push(Eff::Vt(0x314));
    if w764 {
        v.push(Eff::Call(0x008E_6D00));
    }
    if obj_7b0 {
        v.push(Eff::ObjVtI { ptr: 0x7B0, vt: 0xDC, arg: 1 });
    }
    v
}

/// Inputs of the `0x00B4AF80` step.
#[derive(Clone, Copy, Debug, Default)]
pub struct B4af80In {
    pub step: i32,
    /// `+0x618`
    pub req: u32,
    /// `0x00A8C760(10) != 0`
    pub a8c760: bool,
    /// `0x00B32FA0() != 0`
    pub b32fa0: bool,
    /// `+0x94` of the `0x00B32FA0` result
    pub yaw: f32,
}

/// Original: 0x00B4AF80 (motion 0x41A / 0x41B, sound string "0050" / "0051", then at frame
/// 10 the `0x00B37F40` call)
pub fn step_b4af80(i: &B4af80In) -> Out {
    let mut o = Out::new(i.step);
    if i.step == 0 {
        let id = if i.req == 0x1000_0015 { 0x41B } else { 0x41A };
        o.push(Eff::Play { func: PLAY, id, blend: B_1_6, flags: MOT, end: -1.0 });
        let s = if i.req == 0x1000_0014 { "0050" } else { "0051" };
        o.push(Eff::CallStrI(0x00B3_A5D0, s, 1));
        o.push(Eff::Set(0x19D4, 0));
        o.push(Eff::CallFI(0x00EA_A6E0, 10.0, 0));
        o.step = 1;
    } else if i.step != 1 {
        return o;
    }
    o.push(Eff::Update);
    if i.a8c760 {
        let a = if i.b32fa0 { i.yaw } else { 0.0 };
        o.push(Eff::CallFFFII(0x00B3_7F40, -std::f32::consts::FRAC_PI_4, a, 6.0, 1, 0));
    }
    o
}

/// Inputs of the `0x00B4B0A0` step.
#[derive(Clone, Copy, Debug, Default)]
pub struct B4b0a0In {
    pub step: i32,
    /// `+0x4A0` is 1 or 6
    pub mode_1_or_6: bool,
    /// `0x00A94CE0(0) != 0`
    pub done: bool,
}

/// Original: 0x00B4B0A0 (motion 0x40D / 0x412, then 0x40E / 0x413; ends with request
/// 0x10000027 and vt+0x314)
pub fn step_b4b0a0(i: &B4b0a0In) -> Out {
    let mut o = Out::new(i.step);
    match i.step {
        0 | 1 => {
            if i.step == 0 {
                o.push(Eff::Vt(0x318));
                let id = if i.mode_1_or_6 { 0x40D } else { 0x412 };
                o.push(Eff::Play { func: PLAY, id, blend: B_1_6, flags: MOT, end: -1.0 });
                o.step = 1;
            }
            o.push(Eff::Vt(0x318));
            o.push(Eff::Update);
            if i.done {
                o.step += 1;
            }
        }
        2 | 3 => {
            if i.step == 2 {
                let id = if i.mode_1_or_6 { 0x40E } else { 0x413 };
                o.push(Eff::Play { func: PLAY, id, blend: 0.0, flags: MOT, end: -1.0 });
                o.step = 3;
            }
            o.push(Eff::Update);
            if i.done {
                o.push(Eff::Request(0x1000_0027));
                o.push(Eff::Vt(0x314));
            }
        }
        _ => {}
    }
    o
}

/// Inputs of the `0x00B4B1F0` step.
#[derive(Clone, Copy, Debug, Default)]
pub struct B4b1f0In {
    pub step: i32,
    pub mode_1_or_6: bool,
    /// `+0x910` (frame time)
    pub dt: f32,
    /// `+0x94`
    pub yaw: f32,
    /// vt+0x320(0.0667) result
    pub vt320: bool,
}

/// Original: 0x00B4B1F0 (partial). Motion 0x40F, `+0x894 = dt * -0.03`; unless mode 1 / 6
/// `+0x50..+0x58` move by `(0, 0, dt * 0.05)` rotated about Y by `+0x94`
/// (`D3DXMatrixRotationY` + `D3DXVec3TransformNormal`); request 0x10000028 when vt+0x320
/// reports done. Not ported: the add into `+0x5C`, whose source lane is never initialised
/// in the exe's stack frame.
pub fn step_b4b1f0(i: &B4b1f0In) -> Out {
    let mut o = Out::new(i.step);
    if i.step == 0 {
        o.push(Eff::Play { func: PLAY, id: 0x40F, blend: 0.0, flags: 0, end: -1.0 });
        o.push(Eff::SetF(0x894, i.dt * -0.03));
        o.step = 1;
    } else if i.step != 1 {
        return o;
    }
    if !i.mode_1_or_6 {
        // (0, 0, z) times the row-vector Y rotation: x = z * sin, z = z * cos
        let z = i.dt * 0.05;
        o.push(Eff::AddF(0x50, z * i.yaw.sin()));
        o.push(Eff::AddF(0x54, 0.0));
        o.push(Eff::AddF(0x58, z * i.yaw.cos()));
    }
    o.push(Eff::Update);
    if i.vt320 {
        o.push(Eff::Request(0x1000_0028));
    }
    o
}

/// Original: 0x00B4B320 (motions 0x43F, 0x440, 0x441 through the `0x00AA4120` variant,
/// blend 0.2; 0x43F and 0x441 also call `0x00A96070(0, 0x8000000, 1)`; the last end
/// requests 0xB0000). `done` = `0x00A94CE0(0) != 0`.
pub fn step_b4b320(step: i32, done: bool) -> Out {
    let mut o = Out::new(step);
    let mut s = step;
    loop {
        match s {
            0 | 2 | 4 => {
                let id = 0x43F + s / 2;
                o.push(Eff::Play { func: 0x00AA_4120, id, blend: 0.2, flags: 0, end: -1.0 });
                if s != 2 {
                    o.push(Eff::CallN(0x00A9_6070, vec![0, MOT as i32, 1]));
                }
                s += 1;
                o.step = s;
            }
            1 | 3 | 5 => {
                o.push(Eff::Update);
                if done {
                    if s == 5 {
                        o.push(Eff::Request(0xB0000));
                    } else {
                        o.step = s + 1;
                    }
                }
                return o;
            }
            _ => return o,
        }
    }
}

/// State of the `0x00B4B5A0` burst counter (object offsets).
#[derive(Clone, Copy, Debug, Default)]
pub struct BurstState {
    /// `+0x19D4`
    pub phase: i32,
    /// `+0x15B8` (timer)
    pub timer: f32,
    /// `+0x12D0` (shots left)
    pub left: i32,
    /// `+0x12D4` (shots per burst)
    pub per_burst: i32,
    /// `+0x12D8`
    pub w12d8: i32,
    /// `+0x1088` (pause before the next burst)
    pub pause: f32,
}

/// Original: 0x00B4B5A0. Returns `(burst finished, effects)`. `dt` = `+0x910`,
/// `rnd` = `0x00DDE2D0(0, 2)`, `flag40` = `+0x4A8 & 0x40`.
pub fn burst_b4b5a0(st: &mut BurstState, dt: f32, rnd: i16, flag40: bool) -> (bool, Vec<Eff>) {
    let mut v = Vec::new();
    let mut run = true;
    if st.phase == 0 {
        st.timer = 50.0;
        v.push(Eff::CallIAt(0x00B4_6C90, 1, 0xFD0));
        st.phase = 1;
    } else if st.phase != 1 {
        run = false;
    }
    if run {
        st.timer -= dt;
        if st.timer <= 0.0 && st.left != 0 {
            v.push(Eff::CallFI(0x00EA_A6E0, 10.0, 0));
            v.push(Eff::CallN(0x00A9_4BC0, vec![2, 0]));
            v.push(Eff::PlayCh { ch: 2, id: 0x3BC, blend: 0.0, flags: 0x0800_0010, end: 0.0 });
            st.left -= 1;
            st.timer = 6.0;
            st.w12d8 = 1;
        }
    }
    if st.left == 0 && st.timer <= 0.0 {
        st.pause = (rnd as i32 + 1) as f32 * 60.0;
        if flag40 {
            st.pause += 120.0;
        }
        st.left = st.per_burst;
        st.phase = 0;
        v.push(Eff::CallFI(0x00EA_A6E0, 10.0, 0));
        return (true, v);
    }
    (false, v)
}

/// Inputs of the `0x00B4B720` step.
#[derive(Clone, Copy, Debug, Default)]
pub struct B4b720In {
    pub step: i32,
    /// `+0x618`
    pub req: u32,
    /// `+0x628`
    pub w628: u32,
    /// `+0x940` (motion for step 4)
    pub w940: i32,
    /// `+0x944` (request for step 5)
    pub w944: u32,
    /// `0x00A94CE0(0) != 0`
    pub done: bool,
    /// `0x00A8C760(0xF) != 0`
    pub a8c760_f: bool,
    /// `0x00A8C760(0) != 0`
    pub a8c760_0: bool,
    /// `+0xA8C`
    pub dist2: f32,
    /// `+0xAA0`
    pub angle: f32,
    /// `+0xA84 != 0`
    pub has_target: bool,
    /// results of `0x00DDE2D0(0, 1)`, first (step 3 done) and second (step 3 limits)
    pub rnd: [i16; 2],
}

fn pick(req: u32, base: i32) -> i32 {
    match req {
        0x10011 => base + 1,
        0x10012 => base + 2,
        0x10013 => base + 3,
        _ => base,
    }
}

/// Original: 0x00B4B720 (stand-up chain: motions 0x2AC.. then 0x2A8.. picked by the
/// request 0x10010..0x10013, optional follow-up motion `+0x940` and request `+0x944`)
pub fn step_b4b720(i: &B4b720In) -> Out {
    let mut o = Out::new(i.step);
    o.push(Eff::OrB(0xDB4, 2));
    let finish = |o: &mut Out, r: i16| {
        o.push(Eff::CallF(0x00B2_E200, r as f32));
        o.push(Eff::Vt(0x34C));
    };
    let mut s = i.step;
    if s == 0 {
        o.push(Eff::Play { func: PLAY, id: pick(i.req, 0x2AC), blend: B_2_15, flags: MOT, end: -1.0 });
        o.step = 1;
        o.push(Eff::Call(0x00A8_D280));
        s = 1;
    }
    match s {
        1 => {
            o.push(Eff::Update);
            if i.done {
                o.step += 1;
            }
        }
        2 | 3 => {
            if s == 2 {
                o.push(Eff::Set(0x1AD8, i.req));
                o.push(Eff::Play { func: PLAY, id: pick(i.req, 0x2A8), blend: B_1_30, flags: MOT, end: -1.0 });
                o.step = 3;
                o.push(Eff::Call(0x00A8_D280));
            }
            o.push(Eff::Update);
            if i.done {
                finish(&mut o, i.rnd[0]);
            }
            if i.a8c760_f {
                if i.dist2 >= 20.25 || i.angle >= std::f32::consts::FRAC_PI_4 {
                    finish(&mut o, i.rnd[1]);
                } else {
                    let mut next = true;
                    match i.req {
                        0x10010 => {
                            o.push(Eff::Set(0x940, 699));
                            o.push(Eff::Set(0x944, 0x10012));
                        }
                        0x10011 => {
                            o.push(Eff::Set(0x940, 700));
                            o.push(Eff::Set(0x944, 0x10013));
                        }
                        0x10012 => {
                            if i.w628 == 0x10013 {
                                next = false;
                            } else {
                                o.push(Eff::Set(0x940, 0x2BD));
                                o.push(Eff::Set(0x944, 0x10013));
                            }
                        }
                        _ => {
                            finish(&mut o, i.rnd[1]);
                            next = false;
                        }
                    }
                    if next {
                        o.push(Eff::Call(0x00A8_D280));
                        o.step += 1;
                    }
                }
            }
        }
        4 | 5 => {
            if s == 4 {
                o.push(Eff::Play { func: PLAY, id: i.w940, blend: B_2_15, flags: MOT, end: -1.0 });
                o.step = 5;
            }
            o.push(Eff::Update);
            if i.done {
                o.push(Eff::RequestArg(i.w944, 2));
            }
        }
        _ => {}
    }
    if i.has_target && i.a8c760_0 {
        o.push(Eff::CallPtrPlus { func: 0x00A8_E880, ptr: 0xA84, add: 0x40 });
        o.push(Eff::Turn4 { a: 0.2, b: 0.001_745_329_2, c: 0.174_532_92, d: 0.0 });
    }
    o
}

/// Inputs of the `0x00B4BE30` think.
#[derive(Clone, Copy, Debug, Default)]
pub struct B4be30In {
    /// `0x00A85630() == 2`
    pub a85630_is_2: bool,
    /// `+0x61C`
    pub step: i32,
    /// `+0xA84 != 0`
    pub has_target: bool,
    /// `0x00C15850() != 0`
    pub c15850: bool,
    /// `+0x18E8 != 0`
    pub w18e8: bool,
    /// `+0x18F0 != 0`
    pub w18f0: bool,
    /// `+0xBE8 != 0`
    pub wbe8: bool,
    /// `+0x18E4`
    pub w18e4: i32,
    /// `+0xA8C`
    pub dist2: f32,
    /// `+0x924`
    pub timer: f32,
    /// `+0x910`
    pub dt: f32,
    /// `+0xFB4 != 0`, `+0xFB0 != 0`
    pub fb4: bool,
    pub fb0: bool,
    /// `0x00DDE2D0(0, 1)`
    pub rnd: i16,
}

/// Original: 0x00B4BE30 (counts `+0x924` up, or down while `+0x18F0` is set; requests
/// 0x10002 when linked and close, 0x11 / 0x10 after 30 frames; vt+0x34C when within 2.0)
pub fn think_b4be30(i: &B4be30In) -> Vec<Eff> {
    let mut v = Vec::new();
    if i.a85630_is_2 {
        return v;
    }
    if i.step != 0 {
        let linked = i.has_target && i.c15850 && i.w18e8;
        if linked && i.w18f0 && !i.wbe8 && i.dist2 < 16.0 {
            v.push(Eff::Request(0x10002));
            v.push(Eff::CallI(0x00C2_7260, i.w18e4));
            return v;
        }
        if i.w18f0 {
            let t = i.timer - i.dt;
            v.push(Eff::SetF(0x924, t));
            if t < 0.0 {
                v.push(Eff::SetF(0x924, 0.0));
            }
        } else {
            let t = i.dt + i.timer;
            v.push(Eff::SetF(0x924, t));
            if 30.0 < t {
                if i.rnd == 0 {
                    if i.fb4 {
                        v.push(Eff::Request(0x11));
                    }
                } else if i.fb0 {
                    v.push(Eff::Request(0x10));
                }
            }
        }
    }
    if i.dist2 < 4.0 {
        v.push(Eff::Vt(0x34C));
    }
    v
}

/// Inputs of the `0x00B4BF80` step.
#[derive(Clone, Copy, Debug, Default)]
pub struct B4bf80In {
    pub step: i32,
    /// signed 16-bit motion id at `+0x198A`
    pub motion: i16,
    /// `+0x1718`
    pub w1718: i32,
    /// the `0x00A81330` handle and `0x00A7C8A0` object exist and the object passes the type
    /// check (`vt+4` against `0x01BE9D2C`, then `0x00DD6D80`)
    pub held_ok: bool,
    /// position `+0x40`, `+0x48`
    pub pos_x: f32,
    pub pos_z: f32,
    /// words `+0x40..+0x50` of the `0x00A12210(0)` result (None when null)
    pub tgt: Option<[f32; 4]>,
}

/// Original: 0x00B4BF80 (plays the motion at `+0x198A`; then copies the target position into
/// `+0x16C0`, turns toward it and requests 0x7000C when `+0x1718` is set or the squared
/// horizontal distance is at most 1.0)
pub fn step_b4bf80(i: &B4bf80In) -> Out {
    let mut o = Out::new(i.step);
    let mut w1718 = i.w1718;
    if i.step == 0 {
        o.push(Eff::Play { func: PLAY, id: i.motion as i32, blend: B_2_15, flags: 0, end: -1.0 });
        o.step = 1;
        w1718 = 0;
        o.push(Eff::Set(0x1718, 0));
        o.push(Eff::Update);
    } else if i.step == 1 {
        o.push(Eff::Update);
    }
    if i.held_ok {
        if let Some(t) = i.tgt {
            for (k, w) in t.iter().enumerate() {
                o.push(Eff::SetF(0x16C0 + 4 * k as u32, *w));
            }
            o.push(Eff::CallAt(0x00A8_E880, 0x16C0));
            o.push(Eff::Turn4 { a: 0.1, b: 0.001_745_329_2, c: 0.087_266_46, d: 0.0 });
            let dx = i.pos_x - t[0];
            let dz = i.pos_z - t[2];
            if w1718 != 0 || dz * dz + dx * dx <= 1.0 {
                o.push(Eff::Request(0x7000C));
            }
        }
    }
    o
}

/// Original: 0x00B4C100 (motion 0x485; at frame 10 `0x00B3A840` and the motion table at
/// `+0x197C..+0x19A6`; vt+0x34C when the motion ends)
pub fn step_b4c100(step: i32, a8c760_10: bool, done: bool) -> Out {
    let mut o = Out::new(step);
    if step == 0 {
        o.push(Eff::Play { func: PLAY, id: 0x485, blend: B_1_6, flags: MOT, end: -1.0 });
        o.step = 1;
    } else if step != 1 {
        return o;
    }
    o.push(Eff::Update);
    if a8c760_10 {
        o.push(Eff::Call(0x00B3_A840));
        let t: [(u32, u32); 9] = [
            (0x197C, 0x0468_0454),
            (0x1980, 0x0468_0468),
            (0x1984, 0x0470_046C),
            (0x1988, 0x0478_0474),
            (0x198C, 0x0478_0478),
            (0x1990, 0x047C_047B),
            (0x199A, 0x0481_0481),
            (0x199E, 0x047D_0483),
            (0x19A2, 0x048C_048C),
        ];
        for (off, w) in t {
            o.push(Eff::Set(off, w));
        }
    }
    if done {
        o.push(Eff::Vt(0x34C));
    }
    o
}

/// Inputs of the `0x00B4C1F0` shield break.
#[derive(Clone, Copy, Debug, Default)]
pub struct B4c1f0In {
    /// `+0x4E4`
    pub w4e4: i32,
    /// `+0x870`
    pub w870: i32,
    /// `+0x618`
    pub req: u32,
    /// `0x00AC8A50() != 0`
    pub ac8a50: bool,
    /// `+0xF8C`
    pub wf8c: u32,
    /// `0x00B335D0()` result: the word at `+0x4F0` of it, when non-null
    pub b335d0: Option<i32>,
    /// `0x00B34D30() != 0`
    pub b34d30: bool,
}

/// Original: 0x00B4C1F0
pub fn shield_break_b4c1f0(i: &B4c1f0In) -> Vec<Eff> {
    let mut v = Vec::new();
    if i.w4e4 != 0 || i.w870 < 0 || (i.req & 0xFFFF_0000) == 0x000B_0000 || i.ac8a50 {
        return v;
    }
    if let Some(w) = i.b335d0 {
        v.push(Eff::CallI(0x00AC_8B80, w));
        v.push(Eff::Set(0xF8C, 0));
    }
    if i.wf8c != 0 {
        v.push(Eff::Request(0x7000D));
    }
    v.push(Eff::Set(0x13E0, 0));
    if i.b34d30 {
        v.push(Eff::Set(0x4A0, 0xB));
        let t: [u32; 10] = [
            0x0293_0292, 0x0293_0293, 0x0298_0297, 0x0294_0299, 0x0294_0294, 0x0296_0295,
            0x029B_029A, 0x029E_029C, 0x02C1_029F, 0x02B1_029D,
        ];
        for (k, w) in t.iter().enumerate() {
            v.push(Eff::Set(0x197C + 4 * k as u32, *w));
        }
    } else {
        v.push(Eff::Set(0x4A0, 0));
        v.push(Eff::CallI(0x00B2_E5F0, 0));
    }
    v.push(Eff::And(0xDDC, 0xFFFF_7FFF));
    v
}

/// Original: 0x00B4C320 (`wf8c` = `+0xF8C`, `req` = `+0x618`, `ac8a50` =
/// `0x00AC8A50() != 0`; the info pointer is the function's argument)
pub fn shield_hit_b4c320(wf8c: u32, req: u32, ac8a50: bool) -> Vec<Eff> {
    if wf8c == 0 || req == 0x0011_0001 || ac8a50 {
        return Vec::new();
    }
    vec![Eff::VtObjInfoI(0x198, 3), Eff::Request(0x0011_0001)]
}

/// Original: 0x00B4C390. True when `0x00B4C1F0` is called: the `0x00A81330` handle, its
/// `0x00A7C8A0` object (twice) exist and the second passes the type check (`vt+4` against
/// `0x01BE9D20`, then `0x00DD6D80`).
pub fn guard_b4c390(handle: bool, obj1: bool, obj2: bool, type_ok: bool) -> bool {
    handle && obj1 && obj2 && type_ok
}

/// Result of `0x00B4C3F0`: `pre` effects, then `0x00B4C1F0` when `call_b4c1f0`, then
/// `post` effects; or `0x00B4C320(info)` when `call_b4c320`.
#[derive(Clone, Debug, PartialEq)]
pub struct HitGate {
    /// return value (false = ignored)
    pub handled: bool,
    pub pre: Vec<Eff>,
    pub call_b4c1f0: bool,
    pub post: Vec<Eff>,
    pub call_b4c320: bool,
}

/// Original: 0x00B4C3F0 (shield hit gate). `kind` = `info[0]`, `dmg` = `info[1]`; `hp` =
/// `+0x8D8`, `max_hp` = `+0x8DC`, `half_flag` = `+0x8D0`; `shield_ok` = the held handle and
/// both objects exist and the second passes the type check. `hp` is taken as read before the
/// vt+0x198 call and is assumed unchanged by it.
pub fn hit_gate_b4c3f0(kind: i32, dmg: i32, hp: i32, max_hp: i32, half_flag: i32, shield_ok: bool) -> HitGate {
    let mut g = HitGate { handled: false, pre: Vec::new(), call_b4c1f0: false, post: Vec::new(), call_b4c320: false };
    if matches!(kind, 0 | 1 | 2 | 0x1B0 | 0x147) {
        return g;
    }
    let mut hp = hp - dmg;
    g.pre.push(Eff::Set(0x8D8, hp as u32));
    g.pre.push(Eff::VtObjInfoI(0x198, 1));
    if half_flag == 0 && hp < max_hp / 2 {
        g.pre.push(Eff::Set(0x8D0, 1));
    }
    if kind == 0x4F {
        hp = 0;
        g.pre.push(Eff::Set(0x8D8, 0));
    }
    g.handled = true;
    if hp < 1 {
        g.call_b4c1f0 = shield_ok;
        g.post.push(Eff::Call(0x009F_DDE0));
    } else {
        g.call_b4c320 = shield_ok;
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recover_order() {
        let v = recover_b4ae90(0x10, Some(1.5), true, true);
        assert_eq!(v[0], Eff::VtI(0x1D4, 1));
        assert_eq!(v[1], Eff::Call(0x00B3_B110));
        assert_eq!(v[2], Eff::SetF(0x94, 1.5));
        assert_eq!(v.last(), Some(&Eff::ObjVtI { ptr: 0x7B0, vt: 0xDC, arg: 1 }));
    }

    #[test]
    fn b0a0_chain() {
        let o = step_b4b0a0(&B4b0a0In { step: 0, mode_1_or_6: false, done: true });
        assert_eq!(o.step, 2);
        assert!(matches!(o.effs[1], Eff::Play { id: 0x412, .. }));
        let o = step_b4b0a0(&B4b0a0In { step: 3, done: true, ..Default::default() });
        assert_eq!(o.effs.last(), Some(&Eff::Vt(0x314)));
    }

    #[test]
    fn b320_motions() {
        let o = step_b4b320(5, true);
        assert_eq!(o.effs, vec![Eff::Update, Eff::Request(0xB0000)]);
        let o = step_b4b320(2, false);
        assert!(matches!(o.effs[0], Eff::Play { id: 0x440, .. }));
        assert_eq!(o.step, 3);
        let o = step_b4b320(4, false);
        assert!(matches!(o.effs[0], Eff::Play { id: 0x441, .. }));
        assert_eq!(o.effs.len(), 3);
    }

    #[test]
    fn burst_cycle() {
        let mut st = BurstState { left: 1, per_burst: 3, ..Default::default() };
        let (done, _) = burst_b4b5a0(&mut st, 100.0, 0, false);
        assert!(!done);
        assert_eq!((st.left, st.timer, st.w12d8), (0, 6.0, 1));
        let (done, _) = burst_b4b5a0(&mut st, 100.0, 1, true);
        assert!(done);
        assert_eq!((st.left, st.phase, st.pause), (3, 0, 240.0));
    }

    #[test]
    fn hit_gate() {
        assert!(!hit_gate_b4c3f0(1, 5, 10, 10, 0, true).handled);
        let g = hit_gate_b4c3f0(3, 6, 10, 10, 0, true);
        assert!(g.call_b4c320 && g.pre.contains(&Eff::Set(0x8D0, 1)));
        let g = hit_gate_b4c3f0(0x4F, 1, 10, 10, 0, true);
        assert!(g.call_b4c1f0 && g.pre.contains(&Eff::Set(0x8D8, 0)));
    }

    #[test]
    fn think_be30() {
        let i = B4be30In { step: 1, timer: 29.5, dt: 1.0, rnd: 0, fb4: true, dist2: 9.0, ..Default::default() };
        let v = think_b4be30(&i);
        assert!(v.contains(&Eff::Request(0x11)));
        assert!(!v.contains(&Eff::Vt(0x34C)));
    }

    #[test]
    fn stand_up_follow() {
        let i = B4b720In { step: 3, req: 0x10010, done: false, a8c760_f: true, dist2: 1.0, ..Default::default() };
        let o = step_b4b720(&i);
        assert_eq!(o.step, 4);
        assert!(o.effs.contains(&Eff::Set(0x940, 699)));
    }
}
