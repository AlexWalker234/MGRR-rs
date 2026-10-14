//! Em0010 small state steps in `0x00B47500..0x00B47C80`.

use super::eff::*;

#[derive(Clone, Copy, Debug, Default)]
pub struct B47500In {
    pub step: i32,
    /// `0x00A94CE0(0) != 0`
    pub finished: bool,
    /// `0x00A8C760(0x30) != 0`
    pub a8c760: bool,
    /// `+0x19CC`
    pub w19cc: i32,
}

/// Original: 0x00B47500 (motion 0x15, then leaves to the stored state or 0x30000)
pub fn step_b47500(i: &B47500In) -> Out {
    let mut o = Out::new(i.step);
    o.push(Eff::Set(0x168C, 1));
    o.push(Eff::Or(0xDD4, 0x0100_0000));
    if i.step == 0 {
        o.push(Eff::Play { func: PLAY, id: 0x15, blend: B_2_15, flags: MOT, end: -1.0 });
        o.step = 1;
        o.push(Eff::Set(0x1590, 0));
        o.push(Eff::Set(0xFC0, 0));
        o.push(Eff::CallF(0x00EA_A6E0, 10.0));
        o.push(Eff::Call(0x00B3_A3A0));
        o.push(Eff::Set(0xF78, 0));
        o.push(Eff::CallI(0x00B3_A5D0, 0));
    } else if i.step != 1 {
        return o;
    }
    o.push(Eff::Update);
    if i.a8c760 {
        o.push(Eff::Call(0x00B3_A290));
    }
    if i.finished {
        if i.w19cc != -1 {
            o.push(Eff::Request(i.w19cc as u32));
        } else {
            o.push(Eff::Request(0x30000));
        }
    }
    o
}

/// Original: 0x00B47C80 (`group_flag`: the group cast resolved and its vtable
/// test passed; `wddb_bit0`: `+0xDDB & 1`)
pub fn step_b47c80(step: i32, group_flag: bool, wddb_bit0: bool, a8cab0: i32) -> Vec<Eff> {
    let mut v = Vec::new();
    if step == 0 {
        return v;
    }
    if !group_flag && !wddb_bit0 {
        v.push(Eff::EndState);
        v.push(Eff::Call(0x00B2_B450));
        return v;
    }
    if step != 5 && a8cab0 != 0x10B {
        v.push(Eff::EndState);
        v.push(Eff::Call(0x00B2_B450));
        v.push(Eff::Request(0xA0001));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b47500_leaves() {
        let o = step_b47500(&B47500In { w19cc: -1, finished: true, step: 1, ..Default::default() });
        assert_eq!(o.effs.last(), Some(&Eff::Request(0x30000)));
        let o = step_b47500(&B47500In::default());
        assert_eq!(o.step, 1);
        assert_eq!(step_b47500(&B47500In { step: 3, ..Default::default() }).effs.len(), 2);
    }

    #[test]
    fn b47c80_paths() {
        assert!(step_b47c80(0, true, true, 0).is_empty());
        assert_eq!(step_b47c80(1, false, false, 0).len(), 2);
        assert_eq!(step_b47c80(1, true, false, 5).len(), 3);
        assert!(step_b47c80(5, true, false, 5).is_empty());
    }
}
