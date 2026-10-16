//! Em0010 helper/weapon/action functions of the block `0x00B2E1C0..0x00B34C00` that were
//! still undocumented in Rust: the `+0xD80` template copy, the held-weapon pose copy, the
//! drop-and-stop step, the wall-check request and the "stop" request `0x00B34C00`.
//! Engine calls come back as `Eff` values in call order; engine results are inputs.

use super::eff::*;

/// Original: 0x00B2ED20. `None` (returns 0) when the pointer at `+0xD80` is null; otherwise
/// returns 1 after: `0x00A82D50`, a copy of the 0x24-word exe data block at `0x018A7C18`
/// into the object at `+0xD80`, `0x00A82B40(obj, 4)` and `0x00A85340(result of 0x00A82D50)`.
pub fn template_copy_b2ed20(d80_set: bool) -> Option<Vec<Eff>> {
    if !d80_set {
        return None;
    }
    Some(vec![
        Eff::Call(0x00A8_2D50),
        Eff::CopyData { src: 0x018A_7C18, dst_ptr: 0xD80, words: 0x24 },
        Eff::CallPtrPlus { func: 0x00A8_2B40, ptr: 0xD80, add: 0 },
        Eff::Call(0x00A8_5340),
    ])
}

/// Original: 0x00B2F430. Clears `+0x768`, runs `0x00ACED80` and the per-frame update, then
/// three identical blocks (`slot` 0..3): when the `0x00A81330` handle and its `0x00A7C8A0`
/// object exist, the held object gets the 4 words at `this+0x50` and at `this+0x90`.
/// `ok[i]` = block i finds both the handle and the object.
pub fn pose_copy_b2f430(ok: [bool; 3]) -> Vec<Eff> {
    let mut v = vec![Eff::Set(0x768, 0), Eff::Call(0x00AC_ED80), Eff::Update];
    for (slot, present) in ok.into_iter().enumerate() {
        if present {
            v.push(Eff::HeldCopy4 { slot: slot as u8, from: 0x50, to: 0x50 });
            v.push(Eff::HeldCopy4 { slot: slot as u8, from: 0x90, to: 0x90 });
        }
    }
    v
}

/// Inputs of the `0x00B2FEC0` step.
#[derive(Clone, Copy, Debug, Default)]
pub struct FallIn {
    /// word at `+0x61C`
    pub step: i32,
    /// `0x00D46690(byte at +0xB24) != 0`
    pub d46690_ok: bool,
    /// word at `+0x4B0` (passed to `0x009F8EA0` on the failure path)
    pub w4b0: i32,
    /// short at `+0x198A` (first argument of `0x00AA4080`)
    pub h198a: i16,
    /// float at `+0x928` (speed, 0.15 after setup; ignored on the setup frame)
    pub speed: f32,
    /// float at `+0x910` (rate multiplier)
    pub rate: f32,
    /// float at `+0x924` (curve parameter before this frame; ignored on the setup frame)
    pub t: f32,
    /// result of the `0x00A581B0` curve sample: the new parameter
    pub sample_t: f32,
    /// position written by `0x00A581B0` (x, y, z)
    pub sample_pos: [f32; 3],
    /// direction written by `0x00A585A0(0.25, sample_t)` (x, y, z)
    pub dir: [f32; 3],
    /// `0x00A54A60(+0x924) != 0` (end of the move)
    pub done: bool,
    /// `+0x40..+0x50` (copied to `+0x1750` on completion)
    pub pos: [u32; 4],
}

/// The curve sample `0x00A581B0` is called with this step (`+0x928 * +0x910`) and `+0x924`.
pub fn fall_sample_args(speed: f32, rate: f32, t: f32) -> (f32, f32) {
    (speed * rate, t)
}

/// Original: 0x00B2FEC0. `+0xDD4 |= 0x800000`, vt+0x220(5.0). Setup frame (`+0x61C == 0`):
/// `0x00D46690(byte +0xB24)`; on 0 the failure report (`0x009F8EA0(buf, 10, +0x4B0, 0)`,
/// `0x00DD5650`) and vt+0x34C, else `0x00A5DCC0(r)`; then `0x00AA4080(+0x198A, 0, 2/15,
/// 1.0, 0, -1.0, 1.0)`, `+0x61C = 1`, `+0x924 = 0`, `+0x928 = 0.15`. Steps other than 0/1
/// return. Every frame: `0x00AC80A0(1.0, 1.0)`, the curve sample `0x00A581B0` (new `+0x924`,
/// position x/z into `+0x50`/`+0x58`), direction `0x00A585A0(0.25, t)` with
/// `+0x94 = atan2(dir.x, dir.z)`; when `0x00A54A60(+0x924)` reports the end, `+0x40..`
/// is copied to `+0x1750..` and vt+0x34C runs. The curve maths stay engine-side: the
/// sample and direction come in through `FallIn` (`fall_sample_args` gives the call args).
pub fn fall_step_b2fec0(i: &FallIn) -> Out {
    let mut o = Out::new(i.step);
    o.push(Eff::Or(0xDD4, 0x0080_0000));
    o.push(Eff::VtF(0x220, 5.0));
    if i.step == 0 {
        if i.d46690_ok {
            o.push(Eff::Call(0x00A5_DCC0));
        } else {
            o.push(Eff::CallN(0x009F_8EA0, vec![10, i.w4b0, 0]));
            o.push(Eff::Call(0x00DD_5650));
            o.push(Eff::Vt(0x34C));
        }
        o.push(Eff::CallN(
            0x00AA_4080,
            vec![
                i.h198a as i32,
                0,
                0x3E08_8889,
                0x3F80_0000,
                0,
                0xBF80_0000u32 as i32,
                0x3F80_0000,
            ],
        ));
        o.step = 1;
        o.push(Eff::Set(0x61C, 1));
        o.push(Eff::Set(0x924, 0));
        o.push(Eff::SetF(0x928, 0.15));
    } else if i.step != 1 {
        return o;
    }
    o.push(Eff::CallFF(0x00AC_80A0, 1.0, 1.0));
    o.push(Eff::SetF(0x924, i.sample_t));
    o.push(Eff::SetF(0x50, i.sample_pos[0]));
    o.push(Eff::SetF(0x58, i.sample_pos[2]));
    o.push(Eff::SetF(0x94, i.dir[0].atan2(i.dir[2])));
    if i.done {
        for k in 0..4 {
            o.push(Eff::Set(0x1750 + 4 * k, i.pos[k as usize]));
        }
        o.push(Eff::Vt(0x34C));
    }
    o
}

/// Original: 0x00B33370 (`obj` is the argument; nothing happens when it is 0). Calls
/// `0x00A7C7F0`, `0x00A7C960`, `0x00A7C8A0(0, obj, w4f0, 0, -1)` and `0x00A8C5F0` with the
/// same argument list (the decompile shows the stack values reused).
pub fn attach_b33370(obj: u32, w4f0: u32) -> Vec<Eff> {
    if obj == 0 {
        return Vec::new();
    }
    vec![
        Eff::Call(0x00A7_C7F0),
        Eff::Call(0x00A7_C960),
        Eff::CallN(0x00A7_C8A0, vec![0, obj as i32, w4f0 as i32, 0, -1]),
        Eff::CallN(0x00A8_C5F0, vec![0, obj as i32, w4f0 as i32, 0, -1]),
    ]
}

/// Probe request of `0x00B342F0` (`Em0010PhotoFrameRouteWallCheck`), handed to `0x0090FB00`.
#[derive(Clone, Debug, PartialEq)]
pub struct WallCheckReq {
    pub name: &'static str,
    /// `(0x009F8B40() << 16) | 7`
    pub flags: u32,
    pub kind: u32,
    pub mask: u32,
    /// the third argument of `0x00B342F0`
    pub arg: u32,
}

/// Original: 0x00B342F0 (partial). The request record is built from constants
/// (name, `10`, `0x3FF001B`, flags from `0x009F8B40`) and the caller's third argument;
/// the start/end vectors come from `D3DXVec3TransformNormal` on `this+0x10` plus the
/// first argument's four floats (their register inputs are not recoverable from the
/// decompile) and are not ported. The first scan loop (`0x00907640` over `+0x195C`, flag
/// `local_88`) only sets a local that is never read, so it has no effect. The function
/// returns the first component of the transformed zero vector.
pub fn wall_check_req_b342f0(r9f8b40: u32, arg: u32) -> WallCheckReq {
    WallCheckReq {
        name: "Em0010PhotoFrameRouteWallCheck",
        flags: (r9f8b40 << 16) | 7,
        kind: 10,
        mask: 0x03FF_001B,
        arg,
    }
}

/// Original: 0x00B33DE0 (flag part). `motions` are the motion ids (`+0x4B0`) of the up to
/// two objects of the previous wall-check hit's first entry (`None` for a missing or
/// non-type-1/2 object). Returns the new `(+0x1950, +0x1954, +0x1958)` flags, all cleared
/// first: `+0x1950` for class 0x20000/0x10000 (`0x009F93B0` / `0x009F9350`), `+0x1954` when
/// that id is exactly `0x12040`, `+0x1958` for class 0xD0000/0xE0000/0xF0000. The follow-up
/// "Em0010WallCheck" request (kind 10, mask `0x3FF001B`) takes register-sourced vectors and
/// is not ported.
pub fn wall_flags_b33de0(motions: &[Option<u32>]) -> (bool, bool, bool) {
    let (mut f50, mut f54, mut f58) = (false, false, false);
    for w in motions.iter().take(2).flatten() {
        match w & 0xF_0000 {
            0x2_0000 | 0x1_0000 => {
                f50 = true;
                if *w == 0x1_2040 {
                    f54 = true;
                }
            }
            0xD_0000 | 0xE_0000 | 0xF_0000 => f58 = true,
            _ => {}
        }
    }
    (f50, f54, f58)
}

/// Inputs of `0x00B345B0`.
#[derive(Clone, Copy, Debug, Default)]
pub struct DyingIn {
    /// word `[0x139]` (already dying)
    pub w139: i32,
    /// word `[0x570]` (vanish timer armed)
    pub w570: i32,
    /// word `[0x6C9]`
    pub w6c9: i32,
    /// word `[0x375]` (state bits)
    pub w375: u32,
    /// word `[0x5D2]`
    pub w5d2: i32,
    /// second argument
    pub p2: i32,
    /// third argument (vanish time in seconds; `<= 0` picks a random one)
    pub p3: f32,
    /// `0x00DDE300(0, 120.0)` result
    pub rand120: f32,
}

/// Original: 0x00B345B0. Starts the death: returns the new vanish timer `[0x56F]` (frames,
/// `None` when unchanged) and the effects. Default timer is 240 + rand(0..120) frames,
/// otherwise `p3 * 60`; afterwards `[0x139]=1`, `0x00B30B70()`, `0x00EAA6E0(9.0, 0)`.
/// `CallN(0x358, [arg, off])` stands for the vtable call `vt+0x358(arg, this+off)`; the
/// SE call `0x00E5E0C0(name, this, -1, 0)` is shown without its `this`/`0` arguments.
pub fn dying_b345b0(i: &DyingIn) -> (Option<i32>, Vec<Eff>) {
    if i.w139 == 0 || i.w570 != 0 || i.w6c9 != 0 {
        return (None, Vec::new());
    }
    let mut v = Vec::new();
    if i.w375 & 0x1000_0000 != 0 && i.p2 == 0 {
        v.push(Eff::CallN(0x0000_0358, vec![2, 0x10C0]));
        v.push(Eff::CallStrI(0x00E5_E0C0, "em0010_se_dmg_spark_death", -1));
    }
    let mut timer = None;
    if i.w375 & 0x100 == 0 {
        let t = if i.p3 <= 0.0 { i.rand120 + 240.0 } else { i.p3 * 60.0 };
        timer = Some(t as i32);
        v.push(Eff::Set(0x570 * 4, 1));
        v.push(Eff::Set(0x56F * 4, t as i32 as u32));
    }
    v.push(Eff::Set(0x139 * 4, 1));
    v.push(Eff::Call(0x00B3_0B70));
    v.push(Eff::CallFI(0x00EA_A6E0, 9.0, 0));
    if i.w5d2 == 0 {
        v.push(Eff::CallN(0x0000_0358, vec![0x20, 0x1170]));
    }
    (timer, v)
}

/// Inputs of `0x00B34C00`.
#[derive(Clone, Copy, Debug, Default)]
pub struct StopIn {
    /// word at `+0x4A0` before the call
    pub w4a0: i32,
    /// word at `+0x4A0` after `0x00AA39C0(0x14)`
    pub w4a0_after: i32,
    /// `0x00D7DEA0(2, *0x009F8B60(), 0)` result is non-null
    pub obj_created: bool,
    /// pointer at `+0x7B0` is non-null
    pub has_7b0: bool,
    /// vt+8 of the `+0x7B0` object returned non-zero
    pub vt8_nonzero: bool,
    /// `0x00A93B70(+0x7B0, 2)` returned non-zero
    pub a93b70_nonzero: bool,
}

/// Original: 0x00B34C00. Returns `(result, effects)`; the result is 1 except when the
/// `+0x7B0` object's group-2 test fails (0). `p2`/`p3` are stored at `+0x594` / `+0x590` of
/// the created object (`ObjSetF` with `ptr: 0` stands for a store into it).
pub fn stop_b34c00(i: &StopIn, w4f0: u32, p2: u32, p3: u32) -> (u32, Vec<Eff>) {
    if i.w4a0 == 0x14 {
        return (1, Vec::new());
    }
    let mut v = vec![Eff::CallI(0x00AA_39C0, 0x14)];
    if i.w4a0_after == 8 {
        v.push(Eff::Call(0x00A8_D2A0));
        v.push(Eff::Call(0x009F_8B60));
        if i.obj_created {
            v.push(Eff::ObjSetF { ptr: 0, off: 0x380, val: 0.0 });
            v.push(Eff::CallN(0x00D7_7C50, vec![w4f0 as i32, 0]));
            v.push(Eff::ObjSetF { ptr: 0, off: 0x594, val: f32::from_bits(p2) });
            v.push(Eff::ObjSetF { ptr: 0, off: 0x590, val: f32::from_bits(p3) });
            v.push(Eff::CallI(0x00D7_71D0, 0xB));
            v.push(Eff::Call(0x00A9_3A00));
            v.push(Eff::Call(0x00D7_B0F0));
            v.push(Eff::Call(0x00D7_B890));
        }
    } else if i.has_7b0 {
        v.push(Eff::ObjVt { ptr: 0x7B0, vt: 8 });
        if i.vt8_nonzero {
            v.push(Eff::CallN(0x00A9_3B70, vec![2]));
            if !i.a93b70_nonzero {
                return (0, v);
            }
            v.push(Eff::CallI(0x00AA_3A90, 0));
            v.push(Eff::CallI(0x00A9_3730, 0xB));
        }
    }
    (1, v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wall_flags_classes() {
        assert_eq!(wall_flags_b33de0(&[]), (false, false, false));
        assert_eq!(wall_flags_b33de0(&[Some(0x1_2040)]), (true, true, false));
        assert_eq!(wall_flags_b33de0(&[None, Some(0x2_0001)]), (true, false, false));
        assert_eq!(wall_flags_b33de0(&[Some(0xE_0000), Some(0x5_0000)]), (false, false, true));
    }

    #[test]
    fn dying_timer() {
        let base = DyingIn { w139: 1, rand120: 30.0, ..Default::default() };
        assert_eq!(dying_b345b0(&DyingIn { w139: 0, ..base }).0, None);
        assert_eq!(dying_b345b0(&base).0, Some(270));
        assert_eq!(dying_b345b0(&DyingIn { p3: 2.0, ..base }).0, Some(120));
        assert_eq!(dying_b345b0(&DyingIn { w375: 0x100, ..base }).0, None);
        let (_, e) = dying_b345b0(&DyingIn { w375: 0x1000_0000, w5d2: 1, ..base });
        assert!(e.iter().any(|x| matches!(x, Eff::CallStrI(0x00E5_E0C0, _, -1))));
    }

    #[test]
    fn template_needs_d80() {
        assert!(template_copy_b2ed20(false).is_none());
        assert_eq!(template_copy_b2ed20(true).unwrap().len(), 4);
    }

    #[test]
    fn pose_copy_blocks() {
        assert_eq!(pose_copy_b2f430([false; 3]).len(), 3);
        assert_eq!(pose_copy_b2f430([true, false, true]).len(), 3 + 4);
    }

    #[test]
    fn attach_null() {
        assert!(attach_b33370(0, 5).is_empty());
        assert_eq!(attach_b33370(7, 5).len(), 4);
    }

    #[test]
    fn stop_early_and_fail() {
        let i = StopIn { w4a0: 0x14, ..Default::default() };
        assert_eq!(stop_b34c00(&i, 0, 0, 0), (1, vec![]));
        let i = StopIn { w4a0: 3, w4a0_after: 3, has_7b0: true, vt8_nonzero: true, ..Default::default() };
        assert_eq!(stop_b34c00(&i, 0, 0, 0).0, 0);
        let i = StopIn { w4a0: 3, w4a0_after: 8, obj_created: true, ..Default::default() };
        assert_eq!(stop_b34c00(&i, 1, 2, 3).1.last(), Some(&Eff::Call(0x00D7_B890)));
    }

    #[test]
    fn fall_step() {
        let o = fall_step_b2fec0(&FallIn { step: 5, ..Default::default() });
        assert_eq!(o.effs.len(), 2);
        let o = fall_step_b2fec0(&FallIn { step: 1, done: true, ..Default::default() });
        assert_eq!(o.effs.last(), Some(&Eff::Vt(0x34C)));
        let o = fall_step_b2fec0(&FallIn { step: 1, dir: [1.0, 0.0, 0.0], sample_t: 0.5, ..Default::default() });
        assert!(o.effs.contains(&Eff::SetF(0x94, std::f32::consts::FRAC_PI_2)));
        assert!(o.effs.contains(&Eff::SetF(0x924, 0.5)));
        let o = fall_step_b2fec0(&FallIn { step: 0, w4b0: 7, ..Default::default() });
        assert!(o.effs.contains(&Eff::CallN(0x009F_8EA0, vec![10, 7, 0])));
        assert!(o.effs.contains(&Eff::SetF(0x928, 0.15)));
        assert_eq!(o.step, 1);
        assert_eq!(fall_sample_args(0.15, 2.0, 0.25), (0.3, 0.25));
        assert_eq!(wall_check_req_b342f0(3, 9).flags, 0x30007);
    }
}
