//! Shared default virtual bodies ("Small functions: shared default virtuals").
//!
//! The exe fills vtable slots of many classes (the cObj family such as
//! AnimFlagObj / ArmThrowObj, Pl0000, BehaviorEmBase, lib::Archive,
//! MainUpdateForPauseSlot, ContentCheckFrameBase, cUIPrimWorkBase, ...) with
//! tiny defaults: empty bodies, constant returns, single field getters and
//! tail calls into another slot of the same object.  Byte-identical bodies
//! share one Rust function here; the stack arguments that `__thiscall`
//! `RET n` pops are kept as ignored parameters so the arity matches.
#![allow(dead_code)]

// ---------------------------------------------------------------------------
// Empty bodies
// ---------------------------------------------------------------------------

/// Original: 0x0040D840, 0x0040D890, 0x0040DA00, 0x0040DA10, 0x0040DA50,
/// 0x0040DA60, 0x0040DA70, 0x0040DA80, 0x0040DC20, 0x0040DC80, 0x0040DC90,
/// 0x0040DCA0, 0x0040DCB0, 0x0040DCC0, 0x0040DCD0, 0x0040DCE0, 0x0040DCF0,
/// 0x0040DD00, 0x0040DD10, 0x0040DD20, 0x0040DD30, 0x0040DD40, 0x0040DD50,
/// 0x0040DD60, 0x0040DD70, 0x0040DD90, 0x0040DDA0, 0x0040DDB0, 0x004EC3C0,
/// 0x00B7A080, 0x00CB3880, 0x00417DF0, 0x004198E0, 0x00419DB0, 0x00419EC0,
/// 0x0041A0C0, 0x0041A2B0, 0x0041AB80, 0x0041B980, 0x0041BC30, 0x0041C220,
/// 0x00442A40, 0x0047F430, 0x004B6710, 0x004B6740, 0x004B6770, 0x004FB920,
/// 0x004FB930, 0x0051B7E0, 0x0051BC40, 0x0051BC50, 0x0051BC60, 0x0057D9D0,
/// 0x0057D9E0, 0x0057E990, 0x0057E9A0, 0x0059F7C0, 0x0059F7D0, 0x0059F7E0,
/// 0x0059F7F0, 0x0059F800, 0x005ABBD0, 0x005AC240, 0x005AC9B0, 0x005ACE60,
/// 0x005ACE70, 0x005AD240, 0x005AD680, 0x005AE530, 0x005AE7E0, 0x005AF6A0,
/// 0x005AFE50, 0x005B0220, 0x005B04D0, 0x00B2BA60, 0x00B2BAE0 (`RET`: no
/// arguments, does nothing; the last group from "Small functions: free
/// functions").
pub fn nop() {}

/// Original: 0x0040D880, 0x0040D930, 0x0040DB00, 0x0040DB90, 0x0040E600,
/// 0x0040E630, 0x004B7B80, 0x00B7D790 (`RET 4`: one ignored argument).
pub fn nop_1(_a: u32) {}

/// Original: 0x0040D900, 0x0040D920, 0x0040D980, 0x0040D9E0, 0x0040DB10,
/// 0x0040DBC0, 0x0040E610, 0x0040E620 (`RET 8`: two ignored arguments).
pub fn nop_2(_a: u32, _b: u32) {}

/// Original: 0x0040D9F0, 0x0040DBB0, 0x0040DDE0, 0x0040E5F0 (`RET 0xC`: three
/// ignored arguments).
pub fn nop_3(_a: u32, _b: u32, _c: u32) {}

/// Original: 0x00D825C0 (`RET 0x10`: four ignored arguments).
pub fn nop_4(_a: u32, _b: u32, _c: u32, _d: u32) {}

// ---------------------------------------------------------------------------
// Constant integer returns
// ---------------------------------------------------------------------------

/// Original: 0x0040D850, 0x0040D860, 0x0040D8B0, 0x0040D8C0, 0x0040D950,
/// 0x0040D960, 0x0040DA40, 0x0040DAD0, 0x0040DB40, 0x0040DB50, 0x0040DB60,
/// 0x0040DB70, 0x0040DBA0, 0x0040DC00, 0x0040DC10, 0x0040DDD0, 0x00CCAB60
/// (`XOR EAX,EAX; RET`).
pub fn ret_0() -> u32 {
    0
}

/// Original: 0x0040D9D0 (`XOR EAX,EAX; RET 4`).
pub fn ret_0_1(_a: u32) -> u32 {
    0
}

/// Original: 0x0040D9C0, 0x0040E5E0 (`XOR EAX,EAX; RET 8`).
pub fn ret_0_2(_a: u32, _b: u32) -> u32 {
    0
}

/// Original: 0x0040DBE0, 0x0040DBF0 (`XOR EAX,EAX; RET 0xC`).
pub fn ret_0_3(_a: u32, _b: u32, _c: u32) -> u32 {
    0
}

/// Original: 0x0040D870, 0x0040D9A0, 0x0040D9B0, 0x0040DB20, 0x0040DB30,
/// 0x0040DB80, 0x0040DC60, 0x0040DC70, 0x0040DD80 (`MOV EAX,1; RET`).
pub fn ret_1() -> u32 {
    1
}

/// Original: 0x0040D940, 0x0040DBD0 (`MOV EAX,1; RET 4`).
pub fn ret_1_1(_a: u32) -> u32 {
    1
}

/// Original: 0x0040D910 (`MOV EAX,1; RET 8`).
pub fn ret_1_2(_a: u32, _b: u32) -> u32 {
    1
}

/// Original: 0x0040DC30, 0x0040DC40, 0x0040DC50, 0x00B7EC70
/// (`MOV EAX,1; RET 0x10`).
pub fn ret_1_4(_a: u32, _b: u32, _c: u32, _d: u32) -> u32 {
    1
}

/// Original: 0x0040D8A0 (`OR EAX,0xFFFFFFFF; RET`).
pub fn ret_minus_1() -> i32 {
    -1
}

/// Original: 0x0040D970 (`OR EAX,0xFFFFFFFF; RET 0xC`).
pub fn ret_minus_1_3(_a: u32, _b: u32, _c: u32) -> i32 {
    -1
}

// ---------------------------------------------------------------------------
// Constant float returns (x87 ST0)
// ---------------------------------------------------------------------------

/// Original: 0x0040D8D0 (`FLD [0x0163C0FC]` = 4.0).
pub fn ret_f32_4_0() -> f32 {
    4.0
}

/// Original: 0x0040D8E0 (`FLD [0x0163C100]` = 4.1).
pub fn ret_f32_4_1() -> f32 {
    4.1
}

/// Original: 0x0040D8F0 (`FLD [0x0163C104]` = 6.5).
pub fn ret_f32_6_5() -> f32 {
    6.5
}

/// Original: 0x0040DAE0, 0x0040DE00, 0x0059FA90 (`FLD1; RET`).
pub fn ret_f32_1_0() -> f32 {
    1.0
}

// ---------------------------------------------------------------------------
// Byte-bool returns (lib::Archive / lib::InputArchive)
// ---------------------------------------------------------------------------

/// Original: 0x00C67850, 0x00C67860, 0x00C67870, 0x00C67880, 0x00C67890,
/// 0x00C678A0, 0x00C678B0, 0x00C678C0, 0x00C678D0, 0x00C678E0, 0x00C678F0
/// (lib::Archive slots 0x44..0x6C: `XOR AL,AL; RET 4`, the base archive
/// refuses every typed serialise call).
pub fn archive_false_1(_a: u32) -> bool {
    false
}

/// Original: 0x00C67970 (lib::InputArchive slot 0: `MOV AL,1; RET`, "is
/// loading" query).
pub fn archive_true() -> bool {
    true
}

// ---------------------------------------------------------------------------
// Field getters (`MOV EAX,[ECX+off]; RET`)
// ---------------------------------------------------------------------------

fn read_u32(obj: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(obj[off..off + 4].try_into().expect("field in range"))
}

/// Original: 0x0040DAC0 (returns the dword at `this+0x6B8`).
pub fn get_6b8(obj: &[u8]) -> u32 {
    read_u32(obj, 0x6B8)
}

/// Original: 0x0040DE20 (returns the dword at `this+0x4B0`).
pub fn get_4b0(obj: &[u8]) -> u32 {
    read_u32(obj, 0x4B0)
}

/// Original: 0x00B7C970 (Pl0000: returns the life at `this+0x870`).
pub fn get_870(obj: &[u8]) -> u32 {
    read_u32(obj, 0x870)
}

/// Original: 0x00D771E0 (returns the dword at `this+0x390`).
pub fn get_390(obj: &[u8]) -> u32 {
    read_u32(obj, 0x390)
}

/// Original: 0x00B7AD80 (Pl0000 slot 0x324: returns the dword at
/// `this+0x8A0`).
pub fn get_8a0(obj: &[u8]) -> u32 {
    read_u32(obj, 0x8A0)
}

// ---------------------------------------------------------------------------
// Self forwarders (`MOV EAX,[ECX]; JMP [EAX+slot]`)
// ---------------------------------------------------------------------------
//
// Each body tail-calls another slot of the same object's vtable with the
// same arguments.  The callee is dynamic, so the port takes it as a closure
// standing for "this object's slot N".

/// vtable byte offsets the forwarders below dispatch to.
pub const SLOT_194: usize = 0x194;
pub const SLOT_34C: usize = 0x34C;
pub const SLOT_10: usize = 0x10;
pub const SLOT_14: usize = 0x14;
pub const SLOT_18: usize = 0x18;
pub const SLOT_3F0: usize = 0x3F0;

/// Original: 0x0040D990 (tail call to own slot +0x194; that slot's default is
/// 0x0040D9B0, see [`ret_1`]).
pub fn forward_slot_194<R>(slot_194: impl FnOnce() -> R) -> R {
    slot_194()
}

/// Original: 0x004ED870 (tail call to own slot +0x34C), 0x004ED860
/// (BehaviorEmBase vt+0x108: calls `SetWait`, slot +0x34C).
pub fn forward_slot_34c<R>(slot_34c: impl FnOnce() -> R) -> R {
    slot_34c()
}

/// Original: 0x00D89870 (tail call to own slot +0x10).
pub fn forward_slot_10<R>(slot_10: impl FnOnce() -> R) -> R {
    slot_10()
}

/// Original: 0x0057E980 (call to own slot +0x3F0).
pub fn forward_slot_3f0<R>(slot_3f0: impl FnOnce() -> R) -> R {
    slot_3f0()
}

/// Original: 0x00D89880 (tail call to own slot +0x14).
pub fn forward_slot_14<R>(slot_14: impl FnOnce() -> R) -> R {
    slot_14()
}

/// Original: 0x00D89890 (tail call to own slot +0x18).
pub fn forward_slot_18<R>(slot_18: impl FnOnce() -> R) -> R {
    slot_18()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants() {
        nop();
        nop_1(1);
        nop_2(1, 2);
        nop_3(1, 2, 3);
        assert_eq!((ret_0(), ret_0_1(9), ret_0_2(9, 9), ret_0_3(9, 9, 9)), (0, 0, 0, 0));
        assert_eq!((ret_1(), ret_1_1(0), ret_1_2(0, 0), ret_1_4(0, 0, 0, 0)), (1, 1, 1, 1));
        assert_eq!((ret_minus_1(), ret_minus_1_3(0, 0, 0)), (-1, -1));
        assert_eq!(ret_minus_1() as u32, 0xFFFF_FFFF);
        assert_eq!(
            (ret_f32_4_0(), ret_f32_4_1(), ret_f32_6_5(), ret_f32_1_0()),
            (4.0, 4.1, 6.5, 1.0)
        );
        assert!(!archive_false_1(0) && archive_true());
    }

    #[test]
    fn getters_read_le_dwords() {
        let mut obj = vec![0u8; 0x8A4];
        obj[0x4B0..0x4B4].copy_from_slice(&0x1122_3344u32.to_le_bytes());
        obj[0x6B8..0x6BC].copy_from_slice(&7u32.to_le_bytes());
        obj[0x8A0..0x8A4].copy_from_slice(&0xDEAD_BEEFu32.to_le_bytes());
        assert_eq!((get_4b0(&obj), get_6b8(&obj), get_8a0(&obj)), (0x1122_3344, 7, 0xDEAD_BEEF));
    }

    #[test]
    fn forwarders_call_own_slot() {
        // 0x0040D990 over the default slot 0x194 body yields 1.
        assert_eq!(forward_slot_194(ret_1), 1);
        assert_eq!(forward_slot_34c(|| 5), 5);
        assert_eq!(forward_slot_10(|| "a"), "a");
        assert_eq!(forward_slot_14(|| 2u8), 2);
        assert_eq!(forward_slot_18(|| ()), ());
    }
}
