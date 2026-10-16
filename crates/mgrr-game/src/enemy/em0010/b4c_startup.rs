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

// ---------------------------------------------------------------------------
// Weapon attach / spawn helpers (0x00B4C8D0..0x00B4D360, 0x00B52690)
// ---------------------------------------------------------------------------

/// Field `+0x13DC`: the primary weapon kind.
pub const W_MAIN: u32 = 0x13DC;
/// Field `+0x13E0`: the secondary weapon kind.
pub const W_SUB: u32 = 0x13E0;

/// Result of the slot decision in 0x00B4C8D0: which kind field is written,
/// the kind value and the attach routine called afterwards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attach {
    pub field: u32,
    pub kind: i32,
    pub func: u32,
    /// argument passed to `func` (slot 4 only)
    pub arg: Option<i32>,
}

fn main_or_sub(kind: i32, partner_kind: Option<i32>) -> u32 {
    match partner_kind {
        Some(p) if p == kind => W_MAIN,
        _ => W_SUB,
    }
}

/// Original: 0x00B4C8D0 (weapon attach by slot). `rec_id` is the weapon
/// record's `+0x24`, `res_c` the `+0xC` of `0x00AC8C70(record)` and
/// `partner_kind` the partner soldier's `+0x13E4` when one is resolved.
/// Slot 3 calls `0x00B3A840` only when `0x00B2FC20(held)` is non-zero;
/// slots 0, 2 and 4 end with the `0x00B2FBF0` / `+0x518 = 0x00AC89D0()`
/// tail. Slot 1 does nothing.
pub fn attach_b4c8d0(slot: i32, rec_id: u32, res_c: i32, partner_kind: Option<i32>) -> Option<Attach> {
    match slot {
        0 => {
            let kind = match rec_id {
                0x30070 => 7,
                0x30060 => 6,
                _ => 1,
            };
            Some(if res_c == 9 {
                Attach { field: W_MAIN, kind, func: 0x00B3_A190, arg: None }
            } else {
                Attach { field: main_or_sub(kind, partner_kind), kind, func: 0x00B3_A290, arg: None }
            })
        }
        2 => {
            let kind = match rec_id {
                0x30040 | 0x30042 => 2,
                0x30080 => 5,
                _ => 3,
            };
            Some(if res_c == 9 {
                Attach { field: W_MAIN, kind, func: 0x00B3_A3A0, arg: None }
            } else {
                Attach { field: main_or_sub(kind, partner_kind), kind, func: 0x00B3_A480, arg: None }
            })
        }
        3 => Some(Attach { field: W_SUB, kind: 4, func: 0x00B3_A840, arg: None }),
        4 => Some(if res_c == 0xD {
            Attach { field: W_MAIN, kind: 6, func: 0x00B3_AA30, arg: Some(1) }
        } else {
            Attach { field: main_or_sub(6, partner_kind), kind: 6, func: 0x00B3_ABA0, arg: Some(1) }
        }),
        _ => None,
    }
}

/// Original: 0x00B4CCB0 (`0x00AC4BB0`, then when `+0xBFC != 0` a log line and
/// `0x00B3B5C0`)
pub fn effs_b4ccb0(wbfc: bool) -> Vec<Eff> {
    let mut v = vec![Eff::Call(0x00AC_4BB0)];
    if wbfc {
        v.push(Eff::Call(0x00DD_5650));
        v.push(Eff::Call(0x00B3_B5C0));
    }
    v
}

/// Original: 0x00B4D020 blade record id by soldier type (`+0x4B0`).
pub fn blade_id_b4d020(soldier_type: u32) -> i32 {
    match soldier_type {
        0x20150 | 0x20152 => 0x30070,
        0x20160 => 0x30031,
        _ => 0x30030,
    }
}

/// Original: 0x00B4D020 (spawn "Em0010_Blade" through `0x00A82090`; on
/// success attach it and stamp `held+0x518 = 0x00AC89D0()`, on failure log;
/// always ends with `0x00B3A290`)
pub fn effs_b4d020(soldier_type: u32, spawned: bool) -> Vec<Eff> {
    let mut v = vec![Eff::CallStrI(0x00A8_2090, "Em0010_Blade", blade_id_b4d020(soldier_type))];
    if spawned {
        v.push(Eff::Call(0x00AC_89D0));
    } else {
        v.push(Eff::Call(0x00DD_5650));
    }
    v.push(Eff::Call(0x00B3_A290));
    v
}

/// Original: 0x00B4D140 assault rifle record id by soldier type.
pub fn assault_id_b4d140(soldier_type: u32) -> i32 {
    if soldier_type == 0x20160 {
        0x30042
    } else {
        0x30040
    }
}

/// Original: 0x00B4D140 (spawn "Em0010_Assault", attach, `0x00B3A480`,
/// magazine size `0x00AC8660(0, 0x9B)` into `+0x12D0` and `+0x12D4`,
/// `0x0040B190`, then spawn and attach "Em0010Magazine" 0x30041). Either
/// failed spawn logs and returns.
pub fn effs_b4d140(soldier_type: u32, gun_ok: bool, mag_ok: bool) -> Vec<Eff> {
    let mut v = vec![Eff::CallStrI(0x00A8_2090, "Em0010_Assault", assault_id_b4d140(soldier_type))];
    if !gun_ok {
        v.push(Eff::Call(0x00DD_5650));
        return v;
    }
    v.push(Eff::Call(0x00B3_A480));
    // the result is stored to both +0x12D4 and +0x12D0
    v.push(Eff::CallN(0x00AC_8660, vec![0, 0x9B]));
    v.push(Eff::Call(0x0040_B190));
    v.push(Eff::CallStrI(0x00A8_2090, "Em0010Magazine", 0x30041));
    if !mag_ok {
        v.push(Eff::Call(0x00DD_5650));
    }
    v
}

/// Original: 0x00B4D360 (spawn "Em0010_Blade" 0x30060 or, when `small`,
/// "Em0010_SmallBlade" 0x30050; attach; always `0x00B3ABA0(small)`)
pub fn effs_b4d360(small: bool) -> Vec<Eff> {
    let (name, id) = if small { ("Em0010_SmallBlade", 0x30050) } else { ("Em0010_Blade", 0x30060) };
    vec![Eff::CallStrI(0x00A8_2090, name, id), Eff::CallI(0x00B3_ABA0, small as i32)]
}

/// Original: 0x00B52690 (re-spawn weapons from the primary kind `+0x13DC`;
/// 0x00B4D020 gets `+0x1094`, 0x00B4D360 gets `+0x1094` / `+0x1098`)
pub fn dispatch_b52690(kind: i32) -> Vec<Eff> {
    match kind {
        1 | 7 => vec![Eff::Call(0x00B4_D020), Eff::Call(0x00B3_A290)],
        2 => vec![Eff::Call(0x00B4_D140), Eff::Call(0x00B3_A3A0)],
        3 => vec![Eff::Call(0x00B3_A660), Eff::Call(0x00B3_A480)],
        5 => vec![Eff::Call(0x00B3_A940), Eff::Call(0x00B3_A480)],
        6 => vec![Eff::CallI(0x00B4_D360, 0), Eff::CallI(0x00B4_D360, 1), Eff::CallI(0x00B3_ABA0, 0)],
        _ => Vec::new(),
    }
}

/// Original: 0x00B4D490 (partial: the arc height and the middle control point;
/// the tangents and the 8-point array handed to `0x00A5E090` are not ported)
pub fn curve_ctrl_b4d490(a: [f32; 3], b: [f32; 3], max_h: f32, min_h: f32) -> [f32; 3] {
    let len = dist2(a, b).sqrt();
    let h = (len * (1.0 / 3.0)).min(max_h).max(min_h);
    let my = if b[1] <= a[1] {
        a[1] + h
    } else if b[1] + 5.0 < a[1] {
        // cannot happen in this branch, but present in the exe
        b[1] + h * 0.5
    } else {
        b[1] + h
    };
    let mid = [(a[0] + b[0]) * 0.5, my, (a[2] + b[2]) * 0.5];
    let d = [(b[0] - a[0]) / 6.0, (b[1] - a[1]) / 6.0, (b[2] - a[2]) / 6.0];
    [mid[0] - d[0], mid[1] - d[1], mid[2] - d[2]]
}

/// Original: 0x00B4D9A0 (message 0x16 from an object of type 0x01DC53D8 whose
/// `[2]` resolves through `0x00AC8C70`: `0x00AC8B80`, held vt+0xD8(1),
/// `0x00B3B8F0`)
pub fn effs_b4d9a0(is_type: bool, msg: i32, obj2: bool, ac8c70: bool) -> Vec<Eff> {
    if is_type && msg == 0x16 && obj2 && ac8c70 {
        vec![Eff::Call(0x00AC_8B80), Eff::HeldVtI { slot: 0, vt: 0xD8, arg: 1 }, Eff::Call(0x00B3_B8F0)]
    } else {
        Vec::new()
    }
}

/// Original: 0x00B4DA50 visual setup decisions for weapon type `w` (`+0x4A4`)
/// and soldier type (`+0x4B0`).
#[derive(Clone, Debug, PartialEq)]
pub struct Visuals {
    /// frame passed to `0x00A9E290`: `(w - 4) / 60`
    pub frame: f32,
    /// also hide "_face_A" / "_face_C" (besides "saya_Double")
    pub hide_face: bool,
    pub b3bc30: bool,
    pub b3bd20: bool,
    /// meshes shown through `0x00AC9210` after hiding "hand_mac" / "hand_gun"
    pub shown: &'static [&'static str],
}

/// Original: 0x00B4DA50 (init visuals; see [`Visuals`]). Also `0x00AC8E10(1)`,
/// the 0x20012/0x2014F motion setup, `0x00AC80A0(1,1)`, `+0x82C = 5`,
/// `0x00B3BE10` always, hides "rifle_ATT" and ends with vt+0x318.
pub fn visuals_b4da50(w: i32, soldier_type: u32) -> Visuals {
    let shown: &'static [&'static str] = match w {
        4 => &["RM_hand_mac", "LM_hand_mac"],
        5 | 8 => &["RG_hand_gun", "LM_hand_mac2"],
        6 | 7 => &["RM_hand_mac", "LM_hand_mac2"],
        _ => &[],
    };
    Visuals {
        frame: (w - 4) as f32 * (1.0 / 60.0),
        hide_face: soldier_type == 0x20160,
        b3bc30: matches!(w, 4 | 5 | 8),
        b3bd20: w == 5,
        shown,
    }
}

/// Original: 0x00B4F530 prelude inputs.
#[derive(Clone, Copy, Debug, Default)]
pub struct HitPre {
    pub kind: i32,
    /// `rec[1]`
    pub dmg: i32,
    /// record byte `+0x11`
    pub b11: u8,
    /// record `+0x8C`
    pub w8c: u32,
    /// `+0x15B4`
    pub w15b4: f32,
    /// `+0x764 != 0 && 0x008E24A0(2) != 0`
    pub flag8000: bool,
}

/// Original: 0x00B4F530 prelude result.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitPreOut {
    pub dd4_or: u32,
    pub dd8_or: u32,
    pub dmg: i32,
    pub result: u32,
}

/// Original: 0x00B4F530 (partial: kind filter, flag stamps, damage zeroing and
/// result flags only; armour stripping, counters/dodges and death are not
/// ported). Returns `None` for the ignored kinds.
pub fn hit_pre_b4f530(i: &HitPre) -> Option<HitPreOut> {
    if matches!(i.kind, 0 | 1 | 2 | 0x1B0 | 0x147) {
        return None;
    }
    let dd4_or = if i.b11 > 5 { 0x0800_0000 } else { 0 };
    let dd8_or = if i.w8c & 0x1000_0000 != 0 { 0x400 } else { 0 };
    let zero = i.w15b4 > 0.0 || i.kind == 0x9D || i.w8c & 0x10 != 0;
    Some(HitPreOut {
        dd4_or,
        dd8_or,
        dmg: if zero { 0 } else { i.dmg },
        result: if i.flag8000 { 0x8001 } else { 1 },
    })
}

/// Original: 0x00B4F530 (result word and armour strip after the prelude).
#[derive(Clone, Copy, Debug, Default)]
pub struct HitFlagsIn {
    pub kind: i32,
    /// `+0x618` (current state)
    pub state: u32,
    /// prelude result (1 or 0x8001)
    pub result: u32,
    /// global `0x01BEA060 & 0x2000000`
    pub global_skip: bool,
    /// record byte `+0x8E` bit 0, with `0x00AC8120` / `0x00BDA170` not vetoing it
    pub b8e: bool,
    /// record `+0x8C`
    pub w8c: u32,
    /// `+0xDD4`
    pub dd4: u32,
    /// `+0xDDC`
    pub ddc: u32,
    /// `+0x4B0`
    pub w4b0: u32,
}

/// One armour piece the kind 0x92 hit strips.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    /// `+0xDDC` bit set once stripped
    pub bit: u32,
    /// meshes hidden through `0x00AC94E0`
    pub meshes: &'static [&'static str],
    /// effect name for `0x00AC9420` (`None`: the chest uses `0x0163D9A8`,
    /// then `0x00B34E20` and `0x00AC8D40(1)`)
    pub effect: Option<&'static str>,
    /// limb name for `0x00AC8DD0(name, 1)`
    pub limb: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HitFlagsOut {
    /// `None`: return 0 at once (kind 0xE2 in state 0xB0007)
    pub result: Option<u32>,
    /// the handler stops here (global skip or kind 0x93)
    pub done: bool,
    pub strips: Vec<Strip>,
    /// `vfunc 0x358(0x15B, +0xE90)` when `+0xDD4 & 0x1000` was clear
    pub call_358: bool,
    pub dd4_or: u32,
}

/// Original: 0x00B4F530 (the part between the prelude and the guard: early
/// return, result bits 0x40 / 0x20, kind 0x93 and the kind 0x92 armour strip).
pub fn hit_flags_b4f530(i: &HitFlagsIn) -> HitFlagsOut {
    let mut o = HitFlagsOut { result: Some(i.result), done: false, strips: vec![], call_358: false, dd4_or: 0 };
    if i.kind == 0xE2 && i.state == 0xB_0007 {
        o.result = None;
        return o;
    }
    let mut r = i.result;
    if i.global_skip {
        o.done = true;
        return o;
    }
    if i.kind == 0x93 {
        o.result = Some(0x4_0000);
        o.done = true;
        return o;
    }
    let armoured = i.dd4 & 0x1000 != 0;
    if i.b8e && armoured {
        r |= 0x40;
    }
    if i.w8c & 0x8000 != 0 && armoured {
        r = r & !0x40 | 0x20;
    }
    if i.kind == 0x92 {
        r = r & !0x40 | 0x20;
        let a = i.w4b0 == 0x2_0170;
        let all = [
            Strip { bit: 0x4_0000, meshes: if a { &["chest_vest"] } else { &[] }, effect: None, limb: None },
            Strip {
                bit: 0x8_0000,
                meshes: if a { &["R_upper_leg_shield", "R_lower_leg_shield"] } else { &["R_hip_armor", "R_leg_armor"] },
                effect: Some("_EFD003"),
                limb: Some("_R_leg_"),
            },
            Strip {
                bit: 0x10_0000,
                meshes: if a { &["L_upper_leg_shield", "L_lower_leg_shield"] } else { &["L_hip_armor", "L_leg_armor"] },
                effect: Some("_EFD004"),
                limb: Some("_L_leg_"),
            },
            Strip {
                bit: 0x20_0000,
                meshes: if a { &["L_forearm_armor1", "R_shoulder_pad"] } else { &["R_shoulder_armor"] },
                effect: Some("_EFD01"),
                limb: Some("_R_arm_"),
            },
            Strip {
                bit: 0x40_0000,
                meshes: if a { &["L_forearm_armor", "L_shoulder_pad"] } else { &["L_shoulder_armor"] },
                effect: Some("_EFD02"),
                limb: Some("_L_arm_"),
            },
        ];
        o.strips = all.into_iter().filter(|s| i.ddc & s.bit == 0).collect();
        o.call_358 = !armoured;
        o.dd4_or = 0x1000;
    }
    o.result = Some(r);
    o
}

/// Original: 0x00B522F0 (partial: the limb flag mapping applied for soldier
/// types 0x20150 / 0x20152 / 0x20170). `Err(())` means the `0x40000` bit wins
/// and `0x00AC8D40(1)` is called instead of a named part.
pub fn limb_b522f0(soldier_type: u32, ddc: u32) -> Option<Result<&'static str, ()>> {
    if !matches!(soldier_type, 0x20150 | 0x20152 | 0x20170) {
        return None;
    }
    if ddc & 0x40000 != 0 {
        return Some(Err(()));
    }
    [(0x80000, "_R_leg_"), (0x100000, "_L_leg_"), (0x200000, "_R_arm_"), (0x400000, "_L_arm_")]
        .iter()
        .find(|(bit, _)| ddc & bit != 0)
        .map(|&(_, n)| Ok(n))
}

/// Original: 0x00B50E00 countdown timers decremented by dt (`+0x910`) while
/// positive. `0x15C8` clears `0x15C4` and `0x1B34` (type 0x20170 only) clears
/// `0x1B38` once below zero.
pub const TIMERS_B50E00: [u32; 9] = [0x1088, 0x13A8, 0x15C8, 0x0FBC, 0x19D0, 0x1824, 0x19DC, 0x1978, 0x1B4C];

/// One 0x00B50E00 countdown: the new value and whether it went below zero.
pub fn countdown(v: f32, dt: f32) -> (f32, bool) {
    if v > 0.0 {
        let n = v - dt;
        (n, n < 0.0)
    } else {
        (v, false)
    }
}

/// Original: 0x00B50E00 `+0x1B60` from the `0x00AC4780` state (partial port).
pub fn alert_b50e00(state: i32) -> i32 {
    match state {
        2 => 1,
        3 | 4 => 2,
        _ => 0,
    }
}

/// Original: 0x00B51680 inputs. `timer` is `+0x15B8`, `shots` `+0x12D0`,
/// `mag` `+0x12D4`.
#[derive(Clone, Copy, Debug, Default)]
pub struct B51680In {
    pub step: i32,
    pub dt: f32,
    pub timer: f32,
    pub shots: i32,
    pub mag: i32,
}

/// Original: 0x00B51680 output.
#[derive(Clone, Debug, PartialEq)]
pub struct B51680Out {
    pub out: Out,
    pub timer: f32,
    pub shots: i32,
}

/// Original: 0x00B51680 (motion 0x44F, then three shots six frames apart:
/// `0x00EAA6E0(10)`, channel-2 motion 0x325 and `0x00B38210` at the aim bone
/// `+0x1AC0`; when done refill from the magazine, set `+0x4A0 = 6` and end
/// the state)
pub fn step_b51680(i: &B51680In) -> B51680Out {
    let mut o = Out::new(i.step);
    o.push(Eff::Copy4 { from: 0x16F4, to: 0x8F4 });
    o.push(Eff::Set(0x168C, 1));
    let (mut timer, mut shots) = (i.timer, i.shots);
    let mut run = i.step == 1;
    if i.step == 0 {
        o.push(Eff::Play { func: PLAY, id: 0x44F, blend: B_1_6, flags: 0, end: -1.0 });
        timer = 30.0;
        o.push(Eff::CallI(0x00B4_6C90, 1));
        o.step = 1;
        shots = 3;
        run = true;
    }
    if run {
        timer -= i.dt;
        if timer <= 0.0 && shots != 0 {
            o.push(Eff::CallFI(0x00EA_A6E0, 10.0, 0));
            o.push(Eff::PlayCh { ch: 2, id: 0x325, blend: 0.0, flags: 0x0800_0010, end: 0.0 });
            o.push(Eff::Call(0x00B3_8210));
            shots -= 1;
            timer = 6.0;
        }
    }
    o.push(Eff::CallFF(0x00AC_80A0, 1.0, 1.0));
    if shots == 0 && timer <= 0.0 {
        o.step += 1;
        shots = i.mag;
        o.push(Eff::SetB(0xFC0, 0));
        o.push(Eff::CallFI(0x00EA_A6E0, 10.0, 0));
        o.push(Eff::Set(0x4A0, 6));
        o.push(Eff::EndState);
    }
    o.push(Eff::Turn { a: 0.1, b: 0.0017453292, c: 0.17453292 });
    B51680Out { out: o, timer, shots }
}

/// Original: 0x00B51870 inputs. `progress` is `+0x920`.
#[derive(Clone, Copy, Debug, Default)]
pub struct B51870In {
    pub step: i32,
    pub dt: f32,
    pub progress: f32,
    /// `0x00A8C760(10) != 0`
    pub a8c760: bool,
    /// `0x00A94CE0(0) != 0` (motion finished)
    pub finished: bool,
}

const LEAP_TURN_A: f32 = 0.1;
const LEAP_TURN_B: f32 = 1.7453292e-4;

/// Original: 0x00B51870 (leap along the 0x00B4D490 curve sampled by
/// `0x00A581B0`: take-off 0x446, rise, air 0x447 with `+0x920` advancing by
/// dt*0.04 up to 1 then 2, land 0x448, end on motion finish). Returns the
/// step output and the new progress.
pub fn step_b51870(i: &B51870In) -> (Out, f32) {
    let mut o = Out::new(i.step);
    let mut p = i.progress;
    o.push(Eff::OrB(0xDB4, 2));
    let advance = |p: f32| p + i.dt * 0.04;
    let mut s = i.step;
    if s == 0 {
        o.push(Eff::Play { func: PLAY, id: 0x446, blend: B_1_30, flags: MOT, end: -1.0 });
        o.push(Eff::Copy4 { from: 0x1700, to: 0x1A40 });
        o.push(Eff::Call(0x00A8_D280));
        o.step += 1;
        s = 1;
    }
    match s {
        1 => {
            o.push(Eff::CallFF(0x00AC_80A0, 1.0, 1.0));
            if i.a8c760 {
                o.push(Eff::Call(0x00B4_D490));
                o.step += 1;
                p = 0.0;
            }
            o.push(Eff::Call(0x00A8_E880));
            o.push(Eff::Turn { a: LEAP_TURN_A, b: LEAP_TURN_B, c: 0.034906585 });
        }
        2 => {
            o.push(Eff::VtI(0x1D4, 1));
            o.push(Eff::CallFF(0x00AC_80A0, 1.0, 1.0));
            o.push(Eff::Call(0x00A5_81B0));
            p = advance(p);
            o.push(Eff::Call(0x00A8_E880));
            o.push(Eff::Turn { a: LEAP_TURN_A, b: LEAP_TURN_B, c: 0.06981317 });
            if i.finished {
                o.step += 1;
            }
        }
        3 | 4 => {
            if s == 3 {
                o.push(Eff::Play { func: PLAY, id: 0x447, blend: B_1_30, flags: 0, end: -1.0 });
                o.step += 1;
            }
            o.push(Eff::CallFF(0x00AC_80A0, 1.0, 1.0));
            o.push(Eff::Call(0x00A5_81B0));
            p = advance(p);
            if p >= 1.0 {
                o.step += 1;
            }
            o.push(Eff::Call(0x00A8_E880));
            o.push(Eff::Turn { a: LEAP_TURN_A, b: LEAP_TURN_B, c: 0.06981317 });
            // the exe advances once more unconditionally here
            o.step += 1;
        }
        5 => {
            o.push(Eff::CallFF(0x00AC_80A0, 1.0, 1.0));
            o.push(Eff::Call(0x00B4_D490));
            o.push(Eff::Call(0x00A5_81B0));
            p = advance(p);
            if p >= 2.0 {
                o.step += 1;
                p = 2.0;
            }
            o.push(Eff::Call(0x00A7_C7F0));
            o.push(Eff::Call(0x00A7_C940));
            o.push(Eff::Call(0x00C6_2C50));
        }
        6 | 7 => {
            if s == 6 {
                o.push(Eff::Play { func: PLAY, id: 0x448, blend: B_1_30, flags: MOT, end: -1.0 });
                o.step += 1;
            }
            o.push(Eff::CallFF(0x00AC_80A0, 1.0, 1.0));
            if i.finished {
                o.push(Eff::EndState);
            }
        }
        _ => {}
    }
    (o, p)
}

/// Original: 0x00B52220 (after `0x00AC2080(0)` refills the hit list at
/// `+0x67C`, pick the record with the highest `rec[1]`, skipping kind 0x147;
/// strict `>` from -1, so the first of equal priorities wins). Input is
/// `(kind, priority)` per record; the chosen record goes to `0x00A8E5D0` when
/// `+0x8D0` and two record fields are set, else to `0x00B4C3F0`.
pub fn pick_b52220(recs: &[(i32, i32)]) -> Option<usize> {
    let mut best = -1;
    let mut idx = None;
    for (n, &(kind, prio)) in recs.iter().enumerate() {
        if kind != 0x147 && best < prio {
            best = prio;
            idx = Some(n);
        }
    }
    idx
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

    #[test]
    fn attach_slots() {
        let a = attach_b4c8d0(0, 0x30070, 9, None).unwrap();
        assert_eq!((a.field, a.kind, a.func), (W_MAIN, 7, 0x00B3_A190));
        let a = attach_b4c8d0(2, 0x30080, 0, Some(5)).unwrap();
        assert_eq!((a.field, a.kind, a.func), (W_MAIN, 5, 0x00B3_A480));
        let a = attach_b4c8d0(2, 0x1, 0, Some(5)).unwrap();
        assert_eq!((a.field, a.kind), (W_SUB, 3));
        assert_eq!(attach_b4c8d0(4, 0, 0xD, None).unwrap().func, 0x00B3_AA30);
        assert_eq!(attach_b4c8d0(1, 0, 0, None), None);
    }

    #[test]
    fn spawn_ids() {
        assert_eq!(blade_id_b4d020(0x20152), 0x30070);
        assert_eq!(effs_b4d020(0, false).len(), 3);
        assert_eq!(assault_id_b4d140(0x20160), 0x30042);
        assert_eq!(effs_b4d140(0, false, true).len(), 2);
        assert_eq!(effs_b4d360(true)[1], Eff::CallI(0x00B3_ABA0, 1));
        assert_eq!(effs_b4ccb0(false).len(), 1);
        assert_eq!(dispatch_b52690(6).len(), 3);
        assert!(dispatch_b52690(4).is_empty());
        assert_eq!(effs_b4d9a0(true, 0x16, true, true).len(), 3);
    }

    #[test]
    fn curve_and_visuals() {
        let c = curve_ctrl_b4d490([0.0, 0.0, 0.0], [0.0, 0.0, 30.0], 30.0, 3.0);
        assert_eq!(c, [0.0, 10.0, 10.0]);
        let v = visuals_b4da50(5, 0x20160);
        assert!(v.hide_face && v.b3bc30 && v.b3bd20);
        assert_eq!(v.shown, &["RG_hand_gun", "LM_hand_mac2"]);
    }

    #[test]
    fn hit_and_limbs() {
        let h = HitPre { kind: 0x9D, dmg: 50, b11: 6, w8c: 0x1000_0000, ..Default::default() };
        let o = hit_pre_b4f530(&h).unwrap();
        assert_eq!((o.dmg, o.dd4_or, o.dd8_or, o.result), (0, 0x0800_0000, 0x400, 1));
        assert_eq!(hit_pre_b4f530(&HitPre { kind: 2, ..Default::default() }), None);
        assert_eq!(limb_b522f0(0x20170, 0x200000), Some(Ok("_R_arm_")));
        assert_eq!(limb_b522f0(0x20170, 0x40000 | 0x80000), Some(Err(())));
        assert_eq!(limb_b522f0(0x20010, 0x80000), None);
    }

    #[test]
    fn hit_flags() {
        let base = HitFlagsIn { result: 1, ..Default::default() };
        assert_eq!(hit_flags_b4f530(&HitFlagsIn { kind: 0xE2, state: 0xB_0007, ..base }).result, None);
        let o = hit_flags_b4f530(&HitFlagsIn { kind: 0x93, ..base });
        assert_eq!((o.result, o.done), (Some(0x4_0000), true));
        let o = hit_flags_b4f530(&HitFlagsIn { kind: 5, b8e: true, dd4: 0x1000, ..base });
        assert_eq!(o.result, Some(0x41));
        let o = hit_flags_b4f530(&HitFlagsIn { kind: 0x92, ddc: 0x4_0000 | 0x20_0000, ..base });
        assert_eq!(o.result, Some(0x21));
        assert_eq!(o.strips.iter().map(|s| s.bit).collect::<Vec<_>>(), vec![0x8_0000, 0x10_0000, 0x40_0000]);
        assert_eq!(o.strips[0].meshes, &["R_hip_armor", "R_leg_armor"]);
        assert!(o.call_358);
        assert_eq!(o.dd4_or, 0x1000);
    }

    #[test]
    fn tick_parts() {
        assert_eq!(countdown(0.5, 1.0), (-0.5, true));
        assert_eq!(countdown(0.0, 1.0), (0.0, false));
        assert_eq!(alert_b50e00(4), 2);
        assert_eq!(pick_b52220(&[(0x147, 9), (3, 2), (4, 2), (5, 1)]), Some(1));
        assert_eq!(pick_b52220(&[]), None);
    }

    #[test]
    fn burst_and_leap() {
        let o = step_b51680(&B51680In { step: 0, dt: 1.0, ..Default::default() });
        assert_eq!((o.out.step, o.timer, o.shots), (1, 29.0, 3));
        let o = step_b51680(&B51680In { step: 1, dt: 1.0, timer: 0.5, shots: 0, mag: 3 });
        assert_eq!((o.out.step, o.shots), (2, 3));
        assert!(o.out.effs.contains(&Eff::EndState));
        let (o, p) = step_b51870(&B51870In { step: 5, dt: 30.0, progress: 1.5, ..Default::default() });
        assert_eq!((o.step, p), (6, 2.0));
        let (o, _) = step_b51870(&B51870In { step: 1, a8c760: true, progress: 0.7, ..Default::default() });
        assert_eq!(o.step, 2);
    }
}
