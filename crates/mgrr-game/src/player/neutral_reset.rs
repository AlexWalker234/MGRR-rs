//! Raiden's back-to-neutral resets (`0x00BE86F0`, `0x00BE8AA0`, the full
//! reset `0x00BE8E60`, the attach reset `0x00BE8F50`) and the contact pass
//! `0x00BDA8A0` (thunk `0x00BE9580`).
//!
//! Like `raiden_resets`, the engine calls are returned as an ordered plan
//! ([`Step`]) for the caller to perform; the branch conditions the exe reads
//! from other objects come in through [`NeutralInput`]. Field numbers are the
//! exe's `Pl0000` dword indices (`[0x9B5]` = byte `+0x26D4`).

/// One step of a reset, in the exe's order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    /// `0x00B7FA30(0)`.
    B7fa30,
    /// `DAT_01BEA090 &= !mask`.
    ClearFlag090(u32),
    /// `DAT_01BEA060 &= !mask`.
    ClearFlag060(u32),
    /// The held object of class `DAT_01B34DA0` lets go (`0x0049CFA0`,
    /// `0x0049CF50`).
    ReleaseHeld,
    /// A Pl0000 virtual call (vtable byte offset).
    VCall(u32),
    /// A Pl0000 virtual call with one argument.
    VCallArg(u32, i32),
    /// A plain engine call (address).
    Call(u32),
    /// `Pl0000[index] = value` (dword index).
    Set(u32, i32),
    /// `0x00EAA6E0(time, 0)`: an effect stop.
    EffectStop(f32),
    /// The custom weapon's `0x00BDC2A0`.
    CustomWeaponBdc2a0,
    /// `0x00A8CAF0(1, 4, 0, 0)` (custom weapon `+0x618` is 1 or 2).
    CustomWeaponA8caf0,
    /// `0x00DA9230(0)`.
    Da9230,
    /// `0x00DA0F50(0, 0, 0)`.
    Da0f50,
    /// `0x00D82DE0([500])`.
    D82de0,
    /// The `[500]` object (class `DAT_01BE9EF4`): its `[0xFB]`, `[0xFC]`,
    /// `[0x62]` = 0.
    ClearAttachLinks,
    /// `0x008E4780(0.35)`.
    E4780(f32),
    /// `0x00B96B30`: the QTE end (`controller::reactions`).
    QteEnd,
    /// The held object's vt+0x16C(`[0x13C]`, (0, 10, 0)).
    HeldPush([f32; 3]),
    /// `0x00A7C950`: the handle cleared.
    ClearHandle,
    /// `0x00A9E120(3, 0x711, 0)` (prologue).
    A9e120(u32, u32),
    /// `0x00A94BC0(layer, rate)`: a model layer fades out.
    Fade(u32, f32),
    /// `0x00DC1300(0)` (camera mode 3).
    Dc1300,
    /// Bone 0xF00's `+0xA2 |= 0x1000`.
    BoneF00Flag(u16),
    /// The globals `DAT_01DC08D4`, `DAT_01DC08BC`, `DAT_01DC08C8` = 0.
    ClearDc08,
    /// `0x00CBC9C0(1, 0)`.
    Cbc9c0,
}

/// The rate every layer fade of these resets uses (one 60 Hz frame).
pub const FADE_RATE: f32 = 1.0 / 60.0;
/// The weapon slot `[0x509]` mode 3 restores.
pub const MODE3_SLOT5: i32 = 0x701;

/// What the resets read from other objects.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct NeutralInput {
    /// `DAT_01BEA094 & 0x1000`, a held object of class `DAT_01B34DA0`.
    pub held_releasable: bool,
    /// The player manager's vt+0x68 (3: custom weapon mode).
    pub manager_mode: i32,
    /// The custom weapon's `+0x618` (`None`: no custom weapon).
    pub custom_weapon_618: Option<i32>,
    /// `0x00DA0F40()` / `0x00DA0F90()` non-zero.
    pub da0f40: bool,
    pub da0f90: bool,
    /// `0x00D82980(0x44)` non-zero.
    pub d82980_44: bool,
    /// `[500]` exists and is of class `DAT_01BE9EF4`.
    pub attach_is_class: bool,
    /// A held object exists (`0x00A81330`, `0x00A7C8A0`).
    pub held: bool,
    /// Effect 9 at `[0x1E6]` exists.
    pub effect9: bool,
    /// `DAT_01BEA090` bit 31.
    pub prologue: bool,
    /// The camera mode `0x00DA10C0()`.
    pub camera_mode: i32,
}

fn neutral(i: &NeutralInput, release_first: bool, qte_end: bool, layer3: bool) -> Vec<Step> {
    let mut s = Vec::with_capacity(48);
    if !release_first {
        s.push(Step::B7fa30);
    }
    s.push(Step::ClearFlag090(0x40));
    if i.held_releasable {
        s.push(Step::ReleaseHeld);
    }
    if release_first {
        s.push(Step::B7fa30);
    }
    s.extend([Step::VCall(0x39C), Step::Call(0x00B8_8400), Step::Set(0x9B5, 0), Step::EffectStop(5.0)]);
    if i.manager_mode == 3 {
        s.push(Step::Set(0x509, MODE3_SLOT5));
        if let Some(k) = i.custom_weapon_618 {
            s.push(Step::CustomWeaponBdc2a0);
            if k == 1 || k == 2 {
                s.push(Step::CustomWeaponA8caf0);
            }
        }
    }
    if i.da0f40 {
        s.push(Step::Da9230);
    }
    if i.da0f90 {
        s.push(Step::Da0f50);
    }
    s.extend([Step::Set(0x24, 0), Step::Set(0x429, 1), Step::Set(0x9B8, 0), Step::Set(0xEF3, 0)]);
    if i.d82980_44 {
        s.push(Step::D82de0);
        if i.attach_is_class {
            s.push(Step::ClearAttachLinks);
        }
        s.push(Step::Set(0x1032, 0));
    }
    s.extend([
        Step::E4780(0.35),
        Step::Set(0x141D, 0),
        Step::Set(0x105B, 0),
        Step::Set(0x1420, 1),
        Step::D82de0,
        Step::ClearFlag060(0x40_0000),
    ]);
    if qte_end {
        s.push(Step::QteEnd);
    }
    s.extend([Step::VCall(0x394), Step::Call(0x00A8_D280), Step::Set(0x988, 0), Step::Set(0xA04, 0)]);
    if i.held {
        s.push(Step::HeldPush([0.0, 10.0, 0.0]));
    }
    s.push(Step::ClearHandle);
    if i.effect9 {
        s.push(Step::EffectStop(10.0));
    }
    if i.prologue {
        s.push(Step::A9e120(3, 0x711));
    }
    for layer in 2..=8 {
        if layer != 3 || layer3 {
            s.push(Step::Fade(layer, FADE_RATE));
        }
    }
    if i.camera_mode == 3 {
        s.push(Step::Dc1300);
    }
    s.extend([Step::Set(0xE16, 0), Step::Set(0x991, 0), Step::BoneF00Flag(0x1000)]);
    s
}

/// Original: 0x00BE86F0 (Raiden: back to neutral) -- ends the QTE
/// (`0x00B96B30`) and fades layers 2, 4..8 (layer 3 stays).
pub fn to_neutral(i: &NeutralInput) -> Vec<Step> {
    neutral(i, false, true, false)
}

/// Original: 0x00BE8AA0 (Raiden: back to neutral, keeping the QTE) -- as
/// [`to_neutral`] but `0x00B7FA30(0)` after the held release, no QTE end, and
/// every layer 2..8 fades.
pub fn to_neutral_all_layers(i: &NeutralInput) -> Vec<Step> {
    neutral(i, true, false, true)
}

/// The full reset's own inputs (`0x00BE8E60`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FullResetInput {
    pub neutral: NeutralInput,
    /// `DAT_01BEA060 & 0x2000000`.
    pub flag_2000000: bool,
    /// `[0x1D9]` non-zero.
    pub has_1d9: bool,
}

/// Original: 0x00BE8E60 (Raiden: full reset) -- vt+0x39C, [`to_neutral`],
/// layer 3 fades too, `DAT_01BEA060` bit 0x2000000 is dropped (handle and
/// `0x00B90990`), then `0x00B7AA80`, the `DAT_01DC08..` globals, `0x00CBC9C0`,
/// `0x008E6D00` with `[0x1D9]` and vt+0x388(0).
pub fn full_reset(i: &FullResetInput) -> Vec<Step> {
    let mut s = vec![Step::VCall(0x39C)];
    s.extend(to_neutral(&i.neutral));
    s.extend([Step::Set(0x9B5, 0), Step::Fade(3, FADE_RATE)]);
    if i.flag_2000000 {
        s.extend([Step::ClearFlag060(0x200_0000), Step::ClearHandle, Step::Call(0x00B9_0990)]);
    }
    s.extend([Step::Call(0x00B7_AA80), Step::ClearDc08, Step::Cbc9c0]);
    if i.has_1d9 {
        s.push(Step::Call(0x008E_6D00));
    }
    s.push(Step::VCallArg(0x388, 0));
    s
}

/// The attach context `+0x7D0` (class `DAT_01BE9EF4`) fields `0x00BE8F50`
/// resets (dword indices of that object).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AttachContext {
    /// `[0x11F..=0x121]`.
    pub f11f: [u32; 3],
    /// `[0x102]`: the bone (−1: none).
    pub bone: i32,
    /// `[0x103]`.
    pub f103: i32,
    /// `[0x104..=0x10B]`, `[0x10C..=0x113]`, `[0x114..=0x11B]`.
    pub blocks: [[f32; 8]; 3],
    /// `[0x11C]`, `[0x11D]`, `[0x11E]`.
    pub f11c: u32,
    pub f11d: u32,
    pub f11e: u32,
    /// `[0x124..=0x127]`: the offset.
    pub offset: [f32; 4],
}

/// The identity pair each block is reset to.
pub const ATTACH_BLOCK: [f32; 8] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];

/// What `0x00BE8F50` leaves to the caller after the context reset.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AttachResetCalls {
    /// The target's handle is kept (`0x00A7C960(0x00A7C7F0())`).
    pub keep_handle: bool,
    /// `+0x764` non-zero: `0x008E3C10`.
    pub e3c10: bool,
    /// `+0x40C8` = 0: `0x00B7E090(0)`.
    pub b7e090: bool,
}

/// The values `0x00BE8F50` writes to globals: `_DAT_01BEA9A4` = 1,
/// `_DAT_01D61AB0` = 0.
pub const ATTACH_RESET_GLOBALS: (u32, u32) = (1, 0);

/// Original: 0x00BE8F50 (Raiden: neutral and attach reset) -- after
/// [`to_neutral_all_layers`] (the caller's), the attach context (only when
/// `+0x7D0` is of class `DAT_01BE9EF4`; `None` here otherwise) is cleared
/// (the handle via `0x00A7C950`); with `keep` set, a target present and
/// `bone` found (`0x00A12210`), the bone and `offset` are kept.
pub fn attach_reset(
    ctx: Option<&mut AttachContext>,
    keep: bool,
    target: bool,
    bone_found: bool,
    bone: i32,
    offset: [f32; 4],
    has_764: bool,
    f40c8: u32,
) -> Option<AttachResetCalls> {
    let c = ctx?;
    c.f11f = [0; 3];
    c.bone = -1;
    c.f103 = -1;
    c.blocks = [ATTACH_BLOCK; 3];
    c.f11c = 0;
    c.f11e = 1;
    c.f11d = 0;
    c.offset = [0.0, 0.0, 0.0, 1.0];
    let keep_handle = keep && target && bone_found;
    if keep_handle {
        c.bone = bone;
        c.offset = offset;
    }
    Some(AttachResetCalls { keep_handle, e3c10: has_764, b7e090: f40c8 == 0 })
}

/// One contact of the list `[0x192]` (`+0x14` first, `+0x18` end, next `+0xC`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contact {
    /// Byte `+4`.
    pub flags: u8,
    /// Its object exists (`0x00A81330`, `0x00A7C8A0`).
    pub object: bool,
}

/// What `0x00BDA8A0` did.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ContactPass {
    /// `[0x416]` non-zero: `0x008781B0`.
    pub b81b0: bool,
    /// `[0xAEE]`, `[0xB0E]`, `[0x3D6]` were cleared.
    pub cleared: bool,
    /// The contacts (indices) that got vt+0x354 and `0x00A7C960`.
    pub taken: Vec<usize>,
}

/// Original: 0x00BDA8A0 (thunk 0x00BE9580: Raiden contact pass) -- the
/// handle is cleared; unless `[0xFB8]` / `[0xFE0]` is set, three fields are
/// cleared and, outside `DAT_01BEA090 & 0x10` and `DAT_01BEA060 &
/// 0x2000000`, every contact with byte `+4` bit 0 and an object is taken
/// (while `DAT_01BEA090 & 0x2000` is clear). Returns 0 in the exe.
#[allow(clippy::too_many_arguments)]
pub fn contact_pass(f416: u32, ffb8: u32, ffe0: u32, flags_090: u32, flags_060: u32, contacts: &[Contact]) -> ContactPass {
    let mut r = ContactPass { b81b0: f416 != 0, ..Default::default() };
    if ffb8 != 0 || ffe0 != 0 {
        return r;
    }
    r.cleared = true;
    if flags_090 & 0x10 != 0 || flags_060 & 0x200_0000 != 0 {
        return r;
    }
    for (n, c) in contacts.iter().enumerate() {
        if c.flags & 1 != 0 && c.object && flags_090 & 0x2000 == 0 {
            r.taken.push(n);
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fades(s: &[Step]) -> Vec<u32> {
        s.iter().filter_map(|x| if let Step::Fade(l, r) = x { assert_eq!(*r, FADE_RATE); Some(*l) } else { None }).collect()
    }

    #[test]
    fn neutral_variants() {
        let i = NeutralInput { held_releasable: true, ..Default::default() };
        let a = to_neutral(&i);
        let b = to_neutral_all_layers(&i);
        assert_eq!(&a[..3], &[Step::B7fa30, Step::ClearFlag090(0x40), Step::ReleaseHeld]);
        assert_eq!(&b[..3], &[Step::ClearFlag090(0x40), Step::ReleaseHeld, Step::B7fa30]);
        assert_eq!(fades(&a), vec![2, 4, 5, 6, 7, 8]);
        assert_eq!(fades(&b), vec![2, 3, 4, 5, 6, 7, 8]);
        assert!(a.contains(&Step::QteEnd) && !b.contains(&Step::QteEnd));
        assert!(a.contains(&Step::ClearFlag060(0x40_0000)) && b.contains(&Step::ClearFlag060(0x40_0000)));
        assert_eq!(a.last(), Some(&Step::BoneF00Flag(0x1000)));
        assert!(a.contains(&Step::E4780(0.35)) && a.contains(&Step::EffectStop(5.0)));
    }

    #[test]
    fn neutral_branches() {
        let i = NeutralInput {
            manager_mode: 3,
            custom_weapon_618: Some(2),
            d82980_44: true,
            attach_is_class: true,
            held: true,
            effect9: true,
            prologue: true,
            camera_mode: 3,
            ..Default::default()
        };
        let s = to_neutral(&i);
        for x in [
            Step::Set(0x509, 0x701),
            Step::CustomWeaponA8caf0,
            Step::ClearAttachLinks,
            Step::Set(0x1032, 0),
            Step::HeldPush([0.0, 10.0, 0.0]),
            Step::EffectStop(10.0),
            Step::A9e120(3, 0x711),
            Step::Dc1300,
        ] {
            assert!(s.contains(&x), "{x:?}");
        }
        let s = to_neutral(&NeutralInput { custom_weapon_618: Some(0), ..i });
        assert!(s.contains(&Step::CustomWeaponBdc2a0) && !s.contains(&Step::CustomWeaponA8caf0));
        let s = to_neutral(&NeutralInput::default());
        assert!(!s.contains(&Step::Set(0x509, 0x701)) && !s.contains(&Step::ReleaseHeld));
        assert_eq!(s.iter().filter(|x| **x == Step::D82de0).count(), 1);
    }

    #[test]
    fn full_reset_order() {
        let s = full_reset(&FullResetInput { flag_2000000: true, has_1d9: true, ..Default::default() });
        assert_eq!(s[0], Step::VCall(0x39C));
        assert_eq!(s[1], Step::B7fa30);
        let n = to_neutral(&NeutralInput::default()).len();
        assert_eq!(&s[n + 1..], &[
            Step::Set(0x9B5, 0),
            Step::Fade(3, FADE_RATE),
            Step::ClearFlag060(0x200_0000),
            Step::ClearHandle,
            Step::Call(0x00B9_0990),
            Step::Call(0x00B7_AA80),
            Step::ClearDc08,
            Step::Cbc9c0,
            Step::Call(0x008E_6D00),
            Step::VCallArg(0x388, 0),
        ]);
    }

    #[test]
    fn attach_reset_keeps_bone_and_offset() {
        let mut c = AttachContext { f11f: [1; 3], bone: 5, f103: 5, blocks: [[9.0; 8]; 3], f11c: 1, f11d: 1, f11e: 0, offset: [1.0; 4] };
        let r = attach_reset(Some(&mut c), false, true, true, 7, [1.0, 2.0, 3.0, 4.0], true, 0).unwrap();
        assert_eq!((c.bone, c.f103, c.offset, c.blocks[1], c.f11e), (-1, -1, [0.0, 0.0, 0.0, 1.0], ATTACH_BLOCK, 1));
        assert_eq!(r, AttachResetCalls { keep_handle: false, e3c10: true, b7e090: true });
        let r = attach_reset(Some(&mut c), true, true, true, 7, [1.0, 2.0, 3.0, 4.0], false, 1).unwrap();
        assert_eq!((c.bone, c.f103, c.offset), (7, -1, [1.0, 2.0, 3.0, 4.0]));
        assert!(r.keep_handle && !r.e3c10 && !r.b7e090);
        attach_reset(Some(&mut c), true, true, false, 7, [1.0; 4], false, 1);
        assert_eq!(c.bone, -1);
        assert_eq!(attach_reset(None, true, true, true, 7, [1.0; 4], false, 0), None);
        assert_eq!(ATTACH_RESET_GLOBALS, (1, 0));
    }

    #[test]
    fn contact_pass_rules() {
        let c = [Contact { flags: 1, object: true }, Contact { flags: 2, object: true }, Contact { flags: 3, object: false }, Contact { flags: 3, object: true }];
        let r = contact_pass(1, 0, 0, 0, 0, &c);
        assert_eq!(r, ContactPass { b81b0: true, cleared: true, taken: vec![0, 3] });
        assert!(!contact_pass(0, 1, 0, 0, 0, &c).cleared);
        assert!(!contact_pass(0, 0, 1, 0, 0, &c).cleared);
        assert!(contact_pass(0, 0, 0, 0x10, 0, &c).taken.is_empty());
        assert!(contact_pass(0, 0, 0, 0, 0x200_0000, &c).taken.is_empty());
        assert!(contact_pass(0, 0, 0, 0x2000, 0, &c).taken.is_empty());
    }
}
