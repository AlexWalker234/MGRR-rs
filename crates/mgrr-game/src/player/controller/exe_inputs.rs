//! The exe's typed action inputs (`player::raiden_action_work`) run on the controller:
//! the map from `Pl0000` action ids (the behaviour table `0x00C054D4`, the requests of
//! `0x00A8CAF0`) to [`Act`], and the [`InputsEngine`] answers from the controller's
//! state.
//!
//! The typed input runs on a copy of `Controller::work` (the engine answers need the
//! live one); the words the input itself writes (`+0xB78`, `+0x894`) are copied back.
//! The first action an input requests wins (the inputs return after their request).

use super::*;
use crate::player::raiden_action_work::{self as raw, InputsEngine};

/// The controller state of a `Pl0000` action id, where the port has one. `cur` is the
/// state running (the id of an attack / air action keeps its variant).
pub(super) fn act_of_exe(id: u32, cur: Act) -> Option<Act> {
    Some(match id {
        2 => Act::Walk,
        3 => Act::Run,
        // 4 the jump, 5 the jump out of the free run (`Controller::enter` makes 4 into 5).
        4 | 5 => Act::Jump,
        // `0xB` / `0xD` the falls, `0xC` / `0xE` the landings (`0x00C104B0`).
        0xB | 0xD => Act::Fall { ninja: false },
        0xC | 0xE => Act::Land,
        0x38 => Act::TowerBrake,
        0x39 => Act::TowerJump,
        0x3A => Act::TowerRun,
        0x3D | 0x3E => Act::MissileRun,
        0x49 => Act::EventUnit,
        0x4F => Act::Attack { chain: Chain::Light, step: 0 },
        0x50 => Act::Attack { chain: Chain::Link, step: 0 },
        0x51 => Act::Attack { chain: Chain::Strong, step: 0 },
        0x52 => Act::Attack { chain: Chain::Rush, step: 0 },
        0x5B..=0x5E => Act::AirAttack { action: id },
        0x61 => Act::Attack { chain: Chain::Directional, step: 0 },
        0x6B | 0x6C => match cur {
            Act::Attack { chain: Chain::Special, .. } => cur,
            _ => return None,
        },
        0x79 => Act::FreeStrong { second: true },
        0x7A => Act::FreeStrong { second: false },
        0x7B => Act::Attack { chain: Chain::Duel, step: 0 },
        0xB7 => Act::Guard,
        0xB8 => Act::Parry { perfect: true },
        0xB9 | 0xBA => Act::Parry { perfect: false },
        0xC5..=0xDA => Act::Damage,
        0xDF | 0xFB => Act::Event,
        _ => return None,
    })
}

/// The `Pl0000` action id of a controller state (`0x00A8CAB0`), 0 where the port has
/// no single id.
pub(super) fn exe_of_act(a: Act) -> u32 {
    match a {
        Act::Walk => 2,
        Act::Run => 3,
        Act::Jump => 4,
        Act::Fall { .. } => 0xB,
        Act::Land => 0xC,
        Act::TowerBrake => 0x38,
        Act::TowerJump => 0x39,
        Act::TowerRun => 0x3A,
        Act::EventUnit => 0x49,
        Act::AirAttack { action } => action,
        Act::Attack { chain: Chain::Light, .. } => 0x4F,
        Act::Attack { chain: Chain::Link, .. } => 0x50,
        Act::Attack { chain: Chain::Strong, .. } => 0x51,
        Act::Attack { chain: Chain::Rush, .. } => 0x52,
        Act::Attack { chain: Chain::Directional, .. } => 0x61,
        Act::Attack { chain: Chain::Duel, .. } => 0x7B,
        Act::FreeStrong { second } => if second { 0x79 } else { 0x7A },
        Act::Guard => 0xB7,
        Act::Parry { perfect } => if perfect { 0xB8 } else { 0xB9 },
        Act::Damage => 0xC5,
        _ => 0,
    }
}

/// Which typed input runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ExeInput {
    /// `0x00C0A340` (`0x69`..`0x6C`).
    C0A340,
    /// `0x00C0A9A0` (`0x6E`).
    C0A9A0,
    /// `0x00B8D240` (`0x5B`).
    AerialLight,
    /// `0x00B8D2F0` (`0x5C`).
    AerialStrong,
    /// `0x00C07A90` (input `0x47`, the free run).
    FreeRun,
    /// `0x00C0AD40` (input `0x7B`, Sam's duel attack).
    C0AD40,
    /// `0x00C096E0` (input `0x5E`, the directional aerial attack).
    Aerial5E,
}


#[derive(Clone, Copy, Debug, PartialEq)]
enum Next {
    Enter(Act),
    /// An aerial attack from `0x00B86B00` (`start_air_attack`'s `again`).
    Air(u32, bool),
}

struct CtlInputs<'a> {
    c: &'a mut Controller,
    pad: &'a PadState,
    f0: u32,
    f1: u32,
    next: Option<Next>,
    /// The tail (`0x00B94500` called): its chooser takes a press at any time.
    tail: bool,
    /// The free-run input runs (`vtable +0x3EC` is `0x00B8A4C0`).
    free_run: bool,
    /// `+0x5080` as `0x00B8A4C0` reads it.
    f5080: u32,
    /// What `vtable +0x320` (the landing test) reports to the caller: the
    /// aerial `0x5E`'s phase 3 reads it (`+0x8A0`, `air.landed`).
    step_done: bool,
}

impl CtlInputs<'_> {
    fn request(&mut self, n: Next) {
        if self.next.is_none() {
            self.next = Some(n);
        }
    }
}

impl InputsEngine for CtlInputs<'_> {
    fn motion_flag(&mut self, bit: u32) -> bool {
        match bit {
            0..=31 => self.f0 >> bit & 1 != 0,
            32..=63 => self.f1 >> (bit - 32) & 1 != 0,
            _ => false,
        }
    }
    /// inferred: the controller's air / ground physics lands the actions, so the step
    /// never reports its end here, except to the aerial `0x5E` (its landing phase is
    /// its own, `step_done`).
    fn step(&mut self, _dt: f32) -> bool {
        self.step_done
    }
    /// `0x00B8CD60`: the stance `0xB7` on the parry buffer with the target in reach.
    /// inferred: true once it requested the stance (the decompile returns 0; its callers
    /// stop on true).
    fn parry(&mut self) -> bool {
        if self.next.is_none() && self.c.parry_input(self.pad, self.f0) {
            self.request(Next::Enter(Act::Guard));
            return true;
        }
        false
    }
    fn set_action(&mut self, id: u32) {
        let id = if id == 3 && !self.c.run_allowed() { 2 } else { id };
        if let Some(a) = act_of_exe(id, self.c.act) {
            self.request(Next::Enter(a));
        }
    }
    fn action(&mut self) -> u32 {
        exe_of_act(self.c.act)
    }
    /// `0x00B89F30` (`Controller::blade_wanted_exe`).
    fn blade_air(&mut self) -> bool {
        self.c.blade_wanted_exe(self.f0, self.pad, 0.0)
    }
    /// `0x00B89E20` (`Controller::blade_allowed_exe`).
    fn blade_allowed(&mut self) -> bool {
        // The camera yaw only feeds a leave the test cannot make here.
        self.c.blade_allowed_exe(self.pad, 0.0)
    }
    fn start_blade(&mut self) {
        self.request(Next::Enter(Act::Blade));
    }
    /// `0x00B86B00(a, b, c)`: `a` lets the light, `c` the strong through; `b`
    /// set starts the light string over (`+0x2620` = 0) and blocks a second
    /// light this jump (`+0x2654` bit 1). The fourth word the callers pass
    /// is not read by the exe.
    fn b86b00(&mut self, a: u32, b: u32, c: u32, _d: u32) -> bool {
        let again = b == 0;
        match self.c.air_attack_choice(self.pad, a != 0, again, c != 0) {
            Some(x) => {
                self.request(Next::Air(x, again));
                true
            }
            None => false,
        }
    }
    /// Under Sam's duel (`DAT_01BEA090 & 0x10`) the chooser reads the presses only inside
    /// the caller's window (`raw::chooser_window`: config words 4 / 6, motion flag 1 or
    /// 0x18 with `+0x39E0`), at any time otherwise; outside the duel the port's
    /// window rule (`Controller::chooser`) stays.
    fn chooser(&mut self, cfg: Option<&[u32; 10]>) -> bool {
        let mut any = self.tail;
        if self.c.duel {
            // `+0x39E0` is only ever cleared (see `player/glow.rs`): 0.
            const F39E0: u32 = 0;
            let open = raw::chooser_window(cfg.unwrap_or(&[0; 10]), self.motion_flag(1), self.motion_flag(0x18), F39E0);
            if !open {
                return false;
            }
            any = true;
        }
        match self.c.chooser(self.pad, self.f0, any) {
            Some(a) => {
                self.request(Next::Enter(a));
                true
            }
            None => false,
        }
    }
    fn jump_input(&mut self, jump: bool, free_run: bool) -> bool {
        self.tail = true;
        match self.c.jump_input(jump, free_run) {
            Some(a) => {
                self.request(Next::Enter(a));
                true
            }
            None => false,
        }
    }
    /// `vtable +0x3EC` (`0x00B8A4C0`). In the dash `+0x5080` is 0 (`0x00B8A510`
    /// clears it on the way in); in the free-run Idle the Idle's own (`idle_5080`).
    /// `+0x3860` is not modelled (taken 0).
    /// inferred: for the other inputs, as the port's tail had it: the run button held
    /// with the stick pushed.
    fn free_run_allowed(&mut self) -> bool {
        if self.free_run {
            let p = &self.c.work.pad;
            return raw::free_run_allowed(self.c.game_flags.f090, 0, p.counters.f25b8, p.run_held, self.f5080);
        }
        self.c.moving(self.pad) && self.pad.held(action::NINJA_RUN)
    }
    fn start_free_run(&mut self) {
        self.request(Next::Enter(Act::NinjaRun));
    }
    fn leave(&mut self) {
        self.request(Next::Enter(Act::Idle));
    }
    fn blade_mode(&mut self) -> bool {
        self.c.act == Act::Blade
    }
    /// `0x00D45A70` (the phase flags "breakdown_1" / "breakdown_2").
    /// inferred: no phase flag table runs live; neither flag is set.
    fn phase_is(&mut self, _name: &str) -> bool {
        false
    }
    /// `0x00C4FD00` over the game work's phase-area list (`zan_query::find_phase_area`).
    /// No phase-area list is loaded live (`phase_area.rs` has no caller): no area holds
    /// Raiden.
    fn c4fd00(&mut self) -> bool {
        crate::enemy::zan_query::find_phase_area(&[], Vec3::ZERO, None, &|_| None, &|_, _| false, &|_, _, _, _| false).is_some()
    }
    /// `0x00B90920`: `+0xE30` pressed with the kept marked enemy `+0x12B4` (`0x00BC8DE0`)
    /// alive, not under `DAT_01BEA094 & 0x20000000` → action `0x60`. The kept mark is
    /// not live in the controller (no `+0x12B4`), so the grab never starts here.
    fn b90920(&mut self) -> bool {
        false
    }
    /// `0x00C13920` vtable `+0x58` / `+0x5C` / `+0x68` / `+0x70`: the player manager.
    fn kind_58(&mut self) -> i32 {
        self.c.manager.weapon_kind()
    }
    fn kind_68(&mut self) -> i32 {
        self.c.manager.sub_weapon_kind()
    }
    fn entry_5c(&mut self, kind: i32) -> Option<u8> {
        self.c.manager.weapon_upgrade(kind)
    }
    fn entry_70(&mut self, kind: i32) -> Option<u8> {
        self.c.manager.sub_weapon_upgrade(kind)
    }
    /// `0x00B80980`: manager mode 5 with `+0x1400`.
    fn b80980(&mut self) -> bool {
        crate::player::weapons_targeting::manager_mode5_active(self.c.manager.sub_weapon_kind(), self.c.work.f1400)
    }
    /// `0x00B86A90`: the skill 0x2000 gate (modes 0 / 5) on the owned skills.
    fn b86a90(&mut self) -> bool {
        let skills = self.c.skills;
        crate::player::gates_b86::Gate { mode: self.c.manager.sub_weapon_kind(), v1400: self.c.work.f1400 != 0 }.skill_2000(|m| skills & m != 0)
    }
    /// `0x00D82980(n)`: state `n` is active in the work's machine (`0x00D827E0` walks
    /// the active states and their children `+0xC` / `+0x10`). 8 is the body root
    /// `0x00B8A510` starts (with Global `0xF`); the Dash (10) and the Idle (0x11) run
    /// under it as children, so it holds in `Act::NinjaRun` and `Act::NinjaStop`.
    fn d82980(&mut self, n: u32) -> bool {
        n == 8 && matches!(self.c.act, Act::NinjaRun | Act::NinjaStop)
    }
    /// `0x00A9F760(n)`: the motion of unit `n` plays. `0xAB` (AvoidMiddleOverJump) is
    /// `Act::Vault`'s; the vault keeps its own branch (`zangeki_vault.rs`).
    fn a9f760(&mut self, n: u32) -> bool {
        n == 0xAB && self.c.act == Act::Vault
    }
}

impl Controller {
    /// Runs the typed input `which` for this tick; `phase` is the action's phase as the
    /// exe input reads it (`+0x61C`). True when it changed the state.
    pub(super) fn exe_action_input(&mut self, which: ExeInput, phase: u32, pad: &PadState, cam_yaw: f32) -> bool {
        let (f0, f1) = self.player.flags();
        let mut w = self.work.clone();
        w.phase = phase;
        w.inputs.bounce = 0.0;
        w.inputs.f27c0 = self.attack_hit as u32;
        w.inputs.f27d0 = self.hit_word;
        w.inputs.stop_5e = false;
        if which == ExeInput::FreeRun {
            // inferred: the port's free run is on the ground (the air one is
            // `Act::Fall { ninja: true }`), so the analyzer's ground record `+0x41E0`
            // exists; `0x00B8A510` cleared `+0x5080` / `+0x2688` on the way in.
            w.inputs.f41e0 = (!self.act.airborne()) as u32;
            w.inputs.f5080 = if self.act == Act::NinjaStop { self.idle_5080 } else { 0 };
            w.inputs.f2688 = 0;
        }
        let g = self.game_flags.clone();
        let f5080 = w.inputs.f5080;
        let step_done = which == ExeInput::Aerial5E && self.air.landed;
        let next = {
            let mut e = CtlInputs { c: self, pad, f0, f1, next: None, tail: false, free_run: which == ExeInput::FreeRun, f5080, step_done };
            match which {
                ExeInput::C0A340 => w.action_input_c0a340(&g, &mut e),
                ExeInput::C0A9A0 => w.action_input_c0a9a0(&g, &mut e),
                ExeInput::AerialLight => w.aerial_light(&mut e),
                ExeInput::AerialStrong => w.aerial_strong(&mut e),
                ExeInput::FreeRun => w.free_run_input(&mut e),
                ExeInput::C0AD40 => w.action_input_c0ad40(&g, &mut e),
                ExeInput::Aerial5E => w.aerial_5e(&mut e),
            }
            e.next
        };
        self.work.inputs.fb78 = w.inputs.fb78;
        if which == ExeInput::FreeRun {
            self.work.inputs.f4198 = w.inputs.f4198;
            self.work.frame_flags[2] = w.frame_flags[2];
        }
        if which == ExeInput::Aerial5E {
            self.air_attack.step = w.phase;
            if w.inputs.stop_5e {
                // `vtable +0x314`, `+0x890..+0x89C` and `+0x1020..+0x102C` × 0,
                // the pitch `+0x90` = 0 (the fall `0xB` follows).
                self.air.vel = Vec3::ZERO;
                self.homing = Vec3::ZERO;
                self.pitch = 0.0;
            }
        }
        if w.inputs.bounce != 0.0 {
            // `+0x894`: the strong's bounce on a landed blow.
            self.air.vel.y = w.inputs.bounce;
        }
        match next {
            Some(Next::Enter(a)) => {
                self.enter(a, pad, cam_yaw);
                true
            }
            Some(Next::Air(x, again)) => {
                self.start_air_attack(x, again, pad, cam_yaw);
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exe_ids_round_trip() {
        for id in [2u32, 3, 4, 0xB, 0xC, 0x38, 0x39, 0x3A, 0x4F, 0x50, 0x51, 0x52, 0x5B, 0x5C, 0x61, 0x7A, 0x79, 0x7B, 0xB7, 0xB8, 0xB9, 0xC5] {
            let a = act_of_exe(id, Act::Idle).unwrap();
            assert_eq!(exe_of_act(a), id, "{id:#x}");
        }
        assert_eq!(act_of_exe(5, Act::Idle), Some(Act::Jump));
        assert_eq!(act_of_exe(0xE, Act::Idle), Some(Act::Land));
        assert_eq!(act_of_exe(6, Act::Idle), None);
        assert_eq!(act_of_exe(0x6C, Act::Idle), None);
    }
}
