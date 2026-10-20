use super::*;

impl Controller {
    /// `0x00B8B610` + `0x00BB8AE0`: the parkour kind of this frame's
    /// analysis when the stick is past `kLowerLimitOfWalk` and the ninja-run
    /// button is held; only the kinds whose state is ported (3 middle wall
    /// pop, 7 two-stage jump, 0xC downward cliff are not; their records are
    /// not analysed either, DEVIATION).
    pub(super) fn parkour_kind(&self, pad: &PadState) -> Option<u32> {
        if !(self.moving(pad) && pad.held(action::NINJA_RUN)) {
            return None;
        }
        let k = self.analysis.kind();
        matches!(
            k,
            freerun::kind::LOW_OVER_JUMP
                | freerun::kind::MIDDLE_OVER_JUMP
                | freerun::kind::SHORT_CLIFF
                | freerun::kind::LONG_CLIFF
                | freerun::kind::HIGH_OVER_JUMP
                | freerun::kind::ANYWAY_HIGH_JUMP
                | freerun::kind::SLIDING
                | freerun::kind::DIVE_ROLL
                | freerun::kind::MIDDLE_CAT_LEAP
                | freerun::kind::UNEVEN_CLIFF
                | freerun::kind::CAT_LEAP
        )
        .then_some(k)
    }

    /// The parkour after the dive roll / slide (their posts' switch over
    /// `0x00B8B610`): the same kinds less `skip` (a state does not restart
    /// itself; the anyway-high jump and the two-stage jump are not in it).
    pub(super) fn parkour_after(&self, pad: &PadState, skip: u32) -> Option<u32> {
        self.parkour_kind(pad).filter(|&k| k != skip && k != freerun::kind::ANYWAY_HIGH_JUMP)
    }

    /// `0x00BD3620`'s tests (with the free-run button held): the grab from
    /// over (`0x00B8B920`: falling, the wall's top `kMin/MaxHeightOfWallEdgeGrabFromOver`
    /// above the feet, no ground within `GroundTest`, within
    /// `kDistanceOfWallEdgeGrabFromOver`), from below (`0x00B8B9C0`: the
    /// same rising, the `FromBelow` constants), the wall pop (`0x00B8B840`:
    /// not in the prologue (`DAT_01BEA090` bit 31), once an air time,
    /// falling; no ground: the top more than `kMaxHeightOfWallEdgeGrabFromOver`
    /// up and the wall within 0.75 m; with ground: the top above −that, the
    /// ground at least 0.5 m down and the wall within 0.5 m).
    pub(super) fn wall_candidate(&self, pad: &PadState, world: &CollisionWorld) -> Option<WallKind> {
        if !pad.held(action::NINJA_RUN) {
            return None;
        }
        let k = &self.lib.constants;
        let w = self.analysis.wall;
        if !w.valid {
            return None;
        }
        let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
        let vy = self.body.vel_y;
        let grab = |side: &str, rising: bool| {
            let (lo, hi) = (k.freerun(&format!("kMinHeightOfWallEdgeGrab{side}"), 1.0), k.freerun(&format!("kMaxHeightOfWallEdgeGrab{side}"), 1.0));
            (vy >= 0.0) == rising && lo <= w.height && w.height <= hi && ground.is_none() && w.dist <= k.freerun(&format!("kDistanceOfWallEdgeGrab{side}"), 1.0)
        };
        if grab("FromOver", false) {
            return Some(WallKind::Over);
        }
        if grab("FromBelow", true) {
            return Some(WallKind::Below);
        }
        let max_over = k.freerun("kMaxHeightOfWallEdgeGrabFromOver", 1.0);
        if self.prologue || self.wall_popped || vy >= 0.0 {
            return None;
        }
        let pop = match ground {
            None => w.height_signed > max_over && w.dist <= 0.75,
            Some(d) => w.height_signed > -max_over && d >= 0.5 && w.dist <= 0.5,
        };
        pop.then_some(WallKind::Pop)
    }

    /// The pre-moves (`0x00BB92F0` / `0x00BB93E0` / `0x00BB94D0`): the
    /// collision off, the velocity zeroed, moved in Raiden's frame up to the
    /// wall: the pop (0, 0, distance − 0.75, 0.5 with ground under); the
    /// grabs (0, height − `kAbosrbHeight…`, distance − `kAbsorbDistance…`).
    /// (The current unit's root flag 0x80 is moot here: the wall state's
    /// unit starts at once.)
    pub(super) fn wall_pre_move(&mut self, kind: WallKind, world: &CollisionWorld) {
        let k = &self.lib.constants;
        let w = self.analysis.wall;
        let local = match kind {
            WallKind::Pop => {
                let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
                Vec3::new(0.0, 0.0, w.dist - if ground.is_some() { 0.5 } else { 0.75 })
            }
            WallKind::Over => Vec3::new(0.0, w.height - k.freerun("kAbosrbHeightOfWallEdgeGrabFromOver", 1.0), w.dist - k.freerun("kAbsorbDistanceOfWallEdgeGrabFromOver", 1.0)),
            WallKind::Below => Vec3::new(0.0, w.height - k.freerun("kAbosrbHeightOfWallEdgeGrabFromBelow", 1.0), w.dist - k.freerun("kAbsorbDistanceOfWallEdgeGrabFromBelow", 1.0)),
        };
        self.vault.collide = false;
        self.body.vel_y = 0.0;
        self.air_vel = Vec3::ZERO;
        self.body.pos += Quat::from_rotation_y(self.yaw) * local;
    }

    /// The enters: WallPop (`0x00BB29C0`) `0xC0`, `0xC1` for a wall over
    /// 2 m, once an air time (`+0x507C`), and with the run button held EST
    /// `0x22` (`0x00AA92C0`); the grabs (`0x00BB2870` / `0x00BB2720`) `0xC4` /
    /// `0xC5`. All with the collision off.
    pub(super) fn start_wall(&mut self, kind: WallKind) {
        let unit = match kind {
            WallKind::Pop => {
                self.set(Act::WallPop);
                self.wall_popped = true;
                // `+0xCF8 & +0xE48`: every caller comes through `wall_candidate`,
                // which asks for the run button held, so the EST always starts.
                self.fx.push(FxEvent { est: 0x22, at: FxAt::Root, ctl: None });
                if self.analysis.wall.height > 2.0 { WALL_POP_UNITS[1] } else { WALL_POP_UNITS[0] }
            }
            WallKind::Over => {
                self.set(Act::WallGrab { over: true });
                WALL_GRAB_UNITS[0]
            }
            WallKind::Below => {
                self.set(Act::WallGrab { over: false });
                WALL_GRAB_UNITS[1]
            }
        };
        self.wall = WallWork { unit, ..Default::default() };
        self.vault.collide = false;
        self.play_id(unit, 2.0);
    }

    /// `0x00BD3620`: a wall state when one of the tests holds (its pre-move,
    /// then its state).
    pub(super) fn wall_request(&mut self, pad: &PadState, world: &CollisionWorld) -> bool {
        let Some(kind) = self.wall_candidate(pad, world) else { return false };
        self.wall_pre_move(kind, world);
        self.start_wall(kind);
        true
    }

    /// `0x00BB90C0`, the parkour end check: the collision back; FreeFall
    /// (100) when not grounded and no ground within `kNeedHeightFreeFall`;
    /// Landing (100) with ground within 0.36 m or grounded; else nothing.
    pub(super) fn parkour_end_check(&mut self, world: &CollisionWorld) -> Option<Act> {
        if !self.vault.collide {
            self.vault.collide = true;
            self.body.pos = physics::depenetrate(world, self.body.pos);
        }
        let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
        let need = self.lib.constants.need_height_free_fall;
        if !self.body.grounded && ground.is_none_or(|d| d >= need) {
            return Some(Act::Fall { ninja: true });
        }
        if ground.is_some_and(|d| d <= JUMP_LAND_PROBE) || self.body.grounded {
            return Some(Act::Land);
        }
        None
    }

    /// `MiddleCatLeapStatePl0010_enter` (`0x00BAC720`): record 8's
    /// thickness / height / distance; `0xAD` (then `0xAF`); the collision
    /// off. DEVIATION: a record with `+0x28` (the collidable flag, not
    /// analysed) would play `0xB1` scaled at once.
    pub(super) fn start_middle_cat_leap(&mut self) {
        self.set(Act::MiddleCatLeap);
        let r = self.analysis.middle_cat;
        self.leap = LeapWork { unit: MIDDLE_CAT_LEAP_UNITS[0], next: MIDDLE_CAT_LEAP_UNITS[2], height: r.height, dist: r.dist, thickness: r.thickness, ..Default::default() };
        self.vault.collide = false;
        self.play_vault_unit(MIDDLE_CAT_LEAP_UNITS[0], Vec3::ONE, 0.0);
    }

    /// `UnevenCliffOverJumpStatePl0010_enter` (`0x00BB21F0`): record 4's
    /// height / `kBaseHeightOfUnevenCliff` and distance /
    /// `kBaseDistanceOfUnevenCliff` scale the jump, played at 1 / the z
    /// scale (at least 0.8); with the ledge edge under 0.5 m the jump `0x9F`
    /// at once with the collision off, else the run-up `0x9E` (z from the
    /// distance − 0.5); the landing `0xA1` when the far side is high and
    /// thicker than 2 m, else `0xA0`.
    pub(super) fn start_uneven_cliff(&mut self) {
        self.set(Act::UnevenCliff);
        let k = &self.lib.constants;
        let r = self.analysis.uneven;
        let base_d = k.freerun("kBaseDistanceOfUnevenCliff", 1.5);
        let y = r.height / k.freerun("kBaseHeightOfUnevenCliff", 1.0);
        let near = self.analysis.edge.is_some_and(|e| e < 0.5);
        let z = if near { r.dist / base_d } else { (r.dist - 0.5) / base_d };
        let rate = (1.0 / z).max(0.8);
        let next = if r.far_high && r.thickness > 2.0 { UNEVEN_CLIFF_UNITS[3] } else { UNEVEN_CLIFF_UNITS[2] };
        self.leap = LeapWork { next, thickness: r.thickness, scale: Vec3::new(1.0, y, z), rate, ..Default::default() };
        if near {
            self.leap.unit = UNEVEN_CLIFF_UNITS[1];
            self.vault.collide = false;
            self.play_vault_unit(UNEVEN_CLIFF_UNITS[1], self.leap.scale, 0.0);
        } else {
            self.leap.unit = UNEVEN_CLIFF_UNITS[0];
            self.vault.collide = true;
            self.play_vault_unit(UNEVEN_CLIFF_UNITS[0], Vec3::ONE, 0.0);
        }
    }

    /// `CatLeapStatePl0010_enter` (`0x00BA9690`): `0xCA`; the launch is
    /// fixed at 50° and 17 m/s (the `0x00D83250` result it computes first is
    /// overwritten); the start height kept. The collision stays on.
    pub(super) fn start_cat_leap(&mut self) {
        self.set(Act::CatLeap);
        self.leap = LeapWork { unit: CAT_LEAP_UNITS[0], angle: 50f32.to_radians(), speed: 17.0, start_y: self.body.pos.y, ..Default::default() };
        self.vault.collide = true;
        self.play_vault_unit(CAT_LEAP_UNITS[0], Vec3::ONE, 0.0);
    }
}
