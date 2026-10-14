//! Em0030 (Gekko) small helpers in `0x00B6D690..0x00B72120` and the think
//! dispatcher `0x00B737E0`: legless-state requests, probe stepping, nearby
//! scan. Engine calls come back as values in the result structs.

/// State request `(id, arg1, arg2)` as passed to `0x00B66B20(id, a, b, 0, 0)`.
pub type Request = (u32, u32, u32);

/// Original: 0x00B6D690 (Em0030 probe check request)
/// `probe_hit` is the result of `0x00B67FC0(+0x19F0, +0x19F4)`.
pub fn probe_request(probe_hit: bool) -> Option<Request> {
    if probe_hit {
        Some((0x80003, 0, 0))
    } else {
        None
    }
}

/// Original: 0x00B6DE30 (Em0030 request unless flag 0x100)
pub fn flag_100_request(e68: u32) -> Option<Request> {
    if e68 & 0x100 == 0 {
        Some((0xB0000, 0, 0))
    } else {
        None
    }
}

/// Animation start issued by `0x00B6DC90` through `0x00AA4080`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AnimStart {
    pub anim: u32,
    pub flags: u32,
}

/// Inputs of `0x00B6DC90` (offsets in the field names).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LeglessStepIn {
    pub phase_61c: i32,
    pub kind_dc0: u32,
    pub e68: u32,
    /// Result of `0x00A94CE0(0)` (animation finished).
    pub anim_done: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LeglessStepOut {
    pub e68: u32,
    pub kind_dc0: u32,
    pub phase_61c: i32,
    pub anim: Option<AnimStart>,
    /// `0x00AC80A0(1.0, 1.0)` is issued.
    pub speed_call: bool,
    pub request: Option<Request>,
}

/// Original: 0x00B6DC90 (Em0030 legless leg-kind step)
pub fn legless_step(i: LeglessStepIn) -> LeglessStepOut {
    let mut o = LeglessStepOut {
        e68: i.e68 | 0x2000_0000,
        kind_dc0: i.kind_dc0,
        phase_61c: i.phase_61c,
        ..Default::default()
    };
    if i.phase_61c != 0 && i.phase_61c != 1 {
        return o;
    }
    if i.phase_61c == 0 {
        // (new dc0, anim, flag 0x40 variant)
        let (dc0, anim, alt) = match i.kind_dc0 {
            0x10 => (Some(9), 0xE6, false),
            0x11 => (Some(10), 0xE6, true),
            0x12 => (Some(0xB), 0xE7, false),
            0x13 => (Some(0xC), 0xE7, true),
            0x14 => (Some(0xD), 0xE8, false),
            0x15 => (Some(0xE), 0xE8, true),
            0x16 => (Some(0xB), 0xD7, false),
            0x17 => (Some(0xC), 0xD7, true),
            0x18 => (Some(0xD), 0xD8, false),
            0x19 => (Some(0xE), 0xD8, true),
            0x1A => (Some(0xD), 0xFF, false),
            0x1B => (Some(0xE), 0xFF, true),
            _ => (None, 0, false),
        };
        if let Some(d) = dc0 {
            o.kind_dc0 = d;
        }
        o.anim = Some(AnimStart { anim, flags: if alt { 0x800_0040 } else { 0x800_0000 } });
        o.phase_61c = i.phase_61c + 1;
    }
    o.speed_call = true;
    if i.anim_done {
        o.request = Some((0xB0000, 0, 0));
    }
    o
}

/// Inputs of `0x00B6F6A0` (offsets in the field names).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HitReactIn {
    pub f183c: i32,
    pub e68: u32,
    /// Result of `0x00A8CAC0()`.
    pub engine_flag: bool,
    pub aa0: f32,
    pub a9c: f32,
}

/// Original: 0x00B6F6A0 (Em0030 hit-direction reaction); returns whether it
/// handled the hit, plus the request to issue.
pub fn hit_react(i: HitReactIn) -> (bool, Option<Request>) {
    if i.f183c == 0 && i.e68 & 0x20000 != 0 {
        return (false, None);
    }
    if !i.engine_flag {
        return (false, None);
    }
    let a = i.aa0;
    if 1.2217305 < a && a < 2.3561945 {
        let arg = if i.a9c < 0.0 { 3 } else { 4 };
        return (true, Some((0x40004, arg, 0)));
    }
    if 2.3561945 < a {
        let arg = if i.a9c < 0.0 { 3 } else { 4 };
        return (true, Some((0x40005, arg, 0)));
    }
    (false, None)
}

/// State of the ground probe sweep at `+0x1804/+0x180C`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProbeSweep {
    pub state_1804: u32,
    pub timer_180c: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProbeStepOut {
    pub sweep: ProbeSweep,
    /// `(state index, miss)`: store `miss as u32` at `+0x1808 + 4 * index`.
    pub store: Option<(u32, bool)>,
    /// Offset handed to `0x00B67430` for the next probe.
    pub probe_offset: Option<[f32; 3]>,
}

/// Original: 0x00B6F9B0 (Em0030 ground probe sweep step)
/// `prev_probe_miss` is `0x00B673F0(+0x1808) == 0`.
pub fn probe_step(s: ProbeSweep, dt: f32, prev_probe_miss: bool) -> ProbeStepOut {
    let mut o = ProbeStepOut { sweep: s, ..Default::default() };
    o.sweep.timer_180c = s.timer_180c - dt;
    if o.sweep.timer_180c > 0.0 {
        return o;
    }
    let offset = match s.state_1804 {
        0 => Some([0.0, 0.0, 7.0]),
        1 => Some([0.0, 0.0, -7.0]),
        2 => Some([7.0, 0.0, 0.0]),
        3 => Some([-7.0, 0.0, 0.0]),
        4 => Some([2.0, 0.0, 2.0]),
        5 => Some([-2.0, 0.0, 2.0]),
        6 => Some([0.0, 10.0, 0.0]),
        7 => None,
        _ => return o,
    };
    if s.state_1804 >= 1 {
        o.store = Some((s.state_1804, prev_probe_miss));
        o.sweep.timer_180c = 60.0;
    }
    o.probe_offset = offset;
    o.sweep.state_1804 = if s.state_1804 == 7 { 0 } else { s.state_1804 + 1 };
    o
}

/// One entity returned by the `0x00C27CB0` neighbour query.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Neighbor {
    pub present: bool,
    /// Passes the `0x00DD6D80` type test.
    pub right_type: bool,
    pub is_self: bool,
    /// `+0x618 & 0xFFFF0000` (object class).
    pub class_hi: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NearbyScanIn {
    pub level_dae: u8,
    pub f36c: i32,
    pub f63c: f32,
    pub f5fd: i32,
    pub f5fc: i32,
    pub f2fa: i32,
    /// `0x00DDE2D0(1, 10)` roll, consumed on the first hit.
    pub roll: i16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NearbyScanOut {
    pub result: bool,
    pub f36c: i32,
    pub f63c: f32,
}

/// Original: 0x00B72120 (Em0030 nearby-ally scan)
pub fn nearby_scan(i: NearbyScanIn, neighbors: &[Neighbor]) -> NearbyScanOut {
    let mut o = NearbyScanOut { result: false, f36c: i.f36c, f63c: i.f63c };
    let idle = i.f36c == 2 || i.f36c == -1;
    if i.level_dae < 5 || !idle {
        return o;
    }
    let ready = i.f63c <= 0.0 && i.f5fd != 0 && i.f5fc != 0;
    if i.f2fa != 0 || !ready {
        o.f36c = 1;
        return o;
    }
    for n in neighbors {
        if n.present && n.right_type && !n.is_self && (n.class_hi == 0x50000 || n.class_hi == 0xA0000) {
            o.f63c = i.roll as f32 * 0.1 * 60.0 + i.f63c;
            o.f36c = 1;
            return o;
        }
    }
    o.result = ready;
    o
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ThinkIn {
    pub f187: i32,
    pub f2a1: i32,
    /// `nearby_scan(..).result`.
    pub scan_ok: bool,
    pub f2a3: f32,
    pub f2a8: f32,
    pub f604: i32,
    pub f608: i32,
    pub f609: i32,
    pub f248: f32,
    /// `hit_react(..).0` (`0x00B6F6A0 != 0`).
    pub react: bool,
    /// Result of `0x00A82E60`.
    pub engine_flag: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ThinkOut {
    /// Number of `vtable+0x34C` calls.
    pub calls_34c: u8,
    pub request: Option<Request>,
    /// `(f380, f187, f37e)` writes for the immediate attack.
    pub attack: Option<(i32, i32, u32)>,
}

/// Original: 0x00B737E0 (Em0030 think dispatcher)
pub fn think(i: ThinkIn) -> ThinkOut {
    let mut o = ThinkOut::default();
    if i.f187 > 3 {
        return o;
    }
    if i.f2a1 != 0 {
        if i.scan_ok && i.f2a3 < 25.0 {
            let id = if i.f2a8 > 2.3561945 { 0x50005 } else { 0x50000 };
            o.attack = Some((3, 4, id));
            return o;
        }
        if i.f604 == 0 {
            o.calls_34c += 1;
        }
        if i.f248 <= 0.0 {
            o.request = Some((0x40002, 0, 2));
            return o;
        }
        if i.react {
            return o;
        }
        if i.f2a3 <= 9.0 {
            o.calls_34c += 1;
        }
    }
    if i.engine_flag {
        o.request = Some((0x20001, 0, 0));
    }
    if i.f604 != 0 && i.f608 != 0 && i.f609 != 0 {
        return o;
    }
    o.calls_34c += 1;
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legless_table() {
        let o = legless_step(LeglessStepIn { phase_61c: 0, kind_dc0: 0x15, anim_done: true, ..Default::default() });
        assert_eq!(o.kind_dc0, 0xE);
        assert_eq!(o.anim, Some(AnimStart { anim: 0xE8, flags: 0x800_0040 }));
        assert_eq!(o.phase_61c, 1);
        assert_eq!(o.request, Some((0xB0000, 0, 0)));
        let o = legless_step(LeglessStepIn { phase_61c: 2, ..Default::default() });
        assert!(o.request.is_none() && !o.speed_call && o.e68 == 0x2000_0000);
    }

    #[test]
    fn probe_sweep_cycles() {
        let mut s = ProbeSweep::default();
        let o = probe_step(s, 1.0, false);
        assert_eq!(o.probe_offset, Some([0.0, 0.0, 7.0]));
        assert!(o.store.is_none());
        s = o.sweep;
        assert_eq!(s.state_1804, 1);
        let o = probe_step(s, 1.0, true);
        assert_eq!(o.store, Some((1, true)));
        assert_eq!(o.sweep.timer_180c, 60.0);
        let s7 = ProbeSweep { state_1804: 7, timer_180c: 0.0 };
        let o = probe_step(s7, 1.0, false);
        assert_eq!(o.sweep.state_1804, 0);
        assert!(o.probe_offset.is_none());
    }

    #[test]
    fn scan_and_think() {
        let base = NearbyScanIn { level_dae: 5, f36c: 2, f5fd: 1, f5fc: 1, roll: 5, ..Default::default() };
        assert!(nearby_scan(base, &[]).result);
        let ally = Neighbor { present: true, right_type: true, is_self: false, class_hi: 0x50000 };
        let o = nearby_scan(base, &[ally]);
        assert!(!o.result && o.f36c == 1 && (o.f63c - 30.0).abs() < 1e-4);
        let t = think(ThinkIn { f2a1: 1, scan_ok: true, f2a3: 10.0, f2a8: 3.0, ..Default::default() });
        assert_eq!(t.attack, Some((3, 4, 0x50005)));
        let t = think(ThinkIn { f604: 1, f608: 1, f609: 1, ..Default::default() });
        assert_eq!(t.calls_34c, 0);
    }
}
