//! The soldier's side of Raiden's AvoidMiddleOverJump
//! (`player/controller/avoid_vault.rs`): message 0x24.
//!
//! * vt+0x14C `0x00B2FE10` (can take a message): hit points above 0, not
//!   dying (`+0x4E4`), vt+0x274 = 0 (`0x004ED850`: `+0xA48`; *not
//!   modelled*, its writer is not ported: taken 0), not legless (`+0x1744`
//!   ≠ 1); for 0x24 also not busy (`0x00B2E880`: `+0xDD4` 0x400 / 0x200, the
//!   motion's guard flags 5 / 6; 0x800 and `+0xDD8` 0x200000 have no R-00
//!   writer, as in `director.rs`) and `+0x19B8` clear (`SetType` 8).
//! * vt+0x150 `0x00B40880` (take it): the sender becomes the handle
//!   `+0x40`, `+0x1ADC` = −1, `+0x1AE0..+0x1AE8` = 0 (no reader ported),
//!   then 0x24 → `0xA000E`.
//! * Action `0xA000E` `0x00B36870`: step 0 plays `0x1D7` (blend 8 frames,
//!   rate 1, map flag `0x8000000`), notices the sender (`0x00A88250` →
//!   battle: `found`, which keeps the `0xA....` action), releases the held
//!   item (`0x00B30B70`), the gun's motion (`0x00B34FD0`, only `0x20170`)
//!   and the shield soldiers' RPG drop (`0x20150` / `0x20152` with
//!   `+0xDD8` 0x20000000): neither class is in R-00, not ported; step 1:
//!   the motion's end → `SetWait` (vt+0x34C); the motion step
//!   `0x00AC80A0(1, 1)` (root motion as every action).

use super::*;

/// `0xA000E`'s unit and blend (`0x00AA4080(0x1D7, 0, 0.13333334, 1, ..)`).
pub const VAULT_OVER_UNIT: u32 = 0x1D7;
pub const VAULT_OVER_BLEND: f32 = 8.0 / 60.0;

impl Soldier {
    /// Message 0x24 through the full gate (`can_take_message`).
    pub fn accepts_vault(&self) -> bool {
        self.can_take_message(0x24)
    }

    /// Original: 0x00B2FE10 (Em0010 vt+0x14C, can take a message)
    ///
    /// The caller's `p3` ≠ 0 first calls `0x00A7C8A0` (engine, not
    /// modelled). The common gate, then by message: 0x24 not busy and
    /// `+0x19B8` clear; 0x25 `+0x19B8` clear; 0x26..0x29 always; any other
    /// message refused.
    pub fn can_take_message(&self, msg: u32) -> bool {
        // `0x00B2E880`, the parts with an R-00 writer.
        let busy = self.flag(5) || self.flag(6);
        message_gate(msg, self.hp > 0, self.dying, false, self.limb.mode == 1, busy, self.set_type == 8)
    }

    /// `0x00B40880` for message 0x24 (`take_message`): `from` is Raiden's
    /// position (the sender, noticed by `0xA000E`).
    pub fn take_vault(&mut self, from: Vec3) {
        self.face = Some(from);
        self.request(action::VAULTED_OVER);
    }

    /// Original: 0x00B36870 (Em0010 exec 0xA000E)
    pub(super) fn exec_vaulted_over(&mut self, out: &mut TickOut) {
        if self.step == 0 {
            self.play(VAULT_OVER_UNIT, VAULT_OVER_BLEND, 1.0);
            self.found(out);
            self.release_item();
            self.step = 1;
        }
        if self.step == 1 && self.finished() {
            self.set_wait();
        }
    }
}

/// `0x00B2FE10` as a pure function: `vt274` is vt+0x274 (`+0xA48`, not
/// modelled: false), `legless` `+0x1744` = 1, `w19b8` `+0x19B8` ≠ 0.
pub fn message_gate(msg: u32, alive: bool, dying: bool, vt274: bool, legless: bool, busy: bool, w19b8: bool) -> bool {
    if !alive || dying || vt274 || legless {
        return false;
    }
    match msg {
        0x24 => !busy && !w19b8,
        0x25 => !w19b8,
        0x26..=0x29 => true,
        _ => false,
    }
}

/// What `0x00B40880` does for one message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MessageTake {
    /// `0x00B39F00(state, p2, 0, 0)`.
    pub request: Option<(u32, u32)>,
    /// `0x00B30DE0` (reset timers, notify the player) is called.
    pub b30de0: bool,
    /// `0x00B30DE0` runs before the request (0x25 / 0x26).
    pub b30de0_first: bool,
    /// Bits OR'ed into `+0xDD8`.
    pub or_dd8: u32,
}

/// Original: 0x00B40880 (Em0010 vt+0x150, take a message)
///
/// `sender` 0 does nothing. Otherwise the sender becomes the handle
/// (`0x00A7C950` / `0x00A7C7F0` / `0x00A7C960`), `+0x1ADC` = −1 and
/// `+0x1AE0..+0x1AE8` = 0, then by message: 0x24 `0xA000E`; 0x25
/// `0xB0005` (`0xB0008` with bit 0x20000 of `0x01BEA094`), 0x26 `0xB0006`
/// (`0xB0009`), both after `0x00B30DE0`; 0x27 `0xB0007` then `0x00B30DE0`;
/// 0x28 / 0x29 `0xA0022` with 0 / 6, `0x00B30DE0` and `+0xDD8` |= 0x8000000.
pub fn take_message(msg: u32, sender: bool, g_bea094: u32) -> MessageTake {
    let mut o = MessageTake::default();
    if !sender {
        return o;
    }
    let alt = g_bea094 & 0x20000 != 0;
    match msg {
        0x24 => o.request = Some((0xA000E, 0)),
        0x25 | 0x26 => {
            let base = if msg == 0x25 { 0xB0005 } else { 0xB0006 };
            o.request = Some((if alt { base + 3 } else { base }, 0));
            o.b30de0 = true;
            o.b30de0_first = true;
        }
        0x27 => {
            o.request = Some((0xB0007, 0));
            o.b30de0 = true;
        }
        0x28 | 0x29 => {
            o.request = Some((0xA0022, if msg == 0x29 { 6 } else { 0 }));
            o.b30de0 = true;
            o.or_dd8 = 0x8000000;
        }
        _ => {}
    }
    o
}

/// The search's view of one enemy (`avoid_vault::VaultTarget`): listed while
/// active and not dying (`+0x4C0` bit 0x20 is set by every enemy's init
/// `0x00AC7C10`; `+0x4E4`: the soldier's `dying`, *inferred* "not alive"
/// for the other classes); vt+0x14C(0x24) only for the soldier class here
/// (the others are not of the vault's family, so their answer changes
/// nothing).
pub fn vault_target(enemy: &crate::enemy::Enemy, brain: &crate::enemy::brain::Brain) -> crate::player::controller::avoid_vault::VaultTarget {
    let s = brain.soldier();
    let dying = s.map_or(!brain.alive(), |s| s.dying);
    crate::player::controller::avoid_vault::VaultTarget {
        index: enemy.index,
        object: enemy.info.id,
        pos: brain.body().pos,
        listed: enemy.active && !dying,
        accepts: s.is_some_and(|s| s.accepts_vault()),
    }
}

/// vt+0x14C then vt+0x150 (`0x00BDD120`): the message reaches a soldier
/// that still takes it; `from` is Raiden's position.
pub fn deliver(brain: &mut crate::enemy::brain::Brain, from: Vec3) {
    if let Some(s) = brain.soldier_mut().filter(|s| s.accepts_vault()) {
        s.take_vault(from);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With the install: message 0x24 → `0xA000E` (`0x1D7`), battle, then
    /// `SetWait`; legless or `SetType` 8 soldiers refuse it.
    #[test]
    #[ignore]
    fn vaulted_over_with_the_install() {
        use crate::collision::CollisionWorld;
        use crate::enemy::assets::{EnemyBody, SoldierClass};
        let vfs = mgrr_vfs::Vfs::open_default().expect("MGR:R install not found");
        let class = SoldierClass::load(&vfs).unwrap();
        let body = EnemyBody::load(&vfs, 0x20010).unwrap();
        let info = crate::enemy::set::SetInfo {
            corps: usize::MAX, group: 0, set_no: 0, id: 0x20010, trans: Vec3::ZERO, rotation: 0.0, set_type: 0, kind: 0, set_flag: 0, set_rtn: 0, hp: 55,
            path_no: -1, bezier_no: -1, initial_rtn: 0, initial_pos: Vec3::ZERO, reflex_view: (60.0, 15.0, 15.0), scout_view: (60.0, 20.0, 25.0), item_alias: 0, free0: -1,
            drop_item_normal: 0, drop_item_stealth: 0, viscera_table_no: 0,
        };
        let new = || Soldier::new(class.motion_lib(mgrr_anim::Skeleton::from_wmb(&body.wmb)).unwrap(), std::sync::Arc::new(class.params.clone()), &info, 7, 1);
        let mut s = new();
        assert!(s.lib.map.get(VAULT_OVER_UNIT).is_some());
        assert!(s.accepts_vault());
        s.take_vault(Vec3::new(0.0, 0.0, 1.0));
        assert_eq!(s.action, action::VAULTED_OVER);
        let w = CollisionWorld::default();
        let mut trail = vec![s.action];
        for _ in 0..240 {
            let input = TickIn {
                target: TargetInfo { present: true, pos: Vec3::new(0.0, 0.0, 3.0), dist2: 9.0, hdist2: 9.0, ..Default::default() },
                other_attacking: false, global_cooldown: 0.0, leg_cooldown: 0.0, world: &w, time: 1.0, comrades: &[], target_life: 1.0, camera_yaw: 0.0, others: &[],
                blade_mode: false, on_screen: true,
            };
            s.tick(&input);
            if trail.last() != Some(&s.action) {
                trail.push(s.action);
            }
        }
        assert!(trail.len() > 1 && s.caution == Caution::Battle, "{trail:x?}");
        let mut t = new();
        t.set_type = 8;
        assert!(!t.accepts_vault());
        t.set_type = 0;
        t.limb.mode = 1;
        assert!(!t.accepts_vault());
    }

    #[test]
    fn take_message_by_kind() {
        assert_eq!(take_message(0x24, false, 0), MessageTake::default());
        assert_eq!(take_message(0x24, true, 0).request, Some((0xA000E, 0)));
        assert_eq!(take_message(0x25, true, 0).request, Some((0xB0005, 0)));
        assert_eq!(take_message(0x25, true, 0x20000).request, Some((0xB0008, 0)));
        assert_eq!(take_message(0x26, true, 0).request, Some((0xB0006, 0)));
        assert_eq!(take_message(0x26, true, 0x20000).request, Some((0xB0009, 0)));
        let t = take_message(0x27, true, 0x20000);
        assert_eq!((t.request, t.b30de0, t.b30de0_first), (Some((0xB0007, 0)), true, false));
        let t = take_message(0x29, true, 0);
        assert_eq!((t.request, t.or_dd8), (Some((0xA0022, 6)), 0x8000000));
        assert_eq!(take_message(0x28, true, 0).request, Some((0xA0022, 0)));
        assert_eq!(take_message(0x2A, true, 0).request, None);
    }

    #[test]
    fn message_gate_by_kind() {
        let g = |m, busy, w| message_gate(m, true, false, false, false, busy, w);
        assert!(g(0x24, false, false));
        assert!(!g(0x24, true, false));
        assert!(!g(0x24, false, true));
        assert!(g(0x25, true, false));
        assert!(!g(0x25, false, true));
        for m in 0x26..=0x29 {
            assert!(g(m, true, true));
        }
        assert!(!g(0x23, false, false));
        assert!(!g(0x2A, false, false));
        assert!(!message_gate(0x26, false, false, false, false, false, false));
        assert!(!message_gate(0x26, true, false, true, false, false, false));
        assert!(!message_gate(0x26, true, false, false, true, false, false));
    }
}
