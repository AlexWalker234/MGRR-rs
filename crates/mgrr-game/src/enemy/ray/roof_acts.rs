//! `Em020a` (the roof): the actions the dispatcher `0x00559860` calls that
//! are outside the attack cycle — action 3, the head hit (0xC), the stream
//! stop (0xD), the tower placements (0x10 / 0x11), action 0x15 and the head
//! down (0x19) — and the per-frame tail of `0x005599B0` (effect timer, head
//! pool, posture layer). State lives in [`super::roof_pool`].

use super::roof_pool::RoofCmd;
use super::*;

/// The lane x the roof actions ease to (`DAT_01881420`).
pub const LANE_X: f32 = 310.0;
/// The lane z (`DAT_01881428`).
pub const LANE_Z: f32 = 116.5;
/// The head-hit action's z while it hangs (`116.5 + 3`).
pub const HEAD_HIT_Z: f32 = 119.5;
/// Where action 0x19 eases x to.
pub const HEAD_DOWN_X: f32 = 309.5;
/// One frame in seconds (the exe stores blend times in seconds).
const F: f32 = 1.0 / 60.0;

const OBJ_OFF: RoofCmd = RoofCmd::HitObject { on: false, kind: 0, damage: 0, level: 0, power: 0 };

impl Ray {
    /// The end of `0x005599B0`: the `+0x2100` effect timer (`0x005486C0`),
    /// the head pool (`0x00558D10`) toward Raiden, the posture layer
    /// (`0x00551900`; `+0xE88` is cleared after it).
    /// Original: 0x005599B0
    pub(super) fn roof_post(&mut self, input: &TickIn) {
        let dt = input.time;
        self.roof.fx.tick(dt);
        if input.target.present {
            self.roof.pool.update(dt, input.target.pos);
        }
        // DEVIATION: the layer's unit `0x58` (layer 2, 16 frames in, weight
        // 0.7) and its fade have no separate motion layer here; only the
        // state byte runs.
        let flag35 = self.flag(0x35);
        let _ = self.roof.layer.step(self.roof.layer_ask, flag35);
        self.roof.layer_ask = false;
    }

    /// The ease `0x00A981B0` the roof actions use: the fraction is the exe's
    /// `_CIpow(base, dt)`, at most `0.5 * dt` a frame, under 0.01 lands.
    fn roof_ease(cur: f32, goal: f32, base: f32, dt: f32) -> f32 {
        approach(cur, goal, base.powf(dt), 0.01, 0.5 * dt)
    }

    /// The common start of actions 0xC / 0xD: the hit object `+0x15F0` ends,
    /// `+0x1634` = 1 (meshes stay shown), `+0x20E0` = 0.
    fn roof_calm(&mut self) {
        if self.roof.hit_obj {
            self.roof.hit_obj = false;
            self.roof.cmds.push(OBJ_OFF);
        }
        self.roof.meshes_shown = true;
        self.roof.flag_20e0 = false;
    }

    /// Action 3 (`0x005502E0`, not in the cycle): unit `0x2A` easing x to the
    /// lane by 0.4 a frame; after 15 then every 30 frames a shoulder missile
    /// from tubes `0x800`.. in turn (kind `0x16`, bullet 100 / 0x1E / 0x96)
    /// at Raiden ± 5 m in x / z (speed 1.0, range 800); unit `0x2B` with a
    /// big hit object (kind `0x35`, 300 / 300) for 300 frames and an event
    /// camera at (x, 22, 106.5); unit `0x2C`, then the wait for 3..4 s. Not
    /// ported: `0x00546F50` / `0x00A8D280` (unread), the camera owner id.
    /// Original: 0x005502E0
    pub(super) fn missiles3(&mut self, input: &TickIn) {
        let dt = input.time;
        let t = input.target;
        if self.step == 0 {
            self.play(0x2A, 16.0 * F, 1.0);
            self.roof.cmds.push(RoofCmd::Camera { id: 0, mode: 9, at: None });
            self.timer2 = 15.0;
            self.count3 = 0;
            self.step = 1;
        }
        let mut run3 = false;
        let mut run5 = false;
        match self.step {
            1 => {
                self.body.pos.x += (LANE_X - self.body.pos.x) * 0.4;
                if self.finished() {
                    self.step = 2;
                }
                self.timer2 -= dt;
                if self.timer2 < 0.0 {
                    if let Some((from, dir)) = self.tube(SHOULDER_TUBES[self.count3 as usize % 6]) {
                        let mut target = t.pos;
                        target.x += self.rng.float(-5.0, 5.0);
                        target.z += self.rng.float(-5.0, 5.0);
                        self.missiles.push(MissileReq { from, dir, target, param: 0, speed: 1.0, kind: MissileKind::Shoulder, range: 800.0, damage: Some(100) });
                    }
                    self.timer2 = 30.0;
                    self.count3 = (self.count3 + 1) % 6;
                }
            }
            2 => {
                self.play(0x2B, 0.0, 1.0);
                self.roof.hit_obj = true;
                self.roof.cmds.push(RoofCmd::HitObject { on: true, kind: 0x35, damage: 300, level: 300, power: 0x96 });
                self.timer = 300.0;
                self.roof.target_invuln = false;
                self.roof.cmds.push(RoofCmd::Camera { id: 0xA00, mode: 2, at: Some(Vec3::new(self.body.pos.x, 22.0, 106.5)) });
                self.step = 3;
                run3 = true;
            }
            3 => run3 = true,
            4 => {
                self.play(0x2C, 0.0, 1.0);
                self.step = 5;
                run5 = true;
            }
            5 => run5 = true,
            _ => {}
        }
        if run3 {
            if self.timer < 0.0 {
                self.step = 4;
                self.roof.hit_obj = false;
                self.roof.cmds.push(OBJ_OFF);
            }
            if self.roof.target_flag_1fc {
                self.roof.target_invuln = true;
            }
        }
        if run5 && self.finished() {
            self.set_wait();
            self.timer = self.rng.float(3.0, 4.0) * 60.0;
            return;
        }
        if self.timer >= 0.0 {
            self.timer -= dt;
        }
    }

    /// Action 0xC (`0x0054B090`), the head hit: the hit relay first
    /// (`0x0054AF90`, not ported); unit `0x31` (32 frames) while x eases to
    /// the lane (0.06^dt, at most 0.5 dt) and z to 119.5; unit `0x32`, a hold
    /// of 420 frames (300 on Hard, 180 above) with the same easing; unit
    /// `0x33` (10 frames) easing z (0.2^dt) to 116.5; at its end z = 116.5
    /// and the wait.
    /// Original: 0x0054B090
    pub(super) fn head_hit_act(&mut self, input: &TickIn) {
        let dt = input.time;
        if self.step == 0 {
            self.play(0x31, 32.0 * F, 1.0);
            self.step = 1;
            self.roof_calm();
        }
        let hold_ease = |s: &mut Ray| {
            s.body.pos.x = Self::roof_ease(s.body.pos.x, LANE_X, 0.06, dt);
            s.body.pos.z = Self::roof_ease(s.body.pos.z, HEAD_HIT_Z, 0.06, dt);
        };
        match self.step {
            1 => {
                if self.finished() {
                    self.step = 2;
                }
                hold_ease(self);
            }
            2 => {
                self.play(0x32, 2.0 * F, 1.0);
                self.timer = by_difficulty(self.difficulty, 420.0, 300.0, 180.0);
                self.step = 3;
                hold_ease(self);
                self.timer -= dt;
            }
            3 => {
                hold_ease(self);
                let t = self.timer;
                self.timer = t - dt;
                if t - dt < 0.0 {
                    self.step = 4;
                }
            }
            4 | 5 => {
                if self.step == 4 {
                    self.play(0x33, 10.0 * F, 1.0);
                    self.step = 5;
                }
                self.body.pos.z = Self::roof_ease(self.body.pos.z, LANE_Z, 0.2, dt);
                if self.finished() {
                    self.body.pos.z = LANE_Z;
                    self.set_wait();
                }
            }
            _ => {}
        }
    }

    /// Action 0xD (`0x00547800`), stop the stream: unit `0x35` (10 frames),
    /// the hit object ended, root motion off; at its end the wait.
    /// Original: 0x00547800
    pub(super) fn stream_stop_act(&mut self) {
        if self.step == 0 {
            self.play(0x35, 10.0 * F, 1.0);
            self.step = 1;
            self.roof_calm();
        }
        // `0x00AC80A0(0, 1)`: the root motion's scale 0. DEVIATION: ours is
        // uniform (*inferred* the same on the ground).
        self.set_root_scale(0.0);
        if self.finished() {
            self.set_wait();
        }
    }

    /// Actions 0x10 / 0x11 (`0x0054A8E0` / `0x0054A9A0`): RAY is placed on the
    /// tower each frame (20.22 m along `NEWTOWER`'s z). 0x10: unit `0x3F`
    /// (32 frames). 0x11: unit 8 (8 frames), 60 frames, then the wait with
    /// yaw −45 degrees and 240 frames (`+0xE84`).
    /// Original: 0x0054A8E0, 0x0054A9A0
    pub(super) fn tower_place_act(&mut self, dt: f32) {
        self.tower_place();
        let b = self.action == action::R2_PLACE_B;
        if self.step == 0 {
            if b {
                self.play(8, 8.0 * F, 1.0);
                self.timer = 60.0;
            } else {
                self.play(0x3F, 32.0 * F, 1.0);
                self.roof.target_invuln = false;
            }
            self.step = 1;
        }
        if b {
            if self.timer < 0.0 {
                self.set_wait();
                self.yaw = -std::f32::consts::FRAC_PI_4;
                self.timer = 240.0;
            }
            if self.timer >= 0.0 {
                self.timer -= dt;
            }
        }
    }

    /// Action 0x15 (`0x0054C680`): unit `0x47` (8 frames); at frame 227 an
    /// effect (60 frames) and a hit object on the model (bullet 100 / 0x1E /
    /// 0x96, kind `0x14`); at 460 the object is removed; the wait at the end.
    /// Original: 0x0054C680
    pub(super) fn act15(&mut self) {
        if self.step == 0 {
            self.play(0x47, 8.0 * F, 1.0);
            self.step = 1;
        }
        if self.crossed(227.0) {
            if self.roof.hit_obj {
                self.roof.cmds.push(OBJ_OFF);
            }
            self.roof.hit_obj = true;
            self.roof.cmds.push(RoofCmd::HitObject { on: true, kind: 0x14, damage: 100, level: 0x1E, power: 0x96 });
        }
        if self.crossed(460.0) {
            if self.roof.hit_obj {
                self.roof.cmds.push(OBJ_OFF);
            }
            self.roof.hit_obj = false;
        }
        if self.finished() {
            self.set_wait();
        }
    }

    /// Starts the head-down sequence for cut region `region` (0x12 head,
    /// 0x13 / 0x14 / 0x19 / 0x17 the arms and legs): action 0x19.
    pub fn start_head_down(&mut self, region: u32) {
        self.cut_region = region;
        self.request(action::R2_HEAD_DOWN, 0);
    }

    fn mesh_hide(&mut self, name: &'static str, hide: bool) {
        if hide {
            if !self.hidden.contains(&name) {
                self.hidden.push(name);
            }
        } else {
            self.hidden.retain(|m| *m != name);
        }
    }

    fn mesh_in(&mut self, name: &'static str, show: bool) {
        if show {
            if !self.shown.contains(&name) {
                self.shown.push(name);
            }
        } else {
            self.shown.retain(|m| *m != name);
        }
    }

    /// Action 0x19 (`0x00554D40`), head down: the posture layer asked
    /// (`+0xE88`), unit `0x37` (60 frames' blend); in region `0x12` the
    /// `Em020A Head` object (`0x2020C`) is created, the `head_down` meshes
    /// hidden and `in_head_down` shown; the hit object ends; region `0x14`
    /// asks the arm's action 5; x eases to 309.5 (0.2^dt); once `+0x2260`
    /// (`roof.camera_ready`) is set, RAY's EST 3 starts once (cut bit 4 /
    /// 2) on bone `0x111` (region 0x13) / `0x110` (0x14), 1 m up its y,
    /// on controller `+0x1BC0`, motion-bound (`0x00A8C8B0`, handle `+0x4B0`).
    /// Not ported: the layer fades (3 / 2 / 5), `vt+0x318`, the flags
    /// `+0x1D70` / `+0x1600` / `+0x1604`, `+0xDD0`'s stop (fade 10), the
    /// call `0x00A8E5D0(+0x2110)` after the start.
    /// Original: 0x00554D40
    pub(super) fn head_down_act(&mut self, input: &TickIn) {
        let dt = input.time;
        self.roof.layer_ask = true;
        if self.step == 0 {
            self.step = 1;
            self.play(0x37, 1.0, 1.0);
            if self.cut_region == 0x12 {
                self.roof.cmds.push(RoofCmd::Object { id: 0x2020C, create: true });
                self.mesh_hide("head_down", true);
                self.mesh_in("in_head_down", true);
            }
            self.timer = 0.0;
            if self.roof.hit_obj {
                self.roof.hit_obj = false;
                self.roof.cmds.push(OBJ_OFF);
            }
            if self.cut_region == 0x14 {
                self.roof.cmds.push(RoofCmd::ArmAction(5));
            }
            self.roof.camera_ready = false;
        }
        self.body.pos.x = Self::roof_ease(self.body.pos.x, HEAD_DOWN_X, 0.2, dt);
        self.timer += dt;
        if self.roof.camera_ready {
            let (bone, bit) = match self.cut_region {
                0x13 => (0x111, 4u16),
                0x14 => (0x110, 2u16),
                _ => return,
            };
            if self.cut_parts & bit == 0 {
                self.ctl_fx_out.push(super::super::em0010::CtlFx::on_bone(3, ctl::PART, bone, Vec3::Y));
            }
            self.cut_parts |= bit;
        }
    }

    /// Think 0x19 (`0x00558300`): once Raiden's `+0x3E18` / `+0x3E1C` are set
    /// the head object (`0x2020C`) is looked up: the cut counts as done
    /// (`head_done`) when the object is gone or its `+0xA80` is not 0 (read
    /// 2026-10-12; the `+0x4C8` bit 1 test does not change the path). Done:
    /// the cut region's part is shown (0x12: the event camera `0x36` at bone 6,
    /// `cut_parts` bit 0 and the meshes named "st" (substring), the head stays
    /// as `0x00554D40` left it; `wp_ar` 0x13, `wp_al` 0x14,
    /// `wp_rr` 0x19, `wp_rl` 0x17), damage `+0x20D8` (0x12) or `+0x20DC` is
    /// taken (*inferred*: vt+0x30C subtracts hit points; kept at least 1).
    /// Not done: region 0x12 only swaps the meshes back (`head_down` shown,
    /// `in_head_down` hidden). Both end with the head object removed
    /// (`0x00558280`), action 0xD and a wait of 3..4 s. Not ported: the "st"
    /// meshes of region 0x12 and the wiring (Raiden's `+0x3E18` / `+0x3E1C` and the
    /// head object's `+0xA80` have no counterpart yet).
    /// Original: 0x00558300
    pub fn head_down_think(&mut self, raiden: (i32, i32), head_done: bool, bone6: Vec3) {
        if self.step == 0 || raiden == (0, 0) {
            return;
        }
        if !head_done {
            if self.cut_region == 0x12 {
                self.mesh_hide("head_down", false);
                self.mesh_in("in_head_down", false);
            }
        } else {
            let dmg = match self.cut_region {
                0x12 => {
                    self.roof.cmds.push(RoofCmd::Camera { id: 0x36, mode: 0, at: Some(bone6) });
                    self.cut_parts |= 1;
                    self.roof.global_bits |= 4;
                    self.roof.damage[0]
                }
                r => {
                    let (mesh, bit) = match r {
                        0x13 => ("wp_ar", 0),
                        0x14 => ("wp_al", 0x40),
                        0x19 => ("wp_rr", 0),
                        0x17 => ("wp_rl", 0),
                        _ => ("", 0),
                    };
                    if !mesh.is_empty() {
                        self.mesh_hide(mesh, false);
                    }
                    self.roof.global_bits |= bit;
                    self.roof.damage[1]
                }
            };
            self.hp -= dmg;
            if self.hp < 2 {
                self.hp = 1;
            }
        }
        self.roof.cmds.push(RoofCmd::RemoveObjects(0x2020C));
        self.request(action::R2_STREAM_STOP, 0);
        self.timer = self.rng.float(3.0, 4.0) * 60.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eases_land_on_goals() {
        // 0.06^1 of the gap, capped at 0.5 a frame.
        assert_eq!(Ray::roof_ease(300.0, 310.0, 0.06, 1.0), 300.5);
        assert_eq!(Ray::roof_ease(309.99, 310.0, 0.06, 1.0), 310.0);
    }

    #[test]
    fn constants_match_the_exe_tables() {
        assert_eq!(HEAD_HIT_Z, LANE_Z + 3.0);
        assert_eq!(by_difficulty(2, 420.0, 300.0, 180.0), 300.0);
        assert_eq!(by_difficulty(3, 420.0, 300.0, 180.0), 180.0);
        assert_eq!(by_difficulty(0, 420.0, 300.0, 180.0), 420.0);
    }
}
