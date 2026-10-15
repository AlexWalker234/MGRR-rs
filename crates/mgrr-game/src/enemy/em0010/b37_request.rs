//! Em0010 soldier block `0x00B37C80..0x00B3BE10`: request dispatch, box-mode
//! enter/leave and the UI-spawn parameter blocks. Engine calls come back as values.

use super::eff::*;

/// Which virtual call `0x00B37C80` makes.
#[derive(Clone, Debug, PartialEq)]
pub enum Dispatch37 {
    /// vt+0x1AC with `(*(req+0x144), req, *(req+0x12C), copy_of_req+0x40..0x80 + req+0x100..0x10C)`
    Vt1ac { a: u32, c: u32, pos: [u32; 3] },
    /// vt+0x1A8 with `(req, param_3, this)`
    Vt1a8,
}

/// Original: 0x00B37C80 (request dispatch on the short at `req+0x84`)
///
/// Takes the 0x40-byte matrix at `req+0x40` and the vector at `req+0x100`; when the
/// short at `+0x84` is -1 the 0x1AC call gets them, otherwise 0x1A8 is called.
pub fn dispatch_b37c80(s84: i16, w144: u32, w12c: u32, pos: [u32; 3]) -> Dispatch37 {
    if s84 == -1 {
        Dispatch37::Vt1ac { a: w144, c: w12c, pos }
    } else {
        Dispatch37::Vt1a8
    }
}

/// (In the box-mode loops `Eff::ObjSetF { ptr: 0, off, val }` stands for a 32-bit store at
/// `off` in the entry array of the `0x00AC89D0` object; `val` carries the raw word.)
/// Inputs of the box-mode functions: whether `this+0x764` is set and the
/// answers of `0x00AC89D0`.
#[derive(Clone, Copy, Debug, Default)]
pub struct BoxIn {
    pub w764: bool,
    pub ac89d0_set: bool,
    /// short at `*(0x00AC89D0()) + 0x32C` (entry count; entries are 0x560 bytes)
    pub count: i16,
}

/// Original: 0x00B3B6F0 (partial: the head sets, the `Em0010_Box` spawn block with the
/// `CardboardSlashSlot` allocation is not ported; the tail clears `+0x460` of each entry
/// and requests 0xC0000)
pub fn box_enter_tail_b3b6f0(i: &BoxIn) -> Vec<Eff> {
    let mut v = vec![Eff::CallI(0x00A8_EDF0, 1), Eff::Set(0x19AC, 1), Eff::Set(0x19B0, 0), Eff::Set(0x19B4, 0), Eff::Set(0x19C4, 1)];
    v.push(Eff::CallI(0x00AC_8E10, 1));
    v.push(Eff::Call(0x00A9_34C0));
    v.push(Eff::CallI(0x00AC_8B20, 0));
    if i.w764 {
        v.push(Eff::CallF(0x008E_49E0, 1.0));
        v.push(Eff::Call(0x008E_3C10));
    }
    v.push(Eff::Set(0x19C0, 0));
    if i.ac89d0_set {
        for k in 0..i.count.max(0) as u32 {
            v.push(Eff::ObjSetF { ptr: 0, off: 0x460 + k * 0x560, val: 0.0 });
        }
    }
    v.push(Eff::RequestArg(0xC_0000, 0));
    v
}

/// Original: 0x00B3B8F0 (box-mode leave: request 0xC0001, flag writes, entry state 2)
pub fn box_leave_b3b8f0(i: &BoxIn, mute_key_missing: bool) -> Vec<Eff> {
    let mut v = vec![Eff::Request(0xC_0001), Eff::Set(0x19AC, 0), Eff::Set(0x19B4, 1)];
    v.push(Eff::Call(0x00AC_9420));
    v.push(Eff::Call(0x00B3_4C00));
    if i.w764 {
        v.push(Eff::Call(0x008E_6D00));
    }
    if mute_key_missing {
        // 0x0094EA60(0xdeadbeef, byte+0xBA8) == 0: 0x00951D60, 0x0094EA80, 0x00CC1250(2, ..), 0x0094EA90
        v.push(Eff::Call(0x0095_1D60));
        v.push(Eff::Call(0x0094_EA80));
        v.push(Eff::Call(0x00CC_1250));
        v.push(Eff::Call(0x0094_EA90));
    }
    if i.ac89d0_set {
        for k in 0..i.count.max(0) as u32 {
            v.push(Eff::ObjSetF { ptr: 0, off: 0x460 + k * 0x560, val: f32::from_bits(2) });
        }
    }
    v.push(Eff::Call(0x00B3_4E20));
    v
}

/// Parameter block the three UI spawners (`Em0010UIKnife`, `Em0010UIGun`, `Em0010UIHako`)
/// pass to `0x00A82090`.
#[derive(Clone, Debug, PartialEq)]
pub struct UiSpawn {
    pub name: &'static str,
    pub kind: u32,
    /// word 0 of the block (always 100)
    pub w0: u32,
    /// `this+0x50..0x5C`
    pub pos: [u32; 3],
    /// `this+0x90`
    pub w90: u32,
    /// `this+0x94, 0x98`
    pub w94_98: [u32; 2],
}

fn ui(name: &'static str, kind: u32, this: &[u32]) -> UiSpawn {
    // `this` is indexed by byte offset / 4
    UiSpawn {
        name,
        kind,
        w0: 100,
        pos: [this[0x50 / 4], this[0x54 / 4], this[0x58 / 4]],
        w90: this[0x90 / 4],
        w94_98: [this[0x94 / 4], this[0x98 / 4]],
    }
}

/// Original: 0x00B3BC30 (partial: spawn block of `Em0010UIKnife`, kind 0x30030; the
/// follow-up calls with `param_3 * 0x0163BB98` are not ported)
pub fn ui_knife_b3bc30(this: &[u32]) -> UiSpawn {
    ui("Em0010UIKnife", 0x30030, this)
}

/// Original: 0x00B3BD20 (partial: spawn block of `Em0010UIGun`, kind 0x30020)
pub fn ui_gun_b3bd20(this: &[u32]) -> UiSpawn {
    ui("Em0010UIGun", 0x30020, this)
}

/// Original: 0x00B3BE10 (partial: spawn block of `Em0010UIHako`, kind 0x21000)
pub fn ui_hako_b3be10(this: &[u32]) -> UiSpawn {
    ui("Em0010UIHako", 0x21000, this)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatch() {
        assert_eq!(dispatch_b37c80(-1, 1, 2, [3, 4, 5]), Dispatch37::Vt1ac { a: 1, c: 2, pos: [3, 4, 5] });
        assert_eq!(dispatch_b37c80(3, 1, 2, [0; 3]), Dispatch37::Vt1a8);
    }

    #[test]
    fn box_modes() {
        let i = BoxIn { w764: true, ac89d0_set: true, count: 2 };
        let e = box_enter_tail_b3b6f0(&i);
        assert_eq!(e.last(), Some(&Eff::RequestArg(0xC_0000, 0)));
        assert_eq!(e.iter().filter(|x| matches!(x, Eff::ObjSetF { .. })).count(), 2);
        let l = box_leave_b3b8f0(&i, true);
        assert_eq!(l[0], Eff::Request(0xC_0001));
        assert_eq!(l.last(), Some(&Eff::Call(0x00B3_4E20)));
    }

    #[test]
    fn ui_blocks() {
        let mut t = vec![0u32; 0x40];
        t[0x50 / 4] = 7;
        t[0x98 / 4 - 0] = 9;
        let t: Vec<u32> = t.into_iter().chain(std::iter::repeat(0).take(0x40)).collect();
        let mut t = t;
        t[0x50 / 4] = 7;
        t[0x98 / 4] = 9;
        let u = ui_gun_b3bd20(&t);
        assert_eq!((u.name, u.kind, u.pos[0], u.w94_98[1]), ("Em0010UIGun", 0x30020, 7, 9));
        assert_eq!(ui_knife_b3bc30(&t).kind, 0x30030);
        assert_eq!(ui_hako_b3be10(&t).kind, 0x21000);
    }
}
