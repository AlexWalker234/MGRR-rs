//! Small pure pieces of the Em0010 helper/action block `0x00B2E1C0..0x00B30330`.
//!
//! Engine calls (motion starts, vtable calls, handle lookups) are not made
//! here; each function takes the values the original reads (named by object
//! offset) and returns what it decides.

/// Follow-up chosen by `0x00B2E1C0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum E1c0 {
    /// Step 0: `+0x13A0 = 1`.
    SetFlag13a0,
    /// Call vt+0x34C.
    CallVt34c,
    Nothing,
}

/// Original: 0x00B2E1C0 (Em0010 step prologue)
pub fn choose_b2e1c0(step: i32, a82e80: bool, w18f0: i32) -> E1c0 {
    if step == 0 {
        E1c0::SetFlag13a0
    } else if a82e80 && w18f0 != 0 {
        E1c0::CallVt34c
    } else {
        E1c0::Nothing
    }
}

/// Original: 0x00B2E200 (timer `+0x1088` in frames; +120 when `+0x4A8 & 0x40`)
pub fn timer_b2e200(seconds: f32, w4a8: u32) -> f32 {
    let t = seconds * 60.0;
    if w4a8 & 0x40 != 0 {
        t + 120.0
    } else {
        t
    }
}

/// What `0x00B2E2D0` decides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct E2d0Out {
    /// New `+0x13DC` (old `+0x13E0`).
    pub w13dc: i32,
    /// New `+0x13E0` (old `+0x13DC`).
    pub w13e0: i32,
    /// Either kind is 6 (the two slot handles get released).
    pub either_is_6: bool,
    /// `+0xFC0` byte.
    pub b_fc0: u8,
    /// Argument of the `0x00AC8660(0, x)` lookup stored into `+0x12D0`.
    pub lookup_arg_12d0: Option<u32>,
    /// Kind 3 stores `+0x12D4 = 1`, `+0x12D0 = 1`.
    pub fixed_12d0_12d4: Option<(i32, i32)>,
    /// `+0x19D0`: `vt(+0x754 object)+0x34(0x71) * 60`.
    pub w19d0: f32,
}

/// Engine calls, in order, after the swap: `0x00A81330` twice, then twice
/// `0x00A7C960(0x00A7C7F0())`; when either kind is 6, the two handles are
/// fetched again (`0x00A81330` x2) and each non-null one gets
/// `0x00A7C960(0x00A7C7F0())` then `0x00A7C950()`. Then `+0xFC0 = 0`,
/// `0x00EAA6E0(10.0, 0)`, the kind-2/3 `+0x12D0` stores and `+0x19D0`.
/// Original: 0x00B2E2D0 (Em0010 swap of the two kind slots)
pub fn swap_b2e2d0(w13dc: i32, w13e0: i32, ac8470: bool, vt34_71: f32) -> E2d0Out {
    let (a, b) = (w13e0, w13dc);
    let mut o = E2d0Out {
        w13dc: a,
        w13e0: b,
        either_is_6: a == 6 || b == 6,
        b_fc0: 0,
        lookup_arg_12d0: None,
        fixed_12d0_12d4: None,
        w19d0: vt34_71 * 60.0,
    };
    if a == 2 {
        o.lookup_arg_12d0 = Some(if ac8470 { 0x9C } else { 0x9B });
    } else if a == 3 {
        o.fixed_12d0_12d4 = Some((1, 1));
    }
    o
}

/// Byte image of `+0x197C..+0x19A6`, the per-kind motion-id tables written
/// by `0x00B2E5F0`.
pub const TABLE_BASE: usize = 0x197C;
pub const TABLE_LEN: usize = 0x2A;

fn put32(buf: &mut [u8; TABLE_LEN], off: usize, v: u32) {
    let o = off - TABLE_BASE;
    buf[o..o + 4].copy_from_slice(&v.to_le_bytes());
}

fn put16(buf: &mut [u8; TABLE_LEN], off: usize, v: u16) {
    let o = off - TABLE_BASE;
    buf[o..o + 2].copy_from_slice(&v.to_le_bytes());
}

/// Original: 0x00B2E5F0 (Em0010 motion table by kind 0..4; other kinds
/// write nothing). Only the offsets the original stores are written.
pub fn motion_table_b2e5f0(kind: u32, buf: &mut [u8; TABLE_LEN]) {
    let list: &[(usize, u32)] = match kind {
        0 => &[
            (0x197C, 0x0245_0241),
            (0x1980, 0x0247_0247),
            (0x1984, 0x025D_025A),
            (0x1988, 0x024E_0260),
            (0x198C, 0x0250_024F),
            (0x1990, 0x0265_0264),
            (0x1994, 0x0254_0253),
            (0x1998, 0x0229_0255),
            (0x199C, 0x022E_022C),
            (0x19A2, 0x01EA_01F6),
        ],
        1 => &[
            (0x197C, 0x0468_0454),
            (0x1980, 0x0468_0468),
            (0x1984, 0x0470_046C),
            (0x1988, 0x0478_0474),
            (0x198C, 0x0478_0478),
            (0x1990, 0x047C_047B),
            (0x199A, 0x0481_0481),
            (0x199E, 0x047D_0483),
            (0x19A2, 0x048C_048C),
        ],
        2 => &[
            (0x197C, 0x0293_0292),
            (0x1980, 0x0293_0293),
            (0x1984, 0x0298_0297),
            (0x1988, 0x0294_0299),
            (0x198C, 0x0294_0294),
            (0x1990, 0x0296_0295),
            (0x1994, 0x029B_029A),
            (0x1998, 0x029E_029C),
            (0x199C, 0x02C1_029F),
            (0x19A0, 0x02B1_029D),
        ],
        3 => &[
            (0x197C, 0x0524_0521),
            (0x1980, 0x0524_0524),
            (0x1984, 0x0532_0531),
            (0x1988, 0x0527_0533),
            (0x198C, 0x0527_0527),
            (0x1990, 0x052E_052D),
            (0x1994, 0x052A_0529),
            (0x1998, 0x053F_052B),
            (0x199C, 0x0541_0540),
            (0x19A0, 0x0542_052F),
        ],
        4 => &[
            (0x197C, 0x026D_0268),
            (0x1980, 0x026D_026D),
            (0x1984, 0x0272_0271),
            (0x1988, 0x026F_0273),
            (0x198C, 0x026F_026F),
            (0x1990, 0x027A_0279),
            (0x1994, 0x0276_0275),
            (0x1998, 0x0285_0277),
            (0x199C, 0x0288_0286),
            (0x19A2, 0x0281_0289),
        ],
        _ => &[],
    };
    // Kinds 0 and 4 store a 16-bit value at +0x19A0 before the dword at +0x19A2.
    match kind {
        0 => put16(buf, 0x19A0, 0x263),
        4 => put16(buf, 0x19A0, 0x27B),
        _ => {}
    }
    for &(o, v) in list {
        put32(buf, o, v);
    }
}

/// Original: 0x00B2E880 (Em0010 flag test)
pub fn flag_b2e880(w_dd4: u32, w_dd8: u32) -> bool {
    if w_dd4 & 0xE00 == 0 {
        (w_dd8 >> 21) & 1 != 0
    } else {
        true
    }
}

/// Original: 0x00B2E8F0 (`false` = returns 0; otherwise the `0x00AC87B0` result is returned)
pub fn runs_ac87b0_b2e8f0(w_dd4: u32) -> bool {
    w_dd4 & 0x100 == 0
}

/// Original: 0x00B2E920 (Em0010 "target in reach" test). Returns the 16
/// bytes written to `+0x1A40` (`+0x16D0..` with the second float + 1.0)
/// when it succeeds.
pub fn reach_b2e920(
    w764_set: bool,
    e2740: bool,
    a8d3d0_7: bool,
    f44: f32,
    f8e4: f32,
    src16d0: [f32; 4],
) -> Option<[f32; 4]> {
    if w764_set && !e2740 {
        return None;
    }
    if a8d3d0_7 && f44 < f8e4 {
        let mut v = src16d0;
        v[1] += 1.0;
        Some(v)
    } else {
        None
    }
}

/// Original: 0x00B2EA70 (same idea with `0x00A8D3D0(10)`; copies the vector unchanged)
pub fn reach_b2ea70(
    w764_set: bool,
    e2740: bool,
    a8d3d0_10: bool,
    src16d0: [f32; 4],
) -> Option<[f32; 4]> {
    if w764_set && !e2740 {
        return None;
    }
    if a8d3d0_10 {
        Some(src16d0)
    } else {
        None
    }
}

/// Original: 0x00B2EDB0
pub fn has_19b8_b2edb0(w19b8: i32) -> bool {
    w19b8 != 0
}

/// Original: 0x00B2EFD0 (`+0x1B4C` timer from `rand(1, 10)`)
pub fn timer_b2efd0(rand_1_10: u32) -> f32 {
    (rand_1_10 as f32 * 0.1 + 5.0) * 60.0
}

/// Stores and call arguments of `0x00B2F010`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct F010Out {
    /// `+0x1B24`
    pub w1b24: i32,
    /// `+0xF40`
    pub f_f40: f32,
    /// `vt+0x110(1)`
    pub vt110_arg: i32,
    /// `vt+0x358(0x1CC, 0)`
    pub vt358_args: (i32, i32),
}

/// Original: 0x00B2F010 (Em0010 enter)
pub fn enter_b2f010() -> F010Out {
    F010Out { w1b24: 1, f_f40: 150.0, vt110_arg: 1, vt358_args: (0x1CC, 0) }
}

/// Original: 0x00B2F060 (voice event name of the versus line type 0..4)
pub fn vs_type_name_b2f060(t: i32) -> Option<&'static str> {
    match t {
        0 => Some("em0010_vs_type_a"),
        1 => Some("em0010_vs_type_b"),
        2 => Some("em0010_vs_type_c"),
        3 => Some("em0010_vs_type_d"),
        4 => Some("em0010_vs_type_e"),
        _ => None,
    }
}

/// Voice-line state `+0x1B54` and timer `+0x1B58`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VoiceState {
    pub state: i32,
    pub timer: f32,
}

/// Voice request issued by `0x00B2F0F0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VoiceCmd {
    None,
    /// Play this event (state 2 and 4: its handle goes to `+0x1B5C`).
    Play(&'static str),
    /// State 5 finished: play the type event of `+0x1B50` (see
    /// [`vs_type_name_b2f060`]) and state returns to 0.
    PlayVsType(i32),
}

/// Original: 0x00B2F0F0 (Em0010 voice sequence). `dt` is `+0x910`,
/// `playing` the `0x00E58ED0(+0x1B5C)` result, `vs_type` is `+0x1B50`.
pub fn voice_b2f0f0(s: &mut VoiceState, dt: f32, playing: bool, vs_type: i32) -> VoiceCmd {
    match s.state {
        1 => {
            s.timer = 60.0;
            s.state += 1;
            VoiceCmd::Play("em0010_vs_type_e")
        }
        2 => {
            s.timer -= dt;
            if s.timer < 0.0 {
                s.state += 1;
                VoiceCmd::Play("em0010_vo_line_action_fail")
            } else {
                VoiceCmd::None
            }
        }
        3 => {
            if !playing {
                s.state += 1;
                s.timer = 30.0;
            }
            VoiceCmd::None
        }
        4 => {
            s.timer -= dt;
            if s.timer < 0.0 {
                s.state += 1;
                VoiceCmd::Play("em0010_vo_line_tandem_lost")
            } else {
                VoiceCmd::None
            }
        }
        5 => {
            if !playing {
                s.state = 0;
                VoiceCmd::PlayVsType(vs_type)
            } else {
                VoiceCmd::None
            }
        }
        _ => VoiceCmd::None,
    }
}

/// What `0x00B2F270` decides in one call.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct F270Out {
    /// New `+0x61C`.
    pub step: i32,
    /// Motion started: (id, flags).
    pub motion: Option<(u32, u32)>,
    /// Case 2 stores: `+0x19C0 = 1`, `+0x364 |= 0x400000` and the pointer fields.
    pub case2_stores: bool,
    /// `vt(0x00C209F0 object)+0x14(10)`.
    pub vt14_10: bool,
    /// The shared `0x00AC80A0(1.0, 1.0)` tick.
    pub tick: bool,
}

/// Original: 0x00B2F270 (Em0010 action steps 0..3). `a94ce0` = motion finished.
pub fn steps_b2f270(step: i32, a94ce0: bool) -> F270Out {
    let mut o = F270Out { step, ..Default::default() };
    match step {
        0 => {
            o.motion = Some((0x396, 0x800_0000));
            o.step += 1;
            o.tick = true;
            if a94ce0 {
                o.step += 1;
            }
        }
        1 => {
            o.tick = true;
            if a94ce0 {
                o.step += 1;
            }
        }
        2 => {
            o.case2_stores = true;
            o.motion = Some((0x397, 0));
            o.vt14_10 = true;
            o.step += 1;
            o.tick = true;
        }
        3 => o.tick = true,
        _ => {}
    }
    o
}

/// Original: 0x00B2F6A0 / 0x00B2F6C0 / 0x00B2F6E0 / 0x00B2F770 (all four are the
/// same body: when `+0x1764 == 0` call vt+0x1F0(0))
pub fn call_vt1f0_when_unset(w1764: i32) -> bool {
    w1764 == 0
}

/// What `0x00B2FA30` decides.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fa30Out {
    pub step: i32,
    pub w_dd8: u32,
    /// Step 0 only: `0x00AC8E10(1)` and `0x00A937E0()`.
    pub entered: bool,
    /// Step 0 with `+0x764 != 0`: `0x008E5C50(5)`.
    pub call_8e5c50_5: bool,
    pub tick: bool,
}

/// Original: 0x00B2FA30 (Em0010 hold action steps 0..1)
pub fn steps_b2fa30(step: i32, w_dd8: u32, w764_set: bool) -> Fa30Out {
    let mut o = Fa30Out { step, w_dd8, ..Default::default() };
    if step == 0 {
        o.w_dd8 |= 0x80_0000;
        o.entered = true;
        o.call_8e5c50_5 = w764_set;
        o.step = 1;
    } else if step != 1 {
        return o;
    }
    o.tick = true;
    o
}

/// Stores made by `0x00B2FD20`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fd20Out {
    /// New `+0xDD8`.
    pub w_dd8: u32,
    /// `+0x1ADC..+0x1AFC`, eight dwords.
    pub w1adc: [i32; 8],
}

/// Engine calls, in order: `0x00AC4140()` first, then these stores, then
/// the partner notify (`clear_notify_b2fd20`, `0x004E3AB0`), then
/// `0x00EAA6E0(9.0, 0)` twice and `0x00A87B80()`.
/// Original: 0x00B2FD20 (Em0010 clear of the two slots)
pub fn clear_b2fd20(w_dd8: u32) -> Fd20Out {
    Fd20Out { w_dd8: w_dd8 | 0x400_0000, w1adc: [-1, 0, 0, 0, -1, 0, 0, 0] }
}

/// Original: 0x00B2FD20 (gate of the `0x004E3AB0` call)
pub fn clear_notify_b2fd20(w_ddc: u32, handle_ok: bool, obj_ok: bool, cast_ok: bool) -> bool {
    w_ddc & 0x2000 != 0 && handle_ok && obj_ok && cast_ok
}

/// `0x00B30080` state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct B30080 {
    /// `+0x61C`
    pub step: i32,
    /// `+0x920`
    pub f920: f32,
    /// `+0x940`
    pub w940: i32,
    /// `+0x1740`
    pub w1740: i32,
    /// `+0x13A0`
    pub w13a0: i32,
    /// `+0x8F0..+0x8FC`
    pub v8f0: [f32; 4],
}

/// Calls requested by `0x00B30080`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct B30080Out {
    /// Motion start (id, blend seconds, flags).
    pub motion: Option<(u32, f32, u32)>,
    pub call_vt34c: bool,
    pub tick: bool,
    /// `vt+0x308(0.1, 0.00017453292, 0.08726646, 0)`
    pub call_vt308: bool,
}

/// Original: 0x00B30080 (Em0010 guard action; `+0x1B6C = 1` each call).
/// `done` = `0x00A94CE0(0)`, `has_target` = `+0xA84 != 0`, `dist_sq` = `+0xA8C`,
/// `reach_sq` = `(sqrt(DAT_01646208) + 4)^2` (the constant is passed in).
pub fn guard_b30080(
    s: &mut B30080,
    done: bool,
    has_target: bool,
    dist_sq: f32,
    reach_sq: f64,
) -> B30080Out {
    let mut o = B30080Out::default();
    match s.step {
        0 => {
            s.w13a0 = 1;
            o.motion = Some((0x1FE, 0.3, 0x800_0000));
            s.step += 1;
            s.f920 = 600.0;
            s.w940 = 0;
            s.w1740 = 0;
            if done {
                s.step += 1;
            }
            o.tick = true;
        }
        1 => {
            if done {
                s.step += 1;
            }
            o.tick = true;
        }
        2 | 3 => {
            if s.step == 2 {
                o.motion = Some((0x1FF, 0.2, 0));
                s.step += 1;
            }
            if done {
                s.w940 += 1;
                if s.w940 > 9 {
                    s.step += 1;
                }
            }
            o.tick = true;
        }
        4 | 5 => {
            if s.step == 4 {
                o.motion = Some((0x200, 0.3, 0x800_0000));
                s.step += 1;
            }
            if done {
                o.call_vt34c = true;
            }
            o.tick = true;
        }
        _ => {}
    }
    if !has_target || s.step > 3 {
        return o;
    }
    if (dist_sq as f64) <= reach_sq && s.f920 > 0.0 {
        let d = 0.349_065_84_f32;
        if s.w940 == 1 {
            for v in s.v8f0.iter_mut() {
                *v -= d;
            }
        } else if s.w940 == 2 {
            for v in s.v8f0.iter_mut() {
                *v += d;
            }
        }
    }
    o.call_vt308 = true;
    o
}

/// Original: 0x00B30330 (Em0010 target-angle test). `Some(4)` = call
/// `0x00A8CB60(4)`; `state` is `0x00A8CAC0()`, `angle_diff` the wrapped
/// heading difference, `dist_sq` is `+0xA8C`.
pub fn state_b30330(has_target: bool, state: i32, angle_diff: f32, dist_sq: f32) -> Option<i32> {
    if !has_target {
        return None;
    }
    if (state != 3 || angle_diff.abs() <= 2.356_194_5) && (state != 3 || dist_sq >= 9.0) {
        return None;
    }
    Some(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_gates() {
        assert_eq!(choose_b2e1c0(0, false, 0), E1c0::SetFlag13a0);
        assert_eq!(choose_b2e1c0(1, true, 1), E1c0::CallVt34c);
        assert_eq!(timer_b2e200(1.0, 0x40), 180.0);
        assert!(flag_b2e880(0x100 << 2, 0));
        assert!(flag_b2e880(0, 1 << 21));
        assert!(!runs_ac87b0_b2e8f0(0x100));
        assert_eq!(timer_b2efd0(10), 360.0);
        assert_eq!(state_b30330(true, 3, 3.0, 100.0), Some(4));
        assert_eq!(state_b30330(true, 3, 1.0, 100.0), None);
        assert_eq!(state_b30330(true, 3, 1.0, 4.0), Some(4));
        assert_eq!(state_b30330(true, 2, 3.0, 4.0), None);
        assert_eq!(vs_type_name_b2f060(4), Some("em0010_vs_type_e"));
        assert_eq!(vs_type_name_b2f060(5), None);
    }

    #[test]
    fn reach_copies() {
        let v = [1.0, 2.0, 3.0, 4.0];
        assert_eq!(reach_b2e920(false, false, true, 0.0, 1.0, v), Some([1.0, 3.0, 3.0, 4.0]));
        assert_eq!(reach_b2e920(true, false, true, 0.0, 1.0, v), None);
        assert_eq!(reach_b2ea70(true, true, true, v), Some(v));
    }

    #[test]
    fn swap_and_table() {
        let o = swap_b2e2d0(1, 2, true, 1.0);
        assert_eq!((o.w13dc, o.w13e0, o.lookup_arg_12d0, o.w19d0), (2, 1, Some(0x9C), 60.0));
        let mut b = [0u8; TABLE_LEN];
        motion_table_b2e5f0(1, &mut b);
        assert_eq!(&b[0..4], &0x0468_0454u32.to_le_bytes());
        motion_table_b2e5f0(0, &mut b);
        assert_eq!(&b[0x19A0 - TABLE_BASE..0x19A2 - TABLE_BASE], &0x263u16.to_le_bytes());
        motion_table_b2e5f0(9, &mut [0u8; TABLE_LEN]);
    }

    #[test]
    fn voice_sequence() {
        let mut s = VoiceState { state: 1, timer: 0.0 };
        assert_eq!(voice_b2f0f0(&mut s, 1.0, false, 0), VoiceCmd::Play("em0010_vs_type_e"));
        s.timer = 0.5;
        assert_eq!(
            voice_b2f0f0(&mut s, 1.0, false, 0),
            VoiceCmd::Play("em0010_vo_line_action_fail")
        );
        assert_eq!(s.state, 3);
        voice_b2f0f0(&mut s, 1.0, false, 0);
        assert_eq!((s.state, s.timer), (4, 30.0));
    }

    #[test]
    fn steps() {
        let o = steps_b2f270(0, true);
        assert_eq!((o.step, o.motion), (2, Some((0x396, 0x800_0000))));
        assert_eq!(steps_b2f270(2, false).step, 3);
        let mut g = B30080::default();
        let o = guard_b30080(&mut g, false, true, 0.0, 100.0);
        assert_eq!((g.step, g.f920, o.call_vt308), (1, 600.0, true));
        assert_eq!(steps_b2fa30(0, 0, true).w_dd8, 0x80_0000);
        assert_eq!(clear_b2fd20(0).w_dd8, 0x400_0000);
    }
}
