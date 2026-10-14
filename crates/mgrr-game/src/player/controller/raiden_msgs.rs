#![allow(dead_code)] // pure decisions, wired in when the engine state exists
//! Raiden message filter, grab response and attack multipliers
//! (0x00B8C900..0x00B8DE40), as pure decisions.

/// Engine state the message filter reads.
#[derive(Clone, Copy, Debug, Default)]
pub struct MsgCtx {
    /// `DAT_01BEA090`.
    pub flags_090: u32,
    /// The message came with a sender (param 3 non-null).
    pub has_sender: bool,
    /// `0x00A7C8A0` resolved the sender to an object.
    pub sender_obj: bool,
    /// Index 0xC61 (`+0x3184`) non-zero.
    pub held_3184: bool,
    /// Sender `vtable +0x180` result.
    pub sender_vt180: bool,
    /// Current action is `0x10B`.
    pub in_action_10b: bool,
    /// Own `vtable +0x1D8` (locked on).
    pub locked_on: bool,
    /// Index 0x14FC (`+0x53F0`).
    pub flags_53f0: u32,
    /// `0x00A81330` non-zero (a held handle).
    pub held_handle: bool,
    /// The held handle resolves (`0x00A7C8A0`).
    pub live_handle: bool,
}

/// Messages accepted without further conditions.
const ALWAYS: &[i32] = &[
    0xB, 0xE, 0xF, 0x10, 0x11, 0x1A, 0x1B, 0x1C, 0x23, 0x2A, 0x2D, 0x30, 0x31, 0x33, 0x37, 0x38,
    0x39, 0x40, 0x42, 0x44, 0x45, 0x46, 0x49, 0x4A, 0x4B, 0x4C, 0x51, 0x52, 0x57, 0x58, 0x59,
    0x5A, 0x5B, 0x5C, 0x5D, 0x5E, 0x5F, 0x60, 0x61, 0x62, 99, 100, 0x68, 0x69, 0x6B,
];

/// Original: 0x00B8C900 (Pl0000 slot 83, message accept filter).
pub fn message_accepted(msg: i32, c: &MsgCtx) -> bool {
    if c.flags_090 & 0x1000 != 0 {
        return false;
    }
    let handle = c.held_handle && c.live_handle;
    if !c.has_sender {
        return msg == 8 && handle;
    }
    if !c.sender_obj {
        return false;
    }
    match msg {
        0 => !c.held_3184 && c.sender_vt180,
        8 => handle,
        0x28 | 0x29 => !c.in_action_10b && !c.locked_on,
        0x32 => (c.flags_53f0 >> 30) & 1 == 0,
        0x3A => !c.held_handle,
        m => ALWAYS.contains(&m),
    }
}

/// Original: 0x00B8CBD0 (Pl0000 slot 97, grab response). Returns 9, 8 or -1.
/// `rec` is the record's (`+0x8C`, `+0x11`).
pub fn grab_response(
    msg: i32,
    has_sender: bool,
    sender_obj: bool,
    rec: Option<(u32, u8)>,
    in_vt32c: bool,
    b7e760: bool,
    held_3184: bool,
) -> i32 {
    if !has_sender || !sender_obj {
        return -1;
    }
    let (flags, kind) = match rec {
        Some(r) => r,
        None => return -1,
    };
    if in_vt32c {
        return -1;
    }
    if msg == 0x49 && !b7e760 {
        return 9;
    }
    if !held_3184 && flags & 0x4000_0000 != 0 && flags & 0x2000_0000 == 0 && flags & 0x0200_0000 == 0 {
        return if kind > 5 { -1 } else { 8 };
    }
    -1
}

/// What the grabbed slot does after its sender checks.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct GrabbedPlan {
    /// `+0x10D4` = 8.0 and `+0x2568` / `+0x256C` / `+0x25A4` = 0.
    pub reset_fields: bool,
    /// `0x00B7B380(sender, pos, 1)`: attach to the grabber.
    pub attach: bool,
    /// Action 0x2E, then `vtable +0x220(10.0)`.
    pub action: Option<u32>,
    pub vt220: Option<f32>,
    /// Action 0x33 for a grabber of kind `0x20070`.
    pub follow_action: Option<u32>,
}

/// Original: 0x00B8CC70 (Pl0000 slot 98, grabbed). `grabber` is the resolved
/// grabber's `+0x4B0`.
pub fn grabbed_plan(response: i32, has_sender: bool, grabber: Option<u32>) -> GrabbedPlan {
    let mut p = GrabbedPlan::default();
    let kind = match (has_sender, grabber) {
        (true, Some(k)) => k,
        _ => return p,
    };
    p.reset_fields = true;
    if response == 9 {
        p.attach = true;
        p.action = Some(0x2E);
        p.vt220 = Some(10.0);
        if kind == 0x20070 {
            p.follow_action = Some(0x33);
        }
    }
    p
}

/// `DAT_01BEA010 & 0x80000003` reduced like the original's signed modulo
/// (a negative value stays negative).
pub fn dat_slot(v: u32) -> i32 {
    let u = (v & 0x8000_0003) as i32;
    if u < 0 {
        ((u.wrapping_sub(1)) | -4) + 1
    } else {
        u
    }
}

/// Original: 0x00B8DBB0 (attack multiplier A). `ty` is the weapon type
/// (`+0x58`); `fixed` is `+0x17EC`; `entry` is the `+0x142C` table value for
/// the type's upgrade level (`None` without an upgrade record); the two
/// scales are `+0x1C9C[DAT_01BEA024]` and `+0x1DF0[dat_slot]`.
pub fn attack_mult_a(ty: i32, fixed: f32, entry: Option<f32>, scale_a: f32, scale_b: f32) -> f32 {
    let base = if ty == 8 { fixed } else { entry.unwrap_or(1.0) };
    base * scale_a * scale_b
}

/// Byte offset of table entry `(level + ty * 6) * 0x14`.
pub fn upgrade_entry_offset(level: u8, ty: i32) -> i32 {
    (level as i32 + ty * 6) * 0x14
}

/// Original: 0x00B8DC40 (attack multiplier B): the `+0x19CC` table entry for
/// the mode's upgrade record, 1.0 without one, times the same two scales.
pub fn attack_mult_b(entry: Option<f32>, scale_a: f32, scale_b: f32) -> f32 {
    entry.unwrap_or(1.0) * scale_a * scale_b
}

/// Original: 0x00B8DDD0 (attack multiplier D): weapon 8 uses `+0x17FC`; else
/// the table entry at `(byte3 + 0x103 + ty * 6) * 0x14`, 1.0 without an
/// upgrade record.
pub fn attack_mult_d(ty: i32, fixed: f32, entry: Option<f32>) -> f32 {
    if ty == 8 {
        fixed
    } else {
        entry.unwrap_or(1.0)
    }
}

/// Table offset used by [`attack_mult_d`].
pub fn upgrade_entry_offset_d(byte3: u8, ty: i32) -> i32 {
    (byte3 as i32 + 0x103 + ty * 6) * 0x14
}

/// Original: 0x00B8DE40 (upgrade byte 3 of the current weapon's record, 0
/// without one).
pub fn upgrade_byte3(rec: Option<[u8; 4]>) -> u8 {
    rec.map(|r| r[3]).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter() {
        let mut c = MsgCtx { has_sender: true, sender_obj: true, ..Default::default() };
        assert!(message_accepted(0xB, &c));
        assert!(!message_accepted(0x20, &c));
        assert!(!message_accepted(0, &c));
        c.sender_vt180 = true;
        assert!(message_accepted(0, &c));
        c.held_3184 = true;
        assert!(!message_accepted(0, &c));
        c.flags_53f0 = 1 << 30;
        assert!(!message_accepted(0x32, &c));
        c.in_action_10b = true;
        assert!(!message_accepted(0x28, &c));
        c.flags_090 = 0x1000;
        assert!(!message_accepted(0xB, &c));
        let h = MsgCtx { held_handle: true, live_handle: true, ..Default::default() };
        assert!(message_accepted(8, &h));
        assert!(!message_accepted(0xB, &h));
    }

    #[test]
    fn grab() {
        assert_eq!(grab_response(0x49, true, true, Some((0, 0)), false, false, true), 9);
        assert_eq!(grab_response(1, true, true, Some((0x4000_0000, 5)), false, true, false), 8);
        assert_eq!(grab_response(1, true, true, Some((0x4000_0000, 6)), false, true, false), -1);
        assert_eq!(grab_response(1, true, true, Some((0x6000_0000, 0)), false, true, false), -1);
        assert_eq!(grab_response(1, true, true, None, false, true, false), -1);
        let p = grabbed_plan(9, true, Some(0x20070));
        assert_eq!((p.attach, p.action, p.follow_action), (true, Some(0x2E), Some(0x33)));
        assert_eq!(grabbed_plan(8, true, Some(0)).action, None);
        assert_eq!(grabbed_plan(9, false, Some(0)), GrabbedPlan::default());
    }

    #[test]
    fn mults() {
        assert_eq!(dat_slot(5), 1);
        assert_eq!(dat_slot(0x8000_0003), -1);
        assert_eq!(attack_mult_a(8, 2.0, None, 1.5, 2.0), 6.0);
        assert_eq!(attack_mult_a(1, 2.0, None, 1.0, 1.0), 1.0);
        assert_eq!(attack_mult_b(Some(3.0), 2.0, 1.0), 6.0);
        assert_eq!(upgrade_entry_offset(2, 3), 20 * 0x14);
        assert_eq!(attack_mult_d(8, 4.0, Some(9.0)), 4.0);
        assert_eq!(upgrade_entry_offset_d(1, 0), 0x104 * 0x14);
        assert_eq!(upgrade_byte3(Some([0, 0, 0, 7])), 7);
        assert_eq!(upgrade_byte3(None), 0);
    }
}
