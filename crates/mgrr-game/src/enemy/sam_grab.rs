//! Raiden's side of Sam's grabs (`Pl0000` actions `0xF0` / `0xF1` / `0xF7`:
//! `0x00419ED0`, `0x0041A0D0`, `0x0041C230`) and his counter throw (`0xED`,
//! `0x00417E00`).
//!
//! Sam's hit hook (`0x004213B0`) turns his thrust, lunge and counter into the
//! grabs `0x30015` / `0x30017` / `0x3002A` (`em0020::Grab`). Raiden then plays
//! his paired motion out of `em0020.dat` (`Pl0010_92b0` / `92c0`,
//! `a648` → `a649`), placed on Sam every frame from the motion's root
//! (`0x00A8CE90`): Sam's position + the root translation in Sam's frame, Sam's
//! yaw + the root yaw (+ π for `0xF0`). Sam deals the damage of battle
//! parameter `0x18` (`0x35` for the counter) when his motion's flag 56 comes
//! on (`0x00425270` / `0x004253F0` / `0x00430500`, Raiden's vtable +0x30C).
//! At the end Raiden gets up (`0xCE` / `0xCD`) or, with no life left, dies.

use super::brain::Brain;
use super::Enemy;
use crate::game::GameVfs;
use crate::player::controller::{Act, Controller};
use crate::player::Player;
use bevy::prelude::*;

#[allow(clippy::type_complexity)]
pub fn sam_grabs(
    vfs: Res<GameVfs>,
    mut loaded: Local<bool>,
    mut player: Query<(&mut Controller, &mut Transform), With<Player>>,
    mut enemies: Query<(&Enemy, &mut Brain), Without<Player>>,
    mut queue: ResMut<crate::audio::SoundQueue>,
    clock: Res<crate::game::GameClock>,
) {
    let Ok((mut ctl, mut tf)) = player.single_mut() else { return };
    for (en, mut brain) in &mut enemies {
        if !en.active {
            continue;
        }
        let Brain::Sam(s) = &mut *brain else { continue };
        let Some(mut g) = s.grab.take() else { continue };
        if !*loaded {
            // Raiden's paired motions live in Sam's DAT (map units with
            // `other` = Raiden, `0x20010`).
            match vfs.read("em/em0020.dat").map_err(anyhow::Error::from).and_then(|b| ctl.lib.add_dat(b)) {
                Ok(()) => *loaded = true,
                Err(e) => warn!("Sam's paired motions: {e:#}"),
            }
        }
        if !g.started {
            for (_, se) in ctl.start_scripted(Act::Event) {
                queue.post(se, crate::player::PLAYER_OBJECT, clock.seconds());
            }
            ctl.script_motion(g.raiden_motions[0], 0.0, false);
            g.started = true;
            g.anchor = (s.body.pos, s.yaw);
        } else if ctl.act != Act::Event {
            // Something else took Raiden (an event, a cutscene).
            continue;
        } else if ctl.player.finished() {
            g.step += 1;
            if g.step < g.raiden_motions.len() {
                ctl.script_motion(g.raiden_motions[g.step], 0.0, false);
            } else {
                ctl.end_grab(g.get_up);
                info!("Sam's grab {:#x} over (Raiden {} hit points)", g.action, ctl.hp);
                continue;
            }
        }
        // `0x00A8CE90`: on Sam, by the motion's root.
        if let Some(t) = ctl.player.cur.as_ref() {
            let (off, rot) = t.motion.sample_root(t.frame);
            // DEVIATION (*inferred*): the paired motions share Sam's start
            // as their origin, so Raiden is placed from where Sam stood
            // when the grab began (Sam's own root motion moves him).
            let (p0, y0) = g.anchor;
            let q = Quat::from_rotation_y(y0);
            ctl.body.pos = p0 + q * off;
            ctl.body.vel_y = 0.0;
            let turn = if g.turn { std::f32::consts::PI } else { 0.0 };
            ctl.yaw = crate::player::controller::wrap_angle(y0 + rot.y + turn);
            *tf = Transform::from_translation(ctl.body.pos).with_rotation(Quat::from_rotation_y(ctl.yaw));
        }
        // The damage on Sam's flag 56 (Flag1 bit 24) — one-frame windows,
        // so any window the motion passed since the last tick counts.
        if let Some(t) = s.motion.cur.as_ref() {
            let now_t = t.seconds();
            // A new motion of Sam's (the grab's own, or its second part):
            // search it from its start.
            if g.track != t.name {
                g.track = t.name.clone();
                g.prev_t = if t.name.contains("92b0") || t.name.contains("92c0") || t.name.contains("92e0") || t.name.contains("a64") { 0.0 } else { -1.0 };
            }
            let crossed = t.seq.flags.iter().any(|w| w.flag1 & (1 << 24) != 0 && w.end >= g.prev_t && w.start <= now_t && now_t >= g.prev_t);
            if crossed && g.prev_t >= 0.0 {
                let damage = hurt_raiden(&mut ctl, &mut queue, &clock, s, g.damage_param);
                info!("Sam's grab {:#x}: {damage} damage (life {:.2})", g.action, ctl.life);
            }
            // Just after the window: the next search starts past it.
            g.prev_t = now_t + 1e-4;
        }
        s.grab = Some(g);
    }
}

/// Sam's hit on Raiden (his vtable +0x30C): the damage of the battle
/// parameter `key` (`0x00AC8520`: by the `+0x2C` key, by difficulty), taken
/// off his life, the slash sound. Returns the damage.
pub fn hurt_raiden(ctl: &mut Controller, queue: &mut crate::audio::SoundQueue, clock: &crate::game::GameClock, sam: &super::em0020::Sam, key: u32) -> i32 {
    let damage = super::assets::param_attack(&sam.params, key, sam.difficulty).unwrap_or(100).max(1);
    ctl.hp = (ctl.hp - damage).max(if ctl.undying { 1 } else { 0 });
    ctl.life = ctl.hp as f32 / crate::player::controller::MAX_HP as f32;
    queue.post("core_se_dmg_slash", crate::player::PLAYER_OBJECT, clock.seconds());
    damage
}
