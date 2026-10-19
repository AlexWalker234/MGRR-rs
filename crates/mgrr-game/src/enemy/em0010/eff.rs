//! Shared effect list for the Em0010 soldier state functions in the
//! `0x00B3EBE0..0x00B48F90` range. Engine calls and field writes come back as
//! values, in call order; offsets are byte offsets into the object.

/// `0x00AA4080` motion play (the default `func`).
pub const PLAY: u32 = 0x00AA_4080;
/// Motion flag used by most of the soldier steps.
pub const MOT: u32 = 0x0800_0000;

pub const B_1_30: f32 = 0.033333335;
pub const B_2_15: f32 = 0.13333334;
pub const B_1_6: f32 = 0.16666667;
pub const B_1_12: f32 = 0.083333336;

#[derive(Clone, Debug, PartialEq)]
pub enum Eff {
    /// motion play call (`0x00AA4080`, or `0x00AA4120` for `func`)
    Play { func: u32, id: i32, blend: f32, flags: u32, end: f32 },
    /// `0x00AC80A0(1,1)` per-frame update
    Update,
    /// `0x00B39F00(id,0,0,0)` state request
    Request(u32),
    /// `0x00B39F00(id,arg,0,0)`
    RequestArg(u32, i32),
    /// vt+0x34C
    EndState,
    /// vt+0x308 turn toward target, fourth argument 0
    Turn { a: f32, b: f32, c: f32 },
    Call(u32),
    CallI(u32, i32),
    CallF(u32, f32),
    /// virtual call by vtable offset
    Vt(u32),
    VtI(u32, i32),
    VtF(u32, f32),
    Set(u32, u32),
    SetF(u32, f32),
    Or(u32, u32),
    And(u32, u32),
    /// four consecutive words copied
    Copy4 { from: u32, to: u32 },
    /// float write through an object pointer held at `ptr`
    ObjSetF { ptr: u32, off: u32, val: f32 },
    /// call with a list of plain integer arguments (data addresses count as integers)
    CallN(u32, Vec<i32>),
    /// call whose first argument is a float and second an int
    CallFI(u32, f32, i32),
    /// call whose first argument is a string literal
    CallStr(u32, &'static str),
    /// byte store
    SetB(u32, u8),
    /// byte OR
    OrB(u32, u8),
    /// 16-bit store
    Set16(u32, u16),
    /// `0x00A9F600(-1,0,0,ch,0,id,blend,flags)` layered motion
    Layer { ch: i32, id: i32, blend: f32, flags: u32 },    /// 32-bit store into the held weapon object (the result of `0x00A7C8A0`)
    PSet(u32, u32),
    /// virtual call (no arguments) on the object pointer stored at `ptr`
    ObjVt { ptr: u32, vt: u32 },
    /// virtual call with one int argument on the object pointer stored at `ptr`
    ObjVtI { ptr: u32, vt: u32, arg: i32 },
    /// call whose single argument is the address `this + off`
    CallAt(u32, u32),
    /// vt+0x308 turn with all four arguments
    Turn4 { a: f32, b: f32, c: f32, d: f32 },
    /// call whose single argument is the pointer stored at `ptr` plus `add`
    CallPtrPlus { func: u32, ptr: u32, add: u32 },
    /// `0x00AA4080` motion play with an explicit end frame and playback speed
    PlaySpeed { id: i32, blend: f32, flags: u32, end: f32, speed: f32 },
    /// virtual call (no arguments) on the held object of the `slot`-th
    /// `0x00A81330` / `0x00A7C8A0` pair in the function
    HeldVt { slot: u8, vt: u32 },
    /// as `HeldVt`, one int argument
    HeldVtI { slot: u8, vt: u32, arg: i32 },
    /// call whose first argument is a string literal and second an int
    CallStrI(u32, &'static str, i32),
    /// call with a string literal, a float and two ints
    CallStrFII(u32, &'static str, f32, i32, i32),
    /// call with two ints, a float and an int
    CallIIFI(u32, i32, i32, f32, i32),
    /// four words copied from `*(this+ptr)+from..` to `this+to..`
    PtrCopy4 { ptr: u32, from: u32, to: u32 },
    /// `0x00AA4080(id, ch, blend, 1.0, flags, end, 1.0)` on a non-zero motion channel
    PlayCh { ch: i32, id: i32, blend: f32, flags: u32, end: f32 },
    /// call with two float arguments
    CallFF(u32, f32, f32),
    /// `words` 32-bit words copied from the exe data block at `src` to the object pointed to
    /// by the word at `this+dst_ptr`
    CopyData { src: u32, dst_ptr: u32, words: u32 },
    /// four words copied from `this+from..` into the held object (result of the `slot`-th
    /// `0x00A81330` / `0x00A7C8A0` pair) at `to..`
    HeldCopy4 { slot: u8, from: u32, to: u32 },
    /// call whose arguments are the address `this + off` and an int
    CallAtI(u32, u32, i32),
    /// call with three floats and two ints
    CallFFFII(u32, f32, f32, f32, i32, i32),
    /// float added to the float field at `off`
    AddF(u32, f32),
    /// call with an int and the address `this + off`
    CallIAt(u32, i32, u32),
    /// virtual call `vt(held object or 0, incoming hit info, arg)`
    VtObjInfoI(u32, i32),
    /// virtual call with two int arguments
    VtII(u32, i32, i32),
    /// virtual call with an int and the address `this + off`
    VtIAt(u32, i32, u32),
    /// call with an int and the held object pointer (result of `0x00A81330` / `0x00A7C8A0`)
    CallIHeld(u32, i32),
    /// non-virtual call (no arguments) with `ECX` = the object pointer stored at `ptr`
    ObjCall { ptr: u32, func: u32 },
    /// as `ObjCall`, one int argument
    ObjCallI { ptr: u32, func: u32, arg: i32 },
    /// as `ObjCall`, one float argument
    ObjCallF { ptr: u32, func: u32, arg: f32 },
    /// call with `ECX` = the fixed global `ecx` and the current values of the
    /// fields at `fields` as arguments, in order
    CallGlobalFields { ecx: u32, func: u32, fields: Vec<u32> },
    /// `|=` into field `off` of the object returned by the earlier call to `func`
    RetObjOr { func: u32, off: u32, val: u32 },
    /// `&=` into field `off` of the object returned by the earlier call to `func`
    RetObjAnd { func: u32, off: u32, val: u32 },
    /// virtual call (no arguments) on the object returned by `func`
    RetVt { func: u32, vt: u32 },
    /// call (no arguments) with `ECX` = the address `this + off`
    CallOnField(u32, u32),
    /// pose copy from the held object: `0x00A8CE90` on it, then yaw/position into
    /// `+0x94` / `+0x50..0x5C` (see `b47_armor::held_pose`)
    HeldPose,
    /// virtual call with any number of int arguments
    VtN(u32, Vec<i32>),
    /// call with the current values of the fields at the given byte offsets, in order
    CallFields(u32, Vec<u32>),
    /// call with an int and the 4-byte value of the exe global at `global`
    CallIGlobal(u32, i32, u32),
    /// virtual call with the 4-byte value of the exe global at `global`
    VtGlobal(u32, u32),
    /// virtual call with any number of int arguments on the object pointer stored at `ptr`
    ObjVtN { ptr: u32, vt: u32, args: Vec<i32> },
    /// call whose single argument is the held object pointer (result of
    /// `0x00A81330` / `0x00A7C8A0`), or 0 when there is none
    CallHeld(u32),
    /// call with int arguments where `args[slot]` is replaced by the held
    /// object pointer (`off == None`) or the 4-byte value at its field `off`
    CallNHeld { func: u32, args: Vec<i32>, slot: u8, off: Option<u32> },
}

pub fn play(id: i32, blend: f32, flags: u32) -> Eff {
    Eff::Play { func: PLAY, id, blend, flags, end: -1.0 }
}

/// Result of a step function: the new `+0x61C` and the effects in order.
#[derive(Clone, Debug, PartialEq)]
pub struct Out {
    pub step: i32,
    pub effs: Vec<Eff>,
}

impl Out {
    pub fn new(step: i32) -> Out {
        Out { step, effs: Vec::new() }
    }
    pub fn push(&mut self, e: Eff) {
        self.effs.push(e);
    }
}

/// The shared "group cast hit" tail: `0x00A81330`, `0x00A7C7F0`, `0x00A7C960`,
/// then state request 6 (also the whole body of `0x00B3FB60`).
pub fn cast_react() -> Vec<Eff> {
    vec![Eff::Call(0x00A8_1330), Eff::Call(0x00A7_C7F0), Eff::Call(0x00A7_C960), Eff::Request(6)]
}

/// Squared distance between two points.
pub fn dist2(a: [f32; 3], b: [f32; 3]) -> f32 {
    let (x, y, z) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    x * x + y * y + z * z
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dist() {
        assert_eq!(dist2([0.0, 0.0, 0.0], [1.0, 2.0, 2.0]), 9.0);
        assert_eq!(cast_react().last(), Some(&Eff::Request(6)));
    }
}
