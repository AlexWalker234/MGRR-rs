//! The soldiers' bullets and rockets.
//!
//! From the data (`core.dat`): `EffectBullet.bxm` / `SeBullet.bxm` give each
//! bullet kind its effects and sounds — the assault rifle `wp0040`
//! (BulletId 25): muzzle EST 0 of `wp0040`'s pack, the core trail EST 26,
//! `wp0040_se_gun_fire`, `core_se_bullet_pass`; the RPG `wp1003` (BulletId
//! 84): `wp1000_se_rpg7_fire` / `_pass`, exploding with `wp1000_se_rpg7_exp`.
//! The rocket is fired by `0x00B38500` at the target (damage battle
//! parameter `0x7D`). The game's codec: "You can deflect bullets in a Ninja
//! Run" (`ckmsg_codec_*`), and the sword deflects them (`core_se_grd_bullet`).
//!
//! *Inferred* (the bullet objects `BehaviorBulletBase` / `Em0010RPGBullet`
//! were not traced): speeds (rifle 90 m/s, rocket 30 m/s), the spread, the
//! rifle round's damage (battle parameter `0x10`, 34 on Normal), the
//! rocket's blast radius (3 m), the tracer drawing (a streak of the sword
//! trail's texture; the core EST 26 is a PART type the effect simulation
//! does not cover).

use super::em0010::ShotKind;
use crate::audio::SoundQueue;
use crate::game::{AppState, GameClock};
use crate::player::controller::{Act, Controller, HitResult};
use crate::player::Player;
use bevy::prelude::*;

/// Sound objects of projectiles (`PROJECTILE_OBJECT_BASE + n % 16`).
pub const PROJECTILE_OBJECT_BASE: mgrr_audio::GameObject = 300;

pub const RIFLE_SPEED: f32 = 90.0;
pub const ROCKET_SPEED: f32 = 30.0;
/// Seconds a projectile lives at most.
pub const LIFETIME: f32 = 3.0;
/// Rocket blast radius (m).
pub const BLAST_RADIUS: f32 = 3.0;
/// The rifle round's battle parameter (`Em0010_battleParameter` id).
pub const RIFLE_PARAM: u32 = 0x10;
/// The rocket's (`0x00B38500` reads `0x7D`).
pub const ROCKET_PARAM: u32 = 0x7D;

/// A projectile in flight.
#[derive(Component, Debug, Clone)]
pub struct Projectile {
    pub kind: ShotKind,
    pub pos: Vec3,
    pub vel: Vec3,
    pub age: f32,
    pub damage: i32,
    /// Where it was fired from (hit direction).
    pub from: Vec3,
    pub object: mgrr_audio::GameObject,
}

/// Counters for logs.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct GunStats {
    pub fired: u32,
    pub hits: u32,
    pub deflected: u32,
    pub explosions: u32,
}

/// Raiden deflects it (the codec: in a Ninja Run; the sword in Blade Mode,
/// the parry stance or a swing — *inferred* beyond the ninja run).
pub fn deflects(act: Act) -> bool {
    matches!(act, Act::NinjaRun | Act::Blade | Act::Guard | Act::Parry { .. } | Act::Attack { .. })
}

/// Fixed step (after the battle): moves projectiles at the world time
/// scale; hits on Raiden (deflected or damage), the stage, explosions.
#[allow(clippy::too_many_arguments)]
pub fn fly(
    mut commands: Commands,
    clock: Res<GameClock>,
    time: Res<crate::blade::TimeScale>,
    world: Option<Res<crate::collision::CollisionWorld>>,
    mut shots: Query<(Entity, &mut Projectile)>,
    mut player: Query<&mut Controller, With<Player>>,
    mut fx: Option<ResMut<crate::fx::Effects>>,
    packs: Option<Res<super::EnemyPacks>>,
    mut queue: ResMut<SoundQueue>,
    audio: Option<Res<crate::audio::GameAudio>>,
    mut stats: ResMut<GunStats>,
    mut enemies: Query<&mut super::brain::Brain>,
) {
    let empty = crate::collision::CollisionWorld::default();
    let world = world.as_deref().unwrap_or(&empty);
    let dt = time.world / GameClock::HZ;
    let now = clock.seconds();
    let mut ctl = player.single_mut().ok();
    if let Some(fx) = fx.as_mut() {
        fx.tracers.clear();
    }
    for (e, mut p) in &mut shots {
        p.age += dt;
        let a = p.pos;
        let b = a + p.vel * dt;
        if let Some(a) = audio.as_ref() {
            a.lock().set_position(p.object, b);
        }
        // Raiden's capsule.
        let mut hit_player = None;
        if let Some(c) = ctl.as_deref() {
            let base = c.body.pos;
            let r = crate::player::physics::RADIUS;
            let (q0, q1) = (base + Vec3::Y * r, base + Vec3::Y * (crate::player::physics::HEIGHT - r));
            let rad = r + if p.kind == ShotKind::Rocket { 0.3 } else { 0.05 };
            if crate::combat::segment_distance2(a, b, q0, q1) <= rad * rad {
                let to = (q0 + q1) * 0.5;
                hit_player = Some(closest_on_segment(a, b, to));
            }
        }
        let wall = {
            let d = b - a;
            world.raycast(a, d.normalize_or_zero(), d.length()).map(|h| h.point)
        };
        let end = match (hit_player, wall) {
            (Some(h), Some(w)) if w.distance(a) < h.distance(a) => Some((w, false)),
            (Some(h), _) => Some((h, true)),
            (None, Some(w)) => Some((w, false)),
            (None, None) => None,
        };
        match end {
            Some((at, true)) => {
                let c = ctl.as_deref_mut().expect("player hit without a player");
                if deflects(c.act) && p.kind == ShotKind::Rifle {
                    // Deflected by the blade: sparks and the guard sound.
                    stats.deflected += 1;
                    debug!("round deflected at tick {} ({} so far)", clock.tick, stats.deflected);
                    spark(fx.as_deref_mut(), at);
                    post(&mut queue, audio.as_deref(), "core_se_grd_bullet", at, p.object, now);
                } else if p.kind == ShotKind::Rocket {
                    explode(&mut commands, fx.as_deref_mut(), &mut queue, audio.as_deref(), at, p.object, now, &mut stats);
                    let (res, sounds) = c.on_enemy_hit(p.from, p.damage, true);
                    for (_, s) in sounds {
                        queue.post(s, crate::player::PLAYER_OBJECT, now);
                    }
                    if res == HitResult::Damaged {
                        stats.hits += 1;
                    }
                } else {
                    let (res, sounds) = c.on_enemy_hit(p.from, p.damage, false);
                    for (_, s) in sounds {
                        queue.post(s, crate::player::PLAYER_OBJECT, now);
                    }
                    if res == HitResult::Damaged {
                        stats.hits += 1;
                        blood(fx.as_deref_mut(), at);
                    }
                }
                commands.entity(e).despawn();
            }
            Some((at, false)) => {
                if p.kind == ShotKind::Rocket {
                    explode(&mut commands, fx.as_deref_mut(), &mut queue, audio.as_deref(), at, p.object, now, &mut stats);
                    // The blast reaches Raiden (and soldiers nearby).
                    if let Some(c) = ctl.as_deref_mut() {
                        if c.body.pos.distance(at) < BLAST_RADIUS {
                            let (_, sounds) = c.on_enemy_hit(p.from, p.damage / 2, true);
                            for (_, s) in sounds {
                                queue.post(s, crate::player::PLAYER_OBJECT, now);
                            }
                        }
                    }
                    for mut br in &mut enemies {
                        if br.alive() && br.body().pos.distance(at) < BLAST_RADIUS {
                            br.take_hit(p.damage / 4, 10, 0.0, true);
                        }
                    }
                } else {
                    spark(fx.as_deref_mut(), at);
                    post(&mut queue, audio.as_deref(), "core_se_bullet_hit_conc", at, p.object, now);
                }
                commands.entity(e).despawn();
            }
            None => {
                p.pos = b;
                if p.age > LIFETIME {
                    commands.entity(e).despawn();
                    continue;
                }
                if let Some(fx) = fx.as_mut() {
                    let (len, width, color): (f32, f32, Vec4) = match p.kind {
                        ShotKind::Rifle => (2.5, 0.035, Vec4::new(1.6, 1.3, 0.8, 1.0)),
                        ShotKind::Rocket => (1.2, 0.18, Vec4::new(1.8, 1.0, 0.5, 1.0)),
                    };
                    let tail = b - p.vel.normalize_or_zero() * len.min(p.age * p.vel.length());
                    fx.tracers.push(crate::fx::Tracer { a: tail, b, width, color });
                    if p.kind == ShotKind::Rocket {
                        // The rocket's exhaust: the RPG pack's smoke when loaded.
                        if let Some(pk) = packs.as_ref().and_then(|k| k.rpg) {
                            if clock.tick.is_multiple_of(8) {
                                fx.spawn(pk, 1, Mat4::from_translation(tail));
                            }
                        }
                    }
                }
            }
        }
    }
}

fn closest_on_segment(a: Vec3, b: Vec3, p: Vec3) -> Vec3 {
    let d = b - a;
    let t = if d.length_squared() > 1e-9 { ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    a + d * t
}

fn post(queue: &mut SoundQueue, audio: Option<&crate::audio::GameAudio>, name: &str, at: Vec3, object: mgrr_audio::GameObject, now: f32) {
    if let Some(a) = audio {
        a.lock().set_position(object, at);
    }
    queue.post(name.to_string(), object, now);
}

/// Sparks of a deflected / ricocheting round (core EST 52, *inferred*).
pub fn spark(fx: Option<&mut crate::fx::Effects>, at: Vec3) {
    if let Some(fx) = fx {
        fx.spawn(mgrr_fx::CORE_PACK, 52, Mat4::from_translation(at));
    }
}

/// Blood of a round on Raiden (core EST 93, *inferred*).
pub fn blood(fx: Option<&mut crate::fx::Effects>, at: Vec3) {
    if let Some(fx) = fx {
        fx.spawn(mgrr_fx::CORE_PACK, 93, Mat4::from_translation(at));
    }
}

/// The rocket explodes: the core explosion (EST 333) and its sound.
#[allow(clippy::too_many_arguments)]
fn explode(
    _commands: &mut Commands,
    fx: Option<&mut crate::fx::Effects>,
    queue: &mut SoundQueue,
    audio: Option<&crate::audio::GameAudio>,
    at: Vec3,
    object: mgrr_audio::GameObject,
    now: f32,
    stats: &mut GunStats,
) {
    stats.explosions += 1;
    if let Some(fx) = fx {
        // Scaled to a rocket's blast (*inferred*: 333 is sized for cars).
        fx.spawn(mgrr_fx::CORE_PACK, 333, Mat4::from_translation(at) * Mat4::from_scale(Vec3::splat(0.25)));
    }
    post(queue, audio, "wp1000_se_rpg7_exp", at, object, now);
}

/// Spawns a projectile from a muzzle toward a target point.
#[allow(clippy::too_many_arguments)]
pub fn fire(
    commands: &mut Commands,
    kind: ShotKind,
    muzzle: Vec3,
    target: Vec3,
    damage: i32,
    spread: f32,
    seq: u32,
    queue: &mut SoundQueue,
    audio: Option<&crate::audio::GameAudio>,
    now: f32,
    stats: &mut GunStats,
) {
    let mut dir = (target - muzzle).normalize_or_zero();
    // A small deterministic spread (*inferred*).
    let s = (seq as f32 * 2.399_963).sin_cos();
    let right = dir.cross(Vec3::Y).normalize_or_zero();
    let up = right.cross(dir);
    dir = (dir + (right * s.0 + up * s.1 * 0.5) * spread).normalize_or_zero();
    let speed = match kind {
        ShotKind::Rifle => RIFLE_SPEED,
        ShotKind::Rocket => ROCKET_SPEED,
    };
    let object = PROJECTILE_OBJECT_BASE + (seq % 16) as mgrr_audio::GameObject;
    let (fire_se, pass_se) = match kind {
        ShotKind::Rifle => ("wp0040_se_gun_fire", "core_se_bullet_pass"),
        ShotKind::Rocket => ("wp1000_se_rpg7_fire", "wp1000_se_rpg7_pass"),
    };
    post(queue, audio, fire_se, muzzle, object, now);
    queue.post(pass_se.to_string(), object, now + 0.05);
    stats.fired += 1;
    commands.spawn((
        Projectile { kind, pos: muzzle, vel: dir * speed, age: 0.0, damage, from: muzzle, object },
        crate::stage::StageEntity,
        DespawnOnExit(AppState::InGame),
        Name::new("projectile"),
    ));
}
