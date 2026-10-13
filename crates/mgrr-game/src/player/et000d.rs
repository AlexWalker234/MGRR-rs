//! `Et000d` (object id `0x4000D`, `et/et000d.dat`): the helper object an
//! event Blade Mode takes as its target (its class info `0x01B352A0`; the
//! `DAT_01B35260` checks of the Zangeki code are for `Et0006`, Raiden's Blade
//! Mode effect object, a sibling class). Raiden's events give it an action by his
//! motion name (`0x005CBB20`); this module holds action 4, the free-run
//! strong's Zangeki jump (Raiden's `7500`). RAY's left-arm event uses action
//! 0x1E (`boss::EtCam`).
//!
//! Its data comes from the install: `et000d_7500.mot` (301 frames; the root
//! moves 6 m along +Z, a key every 50 frames).

use bevy::prelude::*;
use mgrr_formats::dat::Dat;
use mgrr_formats::mot::{Curve, Mot};

/// The Zangeki jump's motion name (`DAT_0164351C`, Raiden's free-run strong
/// motion; `0x005CBB20` maps it to action 4).
pub const JUMP_MOTION: &str = "7500";

/// `0x005CBEF0`: the step-2 wait of every action but 2 / 7 (30) and 0x37
/// (60): 15 frames (`DAT_0163BCD4`).
pub const END_WAIT: f32 = 15.0;

/// `0x005CCB80`: the motion stays while the energy (`0x00BDA020`) is at
/// least this.
pub const MIN_ENERGY: f32 = 10.0;

/// One `Et000d` motion: its last frame and its root (bone −1) position.
#[derive(Debug, Clone)]
pub struct EtMotion {
    pub name: String,
    pub last_frame: f32,
    root: [Option<Curve>; 3],
}

impl EtMotion {
    /// `et000d_<name>.mot` from `et000d.dat`'s bytes.
    pub fn parse(dat: &[u8], name: &str) -> Option<EtMotion> {
        let file = format!("et000d_{name}.mot");
        let mot = Mot::parse(Dat::parse(dat).ok()?.get(&file)?).ok()?;
        let mut root: [Option<Curve>; 3] = [None, None, None];
        for r in mot.records.iter().filter(|r| r.bone == -1 && r.track < 3) {
            root[r.track as usize] = Some(r.curve.clone());
        }
        Some(EtMotion { name: name.into(), last_frame: mot.frame_count.saturating_sub(1) as f32, root })
    }

    /// Loads `et/et000d.dat` from the install (`None` when missing).
    pub fn load(vfs: &mgrr_vfs::Vfs, name: &str) -> Option<EtMotion> {
        let bytes = vfs.read("et/et000d.dat").map_err(|e| warn!("et/et000d.dat: {e}")).ok()?;
        let m = EtMotion::parse(&bytes, name);
        if m.is_none() {
            warn!("et000d_{name}.mot missing");
        }
        m
    }

    /// The root position at `frame` (object space, +Z forward).
    pub fn root(&self, frame: f32) -> Vec3 {
        let s = |i: usize| self.root[i].as_ref().map_or(0.0, |c| c.sample(frame));
        Vec3::new(s(0), s(1), s(2))
    }
}

/// `Et000d` in action 4 (`0x005CCB80`).
#[derive(Debug, Clone)]
pub struct Et000d {
    /// Position `+0x40` and yaw.
    pub pos: Vec3,
    pub yaw: f32,
    /// The action's step `+0x61C` (0 = not started).
    pub step: u32,
    /// The motion's frame.
    pub frame: f32,
    /// `+0x874`: the step-2 count.
    pub count: f32,
    /// `+0x87C`: set by action 0x37, the end of Raiden's event.
    pub end: bool,
}

impl Et000d {
    /// Original: 0x00B7DF20 (the placement), 0x005CBB20 (`7500` -> action 4)
    ///
    /// `0x00B7DF20` finds or makes `Et000d`, puts it at Raiden's position
    /// with his yaw (`vtable +0x7C`; rotation (0, yaw, 0)) and gives it the
    /// action by Raiden's motion name (`0x005CBB20`: 4 chars to `+0x898`;
    /// `7500` -> action 4).
    pub fn start_action4(pos: Vec3, yaw: f32) -> Et000d {
        Et000d { pos, yaw, step: 0, frame: 0.0, count: 0.0, end: false }
    }

    /// The motion step (`vtable +100`): the frame advances by `rate`, held at
    /// the motion's end; the root's delta moves the object along its yaw
    /// (the model update `0x00E3F050`, root mode 0: the delta applied to the
    /// object; `Et000d`'s mode is the default, *inferred*: its `+0x334` was
    /// not traced).
    fn motion_step(&mut self, m: &EtMotion, rate: f32) {
        let next = (self.frame + rate).min(m.last_frame);
        let d = m.root(next) - m.root(self.frame);
        self.pos += Quat::from_rotation_y(self.yaw) * d;
        self.frame = next;
    }

    /// Original: 0x005CCB80 (`Et000d` action 4), 0x005CBF20 (step 2), 0x005CC6B0
    ///
    /// One frame:
    /// * step 0: its motion `+0x898` (`7500`), flag 8 into `+0x894`, a proxy
    ///   (`0x008EC660(1.2, 0.5, 20, 20, 0x78, 6)`, `+0xF4` halved, layer
    ///   0x40: no collision here); then step 1 the same frame.
    /// * step 1: the motion runs at the world rate (`0x00A96030`) while Raiden
    ///   is not in the event (kind `+0x40C8` ≠ 8) or holds Blade Mode
    ///   (`+0xCF8 & +0xE50`), and not with `DAT_01BEA090` bit 15; while the
    ///   energy (`0x00BDA020`) is at least 10 and the motion has not ended
    ///   (`0x00A94CE0(0)`, `0x005CC6B0`) it stays. Else the count `+0x874` =
    ///   15 (`0x005CBEF0`) and step 2.
    /// * step 2 (`0x005CBF20`): the count drops by 1, below 0 step 3; the
    ///   motion keeps running.
    /// * step 3: action 0x37, which sets `+0x87C` (*inferred*: the same
    ///   frame; the 0x37 handler was not decompiled here).
    pub fn action4_tick(&mut self, m: &EtMotion, world_rate: f32, raiden_in_event: bool, lt_held: bool, energy: f32) {
        match self.step {
            0 | 1 => {
                self.step = 1;
                if !raiden_in_event || lt_held {
                    self.motion_step(m, world_rate);
                    if energy >= MIN_ENERGY && self.frame < m.last_frame {
                        return;
                    }
                }
                self.count = END_WAIT;
                self.step = 2;
            }
            2 => {
                self.count -= 1.0;
                if self.count < 0.0 {
                    self.step = 3;
                }
                self.motion_step(m, world_rate);
            }
            _ => self.end = true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `et000d_7500.mot`: 301 frames, 6 m along +Z.
    #[test]
    #[ignore]
    fn et000d_7500_from_the_install() {
        let vfs = mgrr_vfs::Vfs::open_default().unwrap();
        let m = EtMotion::load(&vfs, JUMP_MOTION).unwrap();
        assert_eq!(m.last_frame, 300.0);
        assert!((m.root(300.0).z - 6.0).abs() < 1e-3 && m.root(0.0).length() < 1e-4, "{:?}", m.root(300.0));
    }
}
