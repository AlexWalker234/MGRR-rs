//! Em0010 steps in `0x00B4AE90..0x00B4C3F0`: partner / aim-raise motions and
//! the first two crawl / get-up chains. Engine queries come in as inputs,
//! calls and field writes go out as `Eff`.

use super::eff::*;

const B_1_12_: f32 = 0.083333336;

/// Shared body of the two aim-raise starts (`0x00B4BC00`, `0x00B4BD00`).
#[allow(clippy::too_many_arguments)]
fn aim_raise(step: i32, loop_done: bool, id: i32, f94: f32, f98: f32, f7c: f32, f9c: u32, f80: u32, tag: &'static str, next: u32) -> Out {
    let mut o = Out::new(step);
    o.push(Eff::Set(0x168C, 1));
    o.push(Eff::Or(0xDD4, 0x0100_0000));
    if step == 0 {
        o.push(play(id, B_2_15, MOT));
        o.step = 1;
        o.push(Eff::Set(0x1590, 0));
        o.push(Eff::SetF(0xF94, f94));
        o.push(Eff::SetF(0xF98, f98));
        o.push(Eff::Set(0x1740, 0));
        o.push(Eff::SetF(0xF7C, f7c));
        o.push(Eff::SetB(0xF90, 1));
        o.push(Eff::Set(0xF9C, f9c));
        o.push(Eff::SetB(0xF78, 1));
        o.push(Eff::Set(0xF80, f80));
        o.push(Eff::CallStrI(0x00B3_A5D0, tag, 0));
    } else if step != 1 {
        return o;
    }
    o.push(Eff::Update);
    if loop_done {
        o.push(Eff::Request(next));
    }
    o
}

/// Original: 0x00B4BC00 (motion 0x28E, aim values 58 / 36 / 70, tag "0052", then request 0x20000)
pub fn b4bc00(step: i32, loop_done: bool) -> Out {
    aim_raise(step, loop_done, 0x28E, 58.0, 36.0, 70.0, 0, 1, "0052", 0x20000)
}

/// Original: 0x00B4BD00 (motion 0x28F, aim values 72 / 72 / 33, tag "0053", then request 0xE)
pub fn b4bd00(step: i32, loop_done: bool) -> Out {
    aim_raise(step, loop_done, 0x28F, 72.0, 72.0, 33.0, 1, 0, "0053", 0xE)
}

/// Shared body of the two partner holds (`0x00B4BAA0`, `0x00B4BB50`).
fn partner_hold(step: i32, ev30: bool, loop_done: bool, id: i32, init: u32, tag: &'static str, on_ev: u32) -> Out {
    let mut o = Out::new(step);
    if step == 0 {
        o.push(play(id, B_1_12_, MOT));
        o.push(Eff::Call(init));
        o.push(Eff::SetB(0xF78, 0));
        o.push(Eff::CallStrI(0x00B3_A5D0, tag, 0));
        o.step = 1;
    } else if step != 1 {
        return o;
    }
    o.push(Eff::Update);
    if ev30 {
        o.push(Eff::Call(on_ev));
    }
    if loop_done {
        o.push(Eff::EndState);
    }
    o
}

/// Original: 0x00B4BAA0 (motion 0x2A4, start `0xB3A3A0`, tag "e060", `0xB3A290` on event 0x30)
pub fn b4baa0(step: i32, ev30: bool, loop_done: bool) -> Out {
    partner_hold(step, ev30, loop_done, 0x2A4, 0x00B3_A3A0, "e060", 0x00B3_A290)
}

/// Original: 0x00B4BB50 (motion 0x2A5, start `0xB3A480`, tag "e062", `0xB3A190` on event 0x30)
pub fn b4bb50(step: i32, ev30: bool, loop_done: bool) -> Out {
    partner_hold(step, ev30, loop_done, 0x2A5, 0x00B3_A480, "e062", 0x00B3_A190)
}

/// Original: 0x00B4B4B0 (partial: get-up motion 0x443 on `0xAA4120` blend 0.2,
/// layer call `0xA96070(0, MOT, 1)`, request 0xA0005 and step 2 at the end.
/// The end test (`done`) is a parameter; the teardown calls before the request are not ported.)
pub fn b4b4b0(step: i32, done: bool) -> Out {
    let mut o = Out::new(step);
    o.push(Eff::Vt(0x318));
    if step == 0 {
        o.push(Eff::Play { func: 0x00AA_4120, id: 0x443, blend: 0.2, flags: MOT, end: -1.0 });
        o.push(Eff::CallN(0x00A9_6070, vec![0, MOT as i32, 1]));
        o.step = 1;
    } else if step != 1 {
        return o;
    }
    o.push(Eff::Update);
    if done {
        o.push(Eff::Request(0xA_0005));
        o.step = 2;
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aim_raise_starts() {
        let o = b4bd00(0, false);
        assert_eq!(o.step, 1);
        assert!(o.effs.contains(&Eff::SetF(0xF7C, 33.0)));
        assert!(b4bc00(1, true).effs.contains(&Eff::Request(0x20000)));
        assert!(b4bd00(1, true).effs.contains(&Eff::Request(0xE)));
        assert!(!b4bd00(1, false).effs.iter().any(|e| matches!(e, Eff::Request(_))));
    }

    #[test]
    fn partner_holds() {
        let o = b4baa0(0, false, false);
        assert_eq!(o.step, 1);
        assert!(b4bb50(1, true, true).effs.contains(&Eff::Call(0x00B3_A190)));
        assert_eq!(b4bb50(1, false, true).effs.last(), Some(&Eff::EndState));
    }

    #[test]
    fn getup() {
        assert_eq!(b4b4b0(0, false).step, 1);
        let o = b4b4b0(1, true);
        assert_eq!(o.step, 2);
        assert!(o.effs.contains(&Eff::Request(0xA_0005)));
    }
}
