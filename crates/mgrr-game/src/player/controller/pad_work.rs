//! The controller's side of the exe pad work (`player::raiden_pad`): the per-frame
//! clears and pad update, the jump input of the action-input tail and the damage entry.

use super::*;
use crate::player::raiden_pad::{JumpInput, PadBlock, PadEngine};

/// The pad update's engine answers from the controller.
struct PadView {
    block: PadBlock,
    blade: bool,
    cam_yaw: f32,
    /// AR Mode on (the port's answer to `0x00416D50(0x19)`, as before the wire-up).
    ar_on: bool,
}

impl PadEngine for PadView {
    fn pad_source(&mut self, _src: i32) -> PadBlock {
        self.block
    }
    fn blade_mode(&mut self) -> bool {
        self.blade
    }
    fn camera_heading(&mut self) -> f32 {
        self.cam_yaw
    }
    fn key_416d50(&mut self, n: u32) -> bool {
        n == 0x19 && self.ar_on
    }
    /// inferred: the camera-relative yaw `Controller::stick_dir` gives (the stick angle
    /// turned by the camera heading).
    fn stick_world_yaw(&mut self, angle: f32) -> f32 {
        wrap_angle(self.cam_yaw + angle)
    }
}

/// The jump input's engine answers.
struct JumpView {
    free_run: bool,
}

impl PadEngine for JumpView {
    /// inferred: `vtable +0x3EC` is not traced; the port's free run has no other gate.
    fn free_run_allowed(&mut self) -> bool {
        true
    }
    fn start_free_run(&mut self) {
        self.free_run = true;
    }
}

/// The damage entry's engine answers: the hit points with the controller's floor.
struct DamageView<'a> {
    hp: &'a mut i32,
    floor: i32,
}

impl PadEngine for DamageView<'_> {
    fn apply_damage(&mut self, dmg: i32) {
        *self.hp = (*self.hp - dmg).max(self.floor);
    }
    fn hp(&mut self) -> i32 {
        *self.hp
    }
    fn b877b0(&mut self, n: i32) {
        *self.hp += n;
    }
}

impl Controller {
    /// The pad update `0x00B93790` (slot 240, `vtable +0x3C0`), then `0x00B93700`;
    /// `frames` is the `+0x910` step. The main update `0x00C064C0` (and `0x00ABB300`)
    /// calls `+0x3C0` first and `0x00B93700` later, just before the state updates
    /// `vtable +0x3C4` / `+0x3C8`.
    pub(super) fn pad_work_tick(&mut self, pad: &PadState, cam_yaw: f32, frames: f32) {
        let block = PadBlock {
            held: pad.held,
            pressed: pad.pressed,
            released: pad.released,
            lx: pad.left.x,
            ly: pad.left.y,
            rx: pad.right.x,
            ry: pad.right.y,
            ..Default::default()
        };
        let mut v = PadView { block, blade: self.act == Act::Blade, cam_yaw, ar_on: self.ar_on };
        self.work.pad.update(&self.game_flags, self.yaw, frames, &mut v);
        // The object update `0x00BF2740` runs the deflect (`vtable +0x3D0`) after it.
        self.work.pad.deflect_timer(&self.game_flags, frames);
        self.work.frame_clears(frames, &mut v);
    }

    /// `0x00B94500(jump, free_run, _)`: `Some(Act::Jump)` (action 4) or
    /// `Some(Act::NinjaRun)` (`0x00B8A510`). The exe tests the raw press
    /// `+0xCFC & +0xE18` (no counter: the pad update keeps none for the jump) and, first,
    /// the run button held `+0xCF8 & +0xE48` (callers pass motion flags 0x1C / 0x11).
    pub(super) fn jump_input(&mut self, jump: bool, free_run: bool) -> Option<Act> {
        let mut v = JumpView { free_run: false };
        match self.work.jump_input(&self.game_flags, jump, free_run, &mut v) {
            JumpInput::Jump => Some(Act::Jump),
            JumpInput::FreeRun => Some(Act::NinjaRun),
            JumpInput::None => None,
        }
    }

    /// `0x00B94640(damage, 0)`: the scaled damage (`vtable +0x3B4` answers 1.0: the rate
    /// is not ported), `+0x31A8` = 180 and the post-damage rules. `floor` is the
    /// controller's minimum (1 for a forced knock-back).
    pub(super) fn take_damage(&mut self, damage: i32, floor: i32) {
        let mut v = DamageView { hp: &mut self.hp, floor };
        self.work.take_damage(&self.game_flags, damage, false, &mut v);
    }
}
