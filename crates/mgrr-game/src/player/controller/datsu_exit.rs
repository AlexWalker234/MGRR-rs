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
//! The rest of both exits, by what each is in the port:
//!
//! * `+0x34` (short) / `+0x3C` (jump): the state's motion handle; the short
//!   exit fades its `Datsu_Blend` node out (`0x00E35DE0(node, handle, 10)`),
//!   then both set it to −1. The port's next state's unit blends in instead.
//! * Blade Mode work `+0x2F4`, `+0x188` (the aerial flag), `+0x3EC` (the
//!   action Blade Mode resumes): cleared; the port drops the whole Blade
//!   Mode work when the Zandatsu starts (`enter_zandatsu`: `blade = None`).
//! * `DAT_01DC08BC` / `DAT_01DC08D4` (the 斬 display of the chance slow,
//!   `0x00B85350`): cleared; the port's slow ends at the exit
//!   (`slow.end()`, `zan_disp` with it).
//! * `DAT_01BEA060 &= ~0x400` (short) / `~0x2000400` (jump): the event /
//!   Zangeki bit that `0x00BCDBC0` sets and the QTE bit; the port has no
//!   global for them (the tunnelling guard `0x00B84BF0` that reads 0x400 is
//!   not built).
//! * Jump: `0x00DA8810(0)` (camera state blend 0) and `0x00DB3E80(0, 0)`
//!   (shake off): the port's camera has neither (not built), only the R3
//!   reset `0x00DA0D70` (`camera_reset`).
//! * Short: the proxy's layer 6 (`0x008E5C50`), on again (`0x008E6D00`),
//!   gravity back (`0x008E4580(pos, 1)` teleports the proxy to Raiden),
//!   `vtable +0x314`, the velocity `+0x890` = (0, 0, 0, 1): the port's body
//!   is Raiden's proxy, so only the velocity is reset (`knock_vel`, the body's `vel_y`).
//! * The colour: `0x0093BDD0(colour, +0x87C, +0x884)` pays by the gut's
//!   colour; R-00's guts are colour 0, whose reward is the full refill.
//!   Other colours (repair / item drops) are not R-00's and not built.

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
        if self.zandatsu_short {
            // `+0x890` = (0, 0, 0, 1).
            self.knock_vel = Vec3::ZERO;
            self.body.vel_y = 0.0;
        } else {
            out.camera_reset = true;
        }
        self.datsu_jump = Default::default();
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
#[cfg(test)]
mod probe_tmp {
    use super::*;
    #[test]
    #[ignore]
    fn probe_flags() {
        let vfs = mgrr_vfs::Vfs::open_default().unwrap();
        let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
        let mut lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
        for n in ["pl0010_8550", "pl0010_8580", "pl0010_8581", "pl0010_8582", "pl0010_2171", "pl0010_2182"] {
            let s = lib.seq(n);
            println!("{n}: {:?}", s.flags);
            println!("  fx {:?}", s.effects.iter().map(|e| (e.start, e.eff_no)).collect::<Vec<_>>());
        }
        let sk = lib.skeleton.clone();
        println!("root ids {:?} f00 {:?}", sk.bones.iter().filter(|b| b.parent.is_none()).map(|b| b.id).collect::<Vec<_>>(), sk.index_of(0xF00).map(|i| (sk.bones[i].parent.map(|p| sk.bones[p].id), sk.bones[i].bind_world)));
        for name in ["pl0010_8581", "pl0010_8582"] {
            let m = lib.motion(name).unwrap();
            let mut p = crate::player::motion::MotionPlayer::default();
            p.play(crate::player::motion::Track { name: name.into(), motion: m, seq: lib.seq(name), frame: 0.0, looping: false, loops: 0, root_scale: Vec3::ONE, mirror: false }, 0.0);
            let mut snd = Vec::new();
            let mut tot = Vec3::ZERO;
            for f in 0..160 {
                if f % 10 == 0 || f == 52 {
                    let mut pose = mgrr_anim::Pose::default();
                    p.pose(&sk, &mut pose);
                    let mut w = Vec::new();
                    sk.world_matrices(&pose, &mut w);
                    let at = |id: i16| sk.index_of(id).map(|i| w[i].w_axis.truncate());
                    println!("{name} f{f}: rootacc {tot:.2?} f00 {:.2?} b0 {:.2?} b9 {:.2?}", at(0xF00), at(0), at(9));
                }
                let r = p.step(1.0, &mut snd);
                tot += r.translation;
                if p.finished() { break; }
            }
        }
    }
}
