//! Em0010 grab / jump-up steps (`0x00B43350` and its two aliases, `0x00B43640`, `0x00B43D70`).

use super::eff::*;

/// Original: 0x00B43350 (shared body of 0x00B433F0 / 0x00B43490: latch the target position, request 0x19)
pub fn grab_b43350(
    a81330: bool,
    has_target: bool,
    query_ok: bool,
    target_byte_4c0: u8,
    target_pos: [u32; 4],
) -> Vec<Eff> {
    let mut v = Vec::new();
    if a81330 && has_target && query_ok && target_byte_4c0 & 1 != 0 {
        for (k, w) in target_pos.iter().enumerate() {
            v.push(Eff::Set(0x960 + 4 * k as u32, *w));
        }
        v.push(Eff::Or(0xDD8, 0x4000_0000));
        v.push(Eff::Request(0x19));
    }
    v
}

/// Common exit: end the state, or go on to the saved request.
fn finish(o: &mut Out, w1adc: i32) {
    if w1adc == -1 {
        o.push(Eff::EndState);
    } else {
        o.push(Eff::Request(w1adc as u32));
    }
}

/// Inputs of `0x00B43640`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GrabIn {
    pub step: i32,
    pub finished: bool,
    pub vt320: bool,
    pub w7d8: bool,
    pub busy_b3b110: bool,
    pub w1adc: i32,
}

/// Original: 0x00B43640 (grab motion chain, steps 0-6)
pub fn grab_b43640(i: &GrabIn) -> Out {
    let mut o = Out::new(i.step);
    match i.step {
        0 => {
            o.push(play(0x50e, B_1_6, 0));
            o.step = 1;
            o.push(Eff::Update);
            if i.finished {
                o.step = 2;
            }
            o.push(Eff::Turn { a: 1.0, b: 0.0017453292, c: 0.17453292 });
        }
        1 => {
            o.push(Eff::Update);
            if i.finished {
                o.step = 2;
            }
            o.push(Eff::Turn { a: 1.0, b: 0.0017453292, c: 0.17453292 });
        }
        2 => {
            o.push(Eff::Vt(0x318));
            o.push(play(0x50f, B_1_6, 0));
            o.step = 3;
            o.push(Eff::Update);
            if i.finished {
                o.step = 4;
            }
        }
        3 => {
            o.push(Eff::Update);
            if i.finished {
                o.step = 4;
            }
        }
        4 => {
            o.push(Eff::Vt(0x314));
            o.push(Eff::Update);
            if i.vt320 {
                o.step = 5;
            }
        }
        5 => {
            o.push(Eff::VtI(0x1d4, 0));
            o.push(play(0x510, B_1_6, 0));
            if i.w7d8 {
                o.push(Eff::Call(0x00C7_0800));
            }
            o.step = 6;
        }
        6 => {
            o.push(Eff::Update);
            if i.finished && !i.busy_b3b110 {
                finish(&mut o, i.w1adc);
            }
        }
        _ => {}
    }
    o
}

/// Inputs of `0x00B43D70`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct JumpIn {
    pub step: i32,
    pub w44: f32,
    pub w1a44: f32,
    pub pos: [f32; 3],
    pub target: [f32; 3],
    pub has_ac4d60: bool,
    pub w920: f32,
    pub w940: i32,
    pub w960: [f32; 4],
    pub finished: bool,
    pub jump_done: bool,
    pub vt320: bool,
    pub w7d8: bool,
    pub busy: bool,
    pub w1adc: i32,
}

fn jump_vel(o: &mut Out, i: &JumpIn) {
    if i.w940 != 0 {
        o.push(Eff::SetF(0x50, i.w960[0] + i.pos[0]));
        o.push(Eff::SetF(0x58, i.w960[2] + i.pos[2]));
    } else {
        o.push(Eff::SetF(0x50, (i.target[0] - i.pos[0]) * 0.025 + i.pos[0]));
        o.push(Eff::SetF(0x58, 0.025 * (i.target[2] - i.pos[2]) + i.pos[2]));
    }
}

/// Original: 0x00B43D70 (jump-up grab, steps 0-7). `pos` is (+0x40,+0x44,+0x48) and the
/// +0x50/+0x58 writes use the same x/z values as the originals' reads.
pub fn jump_b43d70(i: &JumpIn) -> Out {
    let mut o = Out::new(i.step);
    let mut s = i.step;
    if s == 0 {
        let h = i.w1a44 - i.w44;
        let v = if h < 7.0 {
            if h > 3.0 { (h - 3.0) * 0.25 } else { 0.0 }
        } else {
            1.0
        };
        o.push(Eff::SetF(0x920, v));
        o.push(Eff::Set(0x940, 0));
        if i.has_ac4d60 {
            o.push(Eff::Set(0x940, 1));
        }
        s = 1;
    } else if s == 1 {
        o.push(play(0x517, B_2_15, MOT));
        s = 2;
    } else if s == 2 {
        o.push(Eff::Update);
        if i.finished {
            s = 3;
        }
    } else if s == 3 {
        o.push(Eff::CallStr(0x00A9_F4C0, "JUMPUP"));
        o.push(Eff::Layer { ch: 0, id: 0x518, blend: B_1_6, flags: 0x0808_0000 });
        o.push(Eff::Layer { ch: 1, id: 0x51d, blend: B_1_6, flags: 0x0808_0000 });
        s = 4;
        if i.w940 == 1 {
            let d = [i.target[0] - i.pos[0], 0.0, i.target[2] - i.pos[2]];
            for (k, w) in [d[0], d[1], d[2], 0.0].iter().enumerate() {
                o.push(Eff::SetF(0x960 + 4 * k as u32, w * 0.02));
            }
        }
    }
    if s == 4 {
        o.push(Eff::Vt(0x318));
        o.push(Eff::CallF(0x00A9_47E0, i.w920));
        o.push(Eff::Update);
        if i.jump_done {
            s = 5;
        }
        jump_vel(&mut o, i);
    } else if s == 5 {
        o.push(Eff::Vt(0x314));
        o.push(Eff::Update);
        jump_vel(&mut o, i);
        if i.vt320 {
            s = 6;
        }
    } else if s == 6 {
        o.push(Eff::VtI(0x1d4, 0));
        o.push(play(0x519, B_1_30, MOT));
        if i.w7d8 {
            o.push(Eff::Call(0x00C7_0800));
        }
        s = 7;
    } else if s == 7 {
        o.push(Eff::VtI(0x1d4, 0));
        o.push(Eff::Update);
        if i.finished && !i.busy {
            finish(&mut o, i.w1adc);
        }
    }
    o.step = s;
    o.push(Eff::Call(0x00A8_E880));
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grab() {
        let v = grab_b43350(true, true, true, 1, [1, 2, 3, 4]);
        assert_eq!(v.last(), Some(&Eff::Request(0x19)));
        assert!(grab_b43350(true, true, true, 0, [0; 4]).is_empty());
        let o = grab_b43640(&GrabIn { step: 6, finished: true, w1adc: -1, ..Default::default() });
        assert_eq!(o.effs.last(), Some(&Eff::EndState));
        assert_eq!(grab_b43640(&GrabIn::default()).step, 1);
    }
    #[test]
    fn jump() {
        let o = jump_b43d70(&JumpIn { w1a44: 5.0, ..Default::default() });
        assert_eq!(o.step, 1);
        assert!(o.effs.contains(&Eff::SetF(0x920, 0.5)));
        let o = jump_b43d70(&JumpIn { step: 7, finished: true, w1adc: 9, ..Default::default() });
        assert!(o.effs.contains(&Eff::Request(9)));
    }
}
