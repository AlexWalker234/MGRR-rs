use super::super::vitals;
use super::*;

impl Controller {
    /// Raiden upright again: the up vector +Y (`0x00B893E0`). The exe then copies
    /// the frame `+0xB0` into the global `DAT_01BEA560` with its inverse at
    /// `DAT_01BEA5A0` and clears `DAT_01BEA6C0` (readers not traced; the port keeps
    /// no such snapshot).
    ///
    /// Original: 0x00B895D0
    pub fn reset_up(&mut self) {
        self.set_up(Vec3::Y);
    }

    /// `0x00B893E0`: Raiden's up vector (normalised; +Y when it is not a
    /// direction). The exe builds the frame `+0xB0` as the rotation from +Y
    /// to it and hands it to the proxy (`0x008E29C0`).
    pub fn set_up(&mut self, up: Vec3) {
        self.up = up.try_normalize().unwrap_or(Vec3::Y);
    }

    /// The rotation `+0x90..+0x98` set to (0, yaw, 0): the lean (the
    /// port's `roll`, `+0x98`) cleared, the pitch `+0x90` cleared, the yaw
    /// kept. Original: 0x00BBC960 (Pl0010_levelRotation)
    pub fn level_rotation(&mut self) {
        self.roll = 0.0;
        self.pitch = 0.0;
    }

    /// Raiden's world rotation: the up frame, the yaw, the lean
    /// (`+0xB0` × the rotation `+0x90..+0x98`).
    pub fn body_rotation(&self) -> Quat {
        // The pitch (`+0x90`, only the aerial `0x5E` sets it) and the lean are
        // never non-zero together, so their order is not traced.
        Quat::from_rotation_arc(Vec3::Y, self.up) * Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(self.pitch) * Quat::from_rotation_z(self.roll)
    }

    /// The face under `pos` the pa15 scripts look for before the fall and
    /// the run (`0x00D59630` / `0x00D59E90`: `0x0090B130` from 1 m above to
    /// 5 m below, mask "Player"): its normal.
    pub fn tower_face_up(world: &CollisionWorld, pos: Vec3) -> Option<Vec3> {
        world.raycast_except(pos + Vec3::Y, Vec3::NEG_Y, 6.0, CollisionWorld::invisible_wall).map(|h| h.normal)
    }

    /// The tower fall (`0x00D59630` after phase event 3): Raiden placed at
    /// `pos` / `yaw` (the script's (259.23, 191.64, 270.53), 135°), his up
    /// from the face under him (`up`, from [`Self::tower_face_up`]; kept
    /// when none), `pl0010_908a` (`pha/pa15.dat`, add it to the library
    /// first) played directly as a scripted act. Returns the sounds.
    pub fn start_tower_fall(&mut self, pos: Vec3, yaw: f32, up: Option<Vec3>) -> Vec<(f32, String)> {
        let sounds = self.start_scripted(Act::Event);
        self.body.pos = pos;
        self.yaw = yaw;
        if let Some(u) = up {
            self.tower.face = u;
            self.set_up(u);
        }
        self.script_motion("pl0010_908a", 0.0, false);
        sounds
    }

    /// The tower run (`0x00D59E90` → `0x00B7FC20`: action `0xF9`, whose end
    /// (`0x00549250`) sets action `0x3A`): Raiden at `pos` / `yaw` with the
    /// face normal `up` as his up vector (`+0x3EC0` / `+0x3ED0`). The caller
    /// plays `0xF9`'s paired motion first (RAY's map, a scripted act).
    pub fn start_tower_run(&mut self, pos: Vec3, yaw: f32, up: Vec3) -> Vec<(f32, String)> {
        let sounds = self.start_scripted(Act::TowerRun);
        self.body.pos = pos;
        self.body.vel_y = 0.0;
        self.air_vel = Vec3::ZERO;
        self.yaw = yaw;
        self.roll = 0.0;
        self.set_up(up);
        self.tower = TowerWork { face: self.up, ..Default::default() };
        sounds
    }

    /// Off the tower (`0x00B8FB40`, action `0x3D`'s enter: up (0, 1, 0)).
    pub fn end_tower(&mut self) {
        self.set_up(Vec3::Y);
        self.roll = 0.0;
    }

    /// One frame of action `0x3A` (`0x00BA5250`; `dt` in frames, `+0x910`).
    /// Step 0 plays `0x4B2`; steps 1 / 3 move Raiden in his up frame
    /// (`0x00B7CF60`: up frame × yaw × (0, 0, d)) with the proxy's gravity
    /// off: forward 0.15 × 1.05 a frame, slowed by the stick pulled back past
    /// 200 (× (s − 200) · 0.00125 · 0.037 / 0.035 · 1.05) and sped up by it
    /// pushed past −200 (× 0.05 · 1.05); sideways along yaw + 90° by the
    /// stick's x past ±200 (× ∓0.05 · 1.05, step 3 ∓0.06); step 1 ends with
    /// the unit (`0x00A94CE0(0)`), step 2 plays `0x4B4`; in step 3 the lean
    /// `+0x928` eases (0.3 a frame) to (x − 200) · 0.00125 · −0.4363 (the
    /// body's roll). Every frame the up vector follows the face
    /// (`0x00B8F840(0.05)`) and the integrator moves the vertical speed
    /// (`tower_integrate`). Both units play at speed 1.2 (`0x00AA4080`'s
    /// last argument; the tick's motion rate). *Inferred*: the units' own
    /// root motion is not applied (the state moves Raiden itself).
    /// Not modeled: step 2's sound-object bits (`+0x118C` → `+0x280`: bit 0
    /// cleared, bit 2 set; no sound-bit consumer in the port).
    pub(super) fn tower_run(&mut self, pad: &PadState, world: &CollisionWorld, dt: f32) {
        const SCALE: f32 = 1.05; // `DAT_018A80E0`
        let fy = pad.left.y.max(-1000.0);
        let sx = pad.left.x;
        match self.tower.step {
            0 => {
                self.play_id(TOWER_RUN_UNITS[0], 2.0);
                // `+0x8A8` (the integrator's fall) = 0.3.
                self.tower.gravity = 0.3;
                self.tower.step = 1;
            }
            2 => {
                self.play_id(TOWER_RUN_UNITS[1], 2.0);
                self.tower.step = 3;
                self.tower.side = 0.0;
                self.roll = 0.0;
                self.tower.lean = 0.0;
            }
            _ => {}
        }
        let mut delta = Vec3::ZERO;
        if self.tower.step == 1 || self.tower.step == 3 {
            let last = self.tower.step == 3;
            self.tower_follow_face(world, 0.05, dt);
            let mut s = 0.15 * SCALE;
            if fy > 200.0 {
                s -= (fy - 200.0) * 0.00125 * if last { 0.035 } else { 0.037 } * SCALE;
            }
            if fy < -200.0 {
                s += (fy + 200.0) * -0.00125 * 0.05 * SCALE;
            }
            self.tower.speed = s;
            let (kr, kl) = if last { (-0.06, 0.06) } else { (-0.05, 0.05) };
            let mut side = 0.0;
            if sx > 200.0 {
                side = (sx - 200.0) * 0.00125 * kr * SCALE;
            }
            if sx < -200.0 {
                side += (sx + 200.0) * -0.00125 * kl * SCALE;
            }
            self.tower.side = side;
            let frame = Quat::from_rotation_arc(Vec3::Y, self.up);
            let fwd = frame * Quat::from_rotation_y(self.yaw) * Vec3::Z;
            let left = frame * Quat::from_rotation_y(wrap_angle(self.yaw + std::f32::consts::FRAC_PI_2)) * Vec3::Z;
            delta = fwd * (dt * s) + left * (side * dt);
            if last {
                let target = (sx - 200.0) * 0.00125 * -0.436_332_3;
                self.tower.lean += (target - self.tower.lean) * 0.3;
                self.roll = self.tower.lean;
            } else if self.player.cur.as_ref().is_some_and(|t| t.loops > 0 || t.finished()) {
                self.tower.step = 2;
            }
        }
        // The integrator `0x00B7ADE0` runs for `0x3A` too (`vtable +0x33C`
        // is true outside `0xE8` / `0xE9`): the fall `+0x8A8` = 0.3 from
        // step 0 along the up vector, held on the face by the landing test.
        delta += self.tower_integrate(world, dt);
        self.tower_move(world, delta);
        self.root_off = true;
        // The input `0x00B7FD70`: the jump button -> `0x39`, the stick
        // pulled back past 400 -> `0x38` (sub-state 4).
        if let Some(req) = vitals::fall_choice(pad.pressed, action::JUMP, pad.left.y) {
            self.tower_request(req);
        }
    }

    /// The proxy on the tower: its capsule stands along the up vector (the
    /// exe turns the proxy, `0x008E29C0`); ours is vertical, so the body is
    /// moved as its foot sphere (radius 0.35, centred 0.35 up the up vector)
    /// swept with the displacement and sliding (*inferred*).
    pub(super) fn tower_move(&mut self, world: &CollisionWorld, delta: Vec3) {
        let r = freerun::RADIUS;
        let mut c = self.body.pos + self.up * r;
        let mut rest = delta;
        for _ in 0..4 {
            if rest.length_squared() < 1e-10 {
                break;
            }
            match world.sweep_sphere_except(c, r, rest, CollisionWorld::invisible_wall) {
                None => {
                    c += rest;
                    break;
                }
                Some(h) => {
                    let len = rest.length();
                    let go = (h.t * len - 0.01).max(0.0) / len;
                    c += rest * go;
                    rest *= 1.0 - go;
                    rest -= h.normal * rest.dot(h.normal);
                }
            }
        }
        self.body.pos = c - self.up * r;
        self.body.vel_y = 0.0;
        self.body.grounded = false;
    }

    /// `0x00B8F840(rate)`: a ray along the up vector from 1 m above the feet
    /// to 0.3 m below ("player sliding"); its normal (else the face found at
    /// the start, `+0x3EC0`) pulls the up vector `+0x3ED0` toward it: the
    /// angle × rate^dt, at most dt degrees (`0x00DE2BC0`), then
    /// `0x00B893E0`.
    pub(super) fn tower_follow_face(&mut self, world: &CollisionWorld, rate: f32, dt: f32) {
        let u = self.up;
        let n = world.raycast_except(self.body.pos + u, -u, 1.3, CollisionWorld::invisible_wall).map(|h| h.normal).unwrap_or(self.tower.face);
        let n = n.try_normalize().unwrap_or(Vec3::Y);
        let axis = u.cross(n);
        if axis.length_squared() > 0.001 {
            let m = crate::engine_math::turn_toward_matrix(u, n, axis, rate.powf(dt), dt * 0.017_453_292);
            self.set_up(crate::camera_core::transform_normal(u, &m));
        }
    }
}
