//! `BehaviorDebrisObject`'s own update (`0x005DDE10`, after the base update
//! `0x005DDA00` that [`super::step_pieces`] and [`super::debris::debris_tick`]
//! port): the soldier pieces' floor catch (`0x005DCDE0`, "debrisFall") and the
//! early explosion of class `0x30330`.
//!
//! The floor catch (fields `+0x984` ray done, `+0x988` / `+0x98C` blockers,
//! `+0x990` floor height, `+0x994` floor known): a piece in the world
//! (`+0x880`) with a body (`+0x7B4`) whose centre of mass is not the origin
//! casts one ray 30 m down (`0x0090B130`, filter layer 0x12 = against the
//! stage hit bodies) while no floor is known; the hit height becomes its
//! floor. Once known, whenever the centre of mass is below floor + 0.2 the
//! object is put at (centre x, floor, centre z) (vfunc `+0x6C`) and every
//! body's vertical speed is multiplied by −(its linear damping)
//! (`0x00913530`: the motion's `hkHalf` at `+0x194`; the debris cinfo sets
//! 0, [`super::physics::LINEAR_DAMPING`]), i.e. stopped.
//! The startup (`0x005E04A0`) clears `+0x98C` and, when `0x009F8D30()` holds
//! and the source object has a ground (`+0xBC`), takes the source's ground
//! height (`+0xC0`) as the floor; neither `0x009F8D30` nor the source's
//! ground is modelled, so the port always casts. No writer of `+0x988` was
//! found (instruction search over the exe): taken as 0.

use super::debris::{early_explode_at, DebrisHandle, DebrisManager, SelfExplode, SOLDIER_DEBRIS};
use super::physics::{PiecePhysics, LINEAR_DAMPING};
use super::pieces::Piece;
use bevy::prelude::*;

/// `0x005DCDE0`: the ray's length below the centre of mass.
pub const FALL_RAY: f32 = 30.0;
/// `0x005DCDE0`: the margin above the floor under which the piece is caught.
pub const FALL_MARGIN: f32 = 0.2;

/// A soldier piece's floor state (`+0x984`, `+0x990`, `+0x994`).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct DebrisFall {
    /// The ray was cast (`+0x984`).
    pub cast: bool,
    /// The floor height (`+0x994` set, `+0x990`).
    pub floor: Option<f32>,
}

impl DebrisFall {
    /// Original: 0x005DCDE0 — one frame at centre-of-mass `com` (`None`
    /// without a body). `ray` casts down from a point and returns the hit
    /// height. Returns the floor to put the piece on this frame.
    pub fn step(&mut self, com: Option<Vec3>, ray: impl FnOnce(Vec3) -> Option<f32>) -> Option<f32> {
        let com = com.filter(|c| *c != Vec3::ZERO)?;
        match self.floor {
            None => {
                if !self.cast {
                    self.floor = ray(com);
                    self.cast = true;
                }
                None
            }
            Some(f) => (com.y < f + FALL_MARGIN).then_some(f),
        }
    }
}

/// Whether a piece of object `id` runs the floor catch (`0x005DDE10`).
pub fn is_soldier_debris(id: u32) -> bool {
    SOLDIER_DEBRIS.contains(&id)
}

/// Fixed step after the debris manager: `0x005DDE10`'s part for every
/// piece of an enemy.
#[allow(clippy::type_complexity)]
pub fn debris_object_tick(
    mut commands: Commands,
    mut manager: ResMut<DebrisManager>,
    physics: Option<ResMut<PiecePhysics>>,
    mut pieces: Query<(Entity, &Piece, &DebrisHandle, Option<&mut DebrisFall>, Option<&mut SelfExplode>)>,
) {
    let Some(mut physics) = physics else { return };
    for (e, p, h, fall, timer) in &mut pieces {
        let id = mgrr_formats::evn::object_id(&h.class.to_ascii_lowercase()).unwrap_or(0);
        if is_soldier_debris(id) && !p.fixed {
            let mut state = fall.as_deref().copied().unwrap_or_default();
            let com = physics.centre_of_mass(p.body);
            if let (Some(floor), Some(c)) = (state.step(com, |from| physics.floor_below(from, FALL_RAY)), com) {
                // DEVIATION (inferred): the exe writes the object position
                // (centre x, floor, centre z); the port's body origin is the
                // cut object's origin, so the body is moved up or down until
                // its centre of mass is at the floor height.
                physics.shift_and_scale_vy(p.body, Vec3::new(0.0, floor - c.y, 0.0), -LINEAR_DAMPING);
            }
            match fall {
                Some(mut f) => *f = state,
                None => {
                    commands.entity(e).insert(state);
                }
            }
        }
        // `+0x7B4`: the piece has a body; `0x00916970`: every body of it is
        // on layer 0x1F (no pairs, `0x008FD8F0`), the port's ghost
        // (*inferred*: collisions off).
        if let Some(mut t) = timer {
            let r = manager.rand();
            if let Some(at) = early_explode_at(id, true, p.age, true, p.ghost, r) {
                t.at = at;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fall_casts_once_then_catches_below_the_margin() {
        let mut f = DebrisFall::default();
        let mut casts = 0;
        assert_eq!(f.step(Some(Vec3::new(1.0, 5.0, 0.0)), |_| { casts += 1; Some(2.0) }), None);
        assert_eq!(f, DebrisFall { cast: true, floor: Some(2.0) });
        assert_eq!(f.step(Some(Vec3::new(1.0, 2.3, 0.0)), |_| { casts += 1; None }), None);
        assert_eq!(f.step(Some(Vec3::new(1.0, 2.1, 0.0)), |_| { casts += 1; None }), Some(2.0));
        assert_eq!(casts, 1);
    }

    #[test]
    fn fall_without_hit_never_casts_again() {
        let mut f = DebrisFall::default();
        assert_eq!(f.step(Some(Vec3::Y), |_| None), None);
        assert_eq!(f.step(Some(Vec3::Y), |_| panic!("cast twice")), None);
        assert_eq!(f.step(None, |_| panic!("no body")), None);
        assert_eq!(DebrisFall::default().step(Some(Vec3::ZERO), |_| panic!("origin")), None);
    }

    #[test]
    fn soldier_ids() {
        assert!(is_soldier_debris(0x20010) && is_soldier_debris(0x20140) && is_soldier_debris(0x20030));
        assert!(!is_soldier_debris(0x20020));
    }
}
