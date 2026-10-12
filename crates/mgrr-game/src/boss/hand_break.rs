//! RAY's right hand breaking into bodies (`docs/re/ray_followups.md` section 1).
//!
//! * **Raiden's press windows** (`Pl0000` QTE handler `0x00AEDDA0`, steps 0xE / 0xF,
//!   the blend node `RUNSLASH`): eight windows of motion frames; a press in window
//!   *i* sets bit *i* of the slash bits (`+0x940`) and the slash end frame
//!   (`+0x924`). Step 0x10 hands the bits to the hand (`0x00AECF90`, `+0xA60`).
//!   [`RunSlash`].
//! * **`0x00B00540`** (RAY's `0x108` frame 3): bones `[0x17, 0x900..0x907]` go into
//!   groups (a group closes after a bone whose bit 7 is set while the bits shift
//!   left; the last bone closes the last group), each a rigid body of 20 kg with
//!   the linear velocity `(0, -3 g, 0)` for group `g`. [`groups`].
//! * **`0x00B00100`** (the hand's update): a body whose first world contact is
//!   below the owner's y + 1.5 hides its meshes (`m017`, `m900`...), plays
//!   effect 0x18 at the point (and 0x19 when it was the last live group) and is
//!   deleted.
//!
//! DEVIATION: Havok's compound body per group (`0x00AE4860`, one convex
//! hull per bone from `em0201_col.hkx`) is one Rapier convex hull over the group's
//! hulls. *Inferred*: the hulls' vertices are in the bone's frame (as the other
//! `_col.hkx` hit bodies); a non-convex leaf (box, capsule, sphere) is its
//! bounding box. The body layer 0xB / filter 0x80 and the bone toggles
//! (`0x00A8C4B0` / `0x00A8C500`) are not ported: the body collides with the
//! stage only. The group's bones follow its body while it lives.

use crate::blade::physics::PiecePhysics;
use bevy::prelude::*;
use mgrr_fx::PackId;
use rapier3d::prelude::RigidBodyHandle;
use std::collections::HashMap;

/// The press windows: (frame after, frame up to, slash end frame).
/// Original: 0x00AEDDA0
pub const WINDOWS: [(f32, f32, f32); 8] = [(0.0, 13.0, 22.0), (17.0, 25.0, 34.0), (25.0, 36.0, 41.0), (38.0, 43.0, 50.0), (47.0, 55.0, 61.0), (58.0, 63.0, 69.0), (66.0, 72.0, 79.0), (76.0, 82.0, 90.0)];
/// `em0200_se_dmg_arm_slash` plays when the frame passes these inside a slash.
/// Original: 0x00AEDDA0
pub const SLASH_SE: [f32; 8] = [13.0, 24.0, 35.0, 43.0, 56.0, 61.0, 71.0, 81.0];
/// The node weight eases this much a frame (`+0x920`).
const WEIGHT_STEP: f32 = 0.3;
/// The hand's bones in the order of `0x00B00540`.
pub const BONES: [i16; 9] = [0x17, 0x900, 0x901, 0x902, 0x903, 0x904, 0x905, 0x906, 0x907];
/// Mass of a group's body (`0x00915E60`, *inferred* setMass), kg.
pub const MASS: f32 = 20.0;
/// A body below the owner's y plus this is deleted (`0x00B00100`).
pub const GROUND: f32 = 1.5;
/// Effects of the hand's pack at the contact point.
pub const FX_HIT: u32 = 0x18;
pub const FX_LAST: u32 = 0x19;

/// Raiden's side of the run up the arm (`0x00AEDDA0` steps 0xE / 0xF).
#[derive(Debug, Clone, Default)]
pub struct RunSlash {
    /// `+0x940`.
    pub bits: u8,
    /// `+0x924`: the end frame of the last slash.
    pub end: f32,
    /// `+0x920`: the `RUNSLASH` node weight.
    pub weight: f32,
    prev: f32,
}

impl RunSlash {
    /// One frame at motion frame `frame` (`dt` frames long): a press inside a
    /// window sets its bit. Returns how many slash sounds to play.
    /// Original: 0x00AEDDA0
    pub fn tick(&mut self, frame: f32, pressed: bool, dt: f32) -> u32 {
        if pressed {
            for (i, &(lo, hi, end)) in WINDOWS.iter().enumerate() {
                if frame > lo && frame <= hi {
                    self.bits |= 1 << i;
                    self.end = end;
                }
            }
        }
        let slashing = frame < self.end;
        let to = if slashing { 1.0 } else { 0.0 };
        let step = WEIGHT_STEP * dt;
        self.weight = if self.weight < to { (self.weight + step).min(to) } else { (self.weight - step).max(to) };
        let n = if slashing { SLASH_SE.iter().filter(|&&f| self.prev < f && f <= frame).count() as u32 } else { 0 };
        self.prev = frame;
        n
    }
}

/// `0x00B00540`: the groups of bone indexes (into [`BONES`]) for the slash bits.
/// Original: 0x00B00540
pub fn groups(bits: u8) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    let mut cur = Vec::new();
    let mut b = bits;
    for k in 0..8 {
        cur.push(k);
        if b & 0x80 != 0 {
            out.push(std::mem::take(&mut cur));
        }
        b <<= 1;
    }
    cur.push(8);
    out.push(cur);
    out
}

/// The mesh-name stem of a hand bone (`"m017"`, `"m900"`: table `0x018A7968`).
pub fn mesh_stem(bone: i16) -> String {
    format!("m{bone:03x}")
}

/// The hand's hit hulls per bone (`em0201_col.hkx`, `em0201_COL._<bone>`).
#[derive(Default)]
pub struct HandAssets {
    hulls: HashMap<i16, Vec<Vec3>>,
    pub pack: Option<PackId>,
}

fn corners(c: [f32; 3], h: [f32; 3]) -> impl Iterator<Item = [f32; 3]> {
    (0..8).map(move |i| [c[0] + if i & 1 == 0 { -h[0] } else { h[0] }, c[1] + if i & 2 == 0 { -h[1] } else { h[1] }, c[2] + if i & 4 == 0 { -h[2] } else { h[2] }])
}

impl HandAssets {
    pub fn load(col_hkx: Option<&[u8]>, pack: Option<PackId>) -> HandAssets {
        use mgrr_formats::hkx::physics::{transform_point, PhysicsScene, Shape, IDENTITY};
        let mut hulls: HashMap<i16, Vec<Vec3>> = HashMap::new();
        if let Some(scene) = col_hkx.and_then(|b| PhysicsScene::parse(b).ok()) {
            for body in &scene.bodies {
                let Some(bone) = body.name.split("._").nth(1).and_then(|t| i16::from_str_radix(t.split('_').next().unwrap_or(""), 16).ok()) else { continue };
                let mut pts = Vec::new();
                body.shape.visit_leaves(IDENTITY, &mut |s, m| {
                    let mut add = |v: [f32; 3]| pts.push(Vec3::from(transform_point(&m, v)));
                    match s {
                        Shape::ConvexVertices { vertices, .. } => vertices.iter().for_each(|v| add(*v)),
                        Shape::Box { half_extents: h, .. } => corners([0.0; 3], *h).for_each(&mut add),
                        Shape::Capsule { a, b, radius: r } | Shape::Cylinder { a, b, radius: r } => {
                            for c in [a, b] {
                                corners(*c, [*r; 3]).for_each(&mut add);
                            }
                        }
                        Shape::Sphere { radius: r } => corners([0.0; 3], [*r; 3]).for_each(&mut add),
                        _ => {}
                    }
                });
                hulls.entry(bone).or_default().extend(pts);
            }
        }
        HandAssets { hulls, pack }
    }
}

struct Group {
    body: Option<RigidBodyHandle>,
    stems: Vec<String>,
    /// (skeleton index, bone matrix relative to the body frame).
    bones: Vec<(usize, Mat4)>,
}

/// The broken hand's bodies.
#[derive(Default)]
pub struct HandBreak {
    groups: Vec<Group>,
    pub broken: bool,
}

impl HandBreak {
    pub fn reset(&mut self, physics: Option<&mut PiecePhysics>) {
        if let Some(p) = physics {
            for g in &self.groups {
                if let Some(h) = g.body {
                    p.remove_spine(h);
                }
            }
        }
        self.groups.clear();
        self.broken = false;
    }

    /// `0x00B00540`: builds the group bodies from the bones' current frames
    /// (`bone_world(id)` → skeleton index and world matrix).
    /// Original: 0x00B00540
    pub fn start(&mut self, bits: u8, assets: &HandAssets, bone_world: impl Fn(i16) -> Option<(usize, Mat4)>, physics: &mut PiecePhysics) {
        self.broken = true;
        for (g, members) in groups(bits).into_iter().enumerate() {
            let mut pts = Vec::new();
            let mut frames = Vec::new();
            let mut stems = Vec::new();
            for k in members {
                let bone = BONES[k];
                let Some((idx, w)) = bone_world(bone) else { continue };
                stems.push(mesh_stem(bone));
                frames.push((idx, w));
                match assets.hulls.get(&bone) {
                    Some(h) => pts.extend(h.iter().map(|p| w.transform_point3(*p))),
                    None => pts.push(w.w_axis.truncate()),
                }
            }
            if frames.is_empty() {
                continue;
            }
            let centre = frames.iter().map(|(_, w)| w.w_axis.truncate()).sum::<Vec3>() / frames.len() as f32;
            let local: Vec<Vec3> = pts.iter().map(|p| *p - centre).collect();
            let inv = Mat4::from_translation(-centre);
            let body = physics.add_hand_body(&local, (centre, Quat::IDENTITY), Vec3::new(0.0, -3.0 * g as f32, 0.0), MASS);
            info!("RAY hand group {g}: {:?}, {} hull points, at {centre:.2?}", stems, local.len());
            self.groups.push(Group { body: Some(body), stems, bones: frames.into_iter().map(|(i, w)| (i, inv * w)).collect() });
        }
    }

    /// `0x00B00100` and the bones following their bodies: `world` is the
    /// prop's bone matrices (root-local, root `root`). Returns the stems of
    /// meshes to hide.
    /// Original: 0x00B00100
    pub fn update(&mut self, physics: &mut PiecePhysics, owner_y: f32, root: Mat4, world: &mut [Mat4], mut fx: Option<&mut crate::fx::Effects>, pack: Option<PackId>) -> Vec<String> {
        let mut hide = Vec::new();
        let live = self.groups.iter().filter(|g| g.body.is_some() && !g.stems.is_empty()).count();
        let inv_root = root.inverse();
        for g in &mut self.groups {
            let Some(h) = g.body else { continue };
            if let Some((p, r)) = physics.pose(h) {
                let m = Mat4::from_rotation_translation(r, p);
                for (i, rel) in &g.bones {
                    if let Some(w) = world.get_mut(*i) {
                        *w = inv_root * m * *rel;
                    }
                }
            }
            if let Some(c) = physics.world_contact(h) {
                if c.y < owner_y + GROUND {
                    hide.append(&mut g.stems);
                    if let (Some(fx), Some(pack)) = (fx.as_deref_mut(), pack) {
                        fx.spawn(pack, FX_HIT, Mat4::from_translation(c));
                        if live == 1 {
                            fx.spawn(pack, FX_LAST, Mat4::from_translation(c));
                        }
                    }
                    physics.remove_spine(h);
                    g.body = None;
                }
            }
        }
        hide
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_count() {
        assert_eq!(groups(0).len(), 1);
        assert_eq!(groups(0).concat().len(), 9);
        assert_eq!(groups(0xFF).len(), 9);
        assert_eq!(groups(0b0000_0101).len(), 3);
        assert_eq!(groups(0x80), vec![vec![0], vec![1, 2, 3, 4, 5, 6, 7, 8]]);
    }

    #[test]
    fn windows() {
        let mut s = RunSlash::default();
        s.tick(10.0, true, 1.0);
        s.tick(30.0, true, 1.0);
        assert_eq!(s.bits, 0b101);
        assert_eq!(s.end, 41.0);
    }
}
