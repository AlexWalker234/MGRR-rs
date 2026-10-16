//! Em0010 soldier vtable slots, small actions and helpers (`0x00B29220..0x00B2BCA0`).
//! Engine answers come in as arguments, every call or store goes out as an `Eff`
//! in the order the exe does it. Offsets are byte offsets into the object.

use super::b3b_chains::ThinkRng;
use super::eff::*;

const BLEND_6: f32 = 0.16666667; // 0x0163D214
const BLEND_8: f32 = 0.13333334; // 0x0163CCE8
const FPS: f32 = 60.0; // 0x0163B958

/// Original: 0x00B29220
pub fn init_b29220() -> Vec<Eff> {
    vec![Eff::Call(0x00A8_C110), Eff::Set(0x1AB4, 0xFFFF_FFFF), Eff::Or(0xDD4, 0x100_0000)]
}

/// Original: 0x00B29240 (`obj_present` = `+0x7B0` set, `vt8` = that object's vt+8 answer)
pub fn exit_b29240(obj_present: bool, vt8: bool) -> Vec<Eff> {
    let mut v = vec![Eff::Call(0x00A8_C180), Eff::And(0xDD4, 0xFEFF_FFFF)];
    if obj_present && vt8 {
        v.push(Eff::ObjVtI { ptr: 0x7B0, vt: 0x108, arg: 0x1F });
    }
    v
}

/// Original: 0x00B29280 (`e7a5f0` = `0x00E7A5F0(0x00E678D0(2, 0, -1))` answer)
pub fn start_b29280(e7a5f0: bool) -> Vec<Eff> {
    let mut v = vec![Eff::Call(0x00A9_3130)];
    if e7a5f0 {
        v.push(Eff::Vt(0x31C));
    }
    v.push(Eff::Set(0x168C, 1));
    v
}

/// Original: 0x00B292D0 (`a81330` = the `0x00A81330` answer)
pub fn gate_b292d0(id: u32, a81330: bool) -> bool {
    (id == 0x30030 || id == 0x30070) && a81330
}

/// Original: 0x00B29670 (`w6af` = `+0x1ABC` target pointer non-null)
pub fn steps_b29670(step: i32, w6af: bool, a94ce0: bool) -> Out {
    let mut o = Out::new(step);
    o.push(Eff::Set(0x168C, 1));
    let mut st = step;
    if st == 0 {
        o.push(play(0x44F, BLEND_6, 0));
        st = 1;
    }
    if st == 1 {
        o.push(Eff::Update);
        if w6af {
            o.push(Eff::CallPtrPlus { func: 0x00A8_E880, ptr: 0x1ABC, add: 0x40 });
            o.push(Eff::Turn4 { a: 1.0, b: 1.745_329_2e-4, c: 0.034_906_585, d: 0.174_532_92 });
        }
        o.step = st;
        return o;
    }
    if st == 2 {
        o.push(play(0x450, BLEND_6, MOT));
        st = 3;
    }
    if st == 3 {
        o.push(Eff::Update);
        if a94ce0 {
            st = 0;
        }
    }
    o.step = st;
    o
}

/// Original: 0x00B29880
pub fn flag_b29880(w618: i32) -> Vec<Eff> {
    if w618 == 0 { vec![Eff::Set(0x13A0, 1)] } else { Vec::new() }
}

/// Original: 0x00B298A0 (`w13dc` = `+0x13DC`, `wddc` = `+0xDDC`)
pub fn steps_b298a0(step: i32, w13dc: i32, wddc: u32, a94ce0: bool, rng: &mut dyn ThinkRng) -> Out {
    const TABLE: [i32; 8] = [0x23, 0x24, 0x25, 0x26, 0x85, 0x86, 0x87, 0x88];
    let mut o = Out::new(step);
    match step {
        0 | 1 => {
            if step == 0 {
                o.push(Eff::Set(0x13A0, 1));
                let mut id = TABLE[(rng.int(0, 100) & 3) as usize];
                if w13dc == 2 {
                    id = TABLE[4 + (rng.int(0, 100) & 3) as usize];
                }
                if wddc & 0x8000 != 0 {
                    id = 0x465;
                }
                o.push(play(id, BLEND_8, MOT));
                o.step = 1;
            }
            o.push(Eff::Update);
            if a94ce0 {
                o.step += 1;
            }
        }
        2 | 3 => {
            if step == 2 {
                let mut id = 5;
                if w13dc == 2 {
                    id = 0x2E5;
                }
                if wddc & 0x8000 != 0 {
                    id = 0x454;
                }
                o.push(play(id, BLEND_8, MOT));
                o.step = 3;
            }
            o.push(Eff::Update);
            if a94ce0 {
                o.step = 0;
            }
        }
        _ => {}
    }
    o
}

/// Result of a timer step: new `+0x61C`, `+0x920`, `+0x924` and the effects.
#[derive(Clone, Debug, PartialEq)]
pub struct Timer {
    pub step: i32,
    pub w920: f32,
    pub w924: f32,
    pub effs: Vec<Eff>,
}

/// Original: 0x00B29D40 (`rand` = `0x00DDE300(0, 30.0)`, `w910` = frame time)
pub fn wait_b29d40(step: i32, w920: f32, w924: f32, w910: f32, rand: f32) -> Timer {
    let (mut st, mut t, mut t2) = (step, w920, w924);
    let mut effs = Vec::new();
    if st == 0 {
        t = rand + FPS;
        t2 = 3.0;
        st = 1;
    }
    if st == 1 {
        t2 -= w910;
        t -= w910;
        if t < 0.0 {
            effs.push(Eff::EndState);
        }
        effs.push(Eff::Update);
    }
    if t > 0.0 {
        t -= w910;
    }
    effs.push(Eff::SetF(0x920, t));
    effs.push(Eff::SetF(0x924, t2));
    Timer { step: st, w920: t, w924: t2, effs }
}

/// Original: 0x00B2A090 (`w197e`/`w1980`/`w1982` = the three motion shorts,
/// `rand_speed` = `0x00DDE300(0.8, 1.2)`, `rand_end` = `0x00DDE300(0, 0)`,
/// `wa84` = `+0xA84` set, `w18f0` = `+0x18F0` non-zero)
pub fn walk_b2a090(
    step: i32,
    w197e: i16,
    w1980: i16,
    w1982: i16,
    rand_speed: f32,
    rand_end: f32,
    w910: f32,
    w920: f32,
    wa84: bool,
    w18f0: bool,
    rng: &mut dyn ThinkRng,
) -> Timer {
    let mut effs = Vec::new();
    let (mut st, mut t, mut t2) = (step, w920, 0.0);
    let mut run = true;
    if st == 0 {
        let id = match rng.short(0, 2) {
            1 => w1980,
            2 => w1982,
            _ => w197e,
        };
        effs.push(Eff::PlaySpeed { id: id as i32, blend: 0.3, flags: 0, end: rand_end, speed: rand_speed });
        let secs = rng.short(3, 6);
        st = 1;
        effs.push(Eff::Set(0x1740, 0));
        t = secs as f32 * FPS;
        t2 = 0.0;
        effs.push(Eff::SetF(0x920, t));
        effs.push(Eff::SetF(0x924, t2));
    } else if st != 1 {
        run = false;
    }
    if run {
        effs.push(Eff::Update);
        t -= w910;
        effs.push(Eff::SetF(0x920, t));
        if t < 0.0 {
            effs.push(Eff::EndState);
        }
    }
    if wa84 {
        if w18f0 {
            effs.push(Eff::CallPtrPlus { func: 0x00A8_E880, ptr: 0xA84, add: 0x40 });
        }
        effs.push(Eff::Turn4 { a: 0.1, b: 0.001_745_329_2, c: 0.087_266_46, d: 0.0 });
    }
    Timer { step: st, w920: t, w924: t2, effs }
}

/// Original: 0x00B2A4E0 (`wdd8` = `+0xDD8`)
pub fn end_unless_b2a4e0(wdd8: u32) -> Vec<Eff> {
    if wdd8 & 0x200_0000 == 0 { vec![Eff::EndState] } else { Vec::new() }
}

/// Original: 0x00B2A510. `c5d`/`c5e` are `0x00AC8660(0, 0x5D / 0x5E)`; returns the
/// answer and the stores (`+0xDD4`, `+0x1AD0`, `+0x1AD4`).
pub fn counter_b2a510(wdd4: u32, w1ad0: i32, w1ad4: i32, c5d: i32, c5e: i32, rng: &mut dyn ThinkRng) -> (bool, Vec<Eff>) {
    if wdd4 & 0x1000 != 0 {
        return (false, Vec::new());
    }
    if wdd4 & 0x2000 == 0 {
        let total = c5d.wrapping_add(rng.short(0, c5e as i16) as i32);
        return (true, vec![Eff::Or(0xDD4, 0x2000), Eff::Set(0x1AD0, total as u32), Eff::Set(0x1AD4, 1)]);
    }
    let n = w1ad4 + 1;
    let mut v = vec![Eff::Set(0x1AD4, n as u32)];
    let more = n != w1ad0;
    if !more {
        v.push(Eff::And(0xDD4, 0xFFFF_DFFF));
    }
    (more, v)
}

/// Original: 0x00B2A660 — the two vectors it hands to `0x0091A7E0` / `0x0091A820`
/// (the held-object calls around them need engine state and stay with the caller).
pub fn kick_vectors_b2a660(rng: &mut dyn ThinkRng) -> ([f32; 3], [f32; 3]) {
    const DEG: f32 = 0.017453292;
    let first = [0.0, 10.0, 0.0];
    let y = rng.short(5, 10) as f32 * DEG;
    let z = rng.short(10, 20) as f32 * DEG;
    (first, [0.0, y, z])
}

/// Original: 0x00B2A740
pub fn fx_b2a740() -> Vec<Eff> {
    vec![Eff::CallFI(0x00EA_A6E0, 9.0, 0), Eff::CallFI(0x00EA_A6E0, 9.0, 0)]
}

/// Original: 0x00B2A800 (`held[i]` = slot i's `0x00A81330` and `0x00A7C8A0` both non-null)
pub fn set_flag_b2a800(param: i32, held: [bool; 10]) -> Vec<Eff> {
    let mut v = vec![Eff::CallI(0x00A8_E710, param)];
    for (i, ok) in held.iter().enumerate() {
        if *ok {
            v.push(Eff::HeldVtI { slot: i as u8, vt: 0x110, arg: param });
        }
    }
    v.push(if param != 0 { Eff::Or(0xDD4, 0x4_0000) } else { Eff::And(0xDD4, 0xFFFB_FFFF) });
    v
}

/// Original: 0x00B2A9C0 (`held[i]` = slot i's pair answered non-null)
pub fn held_vt1c_b2a9c0(held: [bool; 3]) -> Vec<Eff> {
    let mut v = vec![Eff::Call(0x00AC_E700)];
    v.extend(held.iter().enumerate().filter(|(_, h)| **h).map(|(i, _)| Eff::HeldVt { slot: i as u8, vt: 0x1C }));
    v
}

/// Original: 0x00B2AA90 (as `0x00B2A9C0` with vt+0x20)
pub fn held_vt20_b2aa90(held: [bool; 3]) -> Vec<Eff> {
    let mut v = vec![Eff::Call(0x00AC_E6C0)];
    v.extend(held.iter().enumerate().filter(|(_, h)| **h).map(|(i, _)| Eff::HeldVt { slot: i as u8, vt: 0x20 }));
    v
}

/// Original: 0x00B2B450
pub fn release_b2b450(a81330: bool) -> Vec<Eff> {
    let mut v = Vec::new();
    if a81330 {
        v.push(Eff::Call(0x009F_8B10));
        v.push(Eff::Call(0x00A7_C950));
    }
    v.push(Eff::Set(0x654, 0xFFFF_FFFF));
    v
}

/// The item release `0x00B30B70`: `0x00B2B450`'s handle release, then the
/// burst's state (`+0xFC0` byte) cleared, the gun's effect (`+0xFD0`) faded
/// over 10 and the stun effect (`+0x15D0`) over 1 (`0x00EAA6E0`; the two
/// objects are from the earlier analysis, not re-read here), and the blocked
/// blows `+0x1740` = 0. `Soldier::release_item` applies the parts with a
/// Rust field.
///
/// Original: 0x00B30B70
pub fn release_b30b70(a81330: bool) -> Vec<Eff> {
    let mut v = release_b2b450(a81330);
    v.push(Eff::SetB(0xFC0, 0));
    v.push(Eff::CallF(0x00EA_A6E0, 10.0));
    v.push(Eff::CallF(0x00EA_A6E0, 1.0));
    v.push(Eff::Set(0x1740, 0));
    v
}

/// Original: 0x00B2B4A0 (`a8c760_0` / `a8c760_10` = `0x00A8C760(0)` / `(10)`)
pub fn steps_b2b4a0(step: i32, a94ce0: bool, a8c760_0: bool, a8c760_10: bool, rng: &mut dyn ThinkRng) -> Out {
    let mut o = Out::new(step);
    if step == 0 {
        o.push(play(0x2FD, 0.26666668, MOT));
        o.step = 1;
        o.push(Eff::CallF(0x00C2_7260, 2.5));
        o.push(Eff::Call(0x00A8_D280));
    }
    if step == 0 || step == 1 {
        o.push(Eff::Update);
        if a94ce0 {
            o.push(Eff::EndState);
            o.push(Eff::SetF(0xFBC, rng.short(0, 5) as f32 * FPS + 600.0));
        }
    }
    if a8c760_0 {
        o.push(Eff::Turn { a: 0.1, b: 1.745_329_2e-4, c: 0.139_626_34 });
    }
    if a8c760_10 {
        o.push(Eff::Turn { a: 0.1, b: 1.745_329_2e-4, c: 0.034_906_585 });
    }
    o
}

/// Original: 0x00B2B5F0 (`c070a0`, `b94500`, `c07980` are the engine answers; the
/// `0x00A8C760` queries feeding `0x00B94500` are pure)
pub fn stance_b2b5f0(c070a0: bool, b94500: bool, c07980: bool) -> Vec<Eff> {
    let mut v = vec![Eff::Call(0x00B7_D8B0), Eff::VtF(0x320, 0.016666668)];
    if !c070a0 && !b94500 && c07980 {
        v.push(Eff::Call(0x00B9_6B30));
    }
    v
}

const NAME_0001: u32 = 0x0163_B604; // "0001"
const NAME_0002: u32 = 0x0163_BBB8; // "0002"

/// The `0x00A9E290` motion request shared by this group: name, 0, 0, 1.0, 0x8000000, 0, 1.0.
fn motion_a9e290(name: u32) -> Eff {
    Eff::CallN(0x00A9_E290, vec![name as i32, 0, 0, 0x3F80_0000, 0x0800_0000, 0, 0x3F80_0000])
}

/// Original: 0x00B2B880
pub fn request_b2b880() -> Vec<Eff> {
    vec![motion_a9e290(NAME_0001), Eff::CallN(0x00A8_CAF0, vec![1, 0, 0, 0])]
}

/// Original: 0x00B2B8C0
pub fn request_b2b8c0() -> Vec<Eff> {
    vec![motion_a9e290(NAME_0002), Eff::CallN(0x00A8_CAF0, vec![2, 0, 0, 0])]
}

/// Original: 0x00B2B900
pub fn request_b2b900() -> Vec<Eff> {
    vec![motion_a9e290(NAME_0002), Eff::CallN(0x00A8_CAF0, vec![1, 0, 0, 0])]
}

/// Original: 0x00B2B970 (`a8c760_30` = `0x00A8C760(0x30)`)
pub fn steps_b2b970(step: i32, a8c760_30: bool, a94ce0: bool) -> Out {
    let mut o = Out::new(step);
    if step == 0 {
        o.step = 1;
    } else if step != 1 {
        return o;
    }
    if a8c760_30 {
        o.push(Eff::Call(0x00A8_C480));
        o.push(Eff::Set(0xA64, 1));
    }
    if a94ce0 {
        o.step += 1;
        o.push(Eff::SetF(0xA60, 10.0));
        o.push(Eff::Set(0xA64, 1));
    }
    o
}

/// Original: 0x00B2B9E0 (`wa08` = `+0xA08` non-null; the `0x009F8B40` result feeds
/// `0x009F8AE0`)
pub fn steps_b2b9e0(step: i32, wa08: bool, a8c760_31: bool) -> Out {
    let mut o = Out::new(step);
    if step == 0 {
        o.step = 1;
        o.push(Eff::Vt(0x20));
        if wa08 {
            o.push(Eff::Call(0x009F_8B40));
            o.push(Eff::Call(0x009F_8AE0));
        }
    } else if step != 1 {
        return o;
    }
    if a8c760_31 {
        o.push(Eff::Vt(0x1C));
    }
    o
}

/// Original: 0x00B2BA90 (`held` = `0x00A81330` non-zero and `0x00A7C8A0` non-null)
pub fn fallback_b2ba90(held: bool) -> Vec<Eff> {
    if held {
        Vec::new()
    } else {
        vec![Eff::CallN(0x00BA_6810, vec![1, 1]), Eff::VtI(0x388, 0)]
    }
}

/// Original: 0x00B2BCA0 (`name` = address of the motion name handed to `0x00A9E290`)
pub fn begin_b2bca0(name: u32, p3: u32) -> Vec<Eff> {
    vec![motion_a9e290(name), Eff::Set(0x618, 0), Eff::Set(0x8C0, p3), Eff::Set(0x8C4, 1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    struct R(Vec<i32>);
    impl ThinkRng for R {
        fn short(&mut self, _: i16, _: i16) -> i16 {
            self.0.remove(0) as i16
        }
        fn int(&mut self, _: i32, _: i32) -> i32 {
            self.0.remove(0)
        }
    }

    #[test]
    fn small() {
        assert!(gate_b292d0(0x30030, true) && !gate_b292d0(0x30030, false) && !gate_b292d0(1, true));
        assert_eq!(exit_b29240(true, true).len(), 3);
        assert_eq!(exit_b29240(true, false).len(), 2);
        assert!(flag_b29880(1).is_empty());
        assert_eq!(end_unless_b2a4e0(0), vec![Eff::EndState]);
        assert_eq!(set_flag_b2a800(0, [false; 10]).len(), 2);
    }

    #[test]
    fn steps() {
        let o = steps_b29670(0, true, false);
        assert_eq!(o.step, 1);
        assert_eq!(o.effs.len(), 5);
        assert_eq!(steps_b29670(3, false, true).step, 0);
        let mut r = R(vec![5, 7]);
        let o = steps_b298a0(0, 2, 0x8000, false, &mut r);
        assert_eq!(o.effs[1], play(0x465, BLEND_8, MOT));
        let mut r = R(vec![5]);
        let o = steps_b298a0(0, 0, 0, true, &mut r);
        assert_eq!((o.step, o.effs[1].clone()), (2, play(0x24, BLEND_8, MOT)));
        assert_eq!(steps_b2b970(1, false, true).step, 2);
        assert!(steps_b2b970(2, true, true).effs.is_empty());
    }

    #[test]
    fn timers() {
        let t = wait_b29d40(0, 0.0, 0.0, 1.0, 10.0);
        assert_eq!((t.step, t.w920, t.w924), (1, 68.0, 2.0));
        let t = wait_b29d40(1, 0.5, 0.0, 1.0, 0.0);
        assert!(t.effs.contains(&Eff::EndState));
        let mut r = R(vec![0, 4]);
        let t = walk_b2a090(0, 1, 2, 3, 1.0, 0.0, 1.0, 0.0, false, false, &mut r);
        assert_eq!((t.step, t.w920), (1, 239.0));
    }

    #[test]
    fn counter() {
        let mut r = R(vec![2]);
        let (ok, v) = counter_b2a510(0, 0, 0, 10, 5, &mut r);
        assert!(ok && v.contains(&Eff::Set(0x1AD0, 12)));
        let (ok, v) = counter_b2a510(0x2000, 3, 2, 0, 0, &mut r);
        assert!(!ok && v.contains(&Eff::And(0xDD4, 0xFFFF_DFFF)));
        assert!(!counter_b2a510(0x1000, 0, 0, 0, 0, &mut r).0);
    }

    #[test]
    fn release_b30b70_order() {
        let v = release_b30b70(true);
        assert_eq!(v[0], Eff::Call(0x009F_8B10));
        assert_eq!(v[2], Eff::Set(0x654, 0xFFFF_FFFF));
        assert_eq!(v.last(), Some(&Eff::Set(0x1740, 0)));
        assert_eq!(release_b30b70(false).len(), 5);
    }
}
