//! Soldier-type requests and hit reactions of an enemy that carries a
//! partner soldier (`0x004E1300..0x004E5AA0`, `docs/re/r00_level.md`).
//!
//! The partner is the linked object when it is of class `DAT_01BE9D20`
//! (Em0010, the soldier); its calls (`0x00B39F00` request, `0x00B2EC00` /
//! `0x00B2ED20`, `0x00B4AE90`) and the object's own engine calls go through
//! [`PartnerHost`].
#![allow(dead_code)]

/// Action ids of the soldier-type requests (`0x1000xxxx`).
pub mod act {
    pub const VOICE_7: u32 = 0x1000_002B;
    pub const PARTNER_BROKEN: u32 = 0x1000_0029;
    pub const DEATH: u32 = 0x1000_002A;
    pub const HIT_20000: u32 = 0x1000_0024;
    pub const HIT_20: u32 = 0x1000_0025;
    pub const HIT_SPECIAL: u32 = 0x1000_001A;
    pub const HIT_800000: u32 = 0x1000_0021;
    pub const HIT_FRONT: u32 = 0x1000_0016;
    pub const HIT_BACK: u32 = 0x1000_0017;
    pub const HIT_2000000_FRONT: u32 = 0x1000_001F;
    pub const HIT_2000000_BACK: u32 = 0x1000_0020;
}

/// The object's fields these functions read and write.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SoldierWork {
    /// `+0x18C`.
    pub w18c: u32,
    /// `+0x364`: flag word (bit 2 set by every request).
    pub flags_364: u32,
    /// `+0x4A0`.
    pub w4a0: u32,
    /// `+0x4E4`.
    pub w4e4: u32,
    /// `+0x618`: the current action.
    pub action_618: u32,
    /// `+0x764`: voice work present.
    pub has_voice_764: bool,
    /// `+0x824` (u16): shake mode.
    pub shake_824: u16,
    /// `+0x828`: shake time.
    pub shake_828: u32,
    /// `+0x870`: life.
    pub life_870: i32,
    /// `+0x914`: the hit's relative yaw (set by the alive hit reaction).
    pub hit_yaw_914: f32,
    /// `+0x94`: the object's yaw (`+0x90` rotation, word 1).
    pub yaw_94: f32,
    /// `+0xA50`.
    pub wa50: u32,
    /// `+0xA9C`: the hit direction in radians.
    pub hit_dir_a9c: f32,
    /// `+0xDC0`, `+0xDC4`, `+0xDC8`, `+0xDCC`, `+0xDD0`, `+0xDDC`, `+0xE14`.
    pub w_dc0: u32,
    pub w_dc4: u32,
    pub w_dc8: u32,
    pub w_dcc: u32,
    pub w_dd0: u32,
    pub w_ddc: u32,
    pub w_e14: u32,
    /// `+0x1200`.
    pub w1200: u32,
    /// `+0x135C`.
    pub w135c: u32,
}

/// The hit record fields read (`CollisionAttackData`-style).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HitIn {
    /// `+0x0`: the kind.
    pub kind: u32,
    /// `+0x4`: damage.
    pub damage: u32,
    /// `+0x10` (low byte): hit-stop level.
    pub stop_10: u8,
    /// `+0x30`: the attack's yaw.
    pub yaw_30: f32,
    /// `+0x8C`: flag word 1.
    pub flags_8c: u32,
    /// `+0x90`: flag word 2.
    pub flags_90: u32,
}

/// The player fields the hit reaction reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AttackerIn {
    /// `+0x4C0` (low byte).
    pub b4c0: u8,
    /// `+0x4B0`: class id.
    pub class_4b0: u32,
}

/// Engine calls.
pub trait PartnerHost {
    /// `0x004E1460`: the partner exists (linked object of class
    /// `DAT_01BE9D20`).
    fn partner(&mut self) -> bool;
    /// The partner's `+0x814` (its mode).
    fn partner_mode(&mut self) -> u32;
    /// The partner's `+0x894` = 0.
    fn partner_clear_894(&mut self);
    /// `0x00B39F00(action, a, b, c)` on the partner.
    fn partner_request(&mut self, action: u32, a: u32, b: u32, c: u32);
    /// `0x00A9E0D0(partner +0x4F0)`: detach the partner's model.
    fn detach_partner_model(&mut self);
    /// `0x00B4AE90`.
    fn b4ae90(&mut self);
    /// `0x00B2EC00` on the partner.
    fn partner_b2ec00(&mut self) -> bool;
    /// `0x00B2ED20` on the partner.
    fn partner_b2ed20(&mut self);
    /// `0x00A7C950`: clear the partner handle.
    fn clear_partner_handle(&mut self);
    /// `0x008E5C50(n)`: voice.
    fn voice(&mut self, n: u32);
    /// `0x00A8CAB0`: the current action.
    fn current_action(&mut self) -> u32;
    /// `0x00A8CAF0(action, a, b, c)`.
    fn request(&mut self, action: u32, a: u32, b: u32, c: u32);
    /// `0x00A962D0(0, 0)`: the motion pause off.
    fn motion_pause_off(&mut self);
    /// vtable `+0x1FC`: invulnerable.
    fn invulnerable(&mut self) -> bool;
    /// vtable `+0x34C`: `SetWait`.
    fn set_wait(&mut self);
    /// `0x0093C1F0(group +0xBAB, +0x4F0, 2, 0, 0, 0, 10.0, 0.5, -1.0)`.
    fn group_message(&mut self, a: f32, b: f32, c: f32);
    /// `0x00AC8170(player)`: the attacker check for hit flag 0x40.
    fn attacker_ok(&mut self) -> bool;
    /// vtable `+0x30C(damage, 0)`.
    fn damage(&mut self, amount: u32);
    /// vtable `+0x21C(player, level, 0.01, 0)`: hit-stop.
    fn hit_stop(&mut self, level: u8, time: f32);
    /// vtable `+0x220(scale)`: gravity scale.
    fn gravity(&mut self, scale: f32);
    /// vtable `+0x198(player, hit, flags)`.
    fn react(&mut self, flags: u32);
    /// `0x00DDBA30(a)`: angle wrap.
    fn wrap_angle(&mut self, a: f32) -> f32;
}

/// Original: 0x004E1300 (partner: release its hold)
///
/// When the partner is not in the `0x00B2EC00` state, `0x00B2ED20` on it;
/// the handle is cleared either way.
pub fn release_partner(h: &mut dyn PartnerHost) {
    if h.partner() && !h.partner_b2ec00() {
        h.partner_b2ed20();
    }
    h.clear_partner_handle();
}

/// Original: 0x004E14D0 (soldier-type request with partner)
pub fn request_with_partner(w: &mut SoldierWork, action: u32, a: u32, b: u32, c: u32, h: &mut dyn PartnerHost) {
    w.flags_364 |= 2;
    w.w18c = w.w135c;
    if w.action_618 == act::VOICE_7 && w.has_voice_764 {
        h.voice(7);
    }
    // The exe repeats the two stores after the voice.
    w.flags_364 |= 2;
    w.w18c = w.w135c;
    if action & 0xFFFF_0000 != 0x0004_0000 {
        w.w_dcc = h.current_action();
        w.w_dd0 = w.w_dc0;
    }
    h.request(action, a, b, c);
    w.w_dc0 = 0;
    h.motion_pause_off();
    w.w_ddc = 0;
    if h.partner() {
        h.partner_request(action, a, b, c);
    }
    w.w_e14 = 0;
}

/// Original: 0x004E2700 (hit flags → reaction words)
pub fn hit_reaction_words(w: &mut SoldierWork, hit: &HitIn) {
    if hit.flags_90 & 0x800 == 0 {
        w.w_dc4 = 0;
    }
    if hit.flags_8c & 0x10_0000 != 0 {
        w.w_dc8 = 2;
    }
    if hit.flags_90 & 0x200 != 0 {
        w.w_dc8 = 4;
    }
}

/// The partner's part of the break-off (`0x004E3AB0` and the death branch
/// of `0x004E5AA0`): request `0x10000029`, its model detached, `0x00B4AE90`,
/// the hold released.
fn break_partner(h: &mut dyn PartnerHost) {
    h.partner_request(act::PARTNER_BROKEN, 0, 0, 0);
    h.detach_partner_model();
    h.b4ae90();
    release_partner(h);
}

/// Original: 0x004E3AB0 (soldier-type: partner broken off)
pub fn partner_broken_off(w: &mut SoldierWork, h: &mut dyn PartnerHost) {
    if h.partner() {
        if h.partner_mode() != 4 {
            w.shake_824 = 2;
            w.shake_828 = 120;
        }
        h.partner_clear_894();
        break_partner(h);
    }
    w.w4a0 = 0;
    if !h.invulnerable() && w.w1200 == 0 {
        h.set_wait();
        h.group_message(10.0, 0.5, -1.0);
    }
}

/// Whether a hit direction (degrees) counts as from behind: strictly
/// between 90 and 180 on either side.
pub fn from_behind(deg: f32) -> bool {
    (deg < -90.0 && deg > -180.0) || (deg > 90.0 && deg < 180.0)
}

/// The reaction action of a hit (`0x004E5AA0`, after the 0x20000 / 0x20
/// early outs).
pub fn hit_action(hit: &HitIn, attacker: Option<&AttackerIn>, hit_dir_rad: f32) -> u32 {
    if hit.kind == 0x18D || attacker.is_some_and(|a| a.class_4b0 == 0x2_0091) {
        return act::HIT_SPECIAL;
    }
    if hit.flags_90 & 0x80_0000 != 0 {
        return act::HIT_800000;
    }
    let back = from_behind(hit_dir_rad * 57.29578);
    match (hit.flags_90 & 0x200_0000 != 0, back) {
        (false, false) => act::HIT_FRONT,
        (false, true) => act::HIT_BACK,
        (true, false) => act::HIT_2000000_FRONT,
        (true, true) => act::HIT_2000000_BACK,
    }
}

/// Original: 0x004E5AA0 (soldier-type: hit reaction, partner variant)
///
/// Returns whether the hit was taken.
pub fn hit_reaction(w: &mut SoldierWork, hit: &HitIn, attacker: Option<&AttackerIn>, h: &mut dyn PartnerHost) -> bool {
    if matches!(hit.kind, 0 | 1 | 2 | 0x1B0 | 0x147) {
        return false;
    }
    if hit.flags_8c & 0x40 != 0 && !h.attacker_ok() {
        return false;
    }
    h.damage(hit.damage);
    if attacker.is_some_and(|a| a.b4c0 & 0x10 != 0) {
        h.hit_stop(hit.stop_10, 0.01);
        h.gravity(if matches!(hit.kind, 0x47 | 0x48 | 0x42) { 2.0 } else { 10.0 });
    }
    if hit.flags_8c & 0x2_0000 != 0 {
        request_with_partner(w, act::HIT_20000, 0, 0, 0, h);
        return true;
    }
    if hit.flags_8c & 0x20 != 0 {
        request_with_partner(w, act::HIT_20, 0, 0, 0, h);
        return true;
    }
    // A stack local cleared at entry, 0x40 with flag 0x10000 (listing 0x004E5BC6).
    let extra = if hit.flags_8c & 0x1_0000 != 0 { 0x40 } else { 0 };
    let action = hit_action(hit, attacker, w.hit_dir_a9c);
    request_with_partner(w, action, 0, 0, 0, h);
    let flags = extra | 1;
    if w.life_870 < 1 {
        if w.wa50 != 0 {
            hit_reaction_words(w, hit);
        }
        h.react(flags);
        w.w4e4 = 1;
        if h.partner() {
            break_partner(h);
        }
        w.flags_364 |= 2;
        w.w18c = w.w135c;
        let prev = h.current_action();
        w.w_dd0 = w.w_dc0;
        w.w_dcc = prev;
        h.request(act::DEATH, 0, 0, 0);
        w.w_dc0 = 0;
        h.motion_pause_off();
        w.w_ddc = 0;
        return true;
    }
    h.react(flags);
    w.hit_yaw_914 = h.wrap_angle(hit.yaw_30 - w.yaw_94);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct H {
        partner: bool,
        log: Vec<String>,
    }
    impl PartnerHost for H {
        fn partner(&mut self) -> bool {
            self.partner
        }
        fn partner_mode(&mut self) -> u32 {
            1
        }
        fn partner_clear_894(&mut self) {}
        fn partner_request(&mut self, a: u32, _: u32, _: u32, _: u32) {
            self.log.push(format!("p {a:#x}"));
        }
        fn detach_partner_model(&mut self) {}
        fn b4ae90(&mut self) {}
        fn partner_b2ec00(&mut self) -> bool {
            false
        }
        fn partner_b2ed20(&mut self) {
            self.log.push("ed20".into());
        }
        fn clear_partner_handle(&mut self) {
            self.log.push("clear".into());
        }
        fn voice(&mut self, n: u32) {
            self.log.push(format!("voice {n}"));
        }
        fn current_action(&mut self) -> u32 {
            0x55
        }
        fn request(&mut self, a: u32, _: u32, _: u32, _: u32) {
            self.log.push(format!("r {a:#x}"));
        }
        fn motion_pause_off(&mut self) {}
        fn invulnerable(&mut self) -> bool {
            false
        }
        fn set_wait(&mut self) {
            self.log.push("wait".into());
        }
        fn group_message(&mut self, _: f32, _: f32, _: f32) {}
        fn attacker_ok(&mut self) -> bool {
            true
        }
        fn damage(&mut self, _: u32) {}
        fn hit_stop(&mut self, _: u8, _: f32) {}
        fn gravity(&mut self, g: f32) {
            self.log.push(format!("g {g}"));
        }
        fn react(&mut self, f: u32) {
            self.log.push(format!("react {f:#x}"));
        }
        fn wrap_angle(&mut self, a: f32) -> f32 {
            a
        }
    }

    #[test]
    fn request_remembers_previous() {
        let mut w = SoldierWork { action_618: act::VOICE_7, has_voice_764: true, w_dc0: 9, w135c: 4, ..Default::default() };
        let mut h = H { partner: true, ..Default::default() };
        request_with_partner(&mut w, 0x1000_0016, 0, 0, 0, &mut h);
        assert_eq!((w.w_dcc, w.w_dd0, w.w_dc0, w.w18c, w.flags_364), (0x55, 9, 0, 4, 2));
        assert_eq!(h.log, ["voice 7", "r 0x10000016", "p 0x10000016"]);
        w.w_dcc = 0;
        request_with_partner(&mut w, 0x0004_0001, 0, 0, 0, &mut h);
        assert_eq!(w.w_dcc, 0);
    }

    #[test]
    fn hit_actions() {
        let hit = HitIn { kind: 5, ..Default::default() };
        assert_eq!(hit_action(&hit, None, 0.0), act::HIT_FRONT);
        assert_eq!(hit_action(&hit, None, 2.0), act::HIT_BACK);
        assert_eq!(hit_action(&hit, None, -2.0), act::HIT_BACK);
        let h2 = HitIn { flags_90: 0x200_0000, ..hit };
        assert_eq!(hit_action(&h2, None, 0.5), act::HIT_2000000_FRONT);
        let a = AttackerIn { b4c0: 0, class_4b0: 0x2_0091 };
        assert_eq!(hit_action(&hit, Some(&a), 0.0), act::HIT_SPECIAL);
    }

    #[test]
    fn death_breaks_partner() {
        let mut w = SoldierWork { life_870: 0, ..Default::default() };
        let mut h = H { partner: true, ..Default::default() };
        let hit = HitIn { kind: 5, flags_8c: 0x1_0000, ..Default::default() };
        assert!(hit_reaction(&mut w, &hit, None, &mut h));
        assert!(h.log.contains(&"react 0x41".to_string()));
        assert!(h.log.contains(&"p 0x10000029".to_string()));
        assert_eq!(h.log.last().unwrap(), "r 0x1000002a");
        assert_eq!(w.w4e4, 1);
        assert!(!hit_reaction(&mut w, &HitIn { kind: 0x147, ..hit }, None, &mut h));
    }

    #[test]
    fn broken_off_and_words() {
        let mut w = SoldierWork { w4a0: 3, ..Default::default() };
        let mut h = H { partner: true, ..Default::default() };
        partner_broken_off(&mut w, &mut h);
        assert_eq!((w.shake_824, w.shake_828, w.w4a0), (2, 120, 0));
        assert_eq!(h.log, ["p 0x10000029", "ed20", "clear", "wait"]);
        w.w_dc4 = 7;
        hit_reaction_words(&mut w, &HitIn { flags_8c: 0x10_0000, flags_90: 0x200, ..Default::default() });
        assert_eq!((w.w_dc4, w.w_dc8), (0, 4));
    }
}
