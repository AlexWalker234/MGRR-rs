//! RAY's side of the tower after the left-arm QTE (`docs/re/ray_followups.md`
//! §6): the arm-cut restore `0x0054AAD0`, the think `0x0054A690` (Raiden's
//! height 178 / 151 / 90), the tilt ramp `0x00548420`, and actions 0x12 / 0x13
//! (`0x005511C0`) and 0x14 (`0x005515F0`). The `NEWTOWER` objects, the event
//! camera and the stream belong to `crate::boss::tower`; this module only
//! asks for them through [`TowerCmd`].

use super::*;

/// `NEWTOWER` (`0xF0015`) point RAY is placed at (`0x005511C0` / `0x005515F0`:
/// (0, 0, 20.22) through `0x00547930`).
pub const TOWER_PLACE: Vec3 = Vec3::new(0.0, 0.0, 20.22);
/// Where action 0x14 eases RAY's x / z to from frame 170 (`NEWTOWER` (0, 0, 15.02)).
pub const TOWER_EASE_TO: Vec3 = Vec3::new(0.0, 0.0, 15.02);

/// What RAY asks the boss module for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TowerCmd {
    /// Raiden reached 178 m (`0x0054A690`): `NEWTOWER` `0xF0018` starts its
    /// motion (`DAT_0163B604`, flags `0x8000000`), its position moved by
    /// (+0.5, 0, +3.5).
    TiltStart,
    /// The tilt ramp (`0x00548420`): the motion player's scrub, seconds.
    TiltScrub(f32),
    /// `0x00E00FB0(id, 4)`: RAY's effect 4 (`em0200` EST 4, bone 276; first
    /// read as an event camera): the laser's charge, started on RAY's own
    /// effect controller `+0x1640` (owner RAY, part 0xFF).
    ChargeStart,
    /// The controller's stop (`vtable +8`, fade 60 frames) of what it started:
    /// action 0x12 / 0x13 steps 0 and 4, action 0x14 frame 227.
    ChargeStop(f32),
    /// The stream mode (`+0x2268`): 0 off, 1 the arm-cut restore, 2 the
    /// `NEWTOWER` paths (`0x005483F0`; not ported, the stream's business).
    StreamMode(u32),
}

/// RAY's tower state (`+0x20EC` bits, `+0x227C` / `+0x2280`).
#[derive(Debug, Clone, Default)]
pub struct TowerWork {
    /// Set by [`Ray::tower_restore`]: RAY is in the tower fight.
    pub active: bool,
    /// `+0x20EC` bits 8 / 2 / 4: the thresholds 178 / 151 / 90 passed.
    pub tilt_started: bool,
    pub passed_151: bool,
    pub passed_90: bool,
    /// `+0x227C`: the tilt ramp runs; `+0x2280`: its value.
    pub ramp_on: bool,
    pub ramp: f32,
    /// `NEWTOWER` (`0xF0015`) position and yaw, set by the boss module.
    pub xf: Option<(Vec3, f32)>,
    /// Requests this tick, taken by the boss module.
    pub cmds: Vec<TowerCmd>,
    /// Action 0x14's x / z ease is on (`[0x250]`).
    ease: bool,
}

/// One step of the tilt ramp's value (`0x00548420`); `None` at or below 120 m.
pub fn ramp_next(cur: f32, y: f32) -> Option<f32> {
    let over = y - 120.0;
    (over > 0.0).then(|| cur + ((174.0 - over * 1.2 + 7.0) - cur) * 0.1)
}

impl Ray {
    /// `0x00547930`: a point in `NEWTOWER`'s frame (its matrix applied, plus
    /// its position); `None` without the object.
    /// Original: 0x00547930
    pub fn tower_point(&self, local: Vec3) -> Option<Vec3> {
        let (pos, yaw) = self.tower.xf?;
        Some(pos + Quat::from_rotation_y(yaw) * local)
    }

    pub(super) fn tower_place(&mut self) {
        if let Some(p) = self.tower_point(TOWER_PLACE) {
            self.body.pos = p;
        }
    }

    /// `0x0054AAD0` (the arm-cut restore, run by `btl_ray02_3_start`): the
    /// arm shown / hidden as after the QTE (`left_arm` / `kata_L` /
    /// `missilepod_L` off), the stream reset (`+0x226C` = 0, `+0x2268` = 1,
    /// `+0x2270` = 0), then action 0x13. Not ported: the five Havok bodies
    /// `+0x2010..+0x2020`, the part flags 6 / 0xE (`0x00A938C0`), the
    /// `qtelh` cap.
    /// Original: 0x0054AAD0
    pub fn tower_restore(&mut self) {
        self.tower = TowerWork { active: true, xf: self.tower.xf, ..Default::default() };
        for m in ["left_arm", "kata_L", "missilepod_L", "wp_al"] {
            if !self.hidden.contains(&m) {
                self.hidden.push(m);
            }
        }
        self.tower.cmds.push(TowerCmd::StreamMode(1));
        // The restore's own stream part: `+0x226C` = 0, `+0x2268` = 1, `+0x2270` = 0.
        self.roof_stream.start1();
        self.request(action::R2_TOWER_B, 0);
    }

    /// `0x0054A690`, run while the action is 0x10..0x13 (ours 0x112 / 0x113).
    /// Original: 0x0054A690
    pub(super) fn tower_think(&mut self, input: &TickIn) {
        let y = input.target.pos.y;
        let w = &mut self.tower;
        if !w.tilt_started && y <= 178.0 {
            w.tilt_started = true;
            w.ramp = 0.0;
            w.ramp_on = true;
            w.cmds.push(TowerCmd::TiltStart);
        }
        if !w.passed_151 && y <= 151.0 {
            w.passed_151 = true;
            self.request(action::R2_TOWER_A, 0);
        }
        if !self.tower.passed_90 && y <= 90.0 {
            self.tower.passed_90 = true;
            self.request(action::R2_TOWER_END, 0);
            self.tower.cmds.push(TowerCmd::StreamMode(0));
            self.roof_stream.stop();
        }
    }

    /// `0x00548420`: while the ramp runs and Raiden is above 120 m, the
    /// value eases 0.1 a frame toward 181 - 1.2 (y - 120), and a 60th of it
    /// is the motion scrub (the exe sends it to a motion player, *inferred*
    /// `0xF0018`'s); at or below 120 m the ramp stops.
    /// Original: 0x00548420
    pub(super) fn tower_ramp(&mut self, y: f32) {
        let w = &mut self.tower;
        if !w.ramp_on {
            return;
        }
        match ramp_next(w.ramp, y) {
            Some(v) => {
                w.ramp = v;
                w.cmds.push(TowerCmd::TiltScrub(v / 60.0));
            }
            None => w.ramp_on = false,
        }
    }

    /// Per tick while the tower fight runs.
    pub(super) fn tower_tick(&mut self, input: &TickIn) {
        if self.tower.active && input.target.present {
            self.tower_ramp(input.target.pos.y);
        }
    }

    /// Actions 0x12 / 0x13 (`0x005511C0`): placed at `NEWTOWER` (0, 0, 20.22)
    /// every frame; speed 2.5 / 0.45 (0x13: 1 / 1). Steps 0..7: unit `0x41`
    /// (blend 1/15) to its end, `0x43` with the event camera, `0x44` (`0x4C`
    /// for 0x13) with the laser (param `0x1D`) and stream 2, `0x45` with the
    /// laser off, then the wait. Not ported: the effect controller fade 60
    /// and the laser's own bullet (BulletId from `0x009F8B40`, description
    /// word 0x56): the head beam stands in (*inferred*).
    /// Original: 0x005511C0
    pub(super) fn tower_stomp(&mut self) {
        self.tower_place();
        let b = self.action == action::R2_TOWER_B;
        let (s1, s2) = if b { (1.0, 1.0) } else { (2.5, 0.45) };
        match self.step {
            0 => {
                self.play(0x41, 1.0 / 15.0, s1);
                self.timer = 60.0;
                self.beam = None;
                self.tower.cmds.push(TowerCmd::ChargeStop(60.0));
                self.step = 1;
            }
            2 => {
                self.play(0x43, 1.0 / 15.0, s1);
                self.tower.cmds.push(TowerCmd::ChargeStart);
                self.step = 3;
            }
            4 => {
                self.play(if b { 0x4C } else { 0x44 }, 1.0 / 30.0, s2);
                self.timer = 60.0;
                self.beam = Some(Beam { param: 0x1D, aim: None });
                self.tower.cmds.push(TowerCmd::ChargeStop(60.0));
                self.tower.cmds.push(TowerCmd::StreamMode(2));
                // `0x005483F0` (read 2026-10-12): mode 2, timers and pod 0, path 3.
                self.roof_stream.start2();
                self.step = 5;
            }
            6 => {
                self.play(0x45, 1.0 / 30.0, s1);
                self.beam = None;
                self.step = 7;
            }
            _ => {}
        }
        if self.finished() {
            match self.step {
                1 | 3 | 5 => self.step += 1,
                7 => self.set_wait(),
                _ => {}
            }
        }
    }

    /// Action 0x14 (`0x005515F0`): unit `0x47` (blend 2/15, speed 1.1), placed
    /// at `NEWTOWER` (0, 0, 20.22); frame 190 the event camera; 227 the laser
    /// (param `0x1D`); from 170 x / z ease toward `NEWTOWER` (0, 0, 15.02) by
    /// `2^dt` of the gap (the exe's `pow(2.0, +0x910)`; the argument order is
    /// *inferred* from the x87 pushes: a factor of 2 at dt = 1); 460 the
    /// laser off; at the end the wait. Not ported: the 4.5 degree step the
    /// start stores (`[0x24]`), the effect fade at 227 / 460.
    /// Original: 0x005515F0
    pub(super) fn tower_end_act(&mut self, dt: f32) {
        if self.step == 0 {
            self.play(0x47, 2.0 / 15.0, 1.1);
            self.step = 1;
            self.tower.ease = false;
            self.beam = None;
            self.tower_place();
        }
        if self.crossed(190.0) {
            self.tower.cmds.push(TowerCmd::ChargeStart);
        }
        if self.crossed(227.0) {
            self.tower.cmds.push(TowerCmd::ChargeStop(60.0));
            self.beam = Some(Beam { param: 0x1D, aim: None });
        }
        if self.crossed(170.0) {
            self.tower.ease = true;
        }
        if self.tower.ease {
            if let Some(goal) = self.tower_point(TOWER_EASE_TO) {
                let k = 2.0f32.powf(dt);
                self.body.pos.x += (goal.x - self.body.pos.x) * k;
                self.body.pos.z += (goal.z - self.body.pos.z) * k;
            }
        }
        if self.crossed(460.0) {
            self.beam = None;
        }
        if self.finished() {
            self.set_wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ramp_eases_toward_the_height_target() {
        assert_eq!(ramp_next(0.0, 120.0), None);
        let v = ramp_next(0.0, 178.0).unwrap();
        assert!((v - (181.0 - 1.2 * 58.0) * 0.1).abs() < 1e-4);
        let mut x = 0.0;
        for _ in 0..200 {
            x = ramp_next(x, 150.0).unwrap();
        }
        assert!((x - (181.0 - 1.2 * 30.0)).abs() < 0.01);
    }
}
