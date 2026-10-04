//! The radio face (`CodecModelObj`): the speaker's head model (`ui0201` =
//! Boris, …) rendered into the `hud0016` window's `ext 500` node.
//! Placeholder until the model render lands: no face is drawn.

use bevy::prelude::*;

pub struct FacePlugin;

impl Plugin for FacePlugin {
    fn build(&self, _app: &mut App) {}
}
