//! How a soldier enters the fight: the start routines (`SetRtn`, `+0x4AC`,
//! the tail of `Em0010_startup` `0x00B53390`), the drops that three of them
//! request (`0x100000` drop in `0x00B409E0`, `0x100002` jump down
//! `0x00B40DD0`, `0x100004` drop from above `0x00B41380`) and the walk
//! `0x100003` of routine 6 with its think `0x00B410E0`.
//!
//! R-00 uses routines 0, 3 (`pa15`'s `em0140`), 6 (the opening), 7 (`pa10`'s
//! walkway) and 11 (the rifle soldiers). Not ported: routines 1, 4, 5, 8 and
//! 10 (`0x100001`, the stance `0x241` with `0x00B3B490`, `0x1000B`,
//! `0xD0000`; no R-00 soldier has them), the patrol an `InitialRtn` 4 ends
//! the drops in (no route data here: `SetWait` instead), `+0x19D0`
//! (parameter `0x71`), the armour effect flags, the camera shake
//! `0x00EAA6E0(10, 0)` of the jump down's landing, `+0xDD4` bits `0x800002`
//! (set each frame; their readers were not traced), `+0xDD8` `0x400000` of
//! routine 11 (no reader found) and the area-link message 4 of the drop in.

use super::*;

/// Motion frame of the jump down after which `0x00A959F0` (read as the
/// motion's frame, *inferred*) puts the ground contact off.
const JUMP_AIR_FRAME: f32 = 40.0;
/// The extra fall of the jump down's step 3 (`+0x894` -= 0.02 m a frame, a
/// frame).
const JUMP_FALL: f32 = 0.02;
/// Frames on the ground in a landing wait after which the port moves on
/// (*inferred*: the exe waits for the landing test `vt+0x320` only; a body
/// that never leaves the ground must not hang).
const LAND_WAIT: f32 = 20.0;

/// The action the drop in and the jump down end in: the draw `0x23` for
/// `InitialRtn` 5, else the run at the target `0x13`.
pub fn after_drop_in(initial_rtn: i32) -> u32 {
    if initial_rtn == 5 {
        action::DRAW_GUN
    } else {
        action::RUN
    }
}

/// What the drop from above does at its end (`0x00B41380` step 5): the draw
/// `0x23` for `InitialRtn` 5 (unless `InitialRtn` 4 or `SetFlag` 4 send it
/// on patrol: not ported); `None` is `SetWait`.
pub fn after_drop_above(initial_rtn: i32, set_flag: u32) -> Option<u32> {
    if initial_rtn != 4 && set_flag & 4 == 0 && initial_rtn == 5 {
        Some(action::DRAW_GUN)
    } else {
        None
    }
}

/// The animation unit of the drop from above's landing: `0x4BF`, `0x4C0`
/// for routine 9 with the blade.
pub fn landing_unit(set_rtn: i32, weapon: i32) -> u32 {
    if set_rtn == 9 && weapon == 1 {
        0x4C0
    } else {
        0x4BF
    }
}

impl Soldier {
    /// Original: 0x00B2EB10 (the main weapon is a blade kind: 1, 5, 6 or 7)
    pub(super) fn blade_kind(&self) -> bool {
        matches!(self.weapons[0], 1 | 5 | 6 | 7)
    }

    /// `Behavior_requestAnimationByMap` with the flag `0x8000000` (play once,
    /// *inferred*: the units `0x2D4` / `0x2D6` / `0x2D8` / `0x4BD`.. are loops in
    /// the map and these actions wait for their end).
    pub(super) fn play_once(&mut self, id: u32, blend: f32) {
        self.play(id, blend, 1.0);
        if let Some(c) = self.motion.cur.as_mut() {
            c.looping = false;
        }
    }

    /// `0x00B3A190` + `+0xFA4` = 0: the weapon in the hand.
    fn take_weapon(&mut self) {
        if self.blade_kind() {
            self.drawn = true;
        }
        self.sheathed = false;
    }

    /// The start routine (`0x00B53390`, after the model is set up). The
    /// soldier starts sheathed (`+0xFA4` = 1); the routines take the weapon.
    /// Routines this port does not know keep the old behaviour (blade in the
    /// hand, the wait).
    pub(super) fn start_routine(&mut self) {
        self.sheathed = true;
        match self.set_rtn {
            2 => self.request(action::DROP_IN),
            3 => {
                self.request(action::JUMP_DOWN);
                if self.blade_kind() {
                    self.take_weapon();
                }
            }
            6 => {
                self.take_weapon();
                self.drawn = true;
                self.request(action::START_WALK);
            }
            7 | 9 => self.request(action::DROP_ABOVE),
            0xB if matches!(self.weapons[0], 2 | 3) => {
                self.take_weapon();
                self.set_wait();
            }
            0 | 0xC => self.set_wait(),
            _ => {
                self.drawn = self.weapons[0] == 1;
                self.sheathed = false;
                self.set_wait();
            }
        }
    }

    /// The landing test (`vt+0x320`): on the ground and not rising after the
    /// body has been in the air (*inferred*; the argument 1/15 or 1/30 s is
    /// not modelled). `timer2` counts the frames on the ground.
    pub(super) fn touched_down(&mut self, dt: f32) -> bool {
        if !self.body.grounded {
            self.was_airborne = true;
            self.timer2 = 0.0;
            return false;
        }
        self.timer2 += dt;
        self.body.vel_y <= 0.0 && (self.was_airborne || self.timer2 > LAND_WAIT)
    }

    /// Start of a landing wait.
    pub(super) fn begin_landing_wait(&mut self) {
        self.timer2 = 0.0;
        self.was_airborne = false;
    }

    /// Original: 0x00B409E0 (Em0010 exec 0x100000: drop in)
    ///
    /// Unit `0x2D4` once (`+0xDD4` 0x4000: no caution change meanwhile,
    /// `drop_lock`); at its end the post is the spot, then the draw
    /// (`InitialRtn` 5) or `SetWait` and the run at the target unless
    /// `SetFlag` 0x40000.
    pub(super) fn exec_drop_in(&mut self) {
        if self.step == 0 {
            self.drop_lock = true;
            self.play_once(0x2D4, 0.0);
            self.step = 1;
        }
        self.root_scale(1.0);
        if self.finished() {
            self.post = self.body.pos;
            if self.initial_rtn == 5 {
                self.request(action::DRAW_GUN);
            } else {
                self.set_wait();
                if self.set_flag & 0x40000 == 0 {
                    self.request(action::RUN);
                }
            }
        }
    }

    /// Original: 0x00B40DD0 (Em0010 exec 0x100002: jump down)
    ///
    /// `0x2D6` (the ground contact goes off from motion frame 40 on) until it
    /// ends, `0x2D7` until the landing test, with 0.02 m a frame of extra fall,
    /// `0x2D8` until it ends; then the post is the spot and the draw
    /// (`InitialRtn` 5) or the run at the target.
    pub(super) fn exec_jump_down(&mut self, dt: f32) {
        match self.step {
            0 => {
                self.drop_lock = true;
                self.play_once(0x2D6, 0.0);
                self.step = 1;
            }
            1 => {
                self.root_scale(1.0);
                self.no_ground = self.motion.frame() > JUMP_AIR_FRAME;
                if self.finished() {
                    self.no_ground = false;
                    self.step = 2;
                }
            }
            2 => {
                self.play(0x2D7, 0.0, 1.0);
                self.step = 3;
                self.begin_landing_wait();
            }
            3 => {
                self.root_scale(1.0);
                if self.touched_down(dt) {
                    self.step = 4;
                } else {
                    self.body.vel_y -= JUMP_FALL * 60.0 * dt;
                }
            }
            4 => {
                self.play_once(0x2D8, 4.0 / 60.0);
                self.step = 5;
            }
            _ => {
                self.root_scale(1.0);
                if self.finished() {
                    self.post = self.body.pos;
                    self.request(after_drop_in(self.initial_rtn));
                }
            }
        }
    }

    /// Original: 0x00B41380 (Em0010 exec 0x100004: drop from above)
    ///
    /// `0x4BD` with the ground contact on only while the motion flag 12 is up, `0x4BE` until the landing test, the landing `0x4BF` (`0x4C0`,
    /// routine 9 with the blade); motion flag 0x30 puts the blade in the hand.
    /// At its end `SetWait` (the draw `0x23` for `InitialRtn` 5; the patrol of
    /// `InitialRtn` 4 is not ported).
    pub(super) fn exec_drop_above(&mut self, dt: f32) {
        match self.step {
            0 => {
                self.drop_lock = true;
                self.play_once(0x4BD, 0.0);
                self.step = 1;
            }
            1 => {
                self.root_scale(1.0);
                // `vt+0x314` every frame, `vt+0x318` while motion flag 12 is up.
                self.no_ground = !self.flag(0xC);
                if self.finished() {
                    self.no_ground = false;
                    self.step = 2;
                }
            }
            2 => {
                self.play_once(0x4BE, 0.0);
                self.step = 3;
                self.begin_landing_wait();
            }
            3 => {
                self.root_scale(1.0);
                if self.touched_down(dt) {
                    self.step = 4;
                }
            }
            4 => {
                self.play_once(landing_unit(self.set_rtn, self.weapons[0]), 0.0);
                self.step = 5;
            }
            _ => {
                self.root_scale(1.0);
                if self.flag(0x30) {
                    self.take_weapon();
                }
                if self.finished() {
                    match after_drop_above(self.initial_rtn, self.set_flag) {
                        Some(a) => self.request(a),
                        None => self.set_wait(),
                    }
                }
            }
        }
    }

    /// Original: 0x00B410E0 (Em0010 think 0x100003: walk)
    ///
    /// With a target: a blade soldier in sight whose own and the shared
    /// cooldowns are over attacks within 5 m (the strafes' choice: jump slash,
    /// slash under 2 m, turning slash from behind, second slash under 2.5 m)
    /// and re-arms the cooldown. Else when hit while in sight: a step away
    /// (faced: a back step, 1 in 4 the guard). Out of sight the timer counts
    /// up and past 60 frames a side strafe starts; in sight it runs down.
    /// Under 4 m: `SetWait`.
    pub(super) fn think_walk(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = input.target;
        if !t.present {
            return;
        }
        let dt = input.time;
        if self.step != 0 {
            if self.attack_cooldown < 0.0 && input.global_cooldown <= 0.0 && self.visible() && self.weapons[0] == 1 && t.dist2 < 25.0 {
                return self.attack_choice(&t, out, false);
            }
            if t.attacking_me && self.visible() {
                return self.step_away(&t);
            }
            if !self.visible() {
                self.timer2 += dt;
                if self.timer2 > 60.0 {
                    let a = if self.rng.int(0, 1) == 0 { action::STRAFE[1] } else { action::STRAFE[0] };
                    self.request(a);
                }
            } else if !t.attacking_me {
                self.timer2 = (self.timer2 - dt).max(0.0);
            }
        }
        if t.dist2 < 16.0 {
            self.set_wait();
        }
    }

    /// Original: 0x00B29370 (Em0010 exec 0x100003: walk)
    ///
    /// The walk loop (`+0x197E` = `0x245`) from step 0; every frame the look
    /// point is the target and the soldier turns toward it (1.0, 0.1 deg, 5
    /// deg), in or out of battle. The `+0xDD4` flag `0x800000` it sets has no
    /// traced reader.
    pub(super) fn exec_start_walk(&mut self, has_target: bool) {
        if self.step == 0 {
            self.play(table::WALK, 0.3, 1.0);
            self.step = 1;
        }
        self.root_scale(1.0);
        if has_target {
            self.turn(1.0, 0.1f32.to_radians(), 5f32.to_radians());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_end_in_the_run_or_the_draw() {
        assert_eq!(after_drop_in(0), action::RUN);
        assert_eq!(after_drop_in(5), action::DRAW_GUN);
    }

    #[test]
    fn drop_from_above_ends_in_the_wait_unless_draw() {
        assert_eq!(after_drop_above(0, 0), None);
        assert_eq!(after_drop_above(5, 0), Some(action::DRAW_GUN));
        // The patrol cases (`InitialRtn` 4 or `SetFlag` 4) are not ported: the wait.
        assert_eq!(after_drop_above(4, 0), None);
        assert_eq!(after_drop_above(5, 4), None);
    }

    #[test]
    fn landing_unit_by_routine_and_weapon() {
        assert_eq!(landing_unit(7, 1), 0x4BF);
        assert_eq!(landing_unit(9, 1), 0x4C0);
        assert_eq!(landing_unit(9, 2), 0x4BF);
    }

    /// With the real data: the walkway soldier (`SetRtn` 7) drops, lands and
    /// ends in the combat wait on the floor; the `SetRtn` 3 soldier lands and
    /// runs at the target; the `SetRtn` 6 soldier walks.
    #[test]
    #[ignore]
    fn start_routines_run_with_the_install() {
        use crate::collision::{BodyInfo, CollisionWorld, Tri};
        use crate::enemy::assets::{EnemyBody, SoldierClass};
        use mgrr_anim::Skeleton;
        let vfs = mgrr_vfs::Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
        let class = SoldierClass::load(&vfs).unwrap();
        let body = EnemyBody::load(&vfs, 0x20142).unwrap();
        // A floor at y = 0 and a platform at y = 6 for x < 0.
        let mut w = CollisionWorld::default();
        let quad = |w: &mut CollisionWorld, x0: f32, x1: f32, y: f32| {
            let (a, b, c, d) = (Vec3::new(x0, y, -50.0), Vec3::new(x0, y, 50.0), Vec3::new(x1, y, 50.0), Vec3::new(x1, y, -50.0));
            w.tris.push(Tri { a, b, c, n: Vec3::Y, body: 0, solid: false });
            w.tris.push(Tri { a, b: c, c: d, n: Vec3::Y, body: 0, solid: false });
        };
        quad(&mut w, -50.0, 50.0, 0.0);
        quad(&mut w, -50.0, -0.3, 6.0);
        w.bodies.push(BodyInfo { name: "floor".into(), material: None, flags: None, main_attr: 0, attr_flags: 0, source: String::new(), instance: None });
        w.build();
        let info = |rtn: i32, y: f32| {
            crate::enemy::set::SetInfo {
                corps: usize::MAX,
                group: 0,
                set_no: 0,
                id: 0x20142,
                trans: Vec3::new(-2.0, y, 0.0),
                rotation: std::f32::consts::FRAC_PI_2,
                set_type: 0,
                kind: 0,
                set_flag: 0,
                set_rtn: rtn,
                hp: 55,
                path_no: -1,
                bezier_no: -1,
                initial_rtn: 0,
                initial_pos: Vec3::ZERO,
                reflex_view: (60.0, 15.0, 15.0),
                scout_view: (60.0, 20.0, 25.0),
                item_alias: 0,
                free0: -1,
                drop_item_normal: 0,
                drop_item_stealth: 0,
                viscera_table_no: 0,
            }
        };
        for (rtn, y) in [(7, 6.0), (3, 0.0), (6, 0.0)] {
            let lib = class.motion_lib(Skeleton::from_wmb(&body.wmb)).unwrap();
            let mut s = Soldier::new(lib, std::sync::Arc::new(class.params.clone()), &info(rtn, y), 7, 1);
            let mut trail = Vec::new();
            for f in 0..900 {
                let target = TargetInfo { present: true, pos: Vec3::new(20.0, 0.0, 0.0), dist2: 400.0, hdist2: 400.0, ..Default::default() };
                let input = TickIn {
                    target,
                    other_attacking: false,
                    global_cooldown: 0.0,
                    leg_cooldown: 0.0,
                    world: &w,
                    time: 1.0,
                    comrades: &[],
                    target_life: 1.0,
                    camera_yaw: 0.0,
                    others: &[],
                    blade_mode: false,
                    on_screen: true,
                };
                s.tick(&input);
                if trail.last().is_none_or(|l: &(u32, u32)| l.0 != s.action) {
                    trail.push((s.action, f));
                }
            }
            eprintln!("rtn {rtn}: {trail:x?} y {:.2} drop_lock {}", s.body.pos.y, s.drop_lock);
            match rtn {
                7 => assert!(s.body.pos.y < 0.5 && trail.iter().any(|t| t.0 == action::DROP_ABOVE), "{trail:x?}"),
                3 => assert!(trail.iter().any(|t| t.0 == action::RUN), "{trail:x?}"),
                _ => assert_eq!(trail[0].0, action::START_WALK),
            }
            assert!(!s.drop_lock || rtn == 6);
        }
    }
}
