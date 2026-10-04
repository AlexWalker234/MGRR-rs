//! Keyboard + gamepad input for the menus.
//!
//! Bevy updates `ButtonInput` once per rendered frame while the game logic
//! runs in the 60 Hz fixed step, so presses are collected every frame
//! (`PreUpdate`) and handed to exactly one fixed tick (`GameSet::Input`,
//! the original's pad update `0x00A1E8A0`), never dropped or doubled.

use crate::game::GameSet;
use bevy::input::InputSystems;
use bevy::prelude::*;

/// Menu actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiAction {
    /// Any key or button (title: PRESS ANY KEY).
    Any,
    Up,
    Down,
    Confirm,
    Cancel,
    /// Escape: back / quit.
    Quit,
}

/// Actions gathered since the last fixed tick.
#[derive(Resource, Default)]
pub struct PendingInput {
    actions: Vec<UiAction>,
    /// Left-stick vertical state, for edge detection.
    stick: i8,
}

/// The actions of the current fixed tick.
#[derive(Resource, Default, Debug)]
pub struct GameInput {
    pub actions: Vec<UiAction>,
}

impl GameInput {
    pub fn has(&self, a: UiAction) -> bool {
        self.actions.contains(&a)
    }
}

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PendingInput>()
            .init_resource::<GameInput>()
            .add_systems(PreUpdate, gather.after(InputSystems))
            .add_systems(FixedUpdate, hand_over.in_set(GameSet::Input));
    }
}

fn gather(keys: Res<ButtonInput<KeyCode>>, pads: Query<&Gamepad>, mut pending: ResMut<PendingInput>) {
    let push = |a: UiAction, p: &mut PendingInput| {
        if !p.actions.contains(&a) {
            p.actions.push(a);
        }
    };
    for k in keys.get_just_pressed() {
        push(UiAction::Any, &mut pending);
        match k {
            KeyCode::ArrowUp | KeyCode::KeyW => push(UiAction::Up, &mut pending),
            KeyCode::ArrowDown | KeyCode::KeyS => push(UiAction::Down, &mut pending),
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => push(UiAction::Confirm, &mut pending),
            KeyCode::Backspace => push(UiAction::Cancel, &mut pending),
            KeyCode::Escape => push(UiAction::Quit, &mut pending),
            _ => {}
        }
    }
    for pad in &pads {
        for (b, a) in [
            (GamepadButton::South, Some(UiAction::Confirm)),
            (GamepadButton::Start, Some(UiAction::Confirm)),
            (GamepadButton::East, Some(UiAction::Cancel)),
            (GamepadButton::DPadUp, Some(UiAction::Up)),
            (GamepadButton::DPadDown, Some(UiAction::Down)),
            (GamepadButton::North, None),
            (GamepadButton::West, None),
            (GamepadButton::Select, Some(UiAction::Quit)),
        ] {
            if pad.just_pressed(b) {
                push(UiAction::Any, &mut pending);
                if let Some(a) = a {
                    push(a, &mut pending);
                }
            }
        }
        // Stick flicks move the menu cursor.
        let y = pad.left_stick().y;
        let s = if y > 0.6 { 1 } else if y < -0.6 { -1 } else { 0 };
        if s != pending.stick {
            if s > 0 {
                push(UiAction::Up, &mut pending);
            } else if s < 0 {
                push(UiAction::Down, &mut pending);
            }
            pending.stick = s;
        }
    }
}

fn hand_over(mut pending: ResMut<PendingInput>, mut input: ResMut<GameInput>) {
    input.actions = std::mem::take(&mut pending.actions);
}
