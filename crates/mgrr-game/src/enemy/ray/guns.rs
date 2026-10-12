use super::*;

impl Ray {
    /// `0x00556010` / `0x00557130`: the gun bone `0x12` pitches toward
    /// Raiden: his position in the bone's frame gives the angle
    /// −atan2(z, −y); `[0x24A]` moves toward it by 0.2^dt of the difference
    /// a frame (`_CIpow(0.2, dt)`), and is added to the bone's rotation x.
    pub(super) fn aim_gun(&mut self, target: Vec3, dt: f32) {
        let Some(m) = self.bone_world(GUN_BONE) else { return };
        // The bone's own pitch is in its matrix: take it back out.
        let base = m * Mat4::from_rotation_x(-self.gun_pitch);
        let l = base.inverse().transform_point3(target);
        let want = wrap(-(l.z.atan2(-l.y)));
        let diff = wrap(want - self.gun_pitch);
        self.gun_pitch = wrap(0.2f32.powf(dt) * diff + self.gun_pitch);
    }

    /// One pod bullet from bone `id` along its forward (`0x00416E30` /
    /// `0x0043FE30`: speed m a frame, range 200), and phase flag `0x33`.
    pub(super) fn fire_pod(&mut self, id: i16, speed: f32) {
        self.set_flag(0x33);
        if let Some((from, dir)) = self.tube(id) {
            self.pods.push(PodShot { from, dir, speed });
        }
    }

    /// `0x00556010` (roof action 8): the pod-bullet salvos. `0x14` (0.267 s
    /// blend) while easing to x 318 / z 116.5; `0x15` for at most 720
    /// frames: after 90 frames a bullet from pods `0x806`.. in turn every 6
    /// frames (4 above Hard), 12 (8) after each odd one, 60 after sixteen,
    /// at 0.3 m a frame; two rounds of sixteen end it; `0x15` again for 120
    /// frames while the gun's pitch returns 0.5° a frame; `0x16`; the wait
    /// (3–4 s, Hard 0.5–2 s, above 6 frames) easing to x 310 / z 116.5 by
    /// 0.06 a frame. Not ported: its steps 4 / 5 (a slower second salvo at
    /// 0.15 m a frame while RAY drifts −0.04 m a frame down to x 311.5;
    /// not entered from this function), the stream-lane effect `0x00551C80`,
    /// the abort when Raiden's `+0x354` / `+0x1FC` hold (on the missiles).
    pub(super) fn salvo(&mut self, input: &TickIn) {
        let t = input.target;
        let dt = input.time;
        let hard = self.difficulty > 2;
        match self.step {
            0 | 1 => {
                if self.step == 0 {
                    self.play(0x14, 0.267, 1.0);
                    self.gun_pitch = 0.0;
                    self.step = 1;
                } else if self.motion_end() {
                    self.step = 2;
                }
                // `0x00A981B0` eases: x to 318 (0.15^dt, ≤ 0.5 m), z to
                // 116.5 (0.3^dt, ≤ 1.5 m); y to `+0x20E8` (the lane height)
                // left to the ground follow.
                self.body.pos.x = approach(self.body.pos.x, 318.0, 0.15f32.powf(dt), 0.01, 0.5 * dt);
                self.body.pos.z = approach(self.body.pos.z, ROOF_LANE_Z, 0.3f32.powf(dt), 0.01, 1.5 * dt);
                if t.present {
                    self.aim_gun(t.pos, dt);
                }
            }
            2 => {
                self.play(0x15, 0.0, 1.0);
                self.timer3 = 720.0;
                self.timer2 = 90.0;
                self.count = 0;
                self.count3 = 0;
                self.step = 3;
            }
            3 => {
                self.timer3 -= dt;
                // Two rounds or the time out; Raiden's stagger (his `vtable
                // +0x354`, action `0xD0`) stops it too.
                if self.timer3 < 0.0 || self.count3 > 1 || self.raiden_stagger {
                    self.step = 6;
                    return;
                }
                if t.present {
                    self.aim_gun(t.pos, dt);
                }
                self.timer2 -= dt;
                if self.timer2 < 0.0 {
                    self.fire_pod(ARM_PODS[self.count as usize % 16], 0.3);
                    self.timer2 = if hard { 4.0 } else { 6.0 };
                    self.count += 1;
                    if self.count & 1 != 0 {
                        self.timer2 = if hard { 8.0 } else { 12.0 };
                    }
                    if self.count >= 16 {
                        self.count3 += 1;
                        self.timer2 = 60.0;
                        self.count = 0;
                    }
                }
            }
            6 => {
                self.play(0x15, 0.0333, 1.0);
                self.timer = 120.0;
                self.step = 7;
            }
            7 => {
                self.timer -= dt;
                if self.timer < 0.0 {
                    self.step = 8;
                }
                // Back to 0 by 0.5° a frame.
                let s = 0.5 * DEG;
                self.gun_pitch = if self.gun_pitch > 0.0 { (self.gun_pitch - s).max(0.0) } else { (self.gun_pitch + s).min(0.0) };
            }
            8 => {
                self.play(0x16, 0.1333, 1.0);
                self.step = 9;
            }
            9 => {
                if self.motion_end() {
                    self.set_wait();
                    self.timer = by_difficulty(self.difficulty, self.rng.float(3.0, 4.0) * 60.0, self.rng.float(0.5, 2.0) * 60.0, 6.0);
                }
                self.body.pos.x += (310.0 - self.body.pos.x) * 0.06;
                self.body.pos.z += (ROOF_LANE_Z - self.body.pos.z) * 0.06;
            }
            _ => self.step = 6,
        }
    }

    /// `0x00557130` (roof action 9): eight shots from one arm. The side by
    /// `Lcg(0, 1)` (units `0x19..0x1E` / `0x20..0x25`); x toward Raiden
    /// clamped to 319..337 at the start, 300.5..318.5 in the unit's `Flag0`
    /// bit-0 window; the aim `0x1A` / `0x21`; aborted (to the end unit)
    /// when Raiden is on the other side of RAY's x; `0x1B` / `0x22` easing
    /// x to 305.5 / 312.5; `0x1C` / `0x23`: a bullet every 15 frames (8
    /// above Hard) from the side's pods (`0x807`, `0x809`.. / `0x806`,
    /// `0x808`..) at 0.3 m a frame, aimed 30 m along the pod; after eight,
    /// 90 more frames; `0x1D` / `0x24`, `0x1A` / `0x21`, `0x1E` / `0x25`;
    /// the wait (3–4 s, Hard 0.5–2 s, above 6 frames) easing to x 310 /
    /// z 116.5 by 0.05 a frame. Not ported: the stream interrupt (`+0x20FC`
    /// → action `0xC`), the arms' part toggles `0x00C4D210`. The x eases
    /// use `_CIpow` bases taken from action 8 (*inferred*: 0.15 / 0.2).
    pub(super) fn arm_shots(&mut self, input: &TickIn) {
        let t = input.target;
        let dt = input.time;
        let hard = self.difficulty > 2;
        let s = self.side != 0;
        let u = |a: u32, b: u32| if s { b } else { a };
        match self.step {
            0 | 1 => {
                if self.step == 0 {
                    self.side = self.rng.int(0, 1);
                    let s = self.side != 0;
                    self.play(if s { 0x20 } else { 0x19 }, 0.267, 1.0);
                    self.action_x = if t.present { t.pos.x.clamp(319.0, 337.0) } else { self.body.pos.x };
                    self.step = 1;
                } else if self.motion_end() {
                    self.step = 2;
                }
                if self.flag(0) && t.present {
                    self.action_x = t.pos.x.clamp(300.5, 318.5);
                    self.body.pos.x = approach(self.body.pos.x, self.action_x, 0.15f32.powf(dt), 0.01, 0.5 * dt);
                    self.body.pos.z = approach(self.body.pos.z, ROOF_LANE_Z, 0.3f32.powf(dt), 0.01, 1.5 * dt);
                }
            }
            2 => {
                self.play(u(0x1A, 0x21), 0.267, 1.0);
                self.timer = 0.0;
                self.step = 3;
            }
            3 => {
                self.timer -= dt;
                if self.timer < 0.0 {
                    self.step = 4;
                    if t.present && ((s && t.pos.x < self.body.pos.x) || (!s && self.body.pos.x < t.pos.x)) {
                        self.step = 12;
                    }
                }
            }
            4 => {
                self.play(u(0x1B, 0x22), 0.0333, 1.0);
                self.step = 5;
            }
            5 => {
                if self.motion_end() {
                    self.step = 6;
                }
                if t.present {
                    if s && self.body.pos.x <= t.pos.x && self.body.pos.x > 305.5 {
                        self.body.pos.x = approach(self.body.pos.x, 305.5, 0.2f32.powf(dt), 0.01, 0.2 * dt);
                    }
                    if !s && t.pos.x <= self.body.pos.x && self.body.pos.x < 312.5 {
                        self.body.pos.x = approach(self.body.pos.x, 312.5, 0.2f32.powf(dt), 0.01, 0.2 * dt);
                    }
                }
            }
            6 => {
                self.play(u(0x1C, 0x23), 0.0333, 1.0);
                self.timer2 = 0.0;
                self.count = 0;
                self.timer = 240.0;
                self.count2 = 0;
                self.step = 7;
            }
            7 => {
                self.timer -= dt;
                if self.count2 == 1 {
                    self.step = 8;
                    return;
                }
                self.timer2 -= dt;
                if self.timer2 < 0.0 {
                    // Side 0 shoots from the odd pods, side 1 from the even.
                    let i = self.count as usize % 8;
                    let pod = ARM_PODS[i * 2 + usize::from(!s)];
                    self.fire_pod(pod, 0.3);
                    self.timer2 = if hard { 8.0 } else { 15.0 };
                    self.count += 1;
                    if self.count > 7 {
                        self.count = 0;
                        self.timer2 += 90.0;
                        self.count2 = 1;
                    }
                }
            }
            8 => {
                self.play(u(0x1D, 0x24), 0.0333, 1.0);
                self.step = 9;
            }
            9 => {
                if self.motion_end() {
                    self.step = 10;
                }
            }
            10 => {
                self.play(u(0x1A, 0x21), 0.0333, 1.0);
                self.timer = 0.0;
                self.step = 11;
            }
            11 => {
                self.timer -= dt;
                if self.timer < 0.0 {
                    self.step = 12;
                }
            }
            12 => {
                self.play(u(0x1E, 0x25), 0.1333, 1.0);
                self.step = 13;
            }
            13 => {
                if self.motion_end() {
                    self.set_wait();
                    self.timer = by_difficulty(self.difficulty, self.rng.float(3.0, 4.0) * 60.0, self.rng.float(0.5, 2.0) * 60.0, 6.0);
                }
                self.body.pos.x += (310.0 - self.body.pos.x) * 0.05;
                self.body.pos.z += (ROOF_LANE_Z - self.body.pos.z) * 0.05;
            }
            _ => self.step = 12,
        }
    }
}
