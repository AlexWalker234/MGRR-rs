//! The aerial attack request `0x00B86B00(light_ok, fresh, strong_ok)`:
//! which actions the strong / light presses start in the air, by the
//! sub-weapon kind (`0x00C13920` vtable `+0x68`).

/// The squared stick length the directional `0x5E` needs (300²).
pub const STICK_5E_SQ: f32 = 90000.0;

/// What `0x00B86B00` reads.
#[derive(Clone, Copy, Debug, Default)]
pub struct AirReqIn {
    /// Strong: pressed (`+0xCFC & +0xE24`) or buffered (`+0x256C`).
    pub strong: bool,
    /// Light: pressed (`+0xCFC & +0xE20`) or buffered (`+0x2568`).
    pub light: bool,
    /// The three arguments.
    pub light_ok: bool,
    pub fresh: bool,
    pub strong_ok: bool,
    /// `+0x2654`: bit 0 a `0x5E`, bit 1 a light, bit 2 a strong, bit 3 a
    /// dive this jump.
    pub flags: u32,
    /// `+0x268C`: the light string ended.
    pub light_done: bool,
    /// `0x00B86A90`: the skill `0x2000` gate.
    pub gate_2000: bool,
    /// `+0xD28`: the squared stick length.
    pub stick_sq: f32,
    /// The sub-weapon kind.
    pub kind: i32,
    /// `0x00B80980`: kind 5 with `+0x1400`.
    pub b80980: bool,
    /// Kind 3: the linked object (`0x00B7B200` / `0x00B7B230`) within
    /// `sqrt(+0x27BC)` of Raiden.
    pub linked_near: bool,
}

/// What it does: the actions requested in order (`0x00A8CAF0(id, 0, 0, 0)`),
/// the buffers cleared (`+0x256C` strong, `+0x2568` light), `+0x2620`
/// (the light's next unit) cleared, and `0x00B86010(1)` (the attack target).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AirReq {
    pub actions: Vec<u32>,
    pub clear_strong: bool,
    pub clear_light: bool,
    pub clear_2620: bool,
    pub attack_target: bool,
}

impl AirReq {
    fn strong(actions: &[u32]) -> Self {
        Self { actions: actions.to_vec(), clear_strong: true, clear_2620: true, ..Default::default() }
    }
}

/// Original: 0x00B86B00 (Raiden: aerial attack request) -- `None` when
/// nothing starts (the exe returns 0).
pub fn air_attack_request(i: &AirReqIn) -> Option<AirReq> {
    if i.strong && i.strong_ok {
        if i.flags & 1 == 0 && i.gate_2000 && i.stick_sq > STICK_5E_SQ {
            let mut r = AirReq::strong(&[0x5E]);
            if i.b80980 {
                r.actions.push(0xB4);
            }
            return Some(r);
        }
        if i.flags & 4 != 0 {
            // Bit 3 set, or a kind without a dive: on to the light.
            if i.flags & 8 == 0 {
                match i.kind {
                    0 => return Some(AirReq::strong(&[0x5D])),
                    2 => return Some(AirReq::strong(&[0x9B])),
                    5 => return Some(AirReq::strong(&[if i.b80980 { 0xB3 } else { 0x5D }])),
                    _ => {}
                }
            }
        } else {
            if i.kind == 3 {
                let mut r = AirReq::strong(&[0x9E]);
                r.attack_target = true;
                if i.linked_near {
                    r.actions.push(0xA1);
                }
                return Some(r);
            }
            let mut r = AirReq::strong(&[0x5C]);
            match i.kind {
                1 => r.actions.push(0xA6),
                2 => r.actions.push(0x9A),
                4 => r.actions.push(0xAD),
                5 if i.b80980 => r.actions.push(0xB2),
                _ => {}
            }
            return Some(r);
        }
    }
    let light_free = i.flags & 2 == 0 || !i.fresh;
    if !i.light_done && i.light_ok && light_free && i.light {
        let mut r = AirReq { actions: vec![0x5B], clear_light: true, clear_2620: i.fresh, ..Default::default() };
        if i.b80980 {
            r.actions.push(0xB1);
        }
        return Some(r);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> AirReqIn {
        AirReqIn { strong: true, light: true, light_ok: true, fresh: true, strong_ok: true, ..Default::default() }
    }

    #[test]
    fn strong_then_dive_then_light() {
        let r = air_attack_request(&base()).unwrap();
        assert_eq!(r, AirReq { actions: vec![0x5C], clear_strong: true, clear_2620: true, ..Default::default() });
        let r = air_attack_request(&AirReqIn { flags: 4, ..base() }).unwrap();
        assert_eq!(r.actions, [0x5D]);
        // Strong and dive used: the light, unless one was used this jump.
        let r = air_attack_request(&AirReqIn { flags: 0xC, ..base() }).unwrap();
        assert_eq!((r.actions.as_slice(), r.clear_light, r.clear_2620, r.clear_strong), (&[0x5B][..], true, true, false));
        assert!(air_attack_request(&AirReqIn { flags: 0xE, ..base() }).is_none());
        // In the string (`fresh` 0) the light goes on and keeps `+0x2620`.
        let r = air_attack_request(&AirReqIn { flags: 0xE, fresh: false, ..base() }).unwrap();
        assert_eq!((r.actions.as_slice(), r.clear_2620), (&[0x5B][..], false));
        assert!(air_attack_request(&AirReqIn { flags: 0xC, light_done: true, ..base() }).is_none());
    }

    #[test]
    fn directional_needs_skill_stick_and_bit0() {
        let i = AirReqIn { gate_2000: true, stick_sq: 90001.0, ..base() };
        assert_eq!(air_attack_request(&i).unwrap().actions, [0x5E]);
        assert_eq!(air_attack_request(&AirReqIn { b80980: true, ..i }).unwrap().actions, [0x5E, 0xB4]);
        assert_eq!(air_attack_request(&AirReqIn { stick_sq: 90000.0, ..i }).unwrap().actions, [0x5C]);
        assert_eq!(air_attack_request(&AirReqIn { flags: 1, ..i }).unwrap().actions, [0x5C]);
        // The directional comes before the used-strong test.
        assert_eq!(air_attack_request(&AirReqIn { flags: 0xC, ..i }).unwrap().actions, [0x5E]);
    }

    #[test]
    fn sub_weapon_kinds() {
        let k = |kind, flags| air_attack_request(&AirReqIn { kind, flags, ..base() }).unwrap().actions;
        assert_eq!(k(1, 0), [0x5C, 0xA6]);
        assert_eq!(k(2, 0), [0x5C, 0x9A]);
        assert_eq!(k(4, 0), [0x5C, 0xAD]);
        assert_eq!(k(5, 0), [0x5C]);
        assert_eq!(k(2, 4), [0x9B]);
        assert_eq!(k(5, 4), [0x5D]);
        // Kinds 1 / 3 / 4 have no dive: the light.
        assert_eq!(k(1, 4), [0x5B]);
        let r = air_attack_request(&AirReqIn { kind: 3, linked_near: true, ..base() }).unwrap();
        assert_eq!((r.actions.as_slice(), r.attack_target), (&[0x9E, 0xA1][..], true));
        let r = air_attack_request(&AirReqIn { kind: 5, b80980: true, ..base() }).unwrap();
        assert_eq!(r.actions, [0x5C, 0xB2]);
    }
}
