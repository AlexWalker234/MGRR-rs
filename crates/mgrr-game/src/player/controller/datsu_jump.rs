//! The jump Zandatsu: `ZangekiDatsuJumpStatePl0010` enter `0x00BEF020`,
//! execute `0x00BEF4C0` (phases `+0x30`, sub-steps `+0x34`).
//!
//! * Init `0x00BCD390`: Raiden's position kept (`+0xB0`, the landing's
//!   fallback height), `0x00DB3E80(80, 0)`.
//! * Enter: Raiden faces the gut (`atan2` from his root to the gut); a ray
//!   from the gut 10 m down ("zangekiDatsuJumpSafeCheck"): the hit, or with
//!   none the init's `+0xB0` (Raiden's position), into `+0xC0`
//!   ([`DatsuJump::floor`]; neither the execute `0x00BEF4C0` nor the enter
//!   reads it back); `+0x40` / `+0x44` / `+0x48` = 0 / 40 / 70
//!   ([`DatsuJump::f40`]; not read by the execute either); the "DatsuJump::SafeCheck" all-hits cast from
//!   1.5 m above Raiden (`0x00A926E0`: his up axis; its `+0xE0` offset taken
//!   as 0) to the gut: the first hit on a body whose `FlagValue` has bit 2
//!   and not bit 1 (`0x008F8CF0`) moves the gut there, its height kept
//!   (`0x00AC7060`). The port moves its copy of the gut's place (Raiden is
//!   placed from it); the combat module's gut is not moved.
//! * Phase 0 (`0x521` `8580`, 25 frames): played in place (blend 0, 1/6 s on
//!   a chain Zandatsu; camera state blend `0x00DA8810(0 / 10)` and the
//!   direct view's `0x00DB3E80(0 / 10, 0)`, `crate::camera_blend`). Its end
//!   -> phase 1 (both camera calls with 0).
//! * Phase 1 (`0x522` `8581`, 137 frames): on its first frame Raiden is put
//!   at gut − R·(−0.192, 2.913, 2.073) (the locator `0xF00`'s place at the
//!   unit's frame 0: the gut ends up on it); the "zangekiDatsuStartSafeCheck"
//!   cast from the gut to that point takes only the hit's x / z. In frames
//!   (0, 52] he is placed every frame so that his locator `0xF00` stays on
//!   the gut (root − locator added to the gut, the same cast). At frame 52
//!   (`0x00A952E0`) the gut is taken (`0x00AE4660(0x6F)`, hand bone `0x700`),
//!   the proxy goes off (`0x008E6D00`, gravity `0x008E0AF0(0)`, `vtable
//!   +0x318`, layer 6). Its end -> phase 2.
//! * Phase 2 (`0x523` `8582`, 159 frames): on its first frame the
//!   "zangekiDatsuJumpSafeCheck" ray from 1 m above bone 0 to 10 m below
//!   it (skipped when the context's `+0x360` holds a placement: Raiden is
//!   put there and it is reset, `zangeki_ctx_fields::take_land_override`); a hit puts Raiden's feet at the hit's height (no hit: the state's
//!   `+0xB4`, his height at the init `0x00BCD390`; camera calls with 0); the QTE
//!   safety casts `0x00B89A20` / `0x00B89850`; gravity back on
//!   (`0x008E0AF0(1)` when the proxy exists), `vtable +0x314`. Then each
//!   frame: `Flag0` bit 22 (`8582` frame 39) the gut's effect by its kind
//!   (`0x00AE24F0`), `Flag0` bit 11 (frame 40) **the crush** (reward
//!   `0x0093BDD0`, gut released `0x00ACE4A0`, handle cleared, slow stop
//!   `0x00B7AA80`, proxy layer 6 / on, `+0x10F4` = 1), the chain window
//!   `Flag1` bit 0 (`controller/datsu_chain.rs`). The unit's end -> state
//!   `0xB` (100), the chain count `+0x370` = 0.
//!
//! The "zangekiDatsuJumpOnWaterCheck" (`_DAT_01BEA860`) and the QTE branch
//! (`+0xDC`: "Pl0000::qteSafeCheck" / "jumpDatsuFloorCheck") are not built.

use super::*;

/// The jump's units: `8580` take-off, `8581` the leap and grab, `8582` the
/// crush and landing.
pub const DATSU_JUMP_UNITS: [u32; 3] = [0x521, 0x522, 0x523];
/// `0x016A2A94` / `0x016A2A90` / `0x016A2A8C`: the gut's place in Raiden's
/// frame at phase 1's start.
const START_OFFSET: Vec3 = Vec3::new(-0.192, 2.913, 2.073);
/// The locator kept on the gut in phase 1.
pub(super) const LOCATOR_BONE: i16 = 0xF00;
/// `0x00A94E10(.., 0, 52)` / `0x00A952E0(.., 52)`.
const GRAB_FRAME: f32 = 52.0;
/// The landing ray: from bone 0 + 1 m down to bone 0 − 10 m.
const LAND_UP: f32 = 1.0;
const LAND_DOWN: f32 = 10.0;
/// `0x00A8C760(0xB)`: the crush.
pub const DATSU_CRUSH_FLAG0: u32 = 1 << 11;

/// The jump Zandatsu's state work.
#[derive(Debug, Clone, Copy, Default)]
pub struct DatsuJump {
    /// `+0x30`: 0 take-off, 1 leap, 2 crush / landing.
    pub phase: u8,
    /// The gut's position (`0x00AC70A0`).
    pub gut: Vec3,
    /// Taken at frame 52: the proxy off until phase 2.
    pub grabbed: bool,
    /// `+0xB4`: Raiden's height at the init.
    pub start_y: f32,
    /// The enter's "DatsuJump::SafeCheck" has run.
    pub checked: bool,
    /// `+0xC0`: the enter's floor under the gut (ray hit; without one the
    /// init's `+0xB0`, Raiden's position).
    pub floor: Vec3,
    /// `+0x40` / `+0x44` / `+0x48`: 0 / 40 / 70 from the enter.
    pub f40: [f32; 3],
}

/// `0x00BEF020`: `+0x40` / `+0x44` / `+0x48`.
pub const ENTER_F40: [f32; 3] = [0.0, 40.0, 70.0];
/// The enter's floor ray under the gut.
const FLOOR_DOWN: f32 = 10.0;

/// The "DatsuJump::SafeCheck" start: this far above Raiden.
const SAFE_UP: f32 = 1.5;
/// `0x008F8CF0` masks: a wall (`FlagValue` bit 2) that is not bit 1.
const SAFE_WALL: u32 = 2;
const SAFE_SKIP: u32 = 1;

impl Controller {
    /// Original: 0x00BEF020 (ZangekiDatsuJump enter), 0x00BEF4C0 (phase 0)
    pub(super) fn start_datsu_jump(&mut self, gut: Vec3) {
        self.datsu_jump = DatsuJump { phase: 0, gut, grabbed: false, start_y: self.body.pos.y, checked: false, floor: self.body.pos, f40: ENTER_F40 };
        // A chain Zandatsu (`+0x370` > 0): blend 1/6 s, camera 10 frames.
        let chained = self.datsu_chain > 0;
        self.play_id_fade(DATSU_JUMP_UNITS[0], if chained { 10.0 } else { 0.0 });
        self.cam_req.both(if chained { 10.0 } else { 0.0 }, false);
    }

    /// Original: 0x00BEF020 ("DatsuJump::SafeCheck")
    fn datsu_jump_safe_check(&mut self, world: &CollisionWorld) {
        // "zangekiDatsuJumpSafeCheck" → `+0xC0` (*inferred*: the ray's end
        // point is read as 10 m below the gut; the decompile's stack copy of
        // it is garbled).
        let g = self.datsu_jump.gut;
        if let Some(h) = world.raycast(g, Vec3::NEG_Y, FLOOR_DOWN) {
            self.datsu_jump.floor = h.point;
        }
        let from = self.body.pos + Vec3::Y * SAFE_UP;
        let gut = self.datsu_jump.gut;
        let d = gut - from;
        let len = d.length();
        if len < 1e-4 {
            return;
        }
        for h in world.raycast_havok_all(from, d / len, len) {
            let f = world.body_of(h.tri).map_or(0, |b| b.attr_flags);
            if f & SAFE_SKIP == 0 && f & SAFE_WALL != 0 {
                self.datsu_jump.gut = Vec3::new(h.point.x, gut.y, h.point.z);
                break;
            }
        }
    }

    /// A bone's position in Raiden's model frame (current pose).
    pub(super) fn model_bone(&mut self, id: i16) -> Option<Vec3> {
        let i = self.lib.skeleton.index_of(id)?;
        let mut pose = mgrr_anim::Pose::default();
        self.player.pose(&self.lib.skeleton, &mut pose);
        let mut w = Vec::new();
        self.lib.skeleton.world_matrices(&pose, &mut w);
        w.get(i).map(|m| m.w_axis.truncate())
    }

    /// "zangekiDatsuStartSafeCheck": a cast from the gut to `to`; a hit
    /// gives its x / z, the height stays.
    fn datsu_safe(world: &CollisionWorld, gut: Vec3, to: Vec3) -> Vec3 {
        let d = to - gut;
        let len = d.length();
        if len < 1e-4 {
            return to;
        }
        match world.raycast(gut, d / len, len) {
            Some(h) => Vec3::new(h.point.x, to.y, h.point.z),
            None => to,
        }
    }

    /// Phase changes of `0x00BEF4C0` (after the motion step). Returns true
    /// when the last unit has ended.
    /// Original: 0x00BEF4C0
    pub(super) fn datsu_jump_tick(&mut self, world: &CollisionWorld) -> bool {
        if !self.player.finished() {
            return false;
        }
        match self.datsu_jump.phase {
            0 => {
                self.play_id_fade(DATSU_JUMP_UNITS[1], 0.0);
                self.datsu_jump.phase = 1;
                self.cam_req.both(0.0, false);
                let rot = Quat::from_rotation_y(self.yaw);
                let gut = self.datsu_jump.gut;
                self.body.pos = Self::datsu_safe(world, gut, gut - rot * START_OFFSET);
                self.body.vel_y = 0.0;
                false
            }
            1 => {
                self.play_id_fade(DATSU_JUMP_UNITS[2], 0.0);
                self.datsu_jump.phase = 2;
                self.datsu_jump.grabbed = false;
                self.cam_req.both(0.0, false);
                // The context's `+0x360` placement first (`0x00BEF4C0`).
                if let Some([x, y, z]) = crate::player::zangeki_ctx_fields::take_land_override(&mut self.zctx) {
                    self.body.pos = Vec3::new(x, y, z);
                    self.body.vel_y = 0.0;
                    return false;
                }
                // "zangekiDatsuJumpSafeCheck" from bone 0 (`0x00A12210(0)`).
                let rot = Quat::from_rotation_y(self.yaw);
                let b0 = self.model_bone(0).map_or(self.body.pos, |b| self.body.pos + rot * b);
                let from = b0 + Vec3::Y * LAND_UP;
                self.body.pos.y = world.raycast(from, Vec3::NEG_Y, LAND_UP + LAND_DOWN).map_or(self.datsu_jump.start_y, |h| h.point.y);
                self.body.vel_y = 0.0;
                false
            }
            _ => true,
        }
    }

    /// Raiden's movement in the jump Zandatsu (in place of the default
    /// physics: no fall check, the proxy off between the grab and phase 2).
    pub(super) fn datsu_jump_move(&mut self, mut delta: Vec3, world: &CollisionWorld, dt: f32, gravity: f32) {
        if !self.datsu_jump.checked {
            self.datsu_jump.checked = true;
            self.datsu_jump_safe_check(world);
        }
        let rot = Quat::from_rotation_y(self.yaw);
        match self.datsu_jump.phase {
            1 => {
                let frame = self.player.frame();
                if frame > 0.0 && frame <= GRAB_FRAME && !self.datsu_jump.grabbed {
                    // The locator `0xF00` on the gut (the root motion is
                    // in the locator's offset, so it is not added).
                    if let Some(loc) = self.model_bone(LOCATOR_BONE) {
                        let gut = self.datsu_jump.gut;
                        self.body.pos = Self::datsu_safe(world, gut, gut - rot * loc);
                    }
                } else {
                    // Taken (`0x00A952E0` at frame 52): proxy off, no gravity.
                    self.datsu_jump.grabbed = true;
                    self.body.pos += delta;
                }
                self.body.vel_y = 0.0;
                self.body.grounded = false;
            }
            _ => {
                delta.y = 0.0;
                physics::move_body(world, &mut self.body, delta, dt, gravity);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The jump Zandatsu runs `8580` → `8581` → `8582` and crushes at
    /// `8582`'s `Flag0` bit-11 window (frame 40), not at a fixed time.
    #[test]
    #[ignore]
    fn jump_zandatsu_crushes_at_8582_flag11() {
        let vfs = mgrr_vfs::Vfs::open_default().unwrap();
        let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
        let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
        let mut c = Controller::new(lib, Vec3::ZERO, 0.0);
        c.combat.zandatsu = Some(Vec3::new(0.0, 4.0, 2.0));
        let mut out = TickOut::default();
        c.enter_zandatsu(Vec3::new(0.0, 4.0, 2.0), &mut out);
        assert!(!c.zandatsu_short);
        assert_eq!(c.datsu_jump.phase, 0);
        let world = CollisionWorld::default();
        let pad = PadState::default();
        let mut crush_at = None;
        let mut phases = vec![];
        for t in 0..2000 {
            let o = c.tick(&pad, 0.0, &world);
            if c.act == Act::Zandatsu && phases.last() != Some(&c.datsu_jump.phase) {
                phases.push(c.datsu_jump.phase);
            }
            if o.zandatsu_crush && crush_at.is_none() {
                crush_at = Some((t, c.datsu_jump.phase, c.player.frame()));
            }
            if c.act != Act::Zandatsu {
                break;
            }
        }
        assert_eq!(phases, vec![0, 1, 2]);
        let (_, phase, frame) = crush_at.expect("crushed");
        assert_eq!(phase, 2);
        assert!((39.0..=42.0).contains(&frame), "crush at 8582 frame {frame}");
        assert_ne!(c.act, Act::Zandatsu);
    }
}
