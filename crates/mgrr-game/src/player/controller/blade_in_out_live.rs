//! The Controller's host of the Blade Mode enter / leave ports
//! (`blade_in_out.rs`): `0x00B7E090`, `0x00B8A040`, `0x00B89F80` (in action
//! 0x45's input `0x00B95270`) and `0x00B89E20` run here on the live path.
//!
//! The engine calls the port has no home for are logged no-ops:
//! Raiden's vtable `+0x39C` (not identified), the sheath's
//! `0x00A9E120(3, 0x711, 0)` (no attach list on the Controller) and the time
//! groups `0x00A94BC0(2..8, 1/60)` (the port's model has no time groups).

use super::blade_in_out::{self as bio, BladeInOutHost, LeaveIn};
use super::blade_work::AllowedIn;
use super::*;

struct BladeIo<'a> {
    c: &'a mut Controller,
    pad: &'a PadState,
    cam_yaw: f32,
    out: &'a mut TickOut,
    /// `Some`: `0x00A8CAF0` only stores the action (the exe's request is a
    /// field write, the last one of the frame wins).
    defer: Option<Option<(u32, u32)>>,
}

impl BladeInOutHost for BladeIo<'_> {
    /// `0x00D82980` on `+0x7CC`: 0x44 is the live Zangeki node, 0xB the
    /// work's `Dead` node (root or the root's child, `work_dead.rs`).
    fn in_state(&self, state: u32) -> bool {
        match state {
            bio::STATE_ZANGEKI => self.c.act == Act::Blade && self.c.blade.is_some(),
            bio::STATE_DEAD => self.c.work_in_dead(),
            _ => false,
        }
    }
    /// `0x00D82DE0` → `0x00D82D10`: the root node's exit (slot 8), here the
    /// Zangeki exit `0x00BD2F70`; a root `Dead` has the base exit only.
    fn reset_work_machine(&mut self) {
        if self.c.blade.is_some() {
            self.c.zangeki_exit(self.out);
        }
        self.c.work_dead = false;
    }
    /// The work `+0x7D0` is the Controller's `zctx`: always there.
    fn work_ok(&self) -> bool {
        true
    }
    /// `0x00A8CAF0(id, arg)`: 0x45 is Blade Mode; 0 / 1 idle; else the
    /// port's state of that id.
    fn request_action(&mut self, id: u32, arg: u32) {
        if let Some(d) = self.defer.as_mut() {
            *d = Some((id, arg));
            return;
        }
        let act = match id {
            bio::ACTION_BLADE => {
                if self.c.act != Act::Blade {
                    self.c.set(Act::Blade);
                }
                return;
            }
            0 | 1 => Act::Idle,
            _ => match super::exe_inputs::act_of_exe(id, self.c.act) {
                Some(a) => a,
                None => {
                    warn!("Blade Mode leave: action {id:#X} ({arg}) has no port state (not requested)");
                    return;
                }
            },
        };
        self.c.enter(act, self.pad, self.cam_yaw);
    }
    fn vcall_39c(&mut self) {
        debug!("Raiden vtable +0x39C (0x00B7E090 / 0x00B87BD0): not identified, no-op");
    }
    fn sheath_on_hip(&mut self) {
        debug!("0x00A9E120(3, 0x711, 0) (sheath on the hip): no Controller attach list, no-op");
    }
    fn time_group(&mut self, group: u32, dt: f32) {
        debug!("0x00A94BC0({group}, {dt}) (time group): no port home, no-op");
    }
    /// The work's node 0x44 entered (`0x00D825D0`): `0x00BF1210`.
    fn enter_work_state(&mut self, state: u32) {
        if state == bio::STATE_ZANGEKI {
            self.c.zangeki_enter(self.cam_yaw, self.out);
        }
    }
    /// `0x00B7A500`.
    fn lt_entry(&mut self) -> bool {
        self.c.blade_wanted
    }
    fn call_b7fa30(&mut self, arg: u32) {
        debug!("0x00B7FA30({arg}): no Controller port, no-op");
    }
    fn call_a8d9d0(&mut self) -> bool {
        false
    }
}

impl Controller {
    /// `DAT_01BEA090` as the port knows it: the game flags plus the duel bit
    /// 0x10 (`pa50`'s script, `Controller::duel`).
    fn flags_090(&self) -> u32 {
        self.game_flags.f090 | if self.duel { 0x10 } else { 0 }
    }

    /// Blade Mode from an action input (`kind` 0: the LT entries; the
    /// forced entry `0x00BE8F50` also passes 0).
    /// Original: 0x00B7E090 (Raiden: enter Blade Mode)
    pub(super) fn blade_mode_in(&mut self, kind: i32, pad: &PadState, cam_yaw: f32, out: &mut TickOut) {
        let mut f = self.blade_fields;
        f.fbfc = self.zctx.raiden_bfc;
        let flags = self.flags_090();
        {
            let mut h = BladeIo { c: self, pad, cam_yaw, out, defer: None };
            bio::enter_blade_mode(&mut h, &mut f, flags, kind);
        }
        // `+0xBFC` = 1: read once after a slash by `0x00B8C400`.
        self.zctx.raiden_bfc = f.fbfc;
        self.blade_fields = f;
    }

    /// Leaves Blade Mode for the work's resume action (the fall `0xB` with
    /// the velocity cleared, else action 0).
    /// Original: 0x00B8A040 (Raiden: leave Blade Mode, resume)
    pub(super) fn blade_mode_out(&mut self, no_action: bool, hold: bool, pad: &PadState, cam_yaw: f32, out: &mut TickOut) {
        let mut f = self.blade_fields;
        f.vel = [self.air.vel.x, self.air.vel.y, self.air.vel.z, 0.0];
        f.pos_y = self.body.pos.y;
        f.f2c60 = self.fall_from;
        let mut w = self.zctx.block;
        {
            let mut h = BladeIo { c: self, pad, cam_yaw, out, defer: None };
            bio::leave_blade_resume(&mut h, &mut w, &mut f, no_action, hold);
        }
        // The resume slot is the leave's (`+0x3EC` / `+0x3F0` / `+0x188` /
        // `+0x2F0`); the rest of the block is the exit's (`0x00B8A1D0`).
        let b = &mut self.zctx.block;
        (b.w0fb, b.w0fc, b.w062, b.w0bc) = (w.w0fb, w.w0fc, w.w062, w.w0bc);
        if self.act == (Act::Fall { ninja: false }) {
            // `+0x890..+0x89C` = 0 and `+0x2C60` = `+0x44` for the fall.
            self.air.vel = Vec3::new(f.vel[0], f.vel[1], f.vel[2]);
            self.fall_from = f.f2c60;
        }
        self.blade_fields = f;
    }

    /// Action 0x45's input: `+0x26D8` = 1; with the leave check fired,
    /// `+0x3188` = 180, vtable `+0x388(0)` (`0x00B87BD0`) and
    /// `0x00B8A040(0, 0, 0)`. True when Blade Mode was left. `kind` is
    /// Raiden's `+0x40C8`.
    /// Original: 0x00B95270 (action 0x45 input), 0x00B89F80 (leave check),
    /// 0x00B87BD0 (vtable +0x388)
    pub(super) fn action_45_input(&mut self, kind: i32, pad: &PadState, cam_yaw: f32, out: &mut TickOut) -> bool {
        let z = &self.zctx;
        let i = LeaveIn {
            flags_090: self.flags_090(),
            f3bcc: self.blade_fields.f3bcc,
            kind_40c8: kind,
            work_idle: crate::player::weapons_targeting::idle_state(z.f2f4 as u32, z.f2f8 as u32, z.f2fc as u32, z.f300 as u32, z.f304, z.f5d8),
            // `+0x3860` has no port home (its block is not read).
            v3860: 0,
        };
        let mut w = self.zctx.block;
        let fired = {
            let mut h = BladeIo { c: self, pad, cam_yaw, out, defer: None };
            bio::leave_check(&mut h, &i, &mut w)
        };
        self.zctx.block.w0bc = w.w0bc;
        let (f26d8, f3188) = crate::player::raiden_rows_b10::input_45(fired);
        self.blade_fields.f26d8 = f26d8;
        let Some(v) = f3188 else { return false };
        self.blade_fields.f3188 = v;
        // vtable `+0x388(0)`: `Pl0000` slot 226 (`0x0169C8EC` + 0x388) =
        // `0x00B87BD0`, the reset to idle (action 0, or 1). Its action is
        // only stored; `0x00B8A040` overwrites it with the resume action
        // while the work is in 0x44, so it is taken only when the work
        // left 0x44 (its root is `Dead`, `work_dead.rs`).
        let zangeki = self.act == Act::Blade && self.blade.is_some();
        let mut f = self.blade_fields;
        let idle = {
            let mut h = BladeIo { c: self, pad, cam_yaw, out, defer: Some(None) };
            bio::back_to_idle(&mut h, &mut f);
            h.defer.flatten()
        };
        self.blade_fields = f;
        self.blade_mode_out(false, false, pad, cam_yaw, out);
        if let (false, Some((id, arg))) = (zangeki, idle) {
            let mut h = BladeIo { c: self, pad, cam_yaw, out, defer: None };
            h.request_action(id, arg);
        }
        true
    }

    /// `+0x341C` (m_ChanceSlowTime, set by `0x00B85350`): the port's slow
    /// timer, except a script's group scale (not `0x00B85350`).
    pub(super) fn chance_slow_time(&self) -> f32 {
        if self.slow.scripted { 0.0 } else { self.slow.timer }
    }

    /// Blade Mode may start: the duel and Chance-slow gates, mode 5 with
    /// `+0x1400`, the work's hold `+0x2F0` (dropped once LT is let go), then
    /// LT (`0x00B7A500`). The mode is the player manager's slot 2
    /// (`0x00C13920` vfunc `+0x68`), `+0x1400` the pad work's. `+0x405C` is
    /// 0 in the exe outside the constructor and its own countdown in
    /// `0x00C064C0` (no other writer), so 0 is its value. `+0x3450` is the
    /// slow's flag (`Slow::flag`: its only writer is `0x00B85350`, argument 4
    /// at `0x00B853AF`, 0 on the reset at `0x00B85372`). `+0x3860` is 0 in
    /// the exe: its only setter `0x00B7CCC0` has no caller, no jump and no
    /// pointer to it anywhere in the image (memory word search), so it is
    /// dead code. Not ported (0): `+0x40B8` (set to 1 by `0x00B95140` when the event
    /// QTE's return action `+0x3DF4` is the fall 0xB, cleared by `0x00C064C0`
    /// once `0x008E2740(+0x764)` holds; the port's return is the caller's
    /// scripted event).
    /// Original: 0x00B89E20 (Blade Mode allowed)
    pub(super) fn blade_allowed_exe(&mut self, pad: &PadState, cam_yaw: f32) -> bool {
        let i = AllowedIn {
            flags_090: self.flags_090(),
            flags_094: self.game_flags.f094,
            flags_060: self.game_flags.f060,
            hit_frames: self.chance_slow_time(),
            v3450: self.slow.flag as i32,
            mode: self.manager.sub_weapon_kind(),
            v1400: self.work.f1400 as i32,
            ..Default::default()
        };
        let mut w = self.zctx.block;
        let mut out = TickOut::default();
        let ok = {
            let mut h = BladeIo { c: self, pad, cam_yaw, out: &mut out, defer: None };
            bio::blade_allowed(&mut h, &i, &mut w)
        };
        self.zctx.block.w0bc = w.w0bc;
        ok
    }

    /// Blade Mode wanted from the attack / air / special inputs: not under
    /// `DAT_01BEA090` bit 15; motion flag 0x17 or 1, or the Chance slow
    /// running (`+0x341C` > 0); then `0x00B89E20` (only reached past those).
    /// `f0` is the motion's `Flag0` (`0x00A8C760(n)` = bit n).
    /// Original: 0x00B89F30 (Blade Mode wanted from the action inputs)
    pub(super) fn blade_wanted_exe(&mut self, f0: u32, pad: &PadState, cam_yaw: f32) -> bool {
        bio::wanted_gate(self.flags_090(), f0, self.chance_slow_time()) && self.blade_allowed_exe(pad, cam_yaw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn controller(pos: Vec3) -> Controller {
        let vfs = mgrr_vfs::Vfs::open_default().unwrap();
        let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
        let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
        Controller::new(lib, pos, 0.0)
    }

    /// Ticks with `pad` until Raiden leaves Blade Mode (at most `n` ticks).
    fn until_out(c: &mut Controller, pad: &PadState, w: &CollisionWorld, n: usize) -> bool {
        (0..n).any(|_| {
            c.tick(pad, 0.0, w);
            c.act != Act::Blade
        })
    }

    /// LT on the ground: `0x00B7E090(0)` (action 0x45, the work's 0x44,
    /// `+0xBFC`); LT let go: action 0x45's input leaves through
    /// `0x00B8A040(0, 0, 0)` (`+0x3188` = 180) to action 0 (idle).
    #[test]
    #[ignore]
    fn lt_enters_and_release_leaves_to_idle() {
        let mut c = controller(Vec3::ZERO);
        let w = super::super::tests::box_world(&[(Vec3::new(-50.0, -1.0, -50.0), Vec3::new(50.0, 0.0, 50.0))]);
        for _ in 0..5 {
            c.tick(&PadState::default(), 0.0, &w);
        }
        let lt = PadState { held: action::BLADE_MODE, pressed: action::BLADE_MODE, ..Default::default() };
        c.tick(&lt, 0.0, &w);
        assert_eq!(c.act, Act::Blade);
        assert!(c.blade.is_some() && c.zctx.raiden_bfc);
        assert_eq!(c.blade_fields.f40c8, 0);
        let held = PadState { held: action::BLADE_MODE, ..Default::default() };
        for _ in 0..30 {
            c.tick(&held, 0.0, &w);
            assert_eq!(c.act, Act::Blade);
        }
        assert_eq!(c.blade_fields.f26d8, 1);
        assert!(until_out(&mut c, &PadState::default(), &w, 120), "Blade Mode kept: {:?}", c.act);
        assert_eq!(c.act, Act::Idle);
        assert!(c.blade.is_none());
        assert_eq!(c.blade_fields.f3188, 180.0);
    }

    /// Off the ground `ZangekiReady`'s enter keeps the fall `0xB` in the
    /// resume slot `+0x3EC`; the leave takes it (velocity cleared, the slot
    /// emptied).
    #[test]
    #[ignore]
    fn aerial_blade_mode_resumes_the_fall() {
        let mut c = controller(Vec3::new(0.0, 50.0, 0.0));
        let w = super::super::tests::box_world(&[(Vec3::new(-50.0, -1.0, -50.0), Vec3::new(50.0, 0.0, 50.0))]);
        let none = PadState::default();
        for _ in 0..60 {
            c.tick(&none, 0.0, &w);
            if c.act == (Act::Fall { ninja: false }) {
                break;
            }
        }
        assert_eq!(c.act, Act::Fall { ninja: false });
        let lt = PadState { held: action::BLADE_MODE, pressed: action::BLADE_MODE, ..Default::default() };
        c.tick(&lt, 0.0, &w);
        assert_eq!(c.act, Act::Blade, "no Blade Mode in the air");
        assert_eq!(c.zctx.block.w0fb, bio::ACTION_FALL);
        assert_eq!(c.zctx.block.w062, 1);
        assert!(until_out(&mut c, &none, &w, 120), "Blade Mode kept: {:?}", c.act);
        assert_eq!(c.act, Act::Fall { ninja: false });
        assert_eq!((c.zctx.block.w0fb, c.zctx.block.w062), (0, 0));
    }

    fn ground() -> CollisionWorld {
        super::super::tests::box_world(&[(Vec3::new(-50.0, -1.0, -50.0), Vec3::new(50.0, 0.0, 50.0))])
    }

    /// `0x00B89E20` from the idle input: manager mode 5 (slot 2) with the
    /// pad work's `+0x1400` keeps Raiden out of Blade Mode; mode 5 alone
    /// lets LT in.
    #[test]
    #[ignore]
    fn mode5_with_1400_keeps_lt_out() {
        let mut c = controller(Vec3::ZERO);
        let w = ground();
        for _ in 0..5 {
            c.tick(&PadState::default(), 0.0, &w);
        }
        c.manager.sub_weapon = 5;
        c.work.f1400 = 1;
        let lt = PadState { held: action::BLADE_MODE, pressed: action::BLADE_MODE, ..Default::default() };
        c.tick(&lt, 0.0, &w);
        assert_ne!(c.act, Act::Blade);
        c.work.f1400 = 0;
        c.tick(&lt, 0.0, &w);
        assert_eq!(c.act, Act::Blade);
    }

    /// `0x00B89F30` in the light string's input: LT alone does not enter
    /// Blade Mode outside motion flags 0x17 / 1 (and no Chance slow); the
    /// old homemade gate took the cancel bits 0 / 17 instead.
    #[test]
    #[ignore]
    fn attack_blade_needs_flag_17_or_1() {
        let mut c = controller(Vec3::ZERO);
        let w = ground();
        for _ in 0..5 {
            c.tick(&PadState::default(), 0.0, &w);
        }
        let light = PadState { held: action::LIGHT_ATTACK, pressed: action::LIGHT_ATTACK, ..Default::default() };
        c.tick(&light, 0.0, &w);
        assert!(matches!(c.act, Act::Attack { .. }), "{:?}", c.act);
        let lt = PadState { held: action::BLADE_MODE, ..Default::default() };
        for _ in 0..120 {
            let (f0, _) = c.player.flags();
            let gate = bio::wanted_gate(0, f0, c.chance_slow_time());
            c.tick(&lt, 0.0, &w);
            if c.act == Act::Blade {
                assert!(gate, "Blade Mode outside flags 0x17 / 1");
                return;
            }
            if !matches!(c.act, Act::Attack { .. }) {
                break;
            }
        }
    }
}
