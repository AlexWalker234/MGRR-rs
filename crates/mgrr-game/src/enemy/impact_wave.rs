//! The rocket's blast: a `BehaviorImpactWave` object ("impactWave",
//! `0x00602CB0`) with a `CollisionImpactWave` sphere (`0x00D7DFE0`).
//!
//! * The rocket's setup `0x00ACB5C0` fills its blast block (`+0xF40`,
//!   `0x00ACB220(damage, max radius, life)`): the record (`+0xF50`, a
//!   `CollisionAttackData` copied by `0x0043E160`) gets the rocket's record
//!   type (`+0x940`) and damage (`+0x944`, or `+0x1080` when set), level
//!   10 (`+0x11`), `+0x8C` |= `0x10100000`, `+0x90` |= `0x2000000` (bit 25,
//!   the knock-back), attack id `+0x88` = `+0x760`; kind `0xF` (the
//!   soldiers' rocket) passes (2.0, 0.5) and adds `+0x8C` `0x10`; kind `0xE`
//!   (3.0, 0.5, `+0x90` `0x800`); the others (3.0, 2.0). A maximum radius
//!   above 1 sets the start radius and the growth to 1.0.
//! * It explodes (`0x00A94010(+0xF40)`) at the end of its range or a hit
//!   (`0x00AD7100` state 3; `0x00AD76D0`: the hit test `0x00AD1E00` or
//!   `+0xC00`), and at the sweep's hit point in `0x00AD1E00`: the wave
//!   object at the rocket's place, collision group 5 (`0x00D7DFE0` first
//!   argument), record type `0x187`, its life (`+0x874`) the block's.
//! * Its sphere (`0x00D7A5C0`, slot 9, before the manager's queries): the
//!   centre is the object's place, radius `+0x53C` += growth (`+0x538`) ×
//!   the world rate, clamped to [`+0x530`, `+0x534`] (`0x00D77580` set
//!   them to start, max, growth; the radius starts at the start value);
//!   tested by `0x00D78D00` (`ShapeSphere` query at `+0x510`).
//! * `0x00602D50` (the wave's update): life −= the world delta in seconds
//!   (`0x00A93060`: rate / 60); at 0 the collision is freed.
//! * Group 5 meets the defence groups 1 (Raiden's body, set 0), 2, 4 and 9
//!   (the pair table `0x00D791E0`); the soldiers add their hit volumes
//!   with group 2 (`0x00A93B70(.., 2)` from `0x00B33200` / `0x00B34C00`).
//!   An attack collision hits each owner once (its owner list `+0x438`).
//!
//! The rocket's soldier blast is 2 m (from the first query: 1 m + 1 m a
//! frame) for 0.5 s. RAY's pods (`0x00ACBE80`) fill no blast block, so they
//! make no wave.
//!
//! *Inferred*: the hit direction (record `+0x30` is not set by
//! `0x00ACB220`): from the wave's centre. The Gekko's and RAY's defence
//! groups were not traced (the wave is tested against the soldiers only);
//! the owner rule (`+0x370`, the rocket's `+0xB9C`) is not modelled.

use super::brain::Brain;
use super::Enemy;
use crate::anim::Animator;
use crate::audio::SoundQueue;
use crate::combat::Volume;
use crate::player::controller::Controller;
use crate::player::Player;
use bevy::prelude::*;

/// `0x00ACB220` arguments for kind `0xF` (`0x00ACB5C0`): the maximum
/// radius (`DAT_0163B740`) and the life in seconds (`DAT_0163B5E4`).
pub const ROCKET_MAX_RADIUS: f32 = 2.0;
pub const ROCKET_LIFE: f32 = 0.5;
/// With a maximum above 1: the start radius and the growth per frame.
pub const START_RADIUS: f32 = 1.0;
pub const GROWTH: f32 = 1.0;
/// The record: level, flag words (kind `0xF`), the collision's type.
pub const LEVEL: u8 = 10;
pub const F8C: u32 = 0x1010_0000 | 0x10;
pub const F90: u32 = 0x0200_0000;
pub const RECORD_TYPE: u32 = 0x187;

/// A live blast sphere.
#[derive(Component, Debug, Clone)]
pub struct ImpactWave {
    pub centre: Vec3,
    /// `+0x53C`, clamped to `min..=max`, grown by `growth` a frame.
    pub radius: f32,
    pub min: f32,
    pub max: f32,
    pub growth: f32,
    /// `+0x874`, seconds.
    pub life: f32,
    pub damage: i32,
    /// Owners already struck (the attack's owner list).
    pub hit_player: bool,
    pub hit: Vec<Entity>,
}

impl ImpactWave {
    /// The soldiers' rocket blast (`0x00ACB220(damage, 2.0, 0.5)`).
    /// Original: 0x00ACB220, 0x00A94010, 0x00D77580
    pub fn rocket(centre: Vec3, damage: i32) -> Self {
        ImpactWave { centre, radius: START_RADIUS, min: START_RADIUS, max: ROCKET_MAX_RADIUS, growth: GROWTH, life: ROCKET_LIFE, damage, hit_player: false, hit: Vec::new() }
    }

    /// One frame of `k` (the world rate): the life first (`0x00602D50`),
    /// then the radius (`0x00D7A5C0`). False when it is gone.
    /// Original: 0x00602D50, 0x00D7A5C0
    pub fn step(&mut self, k: f32) -> bool {
        self.life -= k / 60.0;
        if self.life <= 0.0 {
            return false;
        }
        self.radius = (self.radius + self.growth * k).min(self.max).max(self.min);
        true
    }

    pub fn volume(&self) -> Volume {
        Volume::Sphere { c: self.centre, r: self.radius }
    }
}

/// Starts the rocket's wave at `at`.
pub fn spawn_rocket_wave(commands: &mut Commands, at: Vec3, damage: i32) {
    commands.spawn((ImpactWave::rocket(at, damage), Name::new("impactWave")));
}

/// Fixed step (after the shots): grows the waves and strikes Raiden's body
/// (set 0) and the soldiers' hit bodies, each once.
/// Original: 0x00602D50, 0x00D7A5C0, 0x00D78D00
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update(
    mut commands: Commands,
    clock: Res<crate::game::GameClock>,
    time: Res<crate::blade::TimeScale>,
    mut waves: Query<(Entity, &mut ImpactWave)>,
    mut player: Query<(&mut Controller, Option<&Animator>, &Transform), With<Player>>,
    mut enemies: Query<(Entity, &Enemy, &mut Brain, &Animator, &Transform), Without<Player>>,
    mut queue: ResMut<SoundQueue>,
) {
    let k = time.world;
    let now = clock.seconds();
    for (e, mut w) in &mut waves {
        if !w.step(k) {
            commands.entity(e).despawn();
            continue;
        }
        let vol = w.volume();
        if let Ok((mut c, anim, tf)) = player.single_mut() {
            let bone0 = anim.and_then(|a| a.bone_world(0)).map(|b| tf.to_matrix() * b);
            let (q0, q1, r) = crate::player::attack_collision::body_hurtbox(bone0, c.body.pos);
            if !w.hit_player && vol.hits_capsule(q0, q1, r) {
                w.hit_player = true;
                let spec = crate::player::damage::HitSpec { level: LEVEL, f8c: F8C, f90: F90 };
                let (_, sounds) = c.on_enemy_hit(w.centre, w.damage, spec);
                for (_, s) in sounds {
                    queue.post(s, crate::player::PLAYER_OBJECT, now);
                }
            }
        }
        for (ee, enemy, mut br, anim, tf) in &mut enemies {
            if !enemy.active || !br.alive() || br.soldier().is_none() || w.hit.contains(&ee) {
                continue;
            }
            let root = tf.to_matrix();
            let touched = enemy.hit_bodies.iter().any(|hb| {
                anim.bone_world(hb.bone).is_some_and(|b| {
                    let m = root * b;
                    match hb.capsule {
                        Some((a, b2, r)) => vol.hits_capsule(m.transform_point3(a), m.transform_point3(b2), r),
                        None => vol.hits_box(m, hb.min, hb.max),
                    }
                })
            });
            if touched {
                w.hit.push(ee);
                let to = br.body().pos - w.centre;
                br.take_hit(w.damage, i32::from(LEVEL), to.x.atan2(to.z), true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rocket_wave_grows_to_two_metres_for_half_a_second() {
        let mut w = ImpactWave::rocket(Vec3::ZERO, 50);
        assert_eq!(w.radius, 1.0);
        assert!(w.step(1.0));
        assert_eq!(w.radius, 2.0);
        let mut frames = 1;
        while w.step(1.0) {
            frames += 1;
        }
        assert!((29..=30).contains(&frames), "{frames}");
    }
}
