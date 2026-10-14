//! Em0010 per-frame state steps, timers and the hit-handler gate in
//! `0x00B4C8D0..0x00B59580`.

use super::eff::*;

/// Original: 0x00B4CCE0 inputs.
#[derive(Clone, Copy, Debug, Default)]
pub struct B4cce0In {
    pub step: i32,
    /// `+0x808 != 0`
    pub w808: bool,
    /// `0x00C9DB20(0) != 0`
    pub c9db20: bool,
    /// `0x00A97E60(1.5, 0) != 0`
    pub a97e60: bool,
}

/// Original: 0x00B4CCE0 (motion 0x4D via the 0xAA4120 variant, then holds and
/// turns toward the target; may request 0xC0006)
pub fn step_b4cce0(i: &B4cce0In) -> Out {
    let mut o = Out::new(i.step);
    o.push(Eff::Set(0x168C, 1));
    if i.step == 0 {
        o.push(Eff::Call(0x00A8_D6C0));
        o.step = 1;
    } else if i.step != 1 && i.step != 2 {
        return o;
    }
    if i.step == 0 || i.step == 1 {
        o.push(Eff::Play { func: 0x00AA_4120, id: 0x4D, blend: 0.2, flags: 0, end: -1.0 });
        o.step += 1;
    }
    o.push(Eff::Call(0x00A8_D790));
    if i.w808 && i.a97e60 && i.c9db20 {
        o.push(Eff::Request(0xC0006));
    }
    o.push(Eff::Update);
    o.push(Eff::Call(0x00A8_E880));
    o.push(Eff::Turn { a: 0.1, b: 1.7453292e-4, c: 0.2617994 });
    o
}

/// Original: 0x00B4CE20 (motion 0x509; when finished request 0xC0008 if the
/// current request is 0xC0007, otherwise 0xC0005 with argument 1)
pub fn step_b4ce20(step: i32, finished: bool, cur_request: u32) -> Out {
    let mut o = Out::new(step);
    if step == 0 {
        o.push(Eff::Play { func: PLAY, id: 0x509, blend: B_1_6, flags: 0, end: -1.0 });
        o.step = 1;
    } else if step != 1 {
        return o;
    }
    o.push(Eff::Update);
    if finished {
        if cur_request == 0xC0007 {
            o.push(Eff::Call(0x00A8_D790));
            // the vector from 0x00A8D790 is stored to `+0x16C0..+0x16CC` (w = 1.0)
            o.push(Eff::Request(0xC0008));
        } else {
            o.push(Eff::RequestArg(0xC0005, 1));
        }
    }
    o
}

/// Original: 0x00B4DC70 inputs.
#[derive(Clone, Copy, Debug, Default)]
pub struct B4dc70In {
    pub step: i32,
    /// `+0xA84 != 0`
    pub has_target: bool,
    /// `0x00C15850() != 0`
    pub c15850: bool,
    /// `+0x18E8 != 0`
    pub w18e8: bool,
    /// `+0x18F0 != 0`
    pub w18f0: bool,
    /// `0x00B46240(1) != 0`
    pub b46240: bool,
    /// `+0x940`
    pub w940: i32,
    /// `+0xDDC & 0x20`
    pub wddc_bit5: bool,
    /// `+0xA8C`
    pub wa8c: f32,
    /// `+0x910`
    pub dt: f32,
    /// `+0x924`
    pub timer: f32,
    /// `0x00DDE2D0(0, 1) != 0`
    pub coin: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct B4dc70Out {
    /// new `+0x924`
    pub timer: f32,
    pub effs: Vec<Eff>,
}

/// Original: 0x00B4DC70 (timer that counts up while the unit can see the
/// target, down otherwise; past 30 it requests 0x10 or 0x11, and the step ends
/// once `+0xA8C` drops below 4)
pub fn step_b4dc70(i: &B4dc70In) -> B4dc70Out {
    let mut r = B4dc70Out { timer: i.timer, effs: Vec::new() };
    let tail = |r: &mut B4dc70Out| {
        if i.wa8c < 4.0 {
            r.effs.push(Eff::EndState);
        }
    };
    if i.step == 0 {
        tail(&mut r);
        return r;
    }
    let gate = i.has_target && i.c15850 && i.w18e8;
    if gate && i.w18f0 {
        if i.b46240 {
            return r;
        }
        if i.w940 == 1 && i.wddc_bit5 && i.wa8c < 16.0 {
            r.effs.push(Eff::Request(0x10002));
            r.effs.push(Eff::CallF(0x00C2_7260, 2.5));
            return r;
        }
    }
    if i.w18f0 {
        r.timer = i.timer - i.dt;
        if r.timer < 0.0 {
            r.timer = 0.0;
        }
    } else {
        r.timer = i.timer + i.dt;
        if r.timer > 30.0 {
            if i.b46240 {
                return r;
            }
            r.effs.push(Eff::Request(if i.coin { 0x10 } else { 0x11 }));
        }
    }
    tail(&mut r);
    r
}

/// Original: 0x00B52180 (eases `+0x1590` toward the target bearing / (pi*0.75)
/// clamped to -1..1; `None` when the update is skipped)
pub fn step_b52180(
    step: i32,
    has_target: bool,
    b30d00: bool,
    b4b5a0: bool,
    bearing: f32,
    cur: f32,
) -> Option<f32> {
    if step == 0 || !has_target || (b30d00 && b4b5a0) {
        return None;
    }
    let v = (bearing * 1.2732395).clamp(-1.0, 1.0);
    Some((v - cur) * 0.1 + cur)
}

/// Original: 0x00B52DB0 (gate; returns whether a request was issued)
pub fn gate_b52db0(
    w1718: bool,
    target_y: f32,
    self_y: f32,
    wdd8: u32,
    w18f0: bool,
    b52b60: bool,
) -> (bool, Option<u32>) {
    // `1.5 <= diff` is written as `(a < b) != (a == b)` in the decompile
    if !w1718 || (target_y - self_y) <= 1.5 {
        return (false, None);
    }
    if wdd8 & 0x80000 != 0 {
        return (true, Some(0xC0007));
    }
    if w18f0 && b52b60 {
        return (true, Some(0x1000C));
    }
    (true, Some(0x1E))
}

/// Original: 0x00B50A20 hit-handler gate.
#[derive(Clone, Copy, Debug, Default)]
pub struct HitGateIn {
    /// `+0x4C0 & 1`
    pub active: bool,
    /// hit record kind (`*param_2`)
    pub kind: i32,
    /// `0x00A81330() != 0`
    pub a81330: bool,
    /// attacker resolved and `attacker+0x4C0 & 0x10`
    pub attacker_ok: bool,
    /// `+0xDD4 & 0x10000000`
    pub wdd4_bit28: bool,
}

/// Original: 0x00B50A20 (returns whether the attacker branch ran, and whether
/// the trailing `0x00B3C880` call fires)
pub fn gate_b50a20(i: &HitGateIn) -> (bool, bool) {
    if !i.active {
        return (false, false);
    }
    if matches!(i.kind, 0 | 1 | 2 | 0x1B0 | 0x147) {
        return (false, false);
    }
    let handled = i.a81330 && i.attacker_ok;
    (handled, i.wdd4_bit28)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ce20_leaves() {
        let o = step_b4ce20(1, true, 0xC0007);
        assert_eq!(o.effs.last(), Some(&Eff::Request(0xC0008)));
        let o = step_b4ce20(1, true, 5);
        assert_eq!(o.effs.last(), Some(&Eff::RequestArg(0xC0005, 1)));
    }

    #[test]
    fn dc70_counts_up() {
        let i = B4dc70In { step: 1, dt: 1.0, timer: 29.5, wa8c: 10.0, ..Default::default() };
        let o = step_b4dc70(&i);
        assert_eq!(o.timer, 30.5);
        assert!(matches!(o.effs[0], Eff::Request(0x10) | Eff::Request(0x11)));
    }

    #[test]
    fn ease_clamps() {
        assert_eq!(step_b52180(1, true, false, false, 10.0, 0.0), Some(0.1));
        assert_eq!(step_b52180(0, true, false, false, 1.0, 0.0), None);
    }

    #[test]
    fn gates() {
        assert_eq!(gate_b52db0(true, 2.0, 0.0, 0x80000, false, false), (true, Some(0xC0007)));
        assert_eq!(gate_b52db0(false, 0.0, 0.0, 0, false, false), (false, None));
        let g = HitGateIn { active: true, kind: 0x147, ..Default::default() };
        assert_eq!(gate_b50a20(&g), (false, false));
    }
}
