//! The soldier's ledge jump: the floor check ahead (`0x00B33C90`), the
//! navigation tests the walks' and runs' thinks run (`0x00B2EA70`,
//! `0x00B2E920`, `0x00B2E9B0`) and the jump `0x120001` (`0x00B43870`).
//!
//! Where the tests' data comes from (traced for R-00, see docs/enemies.md
//! "Ledge jumps"):
//! - `0x00A8D3D0(n)` tests bit n of the flags of the navigation link the
//!   soldier is on (`+0x7D8` agent, `+0x824` link, `0x00C68A70`). The links
//!   come from the phase's `_path.bin` / `_path_navi.bin` / `_pathNN.bin`
//!   (`0x00C75F70` → `0x00C74490`, big-endian `InputBinaryArchive`). Every
//!   link of pa10 / pa15 has flags 0 (`r00_path_links_have_no_flags`), so
//!   `0x00B2EA70` (bit 10 → `0x120000`) and `0x00B2E920` (bit 7 →
//!   `0x120004`) never fire in R-00 and the 0.3 m drop limit of bit 8 is
//!   never used. Those two jumps are not ported.
//! - `+0xD94` (`0x00AC4D60(n)`, the back jumps `0x26` / `0x27`) is the OR of
//!   the `soFlag0..3` words of the phase's `_territory.bxm` areas the soldier
//!   stands in (`0x00C49A40` loads it, `0x00C3DAC0` each frame from
//!   `0x00AC7E90`). pa10 / pa15 have no `_territory.bxm`, so `+0xD94` is 0.
//! - `0x00B2E9B0` needs no data: no floor within 1 m below the point ahead
//!   and no wall hit → the jump `0x120001` toward the floor check's hit.

use super::*;

/// The floor check's start in the body's frame (`0x00B33C90`: 2 m up, 1 m
/// ahead).
const FLOOR_FROM: Vec3 = Vec3::new(0.0, 2.0, 1.0);
/// Its cast: 100 m down, radius 0.3 (*inferred* from the request's fields:
/// the cast record of `0x0090FB00` was not fully decoded).
const FLOOR_CAST: f32 = 100.0;
const FLOOR_RADIUS: f32 = 0.3;
/// The highest drop that still counts as floor (1.0; 0.3 on a link with
/// bit 8, which R-00 has none of).
const FLOOR_DROP: f32 = 1.0;
/// The jump's drift in the air (`0x00B43870` step 3: 0.06 m a frame ahead).
const AIR_DRIFT: f32 = 0.06;

impl Soldier {
    /// Original: 0x00B33C90 (Em0010 floor check, from the update `0x00B50E00`)
    ///
    /// The exe reads the previous frame's cast and queues the next; the port
    /// casts and reads at once.
    pub(super) fn floor_check(&mut self, world: &crate::collision::CollisionWorld) {
        let rot = Quat::from_rotation_y(self.yaw);
        let from = self.body.pos + rot * FLOOR_FROM;
        let hit = world.sweep_sphere_except(from, FLOOR_RADIUS, Vec3::NEG_Y * FLOOR_CAST, crate::collision::CollisionWorld::invisible_wall);
        self.floor_point = hit.map(|h| h.point);
        self.floor = floor_found(self.body.pos.y, self.floor_point);
    }

    /// Original: 0x00B2E9B0 (Em0010 ledge test)
    ///
    /// No floor ahead, no wall hit and (with a character proxy) standing on
    /// the ground (`0x008E2740`, *inferred* as `grounded`): the jump point
    /// `+0x1A40` is the floor check's hit (the link's end with link bit 8,
    /// never in R-00).
    pub(super) fn ledge_ahead(&mut self) -> bool {
        if self.floor || self.wall_hit || !self.body.grounded {
            return false;
        }
        // The exe keeps the last hit in `+0x1930`; with none the point is
        // where the soldier stands.
        self.ledge_point = self.floor_point.unwrap_or(self.body.pos);
        true
    }

    /// Original: 0x00B41BB0 (Em0010 think 7: walk to the post)
    /// Original: 0x00B45AA0 (Em0010 think 0x22: walk toward the point)
    ///
    /// From the second frame: the ledge jump (back to the walk `7` after it,
    /// `+0x1ADC` = 7; the walk `0x22` ends in `SetWait`). Not ported: the
    /// held-object test `0x00B35500` (Raiden's held object `0x310A1` → `6`)
    /// and think 7's contact test `+0x1B18` (`0x00B355E0`: touching an
    /// object `0x12040` with `+0xDD8` 0x80000 → `0x1000A`), neither of which
    /// R-00 sets up; the navigation jumps tested before the ledge jump
    /// (`0x00B2EA70` → `0x120000`, `0x00B2E920` → `0x120004`, both with
    /// `+0x1ADC` = 7), whose path-graph inputs the soldier does not carry
    /// (see the module notes).
    pub(super) fn think_walk_ledge(&mut self) {
        if self.step == 0 {
            return;
        }
        if self.ledge_ahead() {
            let back = (self.action == action::WALK_POST).then_some(action::WALK_POST);
            self.request(action::LEDGE_JUMP);
            self.queued = back;
        }
    }

    /// The runs' ledge test (`0x00B56420` for `0x13`, `0x00B567C0` for
    /// `0x14`): `0x120001` with nothing queued (`+0x1ADC` = −1).
    pub(super) fn run_ledge(&mut self) -> bool {
        if self.ledge_ahead() {
            self.request(action::LEDGE_JUMP);
            self.queued = None;
            return true;
        }
        false
    }

    /// Original: 0x00B41B10 (Em0010 think 0xA: the `MSG_START_ATTACK` run)
    ///
    /// From the second frame, when the wall check has set `+0xDD4` 4: the
    /// bit is cleared; (the back jumps `0x26` / `0x27` need `+0xD94`, 0 in
    /// R-00); within √10 m (horizontal) of the target `SetWait` (after
    /// `0x00A87BA0`, which pops a stack at `+0x10` the port does not have).
    pub(super) fn think_start_attack(&mut self, t: &TargetInfo) {
        if self.step == 0 || !self.blocked {
            return;
        }
        self.blocked = false;
        if t.present && t.hdist2 < 10.0 {
            self.set_wait();
        }
    }

    /// Original: 0x00B43870 (Em0010 exec 0x120001: the ledge jump)
    ///
    /// The take-off `0x2D6` (blend 1/6 s, ground contact only while motion
    /// flag 12 is up) until its end, `0x2D7` (0.05) drifting 0.06 m a frame
    /// ahead until the landing test, the landing `0x2D8` (0.05) to its end;
    /// then the queued action (`+0x1ADC`) or `SetWait`. Every frame the look
    /// point is the jump point (`0x00A8E880`); the turn toward it needs link
    /// bit 10 (never in R-00). The exe turns the ground contact off every
    /// frame and its landing test casts on its own; the port keeps contact
    /// in the air so its landing test sees the floor (*inferred*). The exit
    /// also waits on `0x00B3B110` (`datsu_followup`).
    ///
    /// Not ported: the path-follow branches of the same function for
    /// `0x120002` / `0x120003` (route `0x00D46690`, placement `0x00A581B0` /
    /// `0x00A585A0`, landing spot stored to `+0x1750`; R-00 only requests
    /// `0x120001`), vtable `0x318` on flag 12, the landing's vtable `0x1D4(0)`
    /// and `0x00C70800` (`+0x7D8`), and the em `0x20170` flags on `+0x280`.
    pub(super) fn exec_ledge_jump(&mut self, dt: f32) {
        self.face = Some(self.ledge_point);
        match self.step {
            0 => {
                self.play_once(0x2D6, 1.0 / 6.0);
                self.step = 1;
            }
            1 => {
                self.root_scale(1.0);
                self.no_ground = !self.flag(0xC);
                if self.finished() {
                    self.no_ground = false;
                    self.step = 2;
                }
            }
            2 => {
                self.play(0x2D7, 0.05, 1.0);
                self.step = 3;
                self.begin_landing_wait();
            }
            3 => {
                self.root_scale(1.0);
                self.air_move = Quat::from_rotation_y(self.yaw) * Vec3::new(0.0, 0.0, AIR_DRIFT);
                if self.touched_down(dt) {
                    self.air_move = Vec3::ZERO;
                    self.step = 4;
                }
            }
            4 => {
                self.play_once(0x2D8, 0.05);
                self.step = 5;
            }
            _ => {
                self.root_scale(1.0);
                if self.finished() && !self.datsu_followup() {
                    match self.queued.take() {
                        Some(a) => self.request(a),
                        None => self.set_wait(),
                    }
                }
            }
        }
    }
}

/// `0x00B33C90`'s result: a hit less than 1 m below the soldier's feet.
fn floor_found(feet_y: f32, hit: Option<Vec3>) -> bool {
    hit.is_some_and(|p| feet_y - p.y < FLOOR_DROP)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_is_within_one_metre_below() {
        assert!(floor_found(10.0, Some(Vec3::new(0.0, 9.5, 1.0))));
        assert!(floor_found(10.0, Some(Vec3::new(0.0, 10.4, 1.0))));
        assert!(!floor_found(10.0, Some(Vec3::new(0.0, 9.0, 1.0))));
        assert!(!floor_found(10.0, None));
    }

    /// A phase's navigation links (`0x00C74490` read order, big-endian):
    /// header `version`, node count, `dataType`, `linkBufferSize`,
    /// `append`; per node id, position (3 × f32), radius, flags, `groupNo`,
    /// `extendId`, a u16, link count (u16) and the link indices (u16); then
    /// the links (target id, width, flags, length). Returns every link's
    /// flags.
    fn link_flags(p: &[u8]) -> Vec<u32> {
        let u32_at = |o: usize| u32::from_be_bytes(p[o..o + 4].try_into().unwrap());
        let u16_at = |o: usize| u16::from_be_bytes(p[o..o + 2].try_into().unwrap()) as usize;
        assert_eq!(u32_at(0), 0x2011_1216);
        let nodes = u32_at(4) as usize;
        let mut o = 20;
        let mut links = 0;
        for _ in 0..nodes {
            o += 4 + 12 + 4 + 4 + 2 + 2 + 2;
            let n = u16_at(o);
            o += 2;
            for i in 0..n {
                links = links.max(u16_at(o + 2 * i) + 1);
            }
            o += 2 * n;
        }
        (0..links).map(|i| u32_at(o + 16 * i + 8)).collect()
    }

    #[test]
    #[ignore]
    fn r00_path_links_have_no_flags() {
        let vfs = mgrr_vfs::Vfs::open_default().expect("install");
        for phase in ["pa10", "pa15"] {
            let bytes = vfs.read(&format!("pha/{phase}.dat")).unwrap();
            let dat = mgrr_formats::dat::Dat::parse(&bytes).unwrap();
            assert!(dat.get(&format!("{phase}_territory.bxm")).is_none(), "{phase} has no territory");
            let mut files = 0;
            for name in ["_path.bin".to_string(), "_path_navi.bin".into(), "_path00.bin".into(), "_path01.bin".into(), "_path02.bin".into(), "_path03.bin".into()] {
                if let Some(p) = dat.get(&format!("{phase}{name}")) {
                    files += 1;
                    assert!(link_flags(p).iter().all(|&f| f == 0), "{phase}{name}");
                }
            }
            assert!(files >= 2);
        }
    }
}
