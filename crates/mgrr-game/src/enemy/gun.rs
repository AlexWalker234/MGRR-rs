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
//! From the exe (`docs/re/functions.md`, "bullets"): every shot fills a
//! bullet description (`0x004105D0` / `0x00410710` / `0x0041CF30` defaults;
//! `0x00416E30` sets start, target, rotation, speed (m per frame) and
//! range, flags bit 1 = fly along the rotation; `0x0043FE30` the same with
//! bit 0 = fly at the target point), word 5 = the hit's damage, `0x44` the
//! `BulletId`, `0x45` the behaviour kind, `0x5A` / `0x5B` gravity / drag,
//! `0x64` / `0x65` two random spread angles; the lifetime is range / speed
//! frames (`0x00AD00B0` / `0x00AE0640`).
//!
//! * The rifle round (`0x00B38210`, fired on `+0x12D8` by the soldier's
//!   update `0x00B51460`): from the gun's bone 0 + (0, 0.01, 0.39) in its
//!   frame, 0.8 m a frame, range 100 (125 frames), drag 0.998 per frame,
//!   no gravity, damage 3, spread ±1.5° (±3.5° while the soldier is off
//!   screen, `+0x18E8` = `0x00B2E440`); it lives in the bullet pool
//!   (`0x00AE0640`, 250 slots, updated by `0x00AD2750`: move, then the hit
//!   sweep from the last position, `"balkan"`).
//! * The rocket (`0x00B38500`, `BehaviorBulletBase` kind `0xF` →
//!   `0x00AD7100`): from the launcher's bone 0 + (0, 0.01, 0.39), 1.2 m a
//!   frame, range 300 (250 frames), damage = param `0x7D`, spread ±1°
//!   (±1.5° / ±3.5° off screen); 2 frames at speed × 0.96 + 0.005 a frame,
//!   then speed × 0.96 + 0.02 a frame, a 3° a frame roll, homing on the
//!   target (its bone 0) while it is more than 3 m ahead: turned by
//!   min(0.1 × angle, 3°) a frame (`0x00ACC460` → `0x00DE2BC0`); the hit
//!   sweep is a sphere of 0.15 m (`0x00ACB320`, `"Bullet"`); at the end of
//!   its range it explodes (vtable `+0x318`).
//! * The rocket's and the pods' hit volume on Raiden: a `CollisionCapsule`
//!   attack collision (group `0xC`, `0x00D7DEA0`) set by `0x00ACB020(size,
//!   radius)`: length 1.5 × size, an axis along −Z (`+0x580` = −90° about
//!   X), centred 0.5 × size behind the shot, sweeping (`+0x38C`); the rocket
//!   (`0x00ACB5C0`) size 0.2 / radius 0.05, the pods (`0x00ACBE80`) 2.0 /
//!   0.3. Group `0xC` meets Raiden's body (group 1, set 0) and set 3 (the
//!   pair table `0x00D791E0`). The "Bullet" sweeps (0.15 / 0.5 m) are the
//!   stage ray casts.
//! * The rocket's blast is `impact_wave` (2 m for 0.5 s, `0x00ACB220`);
//!   the pods make none (`0x00ACBE80` fills no blast block).
//!
//! *Inferred*: the rifle sweep's radius (the `"balkan"` attack's size was
//! not traced; 0.05 m round Raiden's body capsule, set 0 on bone 0), the tracer drawing (a streak of the sword trail's texture; the
//! core EST 26 is a PART type the effect simulation does not cover).
//! Shots fly along the gun's barrel (bone 0 +Z), which the soldier's aim
//! node (`em0010::Soldier::update_aim`, `+0x1590`) points at Raiden; the
//! rocket homes on his bone 0 (taken 0.8 m up).

use super::em0010::ShotKind;
use crate::audio::SoundQueue;
use crate::game::{AppState, GameClock};
use crate::player::controller::{Controller, HitResult};
use crate::player::Player;
use bevy::prelude::*;

/// Sound objects of projectiles (`PROJECTILE_OBJECT_BASE + n % 16`).
pub const PROJECTILE_OBJECT_BASE: mgrr_audio::GameObject = 300;

/// `0x00B38210`: the rifle round, m per frame and range (m).
pub const RIFLE_SPEED: f32 = 0.8;
pub const RIFLE_RANGE: f32 = 100.0;
/// Its drag per frame (description word `0x5B`, `0x00AD2750`).
pub const RIFLE_DRAG: f32 = 0.998;
/// Its damage (description word 5; the rocket's comes from param `0x7D`).
pub const RIFLE_DAMAGE: i32 = 3;
/// `0x00B38500`: the rocket.
pub const ROCKET_SPEED: f32 = 1.2;
pub const ROCKET_RANGE: f32 = 300.0;
/// `0x00AD7100`: speed × 0.96^dt + accel·dt (0.005 for the first 2
/// frames, then 0.01 + 0.01 for kind `0xF`), roll 3° a frame, homing
/// beyond 3 m (rate 0.1, at most 3° a frame).
pub const ROCKET_DECAY: f32 = 0.96;
pub const ROCKET_BOOST_FRAMES: f32 = 2.0;
pub const ROCKET_ACCEL: [f32; 2] = [0.005, 0.02];
pub const ROCKET_HOMING_RATE: f32 = 0.1;
pub const ROCKET_HOMING_MAX: f32 = 0.052_359_88;
pub const ROCKET_HOMING_MIN_AHEAD: f32 = 3.0;
/// The rocket's hit sweep radius (`0x00ACB320(.., 0.15, ..)`).
pub const ROCKET_SWEEP: f32 = 0.15;
/// The muzzle in the gun's bone-0 frame (`0x00B38210` / `0x00B38500`).
pub const MUZZLE_OFFSET: Vec3 = Vec3::new(0.0, 0.01, 0.39);
/// Spread half-ranges (rad): on screen / off screen (`+0x18E8`).
pub const RIFLE_SPREAD: [f32; 2] = [0.026_179_9, 0.061_086_5];
pub const ROCKET_SPREAD: [f32; 2] = [0.017_453_3, 0.026_179_9];
/// `0x00ADAA00` (RAY's pod bullets, kinds `0xA` / `0xB`): 15 frames of
/// launch (speed × 0.85^dt, falling 0.03 m a frame), then the burn: speed
/// plus 0.004 a frame, homing rate 0.06 (at most 3° a frame), the range
/// counted from the burn, a hit sweep of 0.5 m.
pub const POD_LAUNCH_FRAMES: f32 = 15.0;
pub const POD_LAUNCH_DECAY: f32 = 0.85;
pub const POD_LAUNCH_DROP: f32 = 0.03;
pub const POD_ACCEL: f32 = 0.004;
pub const POD_HOMING_RATE: f32 = 0.06;
pub const POD_SWEEP: f32 = 0.5;
/// Their range (`0x00416E30` / `0x0043FE30` with 200).
pub const POD_RANGE: f32 = 200.0;
/// The hit capsules (`0x00ACB020(size, radius)`): (size, radius) of the
/// rocket (`0x00ACB5C0`) and the pods (`0x00ACBE80`).
/// Original: 0x00ACB5C0, 0x00ACBE80
pub const ROCKET_HIT: (f32, f32) = (0.2, 0.05);
pub const POD_HIT: (f32, f32) = (2.0, 0.3);
/// The pods' set-0 `DefenseCol` (`0x00ACBE80`: `0x00D7DEA0(2, key, 0)`,
/// `+0x380` = 0, length 2.0 `+0x594`, radius 0.5 `+0x590`, turned −90°
/// about X, offset (0, 0, 1) by `0x00D77C90`, on the pod's own matrix):
/// from the pod's place to 2 m ahead along its flight.
/// Original: 0x00ACBE80
pub const POD_DEFENSE: (f32, f32, f32) = (2.0, 0.5, 1.0);

/// The pod's defence capsule's ends (+Y end, −Y end) at `p` flying along
/// `fwd`.
/// Original: 0x00ACBE80, 0x00A6B450
pub fn pod_defense_ends(p: Vec3, fwd: Vec3) -> (Vec3, Vec3) {
    let (len, _, off) = POD_DEFENSE;
    (p + fwd * (off - len * 0.5), p + fwd * (off + len * 0.5))
}

/// The hit capsule's ends at a shot's place `p` flying along `fwd`: the
/// first end (`+0x540`, local +Y turned to −Z) at `-(0.5 + 0.75) × size`
/// and the second (`+0x550`) at `(0.75 - 0.5) × size` along `fwd`.
/// Original: 0x00ACB020, 0x00A6B450 (ShapeCapsule update)
pub fn hit_capsule_ends(p: Vec3, fwd: Vec3, size: f32) -> (Vec3, Vec3) {
    let (centre, half) = (-0.5 * size, 0.75 * size);
    (p + fwd * (centre - half), p + fwd * (centre + half))
}
/// The rocket's battle parameter (`0x00B38500` reads `0x7D`).
pub const ROCKET_PARAM: u32 = 0x7D;

/// A projectile in flight.
#[derive(Component, Debug, Clone)]
pub struct Projectile {
    pub kind: ShotKind,
    pub pos: Vec3,
    /// Velocity, m per frame (the rifle round; the rocket: `fwd · speed`).
    pub vel: Vec3,
    /// The rocket's forward axis and speed (m per frame).
    pub fwd: Vec3,
    pub speed: f32,
    /// Frames flown and frames left (range / speed).
    pub age: f32,
    pub life: f32,
    pub damage: i32,
    /// Where it was fired from (hit direction).
    pub from: Vec3,
    pub object: mgrr_audio::GameObject,
    /// The shooter (the bullet's key `+0xB9C`, its description's `+0x170`:
    /// the shooter's own key, `0x00B38210` / `0x00B38500`): its blast
    /// skips the shooter's hit bodies (`collision_pairs::pairs`).
    pub owner: Option<Entity>,
}

impl Projectile {
    /// One step of `k` frames (the world time scale): the new position.
    /// `0x00AD2750` (the pool round) / `0x00AD7100` (the rocket, homing on
    /// `target`).
    pub fn step(&mut self, k: f32, target: Option<Vec3>) -> Vec3 {
        match self.kind {
            ShotKind::Rifle => {
                let mv = self.vel * k;
                self.vel *= RIFLE_DRAG.powf(k);
                self.pos += mv;
            }
            ShotKind::Rocket => {
                self.pos += self.fwd * (self.speed * k);
                let accel = if self.age < ROCKET_BOOST_FRAMES { ROCKET_ACCEL[0] } else { ROCKET_ACCEL[1] };
                self.speed = ROCKET_DECAY.powf(k) * self.speed + accel * k;
                if self.age >= ROCKET_BOOST_FRAMES {
                    if let Some(t) = target {
                        let to = t - self.pos;
                        if to.dot(self.fwd) > ROCKET_HOMING_MIN_AHEAD && to.length_squared() > 0.0 {
                            self.fwd = turn_toward(self.fwd, to.normalize(), ROCKET_HOMING_RATE * k, ROCKET_HOMING_MAX * k * k);
                        }
                    }
                }
                self.vel = self.fwd * self.speed;
            }
            ShotKind::Pod => {
                self.pos += self.fwd * (self.speed * k);
                if self.age < POD_LAUNCH_FRAMES {
                    self.speed *= POD_LAUNCH_DECAY.powf(k);
                    self.pos.y -= POD_LAUNCH_DROP * k;
                    // The range runs from the burn.
                    self.life += k;
                } else {
                    self.speed += POD_ACCEL * k;
                    if let Some(t) = target {
                        let to = t - self.pos;
                        if to.length_squared() > 0.0 {
                            self.fwd = turn_toward(self.fwd, to.normalize(), POD_HOMING_RATE * k, ROCKET_HOMING_MAX * k * k);
                        }
                    }
                }
                self.vel = self.fwd * self.speed;
            }
        }
        self.age += k;
        self.life -= k;
        self.pos
    }
}

/// `0x00DE2BC0`: turns `dir` toward `to` by min(angle × `rate`, `max`)
/// about their common normal.
pub fn turn_toward(dir: Vec3, to: Vec3, rate: f32, max: f32) -> Vec3 {
    let c = dir.dot(to).clamp(-1.0, 1.0);
    let ang = (c.acos() * rate).min(max);
    let axis = dir.cross(to);
    if ang <= 1e-6 || axis.length_squared() < 1e-12 {
        return dir;
    }
    (Quat::from_axis_angle(axis.normalize(), ang) * dir).normalize()
}

/// The two random spread rotations of a description (`0x00AD00B0`): `a`
/// about the side axis (up × dir), then `b` about the axis normal to both.
pub fn spread(dir: Vec3, a: f32, b: f32) -> Vec3 {
    let side = Vec3::Y.cross(dir).normalize_or(Vec3::X);
    let d = Quat::from_axis_angle(side, a) * dir;
    let up = d.cross(side).normalize_or(Vec3::Y);
    (Quat::from_axis_angle(up, b) * d).normalize()
}

/// Counters for logs.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct GunStats {
    pub fired: u32,
    pub hits: u32,
    pub deflected: u32,
    pub explosions: u32,
}

/// Raiden deflects the round: his hit records of the frame are answered
/// to the attacker as deflected by the free-run deflect (`0x00BC4200`,
/// set-1 volumes while in action `0x47` and 3 frames after, word 2) or the
/// Blade Mode slash's window (`0x00BC44D0`, set-3 volumes, word `0x2000`);
/// the pool round (`BehaviorBalkan +0x1A4` `0x00AD1CE0`) then warps to the
/// hit point and is cut. A round met by one of his attack volumes is
/// deflected from the round's side (`+0x308` `0x00ADD6D0`,
/// `attack_collision::touched_by_attack`) only through the round's own
/// set-0 `DefenseCol`s: the rocket's setup `0x00ACB5C0` makes only its
/// hit capsule (`0x00ACB020`, an attack collision) and the pool rounds
/// are no objects, so neither soldier shot is touched that way (the kind
/// using `0x00ADFEE0` has one, and RAY's pods do: `0x00ACBE80` adds a
/// set-0 capsule, group 2, length 2.0, r 0.5; not ported). Guard / parry go through
/// the damage handler (`Controller::on_enemy_hit`).
/// Original: 0x00BC4200, 0x00BC44D0 (the deflect decision)
pub fn deflects(c: &Controller) -> bool {
    c.free_run_deflect_open() || c.cut_deflect_open()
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
    mut player: Query<(&mut Controller, Option<&crate::anim::Animator>, &Transform), With<Player>>,
    mut fx: Option<ResMut<crate::fx::Effects>>,
    packs: Option<Res<super::EnemyPacks>>,
    mut queue: ResMut<SoundQueue>,
    audio: Option<Res<crate::audio::GameAudio>>,
    mut stats: ResMut<GunStats>,
) {
    let empty = crate::collision::CollisionWorld::default();
    let world = world.as_deref().unwrap_or(&empty);
    let k = time.world;
    let now = clock.seconds();
    let (mut ctl, bone0) = match player.single_mut() {
        Ok((c, anim, tf)) => {
            let b0 = anim.and_then(|a| a.bone_world(0)).map(|b| tf.to_matrix() * b);
            (Some(c), b0)
        }
        Err(_) => (None, None),
    };
    if let Some(fx) = fx.as_mut() {
        fx.tracers.clear();
    }
    // The rocket's homing point: Raiden's bone 0 (taken 0.8 m up).
    let homing = ctl.as_deref().map(|c| c.body.pos + Vec3::Y * 0.8);
    for (e, mut p) in &mut shots {
        let a = p.pos;
        let fa = p.fwd;
        let b = p.step(k, homing);
        p.pos = a;
        if let Some(a) = audio.as_ref() {
            a.lock().set_position(p.object, b);
        }
        // Raiden's volumes.
        let mut hit_player = None;
        // The slash deflect window (`0x00BC44D0`): set 3, the "MISSILE_"
        // capsule on bone 0 (`attack_collision::MISSILE_DEFENSE`, 1.9 m, r
        // 0.9), gathers the round while open; without a posed bone 0 the
        // character capsule stands in (`attack_collision::body_hurtbox`).
        let mut window_hit = false;
        if let (Some(c), Some(b0), ShotKind::Rifle) = (ctl.as_deref(), bone0, p.kind) {
            if c.cut_deflect_open() {
                let (q0, q1, r) = crate::player::attack_collision::MISSILE_DEFENSE.capsule(b0);
                let rad = r + 0.05;
                if crate::combat::segment_distance2(a, b, q0, q1) <= rad * rad {
                    window_hit = true;
                    hit_player = Some(closest_on_segment(a, b, (q0 + q1) * 0.5));
                }
            }
        }
        if let (Some(c), false) = (ctl.as_deref(), window_hit) {
            // His hurtbox: the body `DefenseCol` (set 0) on bone 0.
            let (q0, q1, r) = crate::player::attack_collision::body_hurtbox(bone0, c.body.pos);
            let touched = match p.kind {
                ShotKind::Rifle => crate::combat::segment_distance2(a, b, q0, q1) <= (r + 0.05) * (r + 0.05),
                // The hit capsule now and its sweep (`0x00D78380`): from the
                // second end's last place (`+0x560`) to the first end now.
                ShotKind::Rocket | ShotKind::Pod => {
                    let (size, cr) = if p.kind == ShotKind::Rocket { ROCKET_HIT } else { POD_HIT };
                    let (n0, n1) = hit_capsule_ends(b, p.fwd, size);
                    let l1 = hit_capsule_ends(a, fa, size).1;
                    let rad = (r + cr) * (r + cr);
                    crate::combat::segment_distance2(n0, n1, q0, q1) <= rad || crate::combat::segment_distance2(l1, n0, q0, q1) <= rad
                }
            };
            if touched {
                let to = (q0 + q1) * 0.5;
                hit_player = Some(closest_on_segment(a, b, to));
            }
        }
        let wall_hit = {
            let d = b - a;
            world.raycast(a, d.normalize_or_zero(), d.length())
        };
        let wall = wall_hit.as_ref().map(|h| h.point);
        let wall_attr = wall_hit
            .as_ref()
            .and_then(|h| world.tris.get(h.tri as usize))
            .and_then(|t| world.bodies.get(t.body as usize))
            .and_then(|b| b.material)
            .unwrap_or(0) as u32;
        let dir = p.vel.normalize_or(p.fwd);
        let end = match (hit_player, wall) {
            (Some(h), Some(w)) if w.distance(a) < h.distance(a) => Some((w, false)),
            (Some(h), _) => Some((h, true)),
            (None, Some(w)) => Some((w, false)),
            (None, None) => None,
        };
        match end {
            Some((at, true)) => {
                let c = ctl.as_deref_mut().expect("player hit without a player");
                // The Blade Mode slash's window (`0x00BC44D0`): the round
                // is answered with `0x2000` (deflected).
                if (c.free_run_deflect_open() || window_hit || (bone0.is_none() && c.cut_deflect_open())) && p.kind == ShotKind::Rifle {
                    // Deflected by the blade: sparks and the guard sound.
                    stats.deflected += 1;
                    debug!("round deflected at tick {} ({} so far)", clock.tick, stats.deflected);
                    c.ninja_deflect();
                    deflect_fx(fx.as_deref_mut(), at, dir);
                    post(&mut queue, audio.as_deref(), "core_se_grd_bullet", at, p.object, now);
                } else if p.kind != ShotKind::Rifle {
                    explode(&mut commands, fx.as_deref_mut(), &mut queue, audio.as_deref(), at, p.object, now, &mut stats);
                    // The rocket explodes where it is (`0x00AD76D0` → state 3).
                    if p.kind == ShotKind::Rocket {
                        super::impact_wave::spawn_rocket_wave(&mut commands, b, p.damage);
                    }
                    let (res, sounds) = c.on_enemy_hit(p.from, p.damage, crate::player::damage::PROJECTILE_HEAVY);
                    for (_, s) in sounds {
                        queue.post(s, crate::player::PLAYER_OBJECT, now);
                    }
                    if res == HitResult::Damaged {
                        stats.hits += 1;
                    }
                } else {
                    let (res, sounds) = c.on_enemy_hit(p.from, p.damage, crate::player::damage::PROJECTILE_LIGHT);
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
                if p.kind != ShotKind::Rifle {
                    explode(&mut commands, fx.as_deref_mut(), &mut queue, audio.as_deref(), at, p.object, now, &mut stats);
                    // The blast (`impact_wave`) at the sweep's hit point
                    // (`0x00AD1E00`); the pods have none.
                    if p.kind == ShotKind::Rocket {
                        super::impact_wave::spawn_rocket_wave(&mut commands, at, p.damage);
                    }
                } else {
                    wall_fx(fx.as_deref_mut(), at, dir, wall_attr);
                    post(&mut queue, audio.as_deref(), "core_se_bullet_hit_conc", at, p.object, now);
                }
                commands.entity(e).despawn();
            }
            None => {
                p.pos = b;
                if p.life < 0.0 {
                    // The end of its range: the pool round vanishes, the
                    // rocket explodes (`0x00AD7100` state 3).
                    if p.kind != ShotKind::Rifle {
                        explode(&mut commands, fx.as_deref_mut(), &mut queue, audio.as_deref(), b, p.object, now, &mut stats);
                        if p.kind == ShotKind::Rocket {
                            super::impact_wave::spawn_rocket_wave(&mut commands, b, p.damage);
                        }
                    }
                    commands.entity(e).despawn();
                    continue;
                }
                if let Some(fx) = fx.as_mut() {
                    let (len, width, color): (f32, f32, Vec4) = match p.kind {
                        ShotKind::Rifle => (2.5, 0.035, Vec4::new(1.6, 1.3, 0.8, 1.0)),
                        ShotKind::Rocket => (1.2, 0.18, Vec4::new(1.8, 1.0, 0.5, 1.0)),
                        ShotKind::Pod => (0.8, 0.12, Vec4::new(1.8, 1.0, 0.5, 1.0)),
                    };
                    let tail = b - p.vel.normalize_or_zero() * len.min(p.age * p.vel.length());
                    fx.tracers.push(crate::fx::Tracer { a: tail, b, width, color });
                    // (`wp1003` EST 1 is the launcher's red laser sight, not
                    // an exhaust: the effects-accuracy pass stopped spawning
                    // it behind the rocket.)
                    let _ = &packs;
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

/// The rifle round's `EffectAttr.bxm` call: `EffectBullet.bxm` BulletId 25
/// (`wp0040`) `AttrCallId` 1286 (read by `0x00C76690`).
pub const RIFLE_ATTR_CALL: u32 = 1286;
/// The hit attribute the hit handler `0x00AA07C0` passes for a guarded /
/// deflected hit (flag 2, 4, 0x200, 0x40000 or 0x80000; flag 8 → 231).
pub const ATTR_DEFLECT: u32 = 230;

/// Starts `EffectAttr.bxm`'s effect of a call (`(pack, EST)`) at `m`.
fn attr_fx(fx: &mut crate::fx::Effects, e: Option<(String, u32)>, m: Mat4) {
    let Some((data, id)) = e else { return };
    let pack = if data == "core" { Some(mgrr_fx::CORE_PACK) } else { fx.lib.packs.iter().position(|p| p.name.contains(data.as_str())) };
    if let Some(pack) = pack {
        fx.spawn(pack, id, m);
    }
}

/// The hit's matrix: the hit position with the round's direction as +Z
/// (*inferred*: the hit record's `+0x40` frame is not traced).
fn hit_matrix(at: Vec3, dir: Vec3) -> Mat4 {
    let rot = if dir.length_squared() > 1e-8 { Quat::from_rotation_arc(Vec3::Z, dir.normalize()) } else { Quat::IDENTITY };
    Mat4::from_rotation_translation(rot, at)
}

/// A round deflected by Raiden's blade: the ninja run's deflect
/// (`0x00BC4200`) calls Raiden's vtable `+0x198` (`0x00A8CDE0`) with
/// flag 2 → `+0x19C` (`0x00B94DA0`) → the hit effect `0x00AA07C0`: the
/// attack's `EffectAttr` call (hit record `+0x84`, the bullet's
/// `AttrCallId`) with attribute 230 and Raiden's hit category
/// (`+0x4BC`), placed at the hit position (`+0x100`) in the record's frame
/// at scale 1 (`0x009E5D90`). For the rifle round: call 1286, attribute
/// 230 → `_All` core 66.
pub fn deflect_fx(fx: Option<&mut crate::fx::Effects>, at: Vec3, dir: Vec3) {
    let Some(fx) = fx else { return };
    let e = fx.attrs.as_ref().and_then(|t| t.hit(RIFLE_ATTR_CALL, ATTR_DEFLECT, "EffectAttrHit_Pl").map(|(d, i)| (d.to_string(), i)));
    attr_fx(fx, e, hit_matrix(at, dir));
}

/// A round on the stage: the round's call 1286 on the surface's attribute
/// (concrete 0 → core 32). *Inferred*: the pool round's stage-hit path
/// was not traced; the call and table are the exe's.
pub fn wall_fx(fx: Option<&mut crate::fx::Effects>, at: Vec3, dir: Vec3, attr: u32) {
    let Some(fx) = fx else { return };
    let e = fx.attrs.as_ref().and_then(|t| t.hit(RIFLE_ATTR_CALL, attr, "EffectAttrHit_All").map(|(d, i)| (d.to_string(), i)));
    attr_fx(fx, e, hit_matrix(at, -dir));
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

/// Spawns a projectile from a muzzle toward a target point; `rand` are two
/// uniform draws in −1..1 for the spread (the exe's `0x00DDE300` pair),
/// `on_screen` the shooter's `+0x18E8` (narrow spread).
#[allow(clippy::too_many_arguments)]
pub fn fire(
    commands: &mut Commands,
    kind: ShotKind,
    muzzle: Vec3,
    target: Vec3,
    damage: i32,
    rand: (f32, f32),
    on_screen: bool,
    seq: u32,
    queue: &mut SoundQueue,
    audio: Option<&crate::audio::GameAudio>,
    now: f32,
    stats: &mut GunStats,
    owner: Option<Entity>,
) {
    let (speed, range, half) = match kind {
        ShotKind::Rifle => (RIFLE_SPEED, RIFLE_RANGE, RIFLE_SPREAD),
        ShotKind::Rocket | ShotKind::Pod => (ROCKET_SPEED, ROCKET_RANGE, ROCKET_SPREAD),
    };
    // The rocket's off-screen spread is ±1.5° / ±3.5° by axis.
    let (ha, hb) = match (kind, on_screen) {
        (_, true) => (half[0], half[0]),
        (ShotKind::Rifle, false) => (half[1], half[1]),
        (_, false) => (RIFLE_SPREAD[0], RIFLE_SPREAD[1]),
    };
    let dir = spread((target - muzzle).normalize_or(Vec3::Z), rand.0 * ha, rand.1 * hb);
    let object = PROJECTILE_OBJECT_BASE + (seq % 16) as mgrr_audio::GameObject;
    let (fire_se, pass_se) = match kind {
        ShotKind::Rifle => ("wp0040_se_gun_fire", "core_se_bullet_pass"),
        ShotKind::Rocket | ShotKind::Pod => ("wp1000_se_rpg7_fire", "wp1000_se_rpg7_pass"),
    };
    post(queue, audio, fire_se, muzzle, object, now);
    queue.post(pass_se.to_string(), object, now + 0.05);
    stats.fired += 1;
    commands.spawn((
        Projectile { kind, pos: muzzle, vel: dir * speed, fwd: dir, speed, age: 0.0, life: range / speed, damage, from: muzzle, object, owner },
        crate::stage::StageEntity,
        DespawnOnExit(AppState::InGame),
        Name::new("projectile"),
    ));
}

/// Spawns one of RAY's pod bullets: flying along `dir` (the pod bone's
/// forward, description flag bit 1) at `speed` m a frame, range 200,
/// `damage` from RAY's param `0x18`.
/// Its sounds / effects (`SeBullet` / `EffectBullet` BulletId 0x41) are
/// not wired.
pub fn spawn_pod(commands: &mut Commands, from: Vec3, dir: Vec3, speed: f32, damage: i32, seq: u32, owner: Option<Entity>) {
    let dir = dir.normalize_or(Vec3::Z);
    let object = PROJECTILE_OBJECT_BASE + (seq % 16) as mgrr_audio::GameObject;
    commands.spawn((
        Projectile { kind: ShotKind::Pod, pos: from, vel: dir * speed, fwd: dir, speed, age: 0.0, life: POD_RANGE / speed, damage, from, object, owner },
        crate::stage::StageEntity,
        DespawnOnExit(AppState::InGame),
        Name::new("ray pod bullet"),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(kind: ShotKind, dir: Vec3, speed: f32, range: f32) -> Projectile {
        Projectile { kind, pos: Vec3::ZERO, vel: dir * speed, fwd: dir, speed, age: 0.0, life: range / speed, damage: 1, from: Vec3::ZERO, object: 0, owner: None }
    }

    #[test]
    fn rifle_round_drag_and_range() {
        let mut p = shot(ShotKind::Rifle, Vec3::Z, RIFLE_SPEED, RIFLE_RANGE);
        assert_eq!(p.life, 125.0);
        p.step(1.0, None);
        assert!((p.pos.z - 0.8).abs() < 1e-6);
        p.step(1.0, None);
        assert!((p.pos.z - (0.8 + 0.8 * 0.998)).abs() < 1e-5, "{}", p.pos.z);
    }

    #[test]
    fn rocket_speeds_up_to_its_cruise_and_homes() {
        let mut p = shot(ShotKind::Rocket, Vec3::Z, ROCKET_SPEED, ROCKET_RANGE);
        assert!((p.life - 250.0).abs() < 1e-3);
        p.step(1.0, None);
        assert!((p.speed - (1.2 * 0.96 + 0.005)).abs() < 1e-6);
        for _ in 0..400 {
            p.step(1.0, None);
        }
        // speed × 0.96 + 0.02 settles at 0.5 m a frame.
        assert!((p.speed - 0.5).abs() < 1e-3, "{}", p.speed);
        // Homing: at most 3° a frame toward a target 90° off.
        let mut h = shot(ShotKind::Rocket, Vec3::Z, ROCKET_SPEED, ROCKET_RANGE);
        h.age = 2.0;
        h.step(1.0, Some(Vec3::new(10.0, 0.0, 10.0)));
        let turned = h.fwd.angle_between(Vec3::Z);
        assert!((turned - ROCKET_HOMING_MAX).abs() < 1e-4, "{turned}");
    }

    #[test]
    fn spread_stays_within_its_angles() {
        let d = spread(Vec3::Z, RIFLE_SPREAD[0], RIFLE_SPREAD[0]);
        assert!(d.angle_between(Vec3::Z) <= RIFLE_SPREAD[0] * 1.5);
        assert!(d.angle_between(Vec3::Z) > 0.0);
    }
}
