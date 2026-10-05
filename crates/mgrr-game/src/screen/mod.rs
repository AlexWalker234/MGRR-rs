//! Screen feedback: what the game does to the whole picture in reaction to
//! play (`docs/screen.md`).
//!
//! * **Blade Mode / slow screen** *(exe)*: entering Blade Mode starts the
//!   core effect 000 or 002 (`ZangekiStatePl0010_enter` → `0x00BD9220`), a
//!   slow outside Blade Mode starts core 000 (timed) or 001
//!   (`Pl0000_updateSlow` `0x00BC27A0`). They are screen-space records
//!   (bone -3): the blue starburst, the dark vignette, the hexagon frame at
//!   the edges and, in 001 / 002, an `esp09` zoom blur. They live until
//!   Blade Mode / the slow ends.
//! * **Camera shake** *(exe)*: every live `esp20` effect object requests a
//!   shake each frame (`0x00F17840` → `0x00DB1FC0`): explosions, stomps,
//!   heavy hits, landings carry them in their EST. `CameraShake` is the
//!   game's `cCameraShakeOld` (`0x00DA3B30` / `0x00DA3CA0`).
//! * **Screen blur** *(exe shader)*: `esp09` objects → `blur.rs`.
//!
//! The HUD-side effects (the low-life redout, gauge boot-ups) live in
//! `crate::ui`.

pub mod blur;

use crate::fx::Effects;
use crate::game::{AppState, GameSet};
use crate::player::PlayerStatus;
use bevy::prelude::*;
use mgrr_fx::sim::ShakeRequest;

/// Owner keys of the screen effects (`Effects::spawn_owned`).
const OWNER_BLADE: u64 = 0x5C2E_E000_0000_0001;
const OWNER_SLOW: u64 = 0x5C2E_E000_0000_0002;

/// Core effects of the screen (`core/coreeff.dat`).
pub mod est {
    /// Blade Mode with its slow, a timed slow (`0x00BD9220` / `0x00BC27A0`
    /// kind 0).
    pub const SLOW: u32 = 0;
    /// An untimed slow outside Blade Mode (kind 1): + the zoom blur.
    pub const SLOW_UNTIMED: u32 = 1;
    /// Blade Mode without a slow (kind 2): + the zoom blur.
    pub const BLADE_NO_SLOW: u32 = 2;
}

pub struct ScreenPlugin;

impl Plugin for ScreenPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraShake>()
            .init_resource::<ScreenFx>()
            .add_plugins(blur::BlurPlugin)
            .add_systems(FixedUpdate, screen_effects.in_set(GameSet::Objects).run_if(in_state(AppState::InGame)))
            .add_systems(FixedUpdate, camera_shake.in_set(GameSet::Camera).after(crate::camera::scripted_camera).run_if(in_state(AppState::InGame)))
            .add_systems(PostUpdate, build_blurs.run_if(in_state(AppState::InGame)))
            .add_systems(OnExit(AppState::InGame), |mut s: ResMut<CameraShake>, mut f: ResMut<ScreenFx>, mut b: ResMut<blur::BlurFrame>| {
                *s = CameraShake::default();
                *f = ScreenFx::default();
                b.blurs.clear();
            });
    }
}

/// Which screen effects are playing.
#[derive(Resource, Debug, Default, Clone)]
pub struct ScreenFx {
    /// The Blade Mode screen (core effect id) while in Blade Mode.
    pub blade: Option<u32>,
    /// The slow screen outside Blade Mode.
    pub slow: Option<u32>,
    was_slowed: bool,
}

/// Fixed step: start / end the Blade Mode and slow screens with the
/// player's state.
fn screen_effects(status: Res<PlayerStatus>, fx: Option<ResMut<Effects>>, mut s: ResMut<ScreenFx>) {
    let Some(mut fx) = fx else { return };
    // Debug aid: `MGRR_NO_SCREEN_FX=1` leaves the Blade Mode / slow screens out.
    if std::env::var_os("MGRR_NO_SCREEN_FX").is_some() {
        return;
    }
    let in_blade = status.active && status.blade.is_some();
    match (in_blade, s.blade) {
        (true, None) => {
            // `0x00BD9220`: kind 0 with the slow (energy rules), else 2
            // (*inferred*: `+0x528 && (+0x530 || +0x52C)` read as "the
            // Blade Mode slow runs").
            let id = if status.slowed { est::SLOW } else { est::BLADE_NO_SLOW };
            fx.release_owner(OWNER_SLOW);
            s.slow = None;
            if fx.spawn_owned(0, id, Mat4::IDENTITY, Some(OWNER_BLADE)) {
                debug!("Blade Mode screen: core {id:03}");
            }
            s.blade = Some(id);
        }
        (false, Some(_)) => {
            fx.release_owner(OWNER_BLADE);
            s.blade = None;
        }
        _ => {}
    }
    // A slow beginning outside Blade Mode (`Pl0000_updateSlow`: the slows
    // of the parry and the Zandatsu are timed → kind 0).
    let slowed = status.active && status.slowed;
    if slowed && !s.was_slowed && !in_blade && s.slow.is_none() {
        if fx.spawn_owned(0, est::SLOW, Mat4::IDENTITY, Some(OWNER_SLOW)) {
            debug!("slow screen: core {:03}", est::SLOW);
        }
        s.slow = Some(est::SLOW);
    } else if !slowed && s.slow.is_some() {
        fx.release_owner(OWNER_SLOW);
        s.slow = None;
    }
    s.was_slowed = slowed;
}

/// The game's camera shake (`cCameraShakeOld`, the object at `0x01DC5F60`):
/// one request per frame from the live `esp20` objects, a triangle wave of
/// half period `period` frames whose direction flips at random each cycle,
/// `0.1 · amplitude` metres sideways (camera right) and up.
#[derive(Resource, Debug, Clone)]
pub struct CameraShake {
    active: bool,
    priority: i8,
    /// Frames into the cycle (`+0x0C`).
    t: f32,
    /// Half period (`+0x18`).
    half: f32,
    sign: Vec2,
    amp: Vec2,
    /// `+0x1C` frames left / `+0x20` amplitude factor per cycle.
    duration: f32,
    decay: f32,
    rng: u32,
    /// Offset applied to the camera this tick (world).
    pub offset: Vec3,
    /// The camera position after the offset (to tell a re-placed camera).
    written: Option<Vec3>,
    /// The rotation before an axis shake turned the camera.
    base_rotation: Option<Quat>,
    /// Requests accepted / axis requests so far.
    pub requests: u32,
    pub axis_requests: u32,
    /// This frame's axis shake: eye and target offsets (camera-yaw space).
    axis: Option<(Vec3, Vec3)>,
}

impl Default for CameraShake {
    fn default() -> Self {
        CameraShake { active: false, priority: 0, t: 0.0, half: 0.0, sign: Vec2::ONE, amp: Vec2::ZERO, duration: 0.0, decay: 1.0, rng: 0x1234_5678, offset: Vec3::ZERO, written: None, base_rotation: None, requests: 0, axis_requests: 0, axis: None }
    }
}

/// Amplitudes below this stop the shake (`DAT_0163D194`).
const MIN_AMPLITUDE: f32 = 0.05;
/// Metres per unit of amplitude (`DAT_0163B728`).
const AMPLITUDE_SCALE: f32 = 0.1;
/// Distance of the look-at point an axis shake moves (*inferred*: the
/// follow camera's typical eye–target distance).
const AXIS_TARGET: f32 = 4.0;

impl CameraShake {
    /// The game's LCG (`0x01DD0814`): a random sign.
    fn random_sign(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(0x0019_660D).wrapping_add(0x3C6E_F35F);
        let r = (self.rng >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0;
        if r <= 0.0 {
            -1.0
        } else {
            1.0
        }
    }

    /// `0x00DB1FC0`: a request (amplitude, half period, duration 1, decay 1).
    pub fn request(&mut self, r: &ShakeRequest) -> bool {
        if (self.active || self.axis.is_some()) && r.priority < self.priority {
            return false;
        }
        if let Some(a) = r.axis {
            // `0x00DA39C0`: the offsets hold for this frame (flag 0x10).
            self.axis = Some(a);
            self.active = false;
            self.priority = r.priority;
            self.axis_requests += 1;
            return true;
        }
        self.axis = None;
        let half = if r.period == 0.0 { 1.0 } else { r.period };
        self.amp = Vec2::splat(r.amplitude);
        self.half = half;
        self.t = 2.0 * half;
        self.duration = 1.0;
        self.decay = 1.0;
        self.sign = Vec2::new(self.random_sign(), self.random_sign());
        self.priority = r.priority;
        self.active = true;
        self.requests += 1;
        true
    }

    /// `0x00DA3B30` then `0x00DA3CA0`: one frame; the camera offset in the
    /// camera's (right, up) frame.
    pub fn step(&mut self) -> Vec2 {
        if !(self.active && self.half > 0.0 && self.duration >= 0.0 && self.amp.x >= MIN_AMPLITUDE && self.amp.y >= MIN_AMPLITUDE) {
            self.active = false;
            self.priority = 0;
            return Vec2::ZERO;
        }
        // DEVIATION (*inferred*): the duration counts down one frame per
        // step and ends the shake below 0 (the decompiled stop rule keeps a
        // zero duration alive).
        self.duration -= 1.0;
        if self.t >= 2.0 * self.half {
            self.sign = Vec2::new(self.random_sign(), self.random_sign());
            self.t = 0.0;
            if self.decay != 0.0 {
                self.amp *= self.decay;
            }
        }
        self.t += 1.0;
        let f = if self.t > self.half { 2.0 * self.half - self.t } else { self.t };
        let f = f.max(0.0) / self.half;
        self.amp * AMPLITUDE_SCALE * self.sign * f
    }
}

/// Fixed step, after the camera is placed: feed this tick's `esp20`
/// requests to the shake and offset the camera (eye and target together).
fn camera_shake(fx: Option<Res<Effects>>, mut shake: ResMut<CameraShake>, mut cams: Query<&mut Transform, With<crate::camera::GameCamera>>) {
    if let Some(fx) = fx {
        if !fx.shakes.is_empty() && std::env::var_os("MGRR_FX_LOG").is_some() {
            debug!("esp20 requests {:?}", fx.shakes);
        }
        for r in &fx.shakes {
            shake.request(r);
        }
    }
    let Ok(mut t) = cams.single_mut() else { return };
    // A camera nobody re-placed this tick still carries last tick's offset.
    if shake.written == Some(t.translation) {
        t.translation -= shake.offset;
        if let Some(r) = shake.base_rotation {
            t.rotation = r;
        }
    }
    shake.base_rotation = None;
    let o = shake.step();
    // The exe rotates the offsets by the camera's yaw: right stays level.
    let fwd = t.forward().as_vec3();
    let right = Vec3::new(-fwd.z, 0.0, fwd.x).normalize_or_zero();
    let ahead = Vec3::Y.cross(right);
    let mut offset = right * o.x + Vec3::Y * o.y;
    if let Some((eye, target)) = shake.axis.take() {
        // `0x00DA3F20`: eye and target move by their offsets; the target
        // is taken `AXIS_TARGET` m ahead (*inferred*).
        let e = right * eye.x + Vec3::Y * eye.y + ahead * eye.z;
        let g = right * target.x + Vec3::Y * target.y + ahead * target.z;
        let look = t.translation + fwd * AXIS_TARGET + g;
        shake.base_rotation = Some(t.rotation);
        offset += e;
        let eye_pos = t.translation + offset;
        if (look - eye_pos).length_squared() > 1e-6 {
            t.look_at(look, Vec3::Y);
        }
    }
    if (offset != Vec3::ZERO || shake.base_rotation.is_some()) && std::env::var_os("MGRR_FX_LOG").is_some() {
        info!("camera shake {:.3} m (requests {}, axis {})", offset.length(), shake.requests, shake.axis_requests);
    }
    t.translation += offset;
    shake.offset = offset;
    shake.written = Some(t.translation);
}

/// The `esp09` blurs of the last step for the render pass.
fn build_blurs(fx: Option<Res<Effects>>, mut frame: ResMut<blur::BlurFrame>) {
    frame.blurs.clear();
    if let Some(fx) = fx {
        frame.blurs.extend(fx.blurs.iter().take(blur::MAX_BLURS).map(blur::constants));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A request every frame jitters the camera by `0.1 · A / P` with a
    /// random sign; without requests the shake stops.
    #[test]
    fn shake_from_requests() {
        let mut s = CameraShake::default();
        let r = ShakeRequest { amplitude: 6.0, period: 3.0, priority: 0, axis: None };
        assert!(s.request(&r));
        let o = s.step();
        assert!((o.x.abs() - 0.2).abs() < 1e-5 && (o.y.abs() - 0.2).abs() < 1e-5, "{o}");
        // Low priority loses against a running shake.
        assert!(!s.request(&ShakeRequest { priority: -1, ..r }));
        s.step();
        s.step();
        assert_eq!(s.step(), Vec2::ZERO);
    }
}
