//! Em0010 state steps in `0x00B2C600..0x00B2DD60`: the legless / mode-2 /
//! partnered action bodies. Each takes the current `+0x61C` step and the
//! engine query results, and returns the new step plus the effects in order.

use super::eff::*;

const END: f32 = -1.0;
const B_1_5: f32 = 0.2;
const MOT_F40: u32 = 0x0800_0040;
const SLIDER: &str = "KamaeWaitSlider";

fn start(o: &mut Out, id: i32, blend: f32, flags: u32) {
    o.push(Eff::Play { func: PLAY, id, blend, flags, end: END });
    o.step += 1;
}

/// Shared shape: step 0 plays one motion, steps 0 and 1 run the per-frame update.
fn one_shot(step: i32, id: i32, blend: f32, flags: u32) -> Out {
    let mut o = Out::new(step);
    if step == 0 {
        start(&mut o, id, blend, flags);
    } else if step != 1 {
        return o;
    }
    o.push(Eff::Update);
    o
}

/// Original: 0x00B2C600 (motion 0x53C, flags 0x8000040 when `+0x1748` bit 1 is set; ends the state on motion end)
pub fn b2c600(step: i32, bit1: bool, done: bool) -> Out {
    let mut o = Out::new(step);
    if step == 0 {
        start(&mut o, 0x53C, B_1_6, if bit1 { MOT_F40 } else { MOT });
        o.push(Eff::Call(0x00A8_D280));
    } else if step != 1 {
        return o;
    }
    o.push(Eff::Update);
    if done {
        o.push(Eff::EndState);
    }
    o
}

/// Original: 0x00B2C6B0 (motion 0x3A5)
pub fn b2c6b0(step: i32) -> Out {
    one_shot(step, 0x3A5, B_1_6, 0)
}

/// Original: 0x00B2C720 (motion 0x3A8)
pub fn b2c720(step: i32) -> Out {
    one_shot(step, 0x3A8, B_1_6, MOT)
}

/// Original: 0x00B2C790 (aim wait: slider "KamaeWaitSlider", three layered motions 0x3AC / 0x3A9 / 0x3AD
/// on channels 1 / 0 / -1, then a per-frame call with the slider value `+0x1590`)
pub fn b2c790(step: i32, slider: f32) -> Out {
    let mut o = Out::new(step);
    if step == 0 {
        o.push(Eff::CallStrFII(0x00A9_F4C0, SLIDER, B_1_6, 0, 0));
        o.push(Eff::Layer { ch: 1, id: 0x3AC, blend: B_1_6, flags: 0x80000 });
        o.push(Eff::Layer { ch: 0, id: 0x3A9, blend: B_1_6, flags: 0x80000 });
        o.push(Eff::Layer { ch: -1, id: 0x3AD, blend: B_1_6, flags: 0x80000 });
        o.step = 1;
        o.push(Eff::Set(0xFA4, 0));
    } else if step != 1 {
        return o;
    }
    o.push(Eff::CallIIFI(0x00A9_47E0, 0, 0, slider, 0));
    o.push(Eff::Update);
    o
}

/// Original: 0x00B2C890 (motion 0x3AA)
pub fn b2c890(step: i32) -> Out {
    one_shot(step, 0x3AA, B_1_6, MOT)
}

/// Slider easing shared by `0x00B2C940` and `0x00B2C9E0`: the angle toward the
/// partner (the first output of `0x00DDE510`) is scaled by 4/pi, clamped to
/// -1..1 and the slider `+0x1590` moves a tenth of the way toward it.
/// Returns the new slider value, or `None` when nothing is written.
fn slider_ease(step: i32, has_partner: bool, angle: f32, cur: f32) -> Option<f32> {
    if step == 0 || !has_partner {
        return None;
    }
    let v = (angle * 1.2732394).clamp(-1.0, 1.0);
    Some((v - cur) * 0.1 + cur)
}

/// Original: 0x00B2C940
pub fn b2c940(step: i32, has_partner: bool, angle: f32, cur: f32) -> Option<f32> {
    slider_ease(step, has_partner, angle, cur)
}

/// Original: 0x00B2C9E0 (identical body to `b2c940`)
pub fn b2c9e0(step: i32, has_partner: bool, angle: f32, cur: f32) -> Option<f32> {
    slider_ease(step, has_partner, angle, cur)
}

/// Original: 0x00B2CAB0 (motion 0x41E, or 0x41F when `+0x618` is 0x10000017)
pub fn b2cab0(step: i32, action: u32) -> Out {
    one_shot(step, if action == 0x1000_0017 { 0x41F } else { 0x41E }, B_1_6, MOT)
}

/// Original: 0x00B2CB40 (motion 0x426, or 0x427 when `+0x618` is 0x10000017)
pub fn b2cb40(step: i32, action: u32) -> Out {
    one_shot(step, if action == 0x1000_0017 { 0x427 } else { 0x426 }, B_1_6, MOT)
}

/// Original: 0x00B2CCA0 (vt+0x220(10.0), then motion 0x423 when the random draw `0x00DDE2A0(0,1)` is 0, else 0x424; blend 0)
pub fn b2cca0(step: i32, draw: i32) -> Out {
    let mut o = Out::new(step);
    if step == 0 {
        o.push(Eff::VtF(0x220, 10.0));
        start(&mut o, if draw == 0 { 0x423 } else { 0x424 }, 0.0, 0);
    } else if step != 1 {
        return o;
    }
    o.push(Eff::Update);
    o
}

/// Original: 0x00B2CD40 (0: motion 0x3F2 and `+0xFA4` = 1; 2: motion 0x3F3; 1 and 3 only update)
pub fn b2cd40(step: i32) -> Out {
    let mut o = Out::new(step);
    match step {
        0 => {
            start(&mut o, 0x3F2, 0.0, 0);
            o.push(Eff::Set(0xFA4, 1));
        }
        1 | 3 => {}
        2 => start(&mut o, 0x3F3, B_1_12, MOT),
        _ => return o,
    }
    o.push(Eff::Update);
    o
}

/// Original: 0x00B2CE10 (motion 0x3C0 through `0x00AA4120`, blend 0.2, flags 0)
pub fn b2ce10(step: i32) -> Out {
    let mut o = Out::new(step);
    match step {
        0 | 1 => {
            o.step = 2;
            o.push(Eff::Play { func: 0x00AA_4120, id: 0x3C0, blend: B_1_5, flags: 0, end: END });
        }
        2 => {}
        _ => return o,
    }
    o.push(Eff::Update);
    o
}

/// Original: 0x00B2CED0 (motion 0x438, flags 0)
pub fn b2ced0(step: i32) -> Out {
    let mut o = Out::new(step);
    match step {
        0 | 1 => {
            o.step = 2;
            o.push(play(0x438, B_1_6, 0));
        }
        2 => {}
        _ => return o,
    }
    o.push(Eff::Update);
    o
}

/// Original: 0x00B2CF50 (motion 0x430)
pub fn b2cf50(step: i32) -> Out {
    one_shot(step, 0x430, B_1_6, MOT)
}

/// Original: 0x00B2CFD0 (motion 0x431)
pub fn b2cfd0(step: i32) -> Out {
    one_shot(step, 0x431, B_1_6, MOT)
}

/// Original: 0x00B2D040 (three motions in a row: 0x433, 0x434 (flags 0), 0x435; the first two advance on motion end)
pub fn b2d040(step: i32, done: bool) -> Out {
    let mut o = Out::new(step);
    let mut s = step;
    if s == 0 {
        start(&mut o, 0x433, B_1_6, MOT);
        s = 1;
    }
    if s == 1 {
        o.push(Eff::Update);
        if done {
            o.step += 1;
        }
        return o;
    }
    if s == 2 {
        start(&mut o, 0x434, B_1_6, 0);
        s = 3;
    }
    if s == 3 {
        o.push(Eff::Update);
        if done {
            o.step += 1;
        }
        return o;
    }
    if s == 4 {
        start(&mut o, 0x435, B_1_6, MOT);
        s = 5;
    }
    if s == 5 {
        o.push(Eff::Update);
    }
    o
}

/// Original: 0x00B2D1A0 (motion 0x418)
pub fn b2d1a0(step: i32) -> Out {
    one_shot(step, 0x418, B_1_6, MOT)
}

/// Original: 0x00B2D210 (clears `+0x19D4`, then `0x00EAA6E0(10.0, 0)`)
pub fn b2d210() -> Vec<Eff> {
    vec![Eff::Set(0x19D4, 0), Eff::CallFI(0x00EA_A6E0, 10.0, 0)]
}

/// Inputs of the three-part strike chain `0x00B2D2E0`.
#[derive(Clone, Copy, Debug, Default)]
pub struct StrikeIn {
    /// `+0xDD6` bit 0 (animation event hit)
    pub ev_bit16: bool,
    /// `+0xDD4` bit 15
    pub flag_bit15: bool,
    /// result of `0x00A8C760(0xF)`
    pub cond_f: bool,
    /// result of `0x00A8C760(0)`
    pub cond_0: bool,
    /// motion end (`0x00A94CE0(0)`)
    pub done: bool,
    /// hit counter `+0x940`
    pub counter: i32,
    /// hit limit `+0x1AC4`
    pub limit: i32,
    /// saved motion `+0x944`
    pub saved_motion: i32,
    /// partner pointer `+0xA84` is set
    pub has_partner: bool,
}

/// Counter / branch block shared by cases 1 and 5 of `0x00B2D2E0`.
fn strike_hit(o: &mut Out, i: &StrikeIn, motion: i32) {
    if i.ev_bit16 {
        o.push(Eff::And(0xDD4, !0x1_0000));
        o.push(Eff::Set(0x940, (i.counter + 1) as u32));
        o.step += 1;
        if i.counter + 1 == i.limit {
            o.step = 8;
        }
    }
    let flagged = i.cond_f && i.flag_bit15;
    if flagged {
        o.push(Eff::And(0xDD4, !0x8000));
    }
    if flagged || i.done {
        o.push(Eff::Set(0x944, motion as u32));
        o.step = 10;
    }
}

/// Original: 0x00B2D2E0 (partnered strike chain: motions 0x2A8 / 0x2B2, 0x2B6, 0x2A9 / 0x2B1, 0x2B7, 0x2B8, then
/// the saved motion in `+0x944`; blend 1/30; faces the partner at the end)
pub fn b2d2e0(step: i32, i: &StrikeIn) -> Out {
    let mut o = Out::new(step);
    let mut s = step;
    if s == 0 {
        start(&mut o, 0x2A8, B_1_30, MOT);
        o.push(Eff::Call(0x00A8_D280));
        s = 1;
    }
    match s {
        1 => {
            o.push(Eff::Update);
            strike_hit(&mut o, i, 0x2B2);
        }
        2 | 3 => {
            if s == 2 {
                start(&mut o, 0x2B6, B_1_30, MOT);
            }
            o.push(Eff::Update);
            if i.done {
                o.step += 1;
            }
        }
        4 | 5 => {
            if s == 4 {
                start(&mut o, 0x2A9, B_1_30, MOT);
                o.push(Eff::Call(0x00A8_D280));
            }
            o.push(Eff::Update);
            strike_hit(&mut o, i, 0x2B1);
        }
        6 | 7 => {
            if s == 6 {
                start(&mut o, 0x2B7, B_1_30, MOT);
            }
            o.push(Eff::Update);
            if i.done {
                o.step = 0;
            }
        }
        8 => start(&mut o, 0x2B8, B_1_30, MOT),
        9 | 10 | 11 => {
            if s == 10 {
                start(&mut o, i.saved_motion, B_1_30, MOT);
                o.push(Eff::Call(0x00A8_D280));
            }
            o.push(Eff::Update);
            if i.done {
                o.push(Eff::EndState);
            }
        }
        _ => {}
    }
    face_partner(&mut o, i.has_partner, i.cond_0);
    o
}

/// Tail shared by the strike chain and `b2d6e0`: aim at the partner and turn.
fn face_partner(o: &mut Out, has_partner: bool, cond: bool) {
    if has_partner && cond {
        o.push(Eff::CallPtrPlus { func: 0x00A8_E880, ptr: 0xA84, add: 0x40 });
        o.push(Eff::Turn { a: B_1_5, b: 0.001745329, c: 0.17453292 });
    }
}

/// Original: 0x00B2D6E0 (sets `+0xDB4` bit 1; motion 0x2B4, blend 2/15; turns toward the partner when `0x00A8C760(0)`)
pub fn b2d6e0(step: i32, done: bool, has_partner: bool, cond_0: bool) -> Out {
    let mut o = Out::new(step);
    o.push(Eff::OrB(0xDB4, 2));
    if step == 0 {
        start(&mut o, 0x2B4, B_2_15, MOT);
        o.push(Eff::Call(0x00A8_D280));
    }
    if step <= 1 {
        o.push(Eff::Update);
        if done {
            o.push(Eff::EndState);
        }
    }
    face_partner(&mut o, has_partner, cond_0);
    o
}

/// Shared body of `0x00B2D970`, `0x00B2DA20` and `0x00B2DAD0`: sets `+0xDB4` bit 1,
/// plays one motion (blend 1/12), then tracks the partner position.
fn partner_track(step: i32, id: i32, done: bool, has_partner: bool) -> Out {
    let mut o = Out::new(step);
    o.push(Eff::OrB(0xDB4, 2));
    if step == 0 {
        start(&mut o, id, B_1_12, MOT);
    }
    if step <= 1 {
        o.push(Eff::Update);
        if done {
            o.push(Eff::EndState);
        }
    }
    if has_partner {
        o.push(Eff::CallPtrPlus { func: 0x00A8_E880, ptr: 0xA84, add: 0x40 });
    }
    o
}

/// Original: 0x00B2D970 (motion 0x280)
pub fn b2d970(step: i32, done: bool, has_partner: bool) -> Out {
    partner_track(step, 0x280, done, has_partner)
}

/// Original: 0x00B2DA20 (motion 0x281)
pub fn b2da20(step: i32, done: bool, has_partner: bool) -> Out {
    partner_track(step, 0x281, done, has_partner)
}

/// Original: 0x00B2DAD0 (motion 0x282)
pub fn b2dad0(step: i32, done: bool, has_partner: bool) -> Out {
    partner_track(step, 0x282, done, has_partner)
}

/// Original: 0x00B2DB90 (motion 0x454, blend 0, flags 0)
pub fn b2db90(step: i32) -> Out {
    one_shot(step, 0x454, 0.0, 0)
}

/// Original: 0x00B2DC20 (motion 0x489 or 0x48A by the low bit of the draw `0x00DDE2A0(1, 100)`; ends on motion end)
pub fn b2dc20(step: i32, draw: u32, done: bool) -> Out {
    let mut o = Out::new(step);
    if step == 0 {
        start(&mut o, [0x489, 0x48A][(draw & 1) as usize], B_1_6, MOT);
    } else if step != 1 {
        return o;
    }
    o.push(Eff::Update);
    if done {
        o.push(Eff::EndState);
    }
    o
}

/// Original: 0x00B2DD00 (motion 0x487, clears `+0x4A0`; ends on motion end)
pub fn b2dd00(step: i32, done: bool) -> Out {
    let mut o = Out::new(step);
    if step == 0 {
        start(&mut o, 0x487, B_1_6, MOT);
        o.push(Eff::Set(0x4A0, 0));
    } else if step != 1 {
        return o;
    }
    o.push(Eff::Update);
    if done {
        o.push(Eff::EndState);
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_shots() {
        let o = b2cab0(0, 0x1000_0017);
        assert_eq!(o.step, 1);
        assert_eq!(o.effs[0], play(0x41F, B_1_6, MOT));
        assert!(b2c6b0(2).effs.is_empty());
        assert_eq!(b2cd40(2).step, 3);
        assert_eq!(b2ce10(0).step, 2);
    }

    #[test]
    fn chain_and_slider() {
        assert_eq!(b2d040(0, true).step, 2);
        assert_eq!(b2d040(3, true).step, 4);
        let i = StrikeIn { ev_bit16: true, counter: 2, limit: 3, ..Default::default() };
        assert_eq!(b2d2e0(1, &i).step, 8);
        assert_eq!(b2d2e0(8, &i).step, 9);
        assert_eq!(b2c940(0, true, 1.0, 0.0), None);
        let v = b2c940(1, true, 10.0, 0.5).unwrap();
        assert!((v - 0.55).abs() < 1e-6);
        assert_eq!(b2dc20(0, 3, false).effs[0], play(0x48A, B_1_6, MOT));
    }
}
