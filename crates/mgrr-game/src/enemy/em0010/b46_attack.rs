//! Em0010 attack-motion steps and the two timers next to them
//! (`0x00B46620`, `0x00B46730`, `0x00B46890`, `0x00B469A0`, `0x00B473F0`,
//! `0x00B462E0`, `0x00B46340`).

use super::eff::*;

/// Engine answers read by the attack-motion steps.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AtkIn {
    pub step: i32,
    /// `0x00A8C760(0x30)` / `(0x31)` / `(0)` frame-event queries
    pub ev30: bool,
    pub ev31: bool,
    pub ev0: bool,
    /// `0x00A94CE0(0)` motion finished
    pub finished: bool,
    /// `+0x19CC` follow-up request (-1 when none)
    pub w19cc: i32,
    /// target object (`+0x6A84`) present
    pub has_target: bool,
}

/// First-frame set-up shared by the five motions.
fn begin(o: &mut Out, id: i32, dat: i32) {
    o.push(play(id, B_2_15, MOT));
    o.step += 1;
    o.push(Eff::Set(0x1590, 0));
    o.push(Eff::SetB(0xFC0, 0));
    o.push(Eff::CallFI(0x00EA_A6E0, 10.0, 0));
    o.push(Eff::CallN(0x00B3_A5D0, vec![dat, 0]));
}

fn head(i: &AtkIn) -> Out {
    let mut o = Out::new(i.step);
    o.push(Eff::Set(0x168C, 1));
    o.push(Eff::Or(0xDD4, 0x0100_0000));
    o
}

/// Shared body of `0x00B46620`, `0x00B46890` and `0x00B473F0`: two frame-event
/// hooks, then the follow-up request (or `fallback`) when the motion ends.
fn two_hooks(i: &AtkIn, id: i32, dat: i32, hooks: (u32, u32), fallback: u32) -> Out {
    let mut o = head(i);
    if i.step == 0 {
        begin(&mut o, id, dat);
    } else if i.step != 1 {
        return o;
    }
    o.push(Eff::Update);
    if i.ev30 {
        o.push(Eff::Call(hooks.0));
    }
    if i.ev31 {
        o.push(Eff::Call(hooks.1));
    }
    if i.finished {
        if i.w19cc != -1 {
            o.push(Eff::Request(i.w19cc as u32));
        } else {
            o.push(Eff::Request(fallback));
        }
    }
    o
}

/// Original: 0x00B46620 (attack motion 0xF, hooks B3A190 / B3A480, fallback state 0xE)
pub fn attack_b46620(i: &AtkIn) -> Out {
    two_hooks(i, 0xF, 0x0164_57EC, (0x00B3_A190, 0x00B3_A480), 0xE)
}

/// Original: 0x00B46890 (attack motion 0x10, hooks B3A290 / B3A3A0, fallback state 0x20000)
pub fn attack_b46890(i: &AtkIn) -> Out {
    two_hooks(i, 0x10, 0x0164_6730, (0x00B3_A290, 0x00B3_A3A0), 0x20000)
}

/// Original: 0x00B473F0 (attack motion 0x16, hooks B3A190 / B3A480, fallback state 0xE)
pub fn attack_b473f0(i: &AtkIn) -> Out {
    two_hooks(i, 0x16, 0x0164_6744, (0x00B3_A190, 0x00B3_A480), 0xE)
}

/// Original: 0x00B46730 (attack motion 0x12 with a timer block, then turn toward the target on event 0)
pub fn attack_b46730(i: &AtkIn) -> Out {
    let mut o = head(i);
    let mut run = true;
    if i.step == 0 {
        begin(&mut o, 0x12, 0x0164_6728);
        o.push(Eff::SetF(0xF6C, 49.0));
        o.push(Eff::SetF(0xF7C, 24.0));
        o.push(Eff::SetB(0xF68, 1));
        o.push(Eff::Set(0xF70, 1));
        o.push(Eff::SetB(0xF78, 1));
        o.push(Eff::Set(0xF80, 0));
    } else if i.step != 1 {
        run = false;
    }
    if run {
        o.push(Eff::Update);
        if i.finished {
            o.push(Eff::Request(0xE));
        }
    }
    if i.ev0 && i.has_target {
        o.push(Eff::Call(0x00A8_E880));
        o.push(Eff::Turn { a: 0.1, b: 0.0017453292, c: 0.017453292 });
    }
    o
}

/// Original: 0x00B469A0 (attack motion 0x13 with a timer block, ends in state 0x20000)
pub fn attack_b469a0(i: &AtkIn) -> Out {
    let mut o = head(i);
    if i.step == 0 {
        begin(&mut o, 0x13, 0x0164_6738);
        o.push(Eff::SetF(0xF6C, 67.0));
        o.push(Eff::SetF(0xF7C, 96.0));
        o.push(Eff::SetB(0xF68, 1));
        o.push(Eff::Set(0xF70, 0));
        o.push(Eff::SetB(0xF78, 1));
        o.push(Eff::Set(0xF80, 1));
    } else if i.step != 1 {
        return o;
    }
    o.push(Eff::Update);
    if i.finished {
        o.push(Eff::Request(0x20000));
    }
    o
}

/// Original: 0x00B462E0 (countdown at +0xF7C; on expiry fire hook B3A3A0 or B3A480)
pub fn timer_b462e0(armed: bool, left: f32, dt: f32, mode: i32) -> Vec<Eff> {
    let mut v = Vec::new();
    if !armed {
        return v;
    }
    let n = left - dt;
    v.push(Eff::SetF(0xF7C, n));
    if n < 0.0 {
        if mode != 0 {
            v.push(Eff::Call(0x00B3_A3A0));
            v.push(Eff::Set(0xFA4, 0));
        } else {
            v.push(Eff::Call(0x00B3_A480));
        }
        v.push(Eff::SetB(0xF78, 0));
    }
    v
}

/// Original: 0x00B46340 (two countdowns at +0xF94 / +0xF98, hooks B3ABA0 or B3AA30 per slot)
pub fn timer_b46340(armed: bool, a: f32, b: f32, dt: f32, mode: i32) -> Vec<Eff> {
    let mut v = Vec::new();
    if !armed {
        return v;
    }
    let (na, nb) = (a - dt, b - dt);
    v.push(Eff::SetF(0xF94, na));
    v.push(Eff::SetF(0xF98, nb));
    let hook = if mode == 0 { 0x00B3_ABA0 } else { 0x00B3_AA30 };
    if na < 0.0 {
        v.push(Eff::CallI(hook, 0));
    }
    if nb < 0.0 {
        v.push(Eff::CallI(hook, 1));
    }
    if na < 0.0 && nb < 0.0 {
        v.push(Eff::SetB(0xF90, 0));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_and_finish() {
        let o = attack_b46620(&AtkIn::default());
        assert_eq!(o.step, 1);
        assert!(matches!(o.effs[2], Eff::Play { id: 0xF, .. }));
        let i = AtkIn { step: 1, finished: true, w19cc: -1, ..Default::default() };
        assert_eq!(attack_b46620(&i).effs.last(), Some(&Eff::Request(0xE)));
        assert_eq!(attack_b46890(&i).effs.last(), Some(&Eff::Request(0x20000)));
        let i = AtkIn { w19cc: 0x33, ..i };
        assert_eq!(attack_b473f0(&i).effs.last(), Some(&Eff::Request(0x33)));
        assert_eq!(attack_b46620(&AtkIn { step: 2, ..i }).effs.len(), 2);
    }

    #[test]
    fn timer_blocks() {
        let o = attack_b46730(&AtkIn { step: 1, ev0: true, has_target: true, ..Default::default() });
        assert!(o.effs.contains(&Eff::Call(0x00A8_E880)));
        let o = attack_b469a0(&AtkIn::default());
        assert!(o.effs.contains(&Eff::SetF(0xF7C, 96.0)));
        assert_eq!(timer_b462e0(true, 1.0, 2.0, 1).len(), 4);
        assert!(timer_b462e0(false, 1.0, 2.0, 1).is_empty());
        let v = timer_b46340(true, -1.0, 5.0, 1.0, 0);
        assert!(v.contains(&Eff::CallI(0x00B3_ABA0, 0)));
        assert!(!v.contains(&Eff::SetB(0xF90, 0)));
    }
}
