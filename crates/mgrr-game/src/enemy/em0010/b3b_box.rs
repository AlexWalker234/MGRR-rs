//! Em0010 cardboard-box hide entry, the knife / gun / box UI icons, and the hide-state tick
//! and state machine (block `0x00B3B6F0..0x00B3D760`). Engine calls come back as `Eff`
//! values in call order; engine query results and exe globals are inputs.

use super::eff::*;

/// Inputs of `0x00B3B6F0`. Field names are byte offsets on the soldier.
#[derive(Clone, Debug, Default)]
pub struct BoxHideIn {
    /// `+0x4F0`
    pub f4f0: u32,
    /// result of `0x00A82090("Em0010_Box", 0x21000, info)` (0 = not created)
    pub box_obj: u32,
    /// result of `0x00A7C8A0` (0 = none)
    pub held: u32,
    /// `0x00DD6D80(&0x01B351DC)` result
    pub held_class: bool,
    /// the 8-byte `CardboardSlashSlot` allocated by `0x00DD3500`
    pub slot: u32,
    /// `*0x009F8B60()`
    pub r9f8b60: i32,
    /// `+0x764`
    pub f764: u32,
    /// entries of the `0x00AC89D0` object: pointer at `+0x328`, count = short at `+0x32C`
    pub list: Option<(u32, u16)>,
}

/// Original: 0x00B3B6F0. Hide-in-box entry: sets the box flags (`+0x19AC`=1, `+0x19B0`=0,
/// `+0x19B4`=0, `+0x19C4`=1), creates "Em0010_Box" (info word 2 = 1) and attaches it, marks
/// the held object (`+0x7C8`=1), registers a `CardboardSlashSlot` at `+0x19BC` with
/// `0x00D89EC0(0x16, slot)`, hides the hand weapons, clears `+0x460` on every `0x00AC89D0`
/// entry (stride 0x560) and requests `0xC0000`.
pub fn box_hide_b3b6f0(i: &BoxHideIn) -> Vec<Eff> {
    let mut v = vec![
        Eff::CallI(0x00A8_EDF0, 1),
        Eff::Set(0x19AC, 1),
        Eff::Set(0x19B0, 0),
        Eff::Set(0x19B4, 0),
        Eff::Set(0x19C4, 1),
        Eff::CallI(0x00AC_8E10, 1),
        Eff::Call(0x00A9_34C0),
        Eff::CallI(0x00AC_94E0, 0x016A_0E40),
        Eff::CallI(0x00AC_8B20, 0),
        Eff::Call(0x0040_B190),
        Eff::CallStrI(0x00A8_2090, "Em0010_Box", 0x21000),
    ];
    if i.box_obj != 0 {
        v.push(Eff::CallN(0x00AC_8AD0, vec![1, i.f4f0 as i32, i.box_obj as i32, 0, -1, -1]));
        v.push(Eff::Call(0x00A7_C8A0));
        v.push(Eff::PSet(0x7C8, 1));
        if i.held != 0 {
            v.push(Eff::ObjVtI { ptr: i.held, vt: 4, arg: 0x01B3_51DC });
            if i.held_class {
                v.push(Eff::Call(0x00A7_C7F0));
                v.push(Eff::Call(0x00A7_C940));
                v.push(Eff::Call(0x00A7_C960));
            }
        }
    }
    v.extend([
        Eff::CallN(0x00DD_3500, vec![8, 0x01B7_BD48]),
        Eff::Set(0x19BC, i.slot),
        Eff::CallN(0x00D8_9EC0, vec![0x16, i.slot as i32]),
        Eff::Call(0x009F_8B60),
        Eff::CallI(0x00A7_C800, i.r9f8b60),
        Eff::Call(0x009F_8AE0),
        Eff::Call(0x00A9_34C0),
        Eff::CallN(0x00C4_D1A0, vec![i.f4f0 as i32, 0]),
        Eff::CallStr(0x00AC_9420, "hand_mac"),
        Eff::CallStr(0x00AC_94E0, "hand_gun"),
    ]);
    if i.f764 != 0 {
        v.push(Eff::CallF(0x008E_49E0, 1.0));
        v.push(Eff::Call(0x008E_3C10));
    }
    v.push(Eff::Set(0x19C0, 0));
    v.push(Eff::Call(0x00AC_89D0));
    if let Some((base, n)) = i.list {
        for k in 0..n as u32 {
            v.push(Eff::ObjSetF { ptr: base + k * 0x560, off: 0x460, val: 0.0 });
        }
    }
    v.push(Eff::Request(0xC0000));
    v
}

/// The three UI icons spawned over a soldier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiIcon {
    /// `0x00B3BC30`
    Knife,
    /// `0x00B3BD20`
    Gun,
    /// `0x00B3BE10`
    Hako,
}

impl UiIcon {
    pub fn name(self) -> &'static str {
        match self {
            UiIcon::Knife => "Em0010UIKnife",
            UiIcon::Gun => "Em0010UIGun",
            UiIcon::Hako => "Em0010UIHako",
        }
    }
    pub fn id(self) -> i32 {
        match self {
            UiIcon::Knife => 0x30030,
            UiIcon::Gun => 0x30020,
            UiIcon::Hako => 0x21000,
        }
    }
}

/// Spawn info block handed to `0x00A82090`: word 0 = 100, position = `this+0x50..0x58`,
/// rotation = `this+0x90..0x98`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IconInfo {
    pub word0: i32,
    pub pos: [f32; 3],
    pub rot: [f32; 3],
}

/// Original: 0x00B3BC30 / 0x00B3BD20 / 0x00B3BE10 (one body, different name and id).
/// `obj` = the `0x00A82090` result; `g_bb98` = the global at `0x0163BB98`. When created, the
/// icon is attached to bone `p2` with `0x00A7C8A0` and `0x00A9E290`, both taking
/// `(p2, 0, 0, 1.0, 0x8000000, p3 * g_bb98, 0)` (floats passed as their bit patterns).
pub fn ui_icon(
    icon: UiIcon,
    p2: i32,
    p3: f32,
    pos: [f32; 3],
    rot: [f32; 3],
    obj: u32,
    g_bb98: f32,
) -> (IconInfo, Vec<Eff>) {
    let info = IconInfo { word0: 100, pos, rot };
    let mut v = vec![Eff::Call(0x0040_B190), Eff::CallStrI(0x00A8_2090, icon.name(), icon.id())];
    if obj != 0 {
        let args =
            vec![p2, 0, 0, 1.0f32.to_bits() as i32, MOT as i32, (p3 * g_bb98).to_bits() as i32, 0];
        v.push(Eff::Call(0x00A7_C7F0));
        v.push(Eff::Call(0x00A7_C960));
        v.push(Eff::CallN(0x00A7_C8A0, args.clone()));
        v.push(Eff::CallN(0x00A9_E290, args));
        v.push(Eff::Update);
    }
    (info, v)
}

/// Original: 0x00B3D700. Box-state tick: vt+0x1F0(0) while `w5D9 == 0`; when
/// `0x00A8CAC0() == 3` and vt+0x320(`[0x0163B71C]`) (`vt320`) holds, request `0xA0009`.
pub fn box_tick_b3d700(w5d9: i32, a8cac0: i32, vt320: bool) -> Vec<Eff> {
    let mut v = vec![];
    if w5d9 == 0 {
        v.push(Eff::VtI(0x1F0, 0));
    }
    if a8cac0 == 3 && vt320 {
        v.push(Eff::Request(0xA0009));
    }
    v
}

/// Inputs of `0x00B3D760` (`wNNN` = word index). `p53`, `p52`, `p48`, `p47` are the results
/// of `0x00AC85C0(5, 0x53)` etc.; `g_*` are exe globals.
#[derive(Clone, Debug, Default)]
pub struct BoxStateIn {
    pub w187: i32,
    pub ac82f0: bool,
    pub w300: i32,
    pub w5d2: u8,
    pub w186: u32,
    pub w1d9: i32,
    pub a94ce0: bool,
    pub vt320: bool,
    pub p53: i32,
    pub p52: i32,
    pub p48: i32,
    pub p47: i32,
    /// `[0x0163CF70]`
    pub g_cf70: f32,
    /// `[0x0163B728]`
    pub g_b728: f32,
    /// `[0x0163B73C]`
    pub g_b73c: f32,
}

/// Original: 0x00B3D760. Box state machine on `w187`. Sets bit 8 of byte `w36D`. Step 0 plays
/// the enter motion (`0x54C` for the `0x20170` variant, else `0x1A7`), picks the timers
/// `w225`/`w289` (`0x53`/`0x52` for request `0xA0012`, else `0x48`/`0x47`), sets `w288`, and
/// runs the step-1 tail (advance when `0x00A94CE0(0)`, then update). Step 2 plays the exit
/// motion (`0x54D` / `0x1A8`) and falls into step 3: update, and request `0xA0009` when
/// vt+0x320(`[0x0163B71C]`) holds.
pub fn box_state_b3d760(i: &BoxStateIn) -> Out {
    let mut o = Out::new(i.w187);
    o.push(Eff::OrB(0x36D * 4, 8));
    let variant = i.w300 == 0x20170;
    let tail = |o: &mut Out| {
        if i.a94ce0 {
            o.step += 1;
        }
        o.push(Eff::Update);
    };
    match i.w187 {
        0 => {
            let blend = if i.ac82f0 { i.g_cf70 } else { 0.0 };
            let id = if variant { 0x54C } else { 0x1A7 };
            let flags = if i.w5d2 & 1 != 0 { 0x0800_0040 } else { MOT };
            o.push(Eff::Play { func: PLAY, id, blend, flags, end: i.g_b73c });
            o.step += 1;
            let (a, b) = if i.w186 == 0xA0012 { (i.p53, i.p52) } else { (i.p48, i.p47) };
            o.push(Eff::Set(0x225 * 4, a as u32));
            o.push(Eff::Set(0x289 * 4, b as u32));
            o.push(Eff::Set(0x288 * 4, 1));
            if i.w1d9 != 0 {
                o.push(Eff::Call(0x008E_6D00));
            }
            o.push(Eff::Call(0x00B3_0B70));
            o.push(Eff::VtGlobal(0x220, 0x0163_D498));
            tail(&mut o);
        }
        1 => tail(&mut o),
        2 | 3 => {
            if i.w187 == 2 {
                let id = if variant { 0x54D } else { 0x1A8 };
                o.push(Eff::Play { func: PLAY, id, blend: i.g_b728, flags: 0, end: i.g_b73c });
                o.step += 1;
            }
            o.push(Eff::Update);
            if i.vt320 {
                o.push(Eff::Request(0xA0009));
            }
        }
        _ => {}
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_hide_full() {
        let i = BoxHideIn {
            f4f0: 7,
            box_obj: 0x1000,
            held: 0x2000,
            held_class: true,
            slot: 0x3000,
            r9f8b60: 4,
            f764: 1,
            list: Some((0x5000, 2)),
        };
        let v = box_hide_b3b6f0(&i);
        assert_eq!(v[10], Eff::CallStrI(0x00A8_2090, "Em0010_Box", 0x21000));
        assert!(v.contains(&Eff::PSet(0x7C8, 1)));
        assert!(v.contains(&Eff::Call(0x00A7_C940)));
        assert!(v.contains(&Eff::Set(0x19BC, 0x3000)));
        assert!(v.contains(&Eff::ObjSetF { ptr: 0x5560, off: 0x460, val: 0.0 }));
        assert!(v.contains(&Eff::CallF(0x008E_49E0, 1.0)));
        assert_eq!(*v.last().unwrap(), Eff::Request(0xC0000));
    }

    #[test]
    fn box_hide_no_box() {
        let v = box_hide_b3b6f0(&BoxHideIn::default());
        assert!(!v.contains(&Eff::PSet(0x7C8, 1)));
        assert!(!v.iter().any(|e| matches!(e, Eff::ObjSetF { .. })));
        assert!(!v.contains(&Eff::Call(0x008E_3C10)));
    }

    #[test]
    fn icons() {
        let (info, v) = ui_icon(UiIcon::Gun, 3, 2.0, [1.0; 3], [0.5; 3], 9, 0.25);
        assert_eq!(info.word0, 100);
        assert_eq!(v[1], Eff::CallStrI(0x00A8_2090, "Em0010UIGun", 0x30020));
        assert_eq!(v.len(), 7);
        if let Eff::CallN(_, a) = &v[4] {
            assert_eq!(f32::from_bits(a[5] as u32), 0.5);
        } else {
            panic!();
        }
        let (_, v) = ui_icon(UiIcon::Hako, 3, 2.0, [0.0; 3], [0.0; 3], 0, 0.25);
        assert_eq!(v.len(), 2);
        assert_eq!(UiIcon::Knife.id(), 0x30030);
    }

    #[test]
    fn tick() {
        assert_eq!(box_tick_b3d700(0, 3, true), vec![Eff::VtI(0x1F0, 0), Eff::Request(0xA0009)]);
        assert!(box_tick_b3d700(1, 2, true).is_empty());
    }

    #[test]
    fn state_steps() {
        let mut i =
            BoxStateIn { w300: 0x20170, w186: 0xA0012, p53: 5, a94ce0: true, ..Default::default() };
        let o = box_state_b3d760(&i);
        assert_eq!(o.step, 2);
        assert!(matches!(o.effs[1], Eff::Play { id: 0x54C, flags: MOT, .. }));
        assert!(o.effs.contains(&Eff::Set(0x225 * 4, 5)));
        assert_eq!(*o.effs.last().unwrap(), Eff::Update);
        i.w187 = 2;
        i.vt320 = true;
        let o = box_state_b3d760(&i);
        assert_eq!(o.step, 3);
        assert!(matches!(o.effs[1], Eff::Play { id: 0x54D, .. }));
        assert_eq!(*o.effs.last().unwrap(), Eff::Request(0xA0009));
        i.w187 = 5;
        assert_eq!(box_state_b3d760(&i).effs.len(), 1);
    }
}
