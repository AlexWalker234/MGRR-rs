//! Em0010 per-class state dispatchers (`0x00B5CA10`, `0x00B5E120`,
//! `0x00B5E570`, `0x00B5E9C0`, `0x00B5EDF0`, `0x00B5F290`). Each one switches on
//! the state word at `+0x618` and calls the matching step handler.

use super::eff::*;

/// State word offset.
pub const STATE: u32 = 0x618;
const B34920: u32 = 0x00B3_4920;
const B39F00_SPECIAL: u32 = 0x0011_0001;

/// One table row: states, call `vt+0x1d4(1)` first, handler (0 = none).
type Entry = (&'static [u32], bool, u32);

const T_CA10: &[Entry] = &[
    (&[0x0], false, 0x00B41630),
    (&[0x1], false, 0x00B418E0),
    (&[0x4], false, 0x00B42180),
    (&[0x5], false, 0x00B29880),
    (&[0x7], false, 0x00B41BB0),
    (&[0xB], false, 0x00B463F0),
    (&[0xC], false, 0x00B42C20),
    (&[0x14], false, 0x00B567C0),
    (&[0x1E], false, 0x00B458C0),
    (&[0x22], false, 0x00B45AA0),
    (&[0x20000], false, 0x00B57760),
    (&[0x20001, 0x20002, 0x20003, 0x20004], false, 0x00B51D50),
    (&[0x20005], false, 0x00B57C10),
    (&[0x20006, 0x20007, 0x20008], false, 0x00B464C0),
    (&[0xC0005], false, 0x00B2E160),
    (&[0xA0020], false, 0x005F5620),
    (&[0xB0008], false, 0x005F5610),
    (&[0xC0006, 0xC0007], false, 0x00B2E190),
    (&[0xC0008], false, 0x00B2E1C0),
];

const T_E120: &[Entry] = &[
    (&[0x0], false, 0x00B41630),
    (&[0x1], false, 0x00B418E0),
    (&[0x2], false, 0x00B41EF0),
    (&[0x3], false, 0x00B42060),
    (&[0x4], false, 0x00B42180),
    (&[0x5], false, 0x00B29880),
    (&[0x6], false, 0x00B425B0),
    (&[0x7], false, 0x00B41BB0),
    (&[0xA], false, 0x00B41B10),
    (&[0xB], false, 0x00B42B80),
    (&[0xC], false, 0x00B42C20),
    (&[0xD], false, 0x00B30330),
    (&[0xE], false, 0x00B58670),
    (&[0xF], false, 0x00B58A90),
    (&[0x10], false, 0x00B58D50),
    (&[0x11], false, 0x00B59030),
    (&[0x12], false, 0x00B59310),
    (&[0x13], false, 0x00B59580),
    (&[0x14], false, 0x00B567C0),
    (&[0x1E], false, 0x00B458C0),
    (&[0x22], false, 0x00B45AA0),
    (&[0x25], false, 0x00B2A4E0),
    (&[0xA0004], false, 0x00B2F6A0),
    (&[0xA0005, 0xA0012], true, 0x00B3D700),
    (&[0xA0006], true, 0x00B2F6C0),
    (&[0xA0008], true, 0x00B2F6E0),
    (&[0xA000A], false, 0x00B3DD80),
    (&[0xA0013, 0xA0019], false, 0x00B2F770),
    (&[0xA0014], true, 0),
    (&[0xA0022], false, 0x00B47C80),
    (&[0x120000, 0x120001, 0x120002, 0x120003, 0x120004], true, 0),
];

const T_E570: &[Entry] = &[
    (&[0x0], false, 0x00B41630),
    (&[0x1], false, 0x00B418E0),
    (&[0x2], false, 0x00B41EF0),
    (&[0x3], false, 0x00B42060),
    (&[0x4], false, 0x00B42180),
    (&[0x5], false, 0x00B29880),
    (&[0x6], false, 0x00B425B0),
    (&[0x7], false, 0x00B41BB0),
    (&[0xA], false, 0x00B41B10),
    (&[0xB], false, 0x00B42B80),
    (&[0xC], false, 0x00B42C20),
    (&[0xD], false, 0x00B30330),
    (&[0xE], false, 0x00B598D0),
    (&[0xF], false, 0x00B59C00),
    (&[0x10], false, 0x00B59E40),
    (&[0x11], false, 0x00B5A0B0),
    (&[0x12], false, 0x00B5A320),
    (&[0x13], false, 0x00B5A510),
    (&[0x14], false, 0x00B567C0),
    (&[0x1E], false, 0x00B458C0),
    (&[0x22], false, 0x00B45AA0),
    (&[0x25], false, 0x00B2A4E0),
    (&[0xA0004], false, 0x00B2F6A0),
    (&[0xA0005, 0xA0012], true, 0x00B3D700),
    (&[0xA0006], true, 0x00B2F6C0),
    (&[0xA0007], true, 0x00B3DA70),
    (&[0xA0008], true, 0x00B2F6E0),
    (&[0xA000A], false, 0x00B3DD80),
    (&[0xA0013, 0xA0019], false, 0x00B2F770),
    (&[0xA0014], true, 0),
    (&[0xA0022], false, 0x00B47C80),
    (&[0x120000, 0x120001, 0x120002, 0x120003, 0x120004], true, 0),
];

const T_E9C0: &[Entry] = &[
    (&[0x0], false, 0x00B41630),
    (&[0x1], false, 0x00B418E0),
    (&[0x2], false, 0x00B41EF0),
    (&[0x3], false, 0x00B42060),
    (&[0x4], false, 0x00B42180),
    (&[0x5], false, 0x00B29880),
    (&[0x6], false, 0x00B425B0),
    (&[0x7], false, 0x00B41BB0),
    (&[0xA], false, 0x00B41B10),
    (&[0xB], false, 0x00B42B80),
    (&[0xC], false, 0x00B42C20),
    (&[0xD], false, 0x00B30330),
    (&[0xE], false, 0x00B5A7E0),
    (&[0xF], false, 0x00B5ADB0),
    (&[0x10], false, 0x00B5B1E0),
    (&[0x11], false, 0x00B5B5E0),
    (&[0x12], false, 0x00B5B9E0),
    (&[0x13], false, 0x00B5BD50),
    (&[0x14], false, 0x00B567C0),
    (&[0x1E], false, 0x00B458C0),
    (&[0x22], false, 0x00B45AA0),
    (&[0x25], false, 0x00B2A4E0),
    (&[0xA0004], false, 0x00B2F6A0),
    (&[0xA0005, 0xA0012], true, 0x00B3D700),
    (&[0xA0006], true, 0x00B2F6C0),
    (&[0xA0008], true, 0x00B2F6E0),
    (&[0xA000A], false, 0x00B3DD80),
    (&[0xA0013, 0xA0019], false, 0x00B2F770),
    (&[0x100003], false, 0x00B410E0),
    (&[0xA0014], true, 0),
    (&[0xA0022], false, 0x00B47C80),
    (&[0x120000, 0x120001, 0x120002, 0x120003, 0x120004], true, 0),
];

const T_EDF0: &[Entry] = &[
    (&[0x0], false, 0x00B41630),
    (&[0x1], false, 0x00B418E0),
    (&[0x4], false, 0x00B42180),
    (&[0x5], false, 0x00B29880),
    (&[0x6], false, 0x00B425B0),
    (&[0x7], false, 0x00B41BB0),
    (&[0xE], false, 0x00B5C110),
    (&[0xF], false, 0x00B5C530),
    (&[0x10], false, 0x00B5C800),
    (&[0x11], false, 0x00B5C900),
    (&[0x12], false, 0x00B5C720),
    (&[0x13], false, 0x00B4BE30),
    (&[0x14], false, 0x00B567C0),
    (&[0x22], false, 0x00B45AA0),
    (&[0x25], false, 0x00B2A4E0),
    (&[0x7000B], false, 0x00B390F0),
    (&[0xA0004], false, 0x00B2F6A0),
    (&[0xA0005, 0xA0012], true, 0x00B3D700),
    (&[0xA0006], true, 0x00B2F6C0),
    (&[0xA0008], true, 0x00B2F6E0),
    (&[0xA000A], false, 0x00B3DD80),
    (&[0xA0013], false, 0x00B2F770),
    (&[0xA0014], true, 0),
];

const T_F290: &[Entry] = &[
    (&[0x0], false, 0x00B416D0),
    (&[0x1], false, 0x00B41930),
    (&[0x2], false, 0x00B41F40),
    (&[0x3], false, 0x00B420B0),
    (&[0x4], false, 0x00B42230),
    (&[0x5], false, 0x00B298A0),
    (&[0x6], false, 0x00B426F0),
    (&[0x7], false, 0x00B41CB0),
    (&[0x8], false, 0x00B29670),
    (&[0x9], false, 0x00B51680),
    (&[0xA], false, 0x00B29440),
    (&[0xB], false, 0x00B29A70),
    (&[0xC], false, 0x00B30080),
    (&[0xD], false, 0x00B374D0),
    (&[0xE], false, 0x00B29FA0),
    (&[0xF], false, 0x00B2A090),
    (&[0x10], false, 0x00B42FD0),
    (&[0x11], false, 0x00B43190),
    (&[0x12], false, 0x00B2A210),
    (&[0x13], false, 0x00B37650),
    (&[0x14], false, 0x00B377E0),
    (&[0x15], false, 0x00B303B0),
    (&[0x16], false, 0x00B5D5A0),
    (&[0x17], false, 0x00B56AF0),
    (&[0x18], false, 0x00B56C50),
    (&[0x19], false, 0x00B5D750),
    (&[0x1A], false, 0x00B56FF0),
    (&[0x1B], false, 0x00B57160),
    (&[0x1C], false, 0x00B572D0),
    (&[0x1D], false, 0x00B573E0),
    (&[0x1E, 0x25], false, 0x00B37B20),
    (&[0x1F, 0x23], false, 0x00B452E0),
    (&[0x20], false, 0x00B45640),
    (&[0x21], false, 0x00B45960),
    (&[0x22], false, 0x00B45B20),
    (&[0x24], false, 0x00B441E0),
    (&[0x26], false, 0x00B44350),
    (&[0x27], false, 0x00B44550),
    (&[0x10000, 0x10005], false, 0x00B44640),
    (&[0x30000], false, 0x00B2AFC0),
    (&[0x20001, 0x20002, 0x20003, 0x20004], false, 0x00B2AC70),
    (&[0x20005], false, 0x00B2AE30),
    (&[0x20006, 0x20007, 0x20008], false, 0x00B46500),
    (&[0x20009], false, 0x00B46620),
    (&[0x2000A], false, 0x00B46730),
    (&[0x2000B], false, 0x00B46890),
    (&[0x2000C], false, 0x00B469A0),
    (&[0x2000E], false, 0x00B46AB0),
    (&[0x40000], false, 0x00B4BC00),
    (&[0x30001, 0x30002, 0x30003, 0x30004], false, 0x00B2B0D0),
    (&[0x30005], false, 0x00B2B270),
    (&[0x30006, 0x30007, 0x30008], false, 0x00B472D0),
    (&[0x30009], false, 0x00B473F0),
    (&[0x3000A], false, 0x00B47500),
    (&[0x3000B], false, 0x00B477B0),
    (&[0x3000C], false, 0x00B47AE0),
    (&[0xB0000], false, 0x00B3F320),
    (&[0xA0000], false, 0x00B50B00),
    (&[0x60000], false, 0x00B49420),
    (&[0x50000], false, 0x00B4A6A0),
    (&[0x40001], false, 0x00B4BD00),
    (&[0x50001], false, 0x00B388D0),
    (&[0x50002], false, 0x00B2C280),
    (&[0x50003], false, 0x00B4A920),
    (&[0x50004], false, 0x00B2C370),
    (&[0x50005], false, 0x00B2C460),
    (&[0x50006], false, 0x00B4AC10),
    (&[0x50007], false, 0x00B2C550),
    (&[0x70000], false, 0x00B2DB90),
    (&[0x60001], false, 0x00B2BCF0),
    (&[0x60002], false, 0x00B2BDE0),
    (&[0x60003], false, 0x00B49690),
    (&[0x60004], false, 0x00B2BF00),
    (&[0x60005], false, 0x00B2BFA0),
    (&[0x60006], false, 0x00B49890),
    (&[0x60007], false, 0x00B32520),
    (&[0x60008], false, 0x00B32620),
    (&[0x60009, 0x6000A], false, 0x00B2C070),
    (&[0x6000B], false, 0x00B49AA0),
    (&[0x6000C], false, 0x00B49D70),
    (&[0x6000D], false, 0x00B49F30),
    (&[0x6000E], false, 0x00B4A050),
    (&[0x6000F], false, 0x00B4A160),
    (&[0x60010], false, 0x00B4A1B0),
    (&[0x60011], false, 0x00B32700),
    (&[0x60012], false, 0x00B4A2E0),
    (&[0x70008], false, 0x00B33010),
    (&[0x70009], false, 0x00B2DC20),
    (&[0x7000A], false, 0x00B33170),
    (&[0x7000B], false, 0x00B4BF80),
    (&[0x7000C], false, 0x00B4C100),
    (&[0x7000D], false, 0x00B2DD00),
    (&[0xA0001], false, 0x00B3CC60),
    (&[0xA0002], false, 0x00B3CE80),
    (&[0xA0003], false, 0x00B3D190),
    (&[0xA0004], false, 0x00B3D300),
    (&[0xA0005, 0xA0012], false, 0x00B3D760),
    (&[0xA0006], false, 0x00B3D940),
    (&[0xA0007], false, 0x00B3DAC0),
    (&[0xA0008], false, 0x00B3DBC0),
    (&[0xA0009], false, 0x00B3DC20),
    (&[0xA000A], false, 0x00B3DDB0),
    (&[0xA000B], false, 0x00B3DFA0),
    (&[0xA000C], false, 0x00B3E070),
    (&[0xA000D], false, 0x00B3E180),
    (&[0xA000E], false, 0x00B36870),
    (&[0xA000F], false, 0x00B3E4C0),
    (&[0xA0010, 0xA0011], false, 0x00B3E5B0),
    (&[0xA0013, 0xA0019], false, 0x00B3E740),
    (&[0xA0014], false, 0x00B3EAC0),
    (&[0xA0015], false, 0x00B36970),
    (&[0xA0016], false, 0x00B3EBE0),
    (&[0xA0017], false, 0x00B3ECC0),
    (&[0xA0018], false, 0x00B3ED70),
    (&[0xA001A], false, 0x00B3EE20),
    (&[0xA001B, 0xA001C], false, 0x00B3F0B0),
    (&[0xA001D], false, 0x00B2F830),
    (&[0xA001E], false, 0x00B2FAA0),
    (&[0xA001F], false, 0x00B2FB40),
    (&[0xA0020], false, 0x005FA060),
    (&[0xA0021], false, 0x00B2B4A0),
    (&[0xA0022], false, 0x00B30EB0),
    (&[0xA0023], false, 0x00B38F10),
    (&[0xC0005], false, 0x00B4CCE0),
    (&[0xB0001], false, 0x00B3F750),
    (&[0xB0002], false, 0x00B3F940),
    (&[0xB0003], false, 0x00B36B60),
    (&[0xB0004], false, 0x00B3F9E0),
    (&[0xB0005, 0xB0006], false, 0x00B47D30),
    (&[0xB0007], false, 0x00B48420),
    (&[0xB0008, 0xB0009], false, 0x005FB330),
    (&[0xB000A], false, 0x00B2F940),
    (&[0xB000B], false, 0x00B2FA30),
    (&[0xB000C], false, 0x005FA210),
    (&[0x10000000], false, 0x00B2C6B0),
    (&[0x100000], false, 0x00B409E0),
    (&[0xD0000], false, 0x00B38A80),
    (&[0xC0006, 0xC0007], false, 0x00B4CE20),
    (&[0xC0008], false, 0x00B4CF00),
    (&[0xD0001], false, 0x00B38B30),
    (&[0xD0002], false, 0x00B4BAA0),
    (&[0xD0003], false, 0x00B4BB50),
    (&[0x110000], false, 0x00B29D40),
    (&[0x100001], false, 0x00B40AF0),
    (&[0x100002], false, 0x00B40DD0),
    (&[0x100003], false, 0x00B29370),
    (&[0x100004], false, 0x00B41380),
    (&[0x100005], false, 0x00B2FEC0),
    (&[0x120000], false, 0x00B43640),
    (&[0x110001], false, 0x00B29E20),
    (&[0x110002], false, 0x00B42D20),
    (&[0x110003], false, 0x00B42E90),
    (&[0x120001, 0x120002, 0x120003], false, 0x00B43870),
    (&[0x120004], false, 0x00B43D70),
    (&[0x10000001], false, 0x00B2C720),
    (&[0x10000002], false, 0x00B2C790),
    (&[0x10000003], false, 0x00B2C890),
    (&[0x10000005], false, 0x00B389A0),
    (&[0x10000006, 0x10000007, 0x10000008, 0x10000009], false, 0x00B327D0),
    (&[0x1000000A, 0x1000000B, 0x1000000C, 0x1000000D], false, 0x00B32950),
    (&[0x1000000E], false, 0x00B2D1A0),
    (&[0x1000000F], false, 0x00B32BB0),
    (&[0x10000010, 0x10000011], false, 0x00B32C90),
    (&[0x10000012, 0x10000013], false, 0x00B32D90),
    (&[0x10000014, 0x10000015], false, 0x00B4AF80),
    (&[0x10000016, 0x10000017, 0x10000018, 0x10000019], false, 0x00B2CAB0),
    (&[0x1000001A], false, 0x00B2CCA0),
    (&[0x1000001B, 0x1000001C, 0x1000001D, 0x1000001E], false, 0x00B2CB40),
    (&[0x1000001F], false, 0x00B2CF50),
    (&[0x10000020], false, 0x00B2CFD0),
    (&[0x10000021], false, 0x00B2D040),
    (&[0x10000024, 0x10000029], false, 0x00B4B4B0),
    (&[0x10000025], false, 0x00B2CED0),
    (&[0x10000026], false, 0x00B4B0A0),
    (&[0x10000027], false, 0x00B4B1F0),
    (&[0x10000028], false, 0x00B32F20),
    (&[0x1000002A], false, 0x00B4B320),
    (&[0x1000002B], false, 0x00B2CD40),
    (&[0x1000002C], false, 0x00B2CE10),
    (&[0x20000], false, 0x00B2AB60),
    (&[0x10001], false, 0x00B574D0),
    (&[0x10002, 0x10003], false, 0x00B44850),
    (&[0x10004], false, 0x00B44B20),
    (&[0x10006], false, 0x00B30650),
    (&[0x10007], false, 0x00B37970),
    (&[0x10008], false, 0x00B44D10),
    (&[0x10009], false, 0x00B308E0),
    (&[0x1000A], false, 0x00B44E80),
    (&[0x1000B], false, 0x00B51870),
    (&[0x1000C], false, 0x00B44FA0),
    (&[0x1000D], false, 0x00B2D970),
    (&[0x1000E], false, 0x00B2DA20),
    (&[0x1000F], false, 0x00B2DAD0),
    (&[0x10010, 0x10011, 0x10012, 0x10013], false, 0x00B4B720),
    (&[0x10014], false, 0x00B2D6E0),
    (&[0x10015], false, 0x00B2D2E0),
    (&[0x10016], false, 0x00B38C50),
    (&[0x10017], false, 0x00B38D00),
    (&[0x10018], false, 0x00B38DB0),
    (&[0x10019], false, 0x00B38E60),
    (&[0x1001A], false, 0x00B2C600),
];


/// Inputs the dispatchers read besides the state word.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ctx {
    pub state: u32,
    /// `+0x61C` (`param_1[0x187]`)
    pub step: i32,
    /// `0x00A82E80() != 0`
    pub a82e80: bool,
    /// `0x00A82D50() == 1`
    pub a82d50_is1: bool,
    /// `param_1[0x2c2] != -1`
    pub f2c2_set: bool,
    /// `0x00B3AF80() != 0`
    pub b3af80: bool,
}

fn find(tab: &[Entry], s: u32) -> Option<(bool, u32)> {
    tab.iter().find(|(l, _, _)| l.contains(&s)).map(|&(_, p, h)| (p, h))
}

/// Shared body: optional prologue, `vt+0x1d4(0)`, the `0xA0000` special case
/// (and `0x70000` for `0x00B5EDF0`), the table lookup, closing `0x00B34920`.
fn run(c: &Ctx, tab: &[Entry], pre: Vec<Eff>, edf0: bool) -> Vec<Eff> {
    let mut v = pre;
    v.push(Eff::VtI(0x1D4, 0));
    if c.state == 0x70000 && edf0 {
        if c.a82d50_is1 && c.f2c2_set {
            v.push(Eff::Request(0));
        }
    } else if c.state == 0xA0000 {
        if c.step == 0 && c.b3af80 {
            v.push(Eff::Request(B39F00_SPECIAL));
        }
    } else if let Some((p, h)) = find(tab, c.state) {
        if p {
            v.push(Eff::VtI(0x1D4, 1));
        }
        if h != 0 {
            v.push(Eff::Call(h));
        }
    }
    v.push(Eff::Call(B34920));
    v
}

/// Original: 0x00B5CA10
pub fn dispatch_ca10(c: &Ctx) -> Vec<Eff> {
    let mut pre = Vec::new();
    if c.a82e80 && c.state != 0xC0008 {
        pre.push(Eff::PtrCopy4 { ptr: 0xA84, from: 0x40, to: 0x16C0 });
    }
    run(c, T_CA10, pre, false)
}

/// Original: 0x00B5E120
pub fn dispatch_e120(c: &Ctx) -> Vec<Eff> {
    run(c, T_E120, Vec::new(), false)
}

/// Original: 0x00B5E570
pub fn dispatch_e570(c: &Ctx) -> Vec<Eff> {
    run(c, T_E570, Vec::new(), false)
}

/// Original: 0x00B5E9C0
pub fn dispatch_e9c0(c: &Ctx) -> Vec<Eff> {
    run(c, T_E9C0, Vec::new(), false)
}

/// Original: 0x00B5EDF0
pub fn dispatch_edf0(c: &Ctx) -> Vec<Eff> {
    run(c, T_EDF0, Vec::new(), true)
}

/// Inputs for `0x00B5F290` (held-input queries `0x00A8C760(n)` in `btn`).
#[derive(Clone, Copy, Debug)]
pub struct F290In {
    pub a82e80: bool,
    pub state: u32,
    pub btn: [bool; 0x40],
    /// `param_1[0x2a1] != 0`
    pub has_a84: bool,
    /// `param_1[300]`
    pub f4b0: u32,
    /// `param_1[0x129]`
    pub f4a4: i32,
}

impl Default for F290In {
    fn default() -> Self {
        F290In { a82e80: true, state: 0, btn: [false; 0x40], has_a84: false, f4b0: 0, f4a4: 0 }
    }
}

/// Original: 0x00B5F290
pub fn dispatch_f290(c: &F290In) -> Vec<Eff> {
    let mut v = Vec::new();
    if !c.a82e80 {
        v.push(Eff::Set(0x168C, 1));
    }
    if let Some((_, h)) = find(T_F290, c.state) {
        v.push(Eff::Call(h));
    }
    let b = |n: usize| c.btn[n];
    if b(0x1A) {
        v.push(Eff::Set16(0x824, 2));
        v.push(Eff::Set(0x828, 0x78));
    }
    if b(0x1B) {
        v.push(Eff::Set16(0x824, 0));
        v.push(Eff::Set(0x828, 0x78));
    }
    if b(5) {
        v.push(Eff::Or(0xDD4, 0x400));
        v.push(Eff::VtI(0x1D4, 0));
    }
    if b(6) {
        v.push(Eff::Or(0xDD4, 0x200));
        v.push(Eff::VtI(0x1D4, 0));
    }
    if c.has_a84 && b(0) {
        v.push(Eff::Turn4 { a: 0.2, b: 0.0017453292, c: 0.08726646, d: 0.0 });
    }
    if b(0x26) {
        v.push(Eff::VtI(0x1D4, 1));
    }
    if b(0xC) {
        v.push(Eff::Vt(0x318));
    }
    if c.f4b0 == 0x20160 {
        let held = b(0x38);
        if c.f4a4 == 1 {
            if !held {
                v.push(Eff::CallStr(0x00AC_9420, "face_A"));
                v.push(Eff::CallStr(0x00AC_94E0, "Dam_face_A"));
            } else {
                v.push(Eff::CallStr(0x00AC_94E0, "face_A"));
                v.push(Eff::CallStr(0x00AC_9420, "Dam_face_A"));
            }
        }
        if c.f4a4 == 2 {
            if held {
                v.push(Eff::CallStr(0x00AC_94E0, "face_C"));
                v.push(Eff::CallStr(0x00AC_9420, "Dam_face_C"));
            } else {
                v.push(Eff::CallStr(0x00AC_9420, "face_C"));
                v.push(Eff::CallStr(0x00AC_94E0, "Dam_face_C"));
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_lookup() {
        let c = Ctx { state: 0xE, ..Default::default() };
        assert_eq!(dispatch_e120(&c), vec![Eff::VtI(0x1D4, 0), Eff::Call(0xB58670), Eff::Call(B34920)]);
        assert_eq!(dispatch_e9c0(&c)[1], Eff::Call(0xB5A7E0));
        let c = Ctx { state: 0xA0014, ..Default::default() };
        assert_eq!(dispatch_e9c0(&c), vec![Eff::VtI(0x1D4, 0), Eff::VtI(0x1D4, 1), Eff::Call(B34920)]);
        let c = Ctx { state: 0xA0022, ..Default::default() };
        assert_eq!(dispatch_e9c0(&c)[1], Eff::Call(0xB47C80));
    }

    #[test]
    fn special_and_prologue() {
        let c = Ctx { state: 0xA0000, b3af80: true, a82e80: true, ..Default::default() };
        assert_eq!(dispatch_ca10(&c)[2], Eff::Request(0x110001));
        assert!(matches!(dispatch_ca10(&c)[0], Eff::PtrCopy4 { .. }));
        let c = Ctx { state: 0xC0008, a82e80: true, ..Default::default() };
        assert_eq!(dispatch_ca10(&c)[0], Eff::VtI(0x1D4, 0));
        let c = Ctx { state: 0x70000, a82d50_is1: true, f2c2_set: true, ..Default::default() };
        assert_eq!(dispatch_edf0(&c)[1], Eff::Request(0));
    }

    #[test]
    fn f290_tail() {
        let mut c = F290In { state: 0x10006, a82e80: false, ..Default::default() };
        c.btn[0x1A] = true;
        let v = dispatch_f290(&c);
        assert_eq!(v[0], Eff::Set(0x168C, 1));
        assert_eq!(v[1], Eff::Call(0xB30650));
        assert_eq!(v[2], Eff::Set16(0x824, 2));
        assert_eq!(find(T_F290, 0x10005), Some((false, 0xB44640)));
    }
}
