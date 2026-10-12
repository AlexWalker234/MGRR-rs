//! Raiden's side of Sam's finish grab, wired to the world: Sam's request
//! (`0x00434F00`) tells Raiden `0x21` (his action `0xF5`,
//! `player::controller::sam_struggle`); each frame Sam's handlers place
//! Raiden by their locator bone (`Sam::finish_placement`), Raiden's X
//! presses go to Sam's struggle think (`Sam::press`, his `+0xCFC` bit 0x40;
//! *inferred* to be this frame's press of the light-attack button), the
//! X-mash prompt Sam asks for is shown (`Combat::struggle_prompt`) and the
//! hit of the lost struggle (parameter `0x2F`) is dealt.
//!
//! In R-00 it never runs (`+0x12B8` = 0); `em0020/finish_grab.rs`,
//! `finish_outcome.rs` and `sam_struggle.rs` carry unit tests of the flow.

use super::brain::Brain;
use super::sam_grab::hurt_raiden;
use super::Enemy;
use crate::collision::CollisionWorld;
use crate::combat::Combat;
use crate::game::GameVfs;
use crate::player::controller::sam_struggle::StruggleSide;
use crate::player::controller::{Act, Controller};
use crate::player::Player;
use bevy::prelude::*;

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn sam_finish_grab(
    vfs: Res<GameVfs>,
    mut loaded: Local<bool>,
    mut side: Local<Option<StruggleSide>>,
    input: Res<crate::input::PlayerInput>,
    world: Option<Res<CollisionWorld>>,
    mut combat: ResMut<Combat>,
    mut player: Query<(&mut Controller, &mut Transform), With<Player>>,
    mut enemies: Query<(&Enemy, &mut Brain), Without<Player>>,
    mut queue: ResMut<crate::audio::SoundQueue>,
    clock: Res<crate::game::GameClock>,
) {
    combat.struggle_prompt = None;
    let Ok((mut ctl, mut tf)) = player.single_mut() else { return };
    let empty = CollisionWorld::default();
    let world = world.as_deref().unwrap_or(&empty);
    for (en, mut brain) in &mut enemies {
        if !en.active {
            continue;
        }
        let Brain::Sam(s) = &mut *brain else { continue };
        let placement = s.finish_placement();
        if side.is_none() {
            // The message `0x21`: only when Sam is in his finish and Raiden
            // is not already in an event.
            if placement.is_none() || ctl.act == Act::Event {
                continue;
            }
            if !*loaded {
                match vfs.read("em/em0020.dat").map_err(anyhow::Error::from).and_then(|b| ctl.lib.add_dat(b)) {
                    Ok(()) => *loaded = true,
                    Err(e) => warn!("Sam's paired motions: {e:#}"),
                }
            }
            let (sd, sounds) = ctl.start_struggle();
            for (_, se) in sounds {
                queue.post(se, crate::player::PLAYER_OBJECT, clock.seconds());
            }
            *side = Some(sd);
            info!("Sam's finish grab: Raiden takes action 0xF5");
        } else if ctl.act != Act::Event {
            // Something else took Raiden (an event, a cutscene).
            *side = None;
            continue;
        }
        let Some(sd) = side.as_mut() else { continue };
        // Sam's handlers place Raiden at their tail.
        if let Some((pos, yaw)) = placement {
            ctl.body.pos = pos;
            ctl.body.vel_y = 0.0;
            ctl.yaw = yaw;
            *tf = Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw));
        }
        s.press = input.pad.pressed(crate::input::action::LIGHT_ATTACK);
        combat.struggle_prompt = s.prompt.take();
        if let Some(key) = s.raiden_damage.take() {
            let damage = hurt_raiden(&mut ctl, &mut queue, &clock, s, key);
            info!("Sam's finish: {damage} damage (life {:.2})", ctl.life);
        }
        let sam_frame = s.motion.frame();
        if ctl.struggle_tick(sd, Some(s.action), sam_frame) {
            *side = None;
            if ctl.hp <= 0 {
                // *Inferred*: the exe's end of `0xF5` gives the ground back
                // (`vtable +0x388(0)`); a spent life dies in the usual get-up.
                ctl.end_grab(0xCD);
            } else {
                ctl.end_scripted(Vec3::ZERO, world);
            }
            info!("Sam's finish grab over (Raiden {} hit points)", ctl.hp);
        }
    }
}
