use super::*;

impl Controller {
    /// The ninja run's sheathe (`0x00BA9BF0`; `entering` = called from the
    /// run's enter, its argument 1). Outside the prologue `0x482` on layer
    /// 3 (no blend); in the prologue `0x483` blended in over 5 frames, the
    /// hip layer `0x4D` on layer 5 (from the base motion's frame + 1, from 0
    /// when entering) and the sheath relinked to the left hand `0x701`;
    /// `0x146` on layer 2 in both. Context `+0x78` (`dash_sheathing`) is
    /// set while it plays.
    /// DEVIATION: outside the prologue the exe also loops `0x487` `4500` on
    /// layer 4; how layer 4 combines with the sheathe on layer 3 (same
    /// bones) was not traced, so it is not played.
    pub(super) fn start_dash_sheathe(&mut self, entering: bool) {
        let main = if self.prologue { anim::SHEATHE_PROLOGUE } else { anim::SHEATHE };
        let Some(t) = self.unit_track(main) else {
            self.drawn = false;
            return;
        };
        self.player.play_overlay(t, if self.prologue { 5.0 } else { 0.0 });
        self.player.overlay_layer = 3;
        self.dash_sheathing = true;
        if self.prologue {
            let start = if entering { 0.0 } else { self.player.frame() + 1.0 };
            if let Some(mut h) = self.unit_track(anim::DASH_HIPS[0]) {
                h.frame = start.min(h.last_frame());
                self.player.play_aux(5, h, 0.0);
            }
            self.sheath_in_hand = true;
        }
        if let Some(h) = self.unit_track(anim::DASH_HELPER) {
            self.player.play_aux(2, h, 0.0);
        }
    }

    /// The sheathe's end (`0x00BAB570` / `0x00BDD4E0` when `0x482` / `0x483`
    /// ended, the run's / Idle's exits): `+0xB74` = 1, context `+0x78` = 0,
    /// layers 2..5 off, the prologue's sheath back on the hip (`0x711`).
    pub(super) fn finish_sheathe(&mut self) {
        self.drawn = false;
        self.dash_sheathing = false;
        self.sheath_in_hand = false;
        self.player.fade_aux(2, 0.0);
        self.player.fade_aux(5, 6.0);
    }

    /// The ninja run's hip layer 5 for a slash (`0x00BA9A40`): `0x4F` during
    /// the gear-up (`0x3D` / `0x3E`), else `0x4D` below `GearMax`, `0x4E` at
    /// it; from the base motion's frame + 1, no blend.
    pub(super) fn play_dash_hips(&mut self) {
        let name = self.player.name().to_string();
        let gearing_up = anim::NINJA_GEAR_UP.iter().any(|&u| self.lib.map.get(u).is_some_and(|m| m.motion == name));
        let unit = if gearing_up { anim::DASH_HIPS[2] } else if self.gear < 3 { anim::DASH_HIPS[0] } else { anim::DASH_HIPS[1] };
        let start = self.player.frame() + 1.0;
        if let Some(mut h) = self.unit_track(unit) {
            h.frame = start.min(h.last_frame());
            self.player.play_aux(5, h, 0.0);
        }
    }

    /// Ground action from the input, if any (the transitions shared by the
    /// ground states), with the idle / walk / run inputs' Blade Mode first:
    /// `0x00C0EB60` / `0x00C0ED60` / `0x00C0EEF0` call `0x00B89E20`
    /// directly (no motion-flag gate, no ground test).
    pub(super) fn ground_choice(&mut self, pad: &PadState) -> Option<Act> {
        if self.blade_allowed_exe(pad, 0.0) {
            return Some(Act::Blade);
        }
        self.ground_moves(pad)
    }

    /// [`Controller::ground_choice`] without Blade Mode: for the inputs that
    /// took theirs through `0x00B89F30` already (attacks, landings).
    pub(super) fn ground_moves(&self, pad: &PadState) -> Option<Act> {
        // The jump input `0x00B94500(1, 1, 1)` tests the free-run entry first:
        // outside the free run, the run button held with the stick pushed
        // (`0x00B8A4C0`) enters it and the press is gone; in the free run
        // (`0x00C07A90`, `(1, 0, 1)`) the press is the jump (action 4, then
        // 5: `Controller::enter`).
        let in_free_run = matches!(self.act, Act::NinjaRun | Act::NinjaStop);
        if self.jump_buffer > 0 && (in_free_run || !(self.moving(pad) && pad.held(action::NINJA_RUN))) {
            return Some(Act::Jump);
        }
        // The free-run input's strong press (`0x00C07A90`) comes before the
        // chooser.
        if in_free_run && self.free_strong_wanted(pad) {
            return Some(Act::FreeStrong { second: false });
        }
        if let Some(a) = self.attack_choice(pad) {
            return Some(a);
        }
        if self.moving(pad) {
            if pad.held(action::NINJA_RUN) {
                return Some(Act::NinjaRun);
            }
            return Some(if self.run_allowed() && pad.stick_len2() > RUN_THRESHOLD * RUN_THRESHOLD { Act::Run } else { Act::Walk });
        }
        None
    }

    /// The attack part of the chooser `0x00C070A0` (Sam's duel, the skill
    /// attacks, light, strong), from the buffered presses.
    pub(super) fn attack_choice(&self, pad: &PadState) -> Option<Act> {
        if self.duel && (self.work.pad.counters.light_press > 0 || self.work.pad.counters.strong_press > 0) {
            // `0x00C070A0` under `DAT_01BEA090 & 0x10`: a strong or light
            // press is `0x7B` (the parry is tested before the chooser).
            if self.work.pad.counters.light_press > 0 && self.parry_wanted(pad) {
                return Some(Act::Guard);
            }
            return Some(Act::Attack { chain: Chain::Duel, step: 0 });
        }
        if let Some(unit) = self.skill_attack(self.work.pad.counters.light_press > 0, self.work.pad.counters.strong_press > 0) {
            return Some(Act::Attack { chain: Chain::Skill, step: unit as usize });
        }
        if self.work.pad.counters.light_press > 0 {
            if self.parry_wanted(pad) {
                return Some(Act::Guard);
            }
            return Some(Act::Attack { chain: Chain::Light, step: 0 });
        }
        if self.work.pad.counters.strong_press > 0 {
            return Some(Act::Attack { chain: Chain::Strong, step: 0 });
        }
        None
    }

    /// The handlers request the run (action 3) past 900 only without
    /// `DAT_01BEA090` bits 24 / 0x10 (0x10: Sam's duel; bit 24 not traced
    /// here), else the walk (`0x00C0EB60`, `0x00C0AD40`).
    pub(super) fn run_allowed(&self) -> bool {
        !self.duel
    }

    /// Picks the attack an `Act::Attack` request stands for (`player::combo`):
    /// (action, map unit, blend frames). `step` carries the unit of a
    /// special.
    pub(super) fn resolve_attack(&mut self, chain: Chain, step: u32) -> (Chain, u32, f32) {
        use super::super::combo::{pick_next, strong_map, strong_next, NODES, ROOTS, RUSH};
        match chain {
            Chain::Light | Chain::Link => {
                // `0x00C059E0`.
                let node = match self.combo_node {
                    None => ROOTS[self.rng.range(0, 2) as usize],
                    Some(cur) => match pick_next(cur, &mut self.rng) {
                        Some((next, branch)) => {
                            if let Some(link) = NODES[cur].link[branch] {
                                self.combo_pending = Some(next);
                                return (Chain::Link, link, 0.0);
                            }
                            next
                        }
                        None => ROOTS[self.rng.range(0, 2) as usize],
                    },
                };
                self.combo_node = Some(node);
                self.strong_state = -1;
                // The directional attack `0x61` replaces the node's request
                // when the target lies ≥ 50° off the facing and the stick
                // points to the side or behind (`0x00C059E0`).
                if let Some(side) = self.directional_side() {
                    self.dir_side = side;
                    self.dir_pair = self.dir_alt & 1;
                    self.dir_follow = false;
                    let unit = super::super::combo::DIRECTIONAL[side][self.dir_pair][0];
                    self.dir_alt += 1;
                    // Blend `DAT_0163CF70` (1/30 s).
                    return (Chain::Directional, unit, 2.0);
                }
                // Blend `DAT_0163D214` (1/6 s).
                (Chain::Light, NODES[node].map, 10.0)
            }
            Chain::Directional | Chain::Skill => (chain, step, 2.0),
            Chain::Duel => {
                // `0x00B9BFD0` step 0: `0x467` in the prologue (`DAT_01BEA090`
                // bit 31), else `0x474` / `0x475` every second (`+0x2628`);
                // blend `DAT_0163D214` (1/6 s).
                self.duel_count += 1;
                let unit = if self.prologue {
                    0x467
                } else if self.duel_count == 2 {
                    self.duel_count = 0;
                    0x475
                } else {
                    0x474
                };
                self.combo_node = None;
                self.strong_state = -1;
                (Chain::Duel, unit, 10.0)
            }
            Chain::Strong => {
                let s = strong_next(self.strong_state, self.strong_x_link, self.strong_x_first);
                self.strong_state = s;
                self.combo_node = None;
                (Chain::Strong, strong_map(s), 6.0)
            }
            Chain::Rush => {
                self.rush = (0, 0.0, 0.0, 0);
                self.strong_state = 9;
                (Chain::Rush, RUSH[0], 6.0)
            }
            Chain::Special => (Chain::Special, step, 4.0),
        }
    }

    /// Starts an attack's unit (the behaviours' state 0): blade drawn,
    /// buffers consumed, facing the target / stick.
    pub(super) fn begin_attack(&mut self, chain: Chain, unit: u32, fade: f32, pad: &PadState, cam_yaw: f32) {
        self.act = Act::Attack { chain, step: unit as usize };
        self.drawn = true;
        self.work.pad.counters.light_press = 0;
        self.work.pad.counters.strong_press = 0;
        // Attacks start facing the target (`vtable +0x308(1, .., π)`, a
        // snap) when one is near, else the stick direction.
        let stick = Self::stick_dir(pad, cam_yaw).filter(|_| self.moving(pad));
        if chain == Chain::Directional {
            // `0x00B9A3D0` state 0: `0x00B7B270(1, 0.01°, 15°, offset)`, the
            // target kept behind / at the side.
            if let Some(t) = self.target_yaw(f32::MAX) {
                let goal = wrap_angle(t + super::super::combo::DIRECTIONAL_OFFSET[self.dir_side]);
                self.yaw = turn_toward(self.yaw, goal, 1.0, 0.261_799, 0.0);
            }
        } else {
            match (stick, self.target_yaw(6.0)) {
                (Some(d), Some(t)) if wrap_angle(d.x.atan2(d.z) - t).abs() < std::f32::consts::FRAC_PI_3 => self.yaw = t,
                (Some(d), _) => self.yaw = d.x.atan2(d.z),
                (None, Some(t)) => self.yaw = t,
                _ => {}
            }
        }
        if let Some(u) = self.lib.map.get(unit).cloned() {
            self.play_motion_m(&u.motion, u.looping, fade, u.start_frame.unwrap_or(0.0), Vec3::ONE, u.mirror);
        } else {
            warn!("attack unit {unit:#x} missing");
        }
    }

    /// The attack handlers' transitions (`0x00C088E0` light, `0x00C08B10`
    /// link, `0x00C0FFA0` + `0x00C08CA0` strong): the next attack, if any.
    pub(super) fn attack_transition(&mut self, chain: Chain, w1: bool, w25: bool, x: bool, y: bool) -> Option<Act> {
        use super::super::combo::{strong_step, StrongStep, SPECIAL_X, SPECIAL_Y};
        match chain {
            Chain::Light | Chain::Link => {
                if w1 && x {
                    return Some(Act::Attack { chain: Chain::Light, step: 0 });
                }
                if w1 && y {
                    self.strong_state = -1;
                    self.strong_x_link = false;
                    self.strong_x_first = false;
                    return Some(Act::Attack { chain: Chain::Strong, step: 0 });
                }
                (chain == Chain::Light && w25 && x).then_some(Act::Attack { chain: Chain::Special, step: SPECIAL_X as usize })
            }
            Chain::Strong => {
                if self.strong_x_link && w1 && x {
                    self.combo_node = None;
                    return Some(Act::Attack { chain: Chain::Light, step: 0 });
                }
                match strong_step(self.strong_state, w25, w1, x, y)? {
                    StrongStep::Next { x_link, x_first } => {
                        self.strong_x_link = x_link;
                        self.strong_x_first = x_first;
                        Some(Act::Attack { chain: Chain::Strong, step: 0 })
                    }
                    StrongStep::Rush => Some(Act::Attack { chain: Chain::Rush, step: 0 }),
                    StrongStep::Special => Some(Act::Attack { chain: Chain::Special, step: SPECIAL_Y as usize }),
                }
            }
            // `0x61`, the specials and `0x69` / `0x6E` run their own inputs
            // (`controller/action_inputs.rs`); the other skill attacks'
            // inputs (`0x53`, `0x74`, `0x75`) are not in this group: they run
            // to their end.
            // `0x00C0AD40` (input `0x7B`) runs typed (`exe_inputs`, `ExeInput::C0AD40`):
            // the chooser inside its window re-enters `0x7B`.
            Chain::Duel | Chain::Rush | Chain::Special | Chain::Directional | Chain::Skill => None,
        }
    }

    /// `0x00C059E0`'s directional test: the target alive and at least 50°
    /// off the facing, the stick's yaw relative to the facing in a side or
    /// back sector.
    pub(super) fn directional_side(&self) -> Option<usize> {
        let p = self.combat.target?;
        let to = Vec3::new(p.x - self.body.pos.x, 0.0, p.z - self.body.pos.z);
        if to.length_squared() < 1e-6 {
            return None;
        }
        let off = wrap_angle(to.x.atan2(to.z) - self.yaw);
        if off * off < super::super::combo::DIRECTIONAL_MIN_ANGLE2 {
            return None;
        }
        let stick = self.last_stick_yaw?;
        super::super::combo::directional_side(wrap_angle(stick - self.yaw))
    }

    /// The skill attack the chooser (`0x00C070A0`) takes before the light /
    /// strong ones: a forward double tap / a reverse tap with X or Y, the
    /// light button held 25 frames. Each needs its skill.
    pub(super) fn skill_attack(&self, light: bool, strong: bool) -> Option<u32> {
        use super::super::combo::*;
        let has = |m: u32| self.skills & m != 0;
        if strong {
            if self.stick_cmd.forward > 0 && has(skill::DASH_STRONG) {
                return Some(DASH_STRONG_UNIT);
            }
            if self.stick_cmd.reverse > 0 && has(skill::BACK_STRONG) {
                return Some(BACK_STRONG_UNIT);
            }
        }
        if light {
            if self.work.pad.light_hold > HOLD_FRAMES && has(skill::HOLD_LIGHT) {
                return Some(HOLD_LIGHT_UNIT);
            }
            if self.stick_cmd.forward > 0 && has(skill::DASH_LIGHT) {
                return Some(DASH_LIGHT_UNIT);
            }
            if self.stick_cmd.reverse > 0 && has(skill::BACK_LIGHT) {
                return Some(BACK_LIGHT_UNIT);
            }
        }
        None
    }
}
