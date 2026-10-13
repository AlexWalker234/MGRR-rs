//! Skeletal animation: `mgrr-anim` (MOT sampling, cross-fades, `T·R·S`
//! bones, euler X→Y→Z) driving Bevy skinned meshes.
//!
//! The fixed step advances each `Animator` to the tick's time and poses its
//! skeleton (model-space bone matrices, exactly the matrices the viewer
//! uploads). After Bevy's transform propagation the joint entities get
//! `GlobalTransform = character · bone`, so Bevy's skinning computes
//! `character · bone · inverse_bind` per joint — the viewer's palette times
//! its object transform. The extra joint after the bones (vertices without
//! weights, see `render::model`) is the character transform itself.
//!
//! A `MotionScript` is the viewer's `--anim` schedule: motions that each loop
//! for a time, cross-faded into the next; the last one loops forever. Its
//! `SeTrack` (sound) and `AttackTrack` (hit / trail windows) events come from
//! `<motion>_0_seq.bxm` and fire when the script time passes them. It is used
//! with `--anim` (single-motion captures); in play mode the animator is
//! `Animator::controlled` and the player controller (`player::controller`)
//! sets its pose every tick.

use crate::game::{AppState, GameSet};
// anyhow's `Context` under the name of Bevy's prelude `ContextExt`, which it
// shadows (both add `.context()`).
use anyhow::{bail, Context as ContextExt, Result};
use bevy::prelude::*;
use bevy::transform::TransformSystems;
use mgrr_anim::{AnimPlayer, Motion, Pose, Skeleton, FRAMES_PER_SECOND};
use mgrr_formats::bxm::Bxm;
use mgrr_formats::dat::Dat;
use mgrr_formats::mot::Mot;
use mgrr_formats::wmb::Wmb;

/// One motion of a script.
#[derive(Debug, Clone)]
pub struct ScriptMotion {
    pub name: String,
    /// Seconds it plays before the next one starts (ignored for the last).
    pub seconds: f32,
    /// `SeTrack`: (StartTime seconds, event name), sorted.
    pub sounds: Vec<(f32, String)>,
    /// `AttackTrack` windows on the sword (`PartsNo` 1792 = bone 0x700).
    pub attacks: Vec<(f32, f32)>,
}

/// The `--anim` schedule.
#[derive(Debug, Clone)]
pub struct MotionScript {
    pub motions: Vec<ScriptMotion>,
    /// Cross-fade length in seconds.
    pub fade: f32,
}

impl MotionScript {
    /// Start time of motion `i`.
    pub fn start(&self, i: usize) -> f32 {
        self.motions.iter().take(i).map(|m| m.seconds).sum()
    }

    /// Index of the motion playing at time `t`.
    pub fn segment(&self, t: f32) -> usize {
        self.segment_local(t).0
    }

    /// (motion index, seconds into it) at time `t` — the viewer's
    /// `Animator::segment`, with the same f32 arithmetic.
    pub fn segment_local(&self, t: f32) -> (usize, f32) {
        let mut start = 0.0;
        for (i, m) in self.motions.iter().enumerate() {
            if t < start + m.seconds || i + 1 == self.motions.len() {
                return (i, t - start);
            }
            start += m.seconds;
        }
        (0, t)
    }

    /// Sound events with an absolute time in `[t0, t1)`: each motion's
    /// `SeTrack` repeats every loop while it plays (the last motion: for its
    /// first 60 s, like the viewer). `t0` may be −∞.
    pub fn sounds_in(&self, loop_seconds: &[f32], t0: f32, t1: f32) -> Vec<(f32, String)> {
        let mut out = Vec::new();
        let n = self.motions.len();
        for (i, m) in self.motions.iter().enumerate() {
            let start = self.start(i);
            let span = if i + 1 == n { 60.0 } else { m.seconds };
            if start >= t1 || start + span < t0 {
                continue;
            }
            let period = loop_seconds.get(i).copied().unwrap_or(0.0);
            if period <= 0.05 {
                continue;
            }
            let k0 = if t0.is_finite() { (((t0 - start) / period).floor() as i64 - 1).max(0) } else { 0 };
            let mut k = k0;
            while (k as f32) * period < span {
                let base = start + k as f32 * period;
                if base > t1 {
                    break;
                }
                for (et, name) in &m.sounds {
                    let local = k as f32 * period + et;
                    let at = start + local;
                    if local < span && at >= t0 && at < t1 {
                        out.push((at, name.clone()));
                    }
                }
                k += 1;
            }
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }

    /// Absolute attack windows (first loop of each motion, as the viewer).
    pub fn attack_windows(&self) -> Vec<(f32, f32)> {
        let mut out = Vec::new();
        for (i, m) in self.motions.iter().enumerate() {
            let s = self.start(i);
            out.extend(m.attacks.iter().map(|&(b, e)| (s + b, s + e)));
        }
        out
    }
}

/// `SeTrack` sounds (time, event) and `AttackTrack` sword windows (start, end).
pub type MotionEvents = (Vec<(f32, String)>, Vec<(f32, f32)>);

/// `<motion>_0_seq.bxm` of a motion: `SeTrack` sounds and `AttackTrack`
/// windows on the sword.
pub fn motion_events(dat: &Dat, motion: &str) -> MotionEvents {
    let Some(bytes) = dat.get(&format!("{motion}_0_seq.bxm")) else { return Default::default() };
    let Ok(bxm) = Bxm::parse(bytes) else { return Default::default() };
    let mut sounds: Vec<(f32, String)> = bxm
        .root
        .find("SeTrack")
        .map(|t| {
            t.children_named("Seq")
                .filter_map(|s| Some((s.attr("StartTime")?.parse().ok()?, s.attr("EventName")?.to_string())))
                .collect()
        })
        .unwrap_or_default();
    sounds.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut attacks: Vec<(f32, f32)> = bxm
        .root
        .find("AttackTrack")
        .map(|t| {
            t.children_named("Seq")
                .filter(|s| s.attr("PartsNo") == Some("1792"))
                .filter_map(|s| Some((s.attr("StartTime")?.parse().ok()?, s.attr("EndTime")?.parse().ok()?)))
                .collect()
        })
        .unwrap_or_default();
    attacks.sort_by(|a, b| a.0.total_cmp(&b.0));
    attacks.dedup();
    (sounds, attacks)
}

/// A motion script being played (`--anim`).
pub struct Scripted {
    pub player: AnimPlayer,
    pub script: MotionScript,
    /// Loop length of each motion in seconds (`frame_count - 1` frames).
    pub loop_seconds: Vec<f32>,
    /// Script time the pose was sampled at.
    pub time: f32,
    /// Motion sounds are posted up to here (end of the last tick).
    pub sounds_until: f32,
}

/// A character's skeleton and pose; driven by a motion script (`--anim`) or
/// by a controller that writes `pose` / `world` itself.
#[derive(Component)]
pub struct Animator {
    pub skeleton: Skeleton,
    pub scripted: Option<Scripted>,
    pub pose: Pose,
    /// Model-space bone matrices of `pose`.
    pub world: Vec<Mat4>,
    /// Joint entities: one per bone, then the object joint.
    pub joints: Vec<Entity>,
}

impl Animator {
    /// A pose holder for a controller-driven character (bind pose).
    pub fn controlled(skeleton: Skeleton) -> Animator {
        let pose = skeleton.bind_pose();
        let mut world = Vec::new();
        skeleton.world_matrices(&pose, &mut world);
        Animator { skeleton, scripted: None, pose, world, joints: Vec::new() }
    }

    /// Sets the pose and recomputes the bone matrices.
    pub fn set_pose(&mut self) {
        self.skeleton.world_matrices(&self.pose, &mut self.world);
    }

    /// Binds the script's motions (from `dat`) to `wmb`'s skeleton.
    pub fn load(dat_bytes: &[u8], wmb: &Wmb, script: &[(String, f32)], fade: f32) -> Result<Animator> {
        let dat = Dat::parse(dat_bytes)?;
        let skeleton = Skeleton::from_wmb(wmb);
        let mut motions = Vec::new();
        let mut defs = Vec::new();
        let mut loops = Vec::new();
        for (name, seconds) in script {
            let file = format!("{name}.mot");
            let Some(data) = dat.get(&file) else { bail!("{file} not found (Raiden's motions are in pl/pl0010.dat)") };
            let mot = Mot::parse(data).with_context(|| format!("parsing {file}"))?;
            let m = Motion::bind(&mot, &skeleton);
            info!("motion {}: {} frames ({:.2} s), {} records unresolved", m.name, m.frame_count, m.frame_count as f32 / FRAMES_PER_SECOND, m.unresolved);
            loops.push(m.loop_frames() / FRAMES_PER_SECOND);
            motions.push(m);
            let (sounds, attacks) = motion_events(&dat, name);
            defs.push(ScriptMotion { name: name.clone(), seconds: *seconds, sounds, attacks });
        }
        if motions.is_empty() {
            bail!("empty motion script");
        }
        let pose = skeleton.bind_pose();
        Ok(Animator {
            skeleton,
            scripted: Some(Scripted {
                player: AnimPlayer::new(motions),
                script: MotionScript { motions: defs, fade: fade.max(0.0) },
                loop_seconds: loops,
                time: 0.0,
                sounds_until: f32::NEG_INFINITY,
            }),
            pose,
            world: Vec::new(),
            joints: Vec::new(),
        })
    }

    /// Poses the skeleton at script time `t`, evaluated from scratch exactly
    /// as the viewer's `skin_at` does: the previous motion played for its
    /// whole slot, then the current one cross-faded in and advanced by the
    /// time into its slot. Accumulating per-tick steps instead drifts by a few
    /// ULPs and can land on the other side of a loop wrap (a one-frame pose
    /// flip at 1.47 s of the default script). No-op without a script.
    pub fn advance_to(&mut self, t: f32) {
        let Some(s) = self.scripted.as_mut() else { return };
        let (seg, local) = s.script.segment_local(t);
        if seg > 0 {
            s.player.play(seg - 1, true, 0.0);
            s.player.update(s.script.motions[seg - 1].seconds);
        }
        let fade = if seg > 0 { s.script.fade * FRAMES_PER_SECOND } else { 0.0 };
        s.player.play(seg, true, fade);
        s.player.update(local);
        s.time = t;
        s.player.pose(&self.skeleton, &mut self.pose);
        self.skeleton.world_matrices(&self.pose, &mut self.world);
    }

    /// Model-space matrix of bone `id` (global WMB bone id).
    pub fn bone_world(&self, id: i16) -> Option<Mat4> {
        self.world.get(self.skeleton.index_of(id)?).copied()
    }
}

/// Script clock of a character: seconds of game time since it was placed.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct AnimClock {
    pub seconds: f32,
}

pub struct AnimPlugin;

impl Plugin for AnimPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(FixedUpdate, animate.in_set(GameSet::Motion).run_if(in_state(AppState::InGame)))
            .add_systems(PostUpdate, sync_joints.after(TransformSystems::Propagate).before(bevy::camera::visibility::VisibilitySystems::CalculateBounds));
    }
}

/// Characters whose motions post their `SeTrack` sounds on a game object.
#[derive(Component, Debug, Clone, Copy)]
pub struct MotionSounds {
    pub object: mgrr_audio::GameObject,
}

/// Fixed step: pose every animated character at its clock and post the
/// motion sounds due before the end of this tick. The windows chain exactly
/// (each starts where the previous ended, `t + 1/60` in f32 as the viewer's
/// cue cursor), so an event on a tick boundary is posted once.
pub fn animate(clock: Res<crate::game::GameClock>, mut queue: ResMut<crate::audio::SoundQueue>, mut q: Query<(&mut Animator, &mut AnimClock, Option<&MotionSounds>)>) {
    let t = clock.seconds();
    let tick_end = t + 1.0 / crate::game::GameClock::HZ;
    for (mut a, mut c, sounds) in &mut q {
        if a.scripted.is_none() {
            continue;
        }
        c.seconds = t;
        a.advance_to(t);
        let Some(s) = a.scripted.as_mut() else { continue };
        if let Some(o) = sounds {
            for (at, name) in s.script.sounds_in(&s.loop_seconds, s.sounds_until, tick_end) {
                queue.post(name, o.object, at);
            }
        }
        s.sounds_until = tick_end;
    }
}

/// Joint entities follow the pose: `GlobalTransform = character · bone`.
fn sync_joints(chars: Query<(&Animator, &GlobalTransform)>, mut joints: Query<&mut GlobalTransform, Without<Animator>>) {
    for (a, root) in &chars {
        let root_m = root.to_matrix();
        let n = a.world.len();
        for (i, &e) in a.joints.iter().enumerate() {
            let Ok(mut g) = joints.get_mut(e) else { continue };
            let m = if i < n { root_m * a.world[i] } else { root_m };
            *g = GlobalTransform::from(bevy::math::Affine3A::from_mat4(m));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script() -> MotionScript {
        let m = |s: f32, sounds: Vec<(f32, &str)>| ScriptMotion {
            name: "m".into(),
            seconds: s,
            sounds: sounds.into_iter().map(|(t, n)| (t, n.to_string())).collect(),
            attacks: vec![(0.1, 0.2)],
        };
        MotionScript { motions: vec![m(1.0, vec![(0.25, "a")]), m(2.0, vec![(0.5, "b")])], fade: 0.25 }
    }

    #[test]
    fn segments_and_events() {
        let s = script();
        assert_eq!(s.segment(0.5), 0);
        assert_eq!(s.segment(1.0), 1);
        assert_eq!(s.segment(99.0), 1);
        // Motion 0 loops every 0.4 s for 1 s: events at 0.25, 0.65; motion 1
        // (period 1 s) at 1.5, 2.5, ...
        let ev = s.sounds_in(&[0.4, 1.0], 0.0, 2.0);
        let times: Vec<f32> = ev.iter().map(|e| e.0).collect();
        assert_eq!(times.len(), 3, "{times:?}");
        assert!((times[0] - 0.25).abs() < 1e-5 && (times[1] - 0.65).abs() < 1e-5 && (times[2] - 1.5).abs() < 1e-5);
        assert_eq!(s.attack_windows(), vec![(0.1, 0.2), (1.1, 1.2)]);
    }

    /// Tick windows chained the way `animate` does post every event exactly
    /// once, also events that fall on a tick boundary (4.2 s = tick 252 is
    /// one: `t + 1/60` of tick 251 and `252/60` differ in the last ULP).
    #[test]
    fn tick_windows_post_once() {
        let m = |s: f32, sounds: Vec<(f32, &str)>| ScriptMotion {
            name: "m".into(),
            seconds: s,
            sounds: sounds.into_iter().map(|(t, n)| (t, n.to_string())).collect(),
            attacks: Vec::new(),
        };
        let s = MotionScript { motions: vec![m(4.0, vec![]), m(1.77, vec![(0.2, "swish"), (0.25, "step")])], fade: 0.25 };
        let mut until = f32::NEG_INFINITY;
        let mut posted = Vec::new();
        for tick in 0..400u32 {
            let t = tick as f32 / 60.0;
            let end = t + 1.0 / 60.0;
            posted.extend(s.sounds_in(&[1.0, 1.75], until, end).into_iter().map(|(at, n)| (tick, (at * 100.0).round() as u32, n)));
            until = end;
        }
        // The last motion loops (period 1.75 s): a second round at 5.95 / 6.0 s.
        let swish = posted.iter().filter(|p| p.2 == "swish").map(|p| p.1).collect::<Vec<_>>();
        assert_eq!(swish, vec![420, 595], "{posted:?}");
        assert_eq!(posted.len(), 4, "{posted:?}");
    }
}
