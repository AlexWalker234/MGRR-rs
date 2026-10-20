//! The work machine's `DeadStatePl0010` (node 0xB) and the forced Blade
//! Mode leaves that request it.
//!
//! Raiden's work machine (`+0x7CC`, context `StateMachineContextPl0010`
//! `+0x7D0`) builds its nodes with the factory `0x00B91CC0`; id 0xB is
//! `DeadStatePl0010` (ctor `0x00B812F0`, vtable `0x016A1608`). The forced
//! leaves call `0x00B92BE0(ctx, node, 100, 1)` (`blade_in_out::STATE_DEAD`): the *calling node* asks for
//! 0xB (`0x00D82510` on that node), so
//! - the root `Zangeki` (`0x00BD2570`, no life left) is replaced by `Dead`
//!   at root level: action 0x45's input then fires its leave check (the
//!   raised `+0x2F0`), runs Raiden's vtable `+0x388` (`0x00B87BD0`: action
//!   0) and `0x00B8A040`, which does nothing past `+0x3BCC` = 0 because the
//!   machine is no longer in 0x44: Raiden goes to idle, not to the resume
//!   action;
//! - the child `ZangekiChance` (`0x00BF89B0`) / `ZangekiIntercept`
//!   (`0x00BFF980`) is replaced by `Dead` under the root, which stays 0x44:
//!   the leave check fires the same way and `0x00B8A040` resets the machine
//!   and takes the resume action, as an LT release does.
//!
//! Either way `Dead` keeps the work's hold `+0x2F0` raised, so Blade Mode
//! cannot be taken again until LT is let go; the machine is reset out of
//! `Dead` by the next `0x00B89E20` (its state-0xB test).

use super::*;

/// Original: 0x00B92BE0 (request the work's `Dead` node) -- the request is
/// made when the work is idle (`+0x2F4..+0x300` clear, `+0x304` < 1,
/// `+0x5D8` <= 0, as `0x00B83E50`) or when forced (the fourth argument;
/// every caller passes 1).
pub fn dead_request(work_idle: bool, force: bool) -> bool {
    work_idle || force
}

/// Original: 0x00B90E10 (`DeadStatePl0010` slot 2, init) -- after the base
/// init `0x00D82210` (which always returns 1): `+0x324` = `+0x328` when
/// `+0x324` > 0, `+0x32C` = 1, `+0x2F4` / `+0x2F8` / `+0x304` = 0 and the
/// hold `+0x2F0` = 1.
pub fn dead_init(z: &mut crate::player::blade_states::ZangekiCtx) {
    // `+0x324` / `+0x328`: the port has no writer of `+0x324` (it stays 0,
    // `blade_hold::HoldInputs`), so the `> 0` test never takes.
    z.ev.f32c = true;
    z.f2f4 = false;
    z.f2f8 = false;
    z.f304 = 0;
    z.block.w0bc = 1;
}

/// Original: 0x00B90EA0 (`DeadStatePl0010` slot 4, execute) -- the hold
/// `+0x2F0` = 1 every frame, then the base execute (`0x00D82260`).
pub fn dead_execute(z: &mut crate::player::blade_states::ZangekiCtx) {
    z.block.w0bc = 1;
}

impl Controller {
    /// The work machine is in `Dead` (0xB): at root level (`work_dead`) or
    /// as the `Zangeki` root's child.
    /// Original: 0x00D82980 / 0x00D827E0 (in state 0xB: the roots and
    /// their children are searched)
    pub(super) fn work_in_dead(&self) -> bool {
        self.work_dead || self.blade.as_ref().is_some_and(|b| b.child == blade::Child::Dead)
    }

    /// `Dead`'s execute while it is the root (the child's runs in
    /// `blade_pre`).
    /// Original: 0x00B90EA0
    pub(super) fn work_dead_tick(&mut self) {
        if self.work_dead {
            dead_execute(&mut self.zctx);
        }
    }

    /// The root `Zangeki` asks for `Dead` (`0x00BD2570`: life `+0x870` < 1
    /// outside event kind 8, `0x00B92BE0(ctx, root, 100, 1)`). The switch
    /// (`0x00D82410`) runs the root's exit (slot 8, `0x00BD2F70`) and
    /// `Dead`'s init.
    /// Original: 0x00B92BE0, 0x00D82410, 0x00B90E10
    pub(super) fn zangeki_root_to_dead(&mut self, out: &mut TickOut) {
        if !dead_request(false, true) {
            return;
        }
        self.zangeki_exit(out);
        self.work_dead = true;
        dead_init(&mut self.zctx);
    }

    /// `ZangekiChance` (`0x00BF89B0`) or `ZangekiIntercept` (`0x00BFF980`)
    /// asks for `Dead` for itself (`0x00B92BE0(ctx, this, 100, 1)`): the
    /// switch runs the child's exit (`0x00BCD2C0` / `0x00BB6B30`) and
    /// `Dead`'s init; the root stays.
    /// Original: 0x00B92BE0, 0x00D82410, 0x00BCD2C0, 0x00BB6B30, 0x00B90E10
    pub(super) fn zangeki_child_to_dead(&mut self) {
        if !dead_request(false, true) {
            return;
        }
        let Some(child) = self.blade.as_ref().map(|b| (b.child, b.air)) else { return };
        match child {
            (blade::Child::Chance { .. }, air) => {
                // `0x00BCD2C0`: `+0x341C` = 0, `+0x40C8` = 0, `+0x4058` = 0,
                // the velocity cleared when entered in the air.
                let e = crate::player::event_qte_state::chance_exit(air);
                self.slow.timer = e.slow_timer;
                self.blade_fields.f40c8 = e.kind_40c8;
                if e.clear_velocity {
                    self.air.vel = Vec3::ZERO;
                }
            }
            (blade::Child::Intercept { s }, _) => {
                let mut kind = self.blade_fields.f40c8;
                let _ = crate::player::zangeki_writers::intercept_exit(&mut self.zctx, &s, &mut kind, &mut self.slow);
                self.blade_fields.f40c8 = kind;
            }
            _ => {}
        }
        if let Some(b) = self.blade.as_mut() {
            b.child = blade::Child::Dead;
        }
        dead_init(&mut self.zctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_and_init() {
        assert!(dead_request(false, true));
        assert!(dead_request(true, false));
        assert!(!dead_request(false, false));
        let mut z = crate::player::blade_states::ZangekiCtx::new();
        z.f2f4 = true;
        z.f2f8 = true;
        z.f304 = 3;
        z.ev.f32c = false;
        dead_init(&mut z);
        assert!(!z.f2f4 && !z.f2f8 && z.ev.f32c);
        assert_eq!((z.f304, z.block.w0bc), (0, 1));
        z.block.w0bc = 0;
        dead_execute(&mut z);
        assert_eq!(z.block.w0bc, 1);
    }
}
