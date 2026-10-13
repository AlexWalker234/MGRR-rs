//! The Zandatsu states' exits: `ZangekiDatsuShortStatePl0010` `[8]`
//! (`0x00BB3420`) and `ZangekiDatsuJumpStatePl0010` `[8]` (`0x00BB2E30`).
//!
//! Both: when the state's gut handle (`+0x4C` short / `+0x54` jump, taken at
//! the enter) is still set and the gut is still held (its `+0x988`), the
//! reward by its colour (`0x0093BDD0`, the same call as the crush at `Flag0`
//! bit 11) and the gut released (`0x00ACE4A0`: detached, hidden, its effects
//! stopped). The crush clears the handle (`0x00A7C950`), so the exit only
//! rewards a Zandatsu left before its crush. The jump's exit then starts the
//! camera's R3 reset (`0x00DA0D70`).
//!
//! Not built (the port has no counterpart): the time-scale handle `+0x34`
//! eased back (`0x00E35DE0`, rate 10, short), `DAT_01DC08BC` / `DAT_01DC08D4`,
//! the context's `+0x2F4` / `+0x188` / `+0x3EC`, the global bits
//! `DAT_01BEA060 &= ~0x400` (short) / `~0x2000400` (jump), the camera presets
//! cleared (`0x00DA8810(0)`, `0x00DB3E80`, jump), the proxy's layer 6,
//! collision and gravity back, the proxy teleported to Raiden, `vtable +0x314`
//! and the velocities zeroed (short). The colour is not modelled: R-00's
//! reward is the full refill (colour 0).

use super::*;

impl Controller {
    /// Original: 0x00BB3420 (ZangekiDatsuShort exit), 0x00BB2E30 (ZangekiDatsuJump exit)
    pub(super) fn zandatsu_exit(&mut self, out: &mut TickOut) {
        if !self.zandatsu_done {
            // The gut still held: reward and release (the port's crush event
            // removes the spine, `combat.rs`).
            self.zandatsu_done = true;
            out.zandatsu_crush = true;
            self.hp = MAX_HP;
            self.life = 1.0;
            self.energy.refill();
        }
        if !self.zandatsu_short {
            out.camera_reset = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Zandatsu left before its crush still pays (the exits' reward); the
    /// jump one asks for the camera reset, the short one not.
    #[test]
    #[ignore]
    fn exit_rewards_an_uncrushed_zandatsu() {
        let vfs = mgrr_vfs::Vfs::open_default().unwrap();
        let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
        for short in [false, true] {
            let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
            let mut c = Controller::new(lib, Vec3::ZERO, 0.0);
            c.hp = 1;
            c.zandatsu_done = false;
            c.zandatsu_short = short;
            let mut out = TickOut::default();
            c.zandatsu_exit(&mut out);
            assert!(out.zandatsu_crush && c.hp == MAX_HP);
            assert_eq!(out.camera_reset, !short);
            // After the crush: no second reward.
            let mut out = TickOut::default();
            c.hp = 1;
            c.zandatsu_exit(&mut out);
            assert!(!out.zandatsu_crush && c.hp == 1);
        }
    }
}
