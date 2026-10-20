//! Raiden's writes to the target manager (`TargetManagerImplement`,
//! `0x00C26530`, the singleton `DAT_01BEA108`; `game_mgr::TargetManager`).
//!
//! Every access to the manager goes through `0x00C26530` (it creates the
//! singleton on first use); its callers are Raiden's lock-on upkeep
//! `0x00B856E0` (tail), the Zangeki root execute `0x00BD2570`, the entity
//! removal `0x00A806D0` and two DLC Zangeki roots (`0x0089BFC0`,
//! `0x008D02B0`, not in R-00). Only `0x00B856E0` reads a slot (A and B, as
//! "still empty" gates), so no camera or HUD code reads the manager in the
//! exe: the lock-on camera and the reticle read Raiden's lock handle.
//!
//! The manager's list (`0x00A7CA30`) is the global entity list; the port
//! builds it each frame from the live enemies (`combat.rs`).

use crate::game_mgr::{TargetManager, Unit};
use crate::player::zangeki_ctx_fields::RootLockOut;
use bevy::prelude::*;

/// `0x00B856E0`: the lock / Blade Mode partner must be nearer than this
/// (m, between the two objects' vtable `+0x68` points).
pub const PARTNER_RANGE: f32 = 5.0;
/// `0x00B856E0`: the slot A search (vtable `+0x58`, `0x00C27130`): 30°
/// around Raiden's yaw, 5 m.
pub const A_CONE: f32 = 0.523_598_8;
pub const A_RANGE: f32 = 5.0;

/// What the tail of `0x00B856E0` reads.
#[derive(Debug, Clone, Copy)]
pub struct UpkeepIn {
    /// The object of the lock handle `+0x129C` (when it resolves and its
    /// part's `+0x34` is set).
    pub lock_owner: Option<Entity>,
    /// `DAT_018A9EEC` (a RAY is up: `enemy::ray::Ray::boss_flag`).
    pub boss_flag: bool,
    /// `0x00B7A490`: the LT press of this frame.
    pub lt_pressed: bool,
    /// `0x00B7D160`: the handle `+0x11A8` if it resolves, else `+0x1198`
    /// (the grab partner), with its position.
    pub partner: Option<(Entity, Vec3)>,
    /// Raiden (`+0x1188`, the copy of `+0x4F0`), the source of the search.
    pub raiden: Unit,
    /// `+0x94`.
    pub yaw: f32,
    /// `0x00B7A500`: Blade Mode is wanted (LT held).
    pub blade_wanted: bool,
}

/// Original: 0x00B856E0 (the tail after the lock-on handles, from
/// `0x00B85907`):
/// slot C = the lock target's object (none while `DAT_018A9EEC` is set);
/// on an LT press with slot B empty, the partner within 5 m goes to C and,
/// if B is still empty, to B; on an LT press with slot A empty, the nearest
/// entity within 30° of Raiden's yaw and 5 m (`0x00C27130`) goes to A;
/// without Blade Mode wanted, B and A are cleared.
pub fn upkeep_tail(tm: &mut TargetManager, list: &[Unit], i: &UpkeepIn) {
    let c = if i.boss_flag { None } else { i.lock_owner };
    tm.set_c(c, list);
    if i.lt_pressed && tm.get_b(list).is_none() {
        if let Some((p, at)) = i.partner {
            let from = i.raiden.pos;
            if at.distance(from) < PARTNER_RANGE {
                tm.set_c(Some(p), list);
                if tm.get_b(list).is_none() {
                    tm.set_b(Some(p), list);
                }
            }
        }
    }
    if i.lt_pressed && tm.get_a(list).is_none() {
        if let Some(e) = TargetManager::pick_any(list, &i.raiden, i.yaw, A_CONE, A_RANGE) {
            tm.set_a(Some(e), list);
        }
    }
    if !i.blade_wanted {
        tm.set_b(None, list);
        tm.set_a(None, list);
    }
}

/// Original: 0x00BD2570 (the target-manager calls of the Zangeki root's
/// lock-on part, decided by `zangeki_ctx_fields::root_lock`): slot B = the
/// lock-on target; with the state's `+0x34`, B, C and A cleared (in that
/// order).
pub fn apply_root_lock(tm: &mut TargetManager, list: &[Unit], out: RootLockOut, target: Option<Entity>) {
    if out.set_b {
        tm.set_b(target, list);
    }
    if out.clear {
        tm.set_b(None, list);
        tm.set_c(None, list);
        tm.set_a(None, list);
    }
}

/// Original: 0x00A806D0 (the slot part of removing an entity from the
/// list, from `0x00A817F0` / `0x00A819A0`): a removed entity held by slot
/// A, C or B is let go.
pub fn entity_removed(tm: &mut TargetManager, list: &[Unit], e: Entity) {
    if tm.get_a(list) == Some(e) {
        tm.set_a(None, list);
    }
    if tm.get_c(list) == Some(e) {
        tm.set_c(None, list);
    }
    if tm.get_b(list) == Some(e) {
        tm.set_b(None, list);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(i: u32) -> Entity {
        Entity::from_raw_u32(i).unwrap()
    }

    fn base() -> UpkeepIn {
        UpkeepIn {
            lock_owner: None,
            boss_flag: false,
            lt_pressed: false,
            partner: None,
            raiden: Unit::new(e(100), Vec3::ZERO),
            yaw: 0.0,
            blade_wanted: true,
        }
    }

    #[test]
    fn slot_c_follows_the_lock_unless_the_boss_flag() {
        let list = vec![Unit::new(e(1), Vec3::new(0.0, 0.0, 8.0))];
        let mut tm = TargetManager::default();
        let mut i = base();
        i.lock_owner = Some(e(1));
        upkeep_tail(&mut tm, &list, &i);
        assert_eq!(tm.get_c(&list), Some(e(1)));
        i.boss_flag = true;
        upkeep_tail(&mut tm, &list, &i);
        assert_eq!(tm.get_c(&list), None);
    }

    #[test]
    fn lt_press_fills_a_and_the_partner() {
        let list = vec![Unit::new(e(1), Vec3::new(0.0, 0.0, 3.0)), Unit::new(e(2), Vec3::new(4.0, 0.0, 0.0))];
        let mut tm = TargetManager::default();
        let mut i = base();
        i.lt_pressed = true;
        i.partner = Some((e(2), Vec3::new(4.0, 0.0, 0.0)));
        upkeep_tail(&mut tm, &list, &i);
        // e(1) is straight ahead within 5 m; e(2) is 90° off.
        assert_eq!(tm.get_a(&list), Some(e(1)));
        assert_eq!(tm.get_b(&list), Some(e(2)));
        assert_eq!(tm.get_c(&list), Some(e(2)));
        // A partner 5 m away or more is not taken.
        let mut tm = TargetManager::default();
        i.partner = Some((e(2), Vec3::new(5.0, 0.0, 0.0)));
        upkeep_tail(&mut tm, &list, &i);
        assert_eq!(tm.get_b(&list), None);
        // Without Blade Mode wanted, A and B are let go.
        tm.set_b(Some(e(2)), &list);
        i.blade_wanted = false;
        i.lt_pressed = false;
        upkeep_tail(&mut tm, &list, &i);
        assert_eq!((tm.get_a(&list), tm.get_b(&list)), (None, None));
    }

    #[test]
    fn root_lock_and_removal() {
        let list = vec![Unit::new(e(1), Vec3::ZERO)];
        let mut tm = TargetManager::default();
        apply_root_lock(&mut tm, &list, RootLockOut { set_b: true, clear: false }, Some(e(1)));
        assert_eq!(tm.get_b(&list), Some(e(1)));
        // A target outside the list is not stored.
        apply_root_lock(&mut tm, &list, RootLockOut { set_b: true, clear: false }, Some(e(9)));
        assert_eq!(tm.get_b(&list), Some(e(1)));
        tm.set_c(Some(e(1)), &list);
        entity_removed(&mut tm, &list, e(1));
        assert_eq!((tm.get_b(&list), tm.get_c(&list)), (None, None));
        tm.set_b(Some(e(1)), &list);
        apply_root_lock(&mut tm, &list, RootLockOut { set_b: false, clear: true }, None);
        assert_eq!(tm.get_b(&list), None);
    }
}
