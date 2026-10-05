//! `esp104`, the attribute-call proxy (`EffectHitSystemProxy`): an object
//! that, on its first update, asks the effect attribute system
//! (`EffectAttrSystem`, `core/coreeff.dat` `EffectAttr.bxm`) for the effect
//! of call `FWK[0]` on the surface below it (or where it is) and dies. The
//! surface test and the table lookup belong to the game (collision,
//! attributes); this side produces the request (`AttrCall`).
//!
//! * init `0x009D86D0`: the object's frame `+0x450` (the spawn matrix, × the
//!   bone when attached), `FWK` s0 call `+0x494`, s3 placement `+0x4A8`
//!   (0 surface, 1 / 2 where it is; other values fail the init), s4 ray
//!   direction `+0x498` (0 down, 1 the frame's −Y, 2 the owner's root −Y),
//!   byte 0x11 orientation `+0x49C`, byte 0x10 follow the owner `+0x4A4`,
//!   reach `+0x490` = `FVWK` float 14 (when > 1e-6) else 50.
//! * update `0x009F6AA0`: `0x00F12A40`, then (unless stopping) `0x009F3F30`
//!   (surface) or `0x009F4BA0` (here), both ending the object.

use crate::esp::{euler_xyz, Blk, Blocks, Camera, Esp};
use glam::{Mat4, Quat, Vec3};

/// The type-104 state (`+0x450..+0x4A8`).
#[derive(Debug, Clone)]
pub struct AttrProxy {
    /// `+0x450` the frame.
    pub frame: Mat4,
    /// `+0x490` the ray's reach.
    pub reach: f32,
    /// `+0x494` `EffectAttr` call id.
    pub call: i32,
    /// `+0x498` ray direction: 0 world down, 1 the frame's −Y, 2 the owner
    /// root's −Y.
    pub dir: u8,
    /// `+0x49C` orientation of the effect on the surface (`0x009F3F30`).
    pub rot: u8,
    /// `+0x4A4` the effect follows the owner.
    pub follow: bool,
    /// `+0x4A8` 0 = on the surface hit, 1 / 2 = where the object is (2:
    /// also passes the owner's object).
    pub here: u8,
}

/// Where a call's effect goes.
#[derive(Debug, Clone, PartialEq)]
pub enum AttrPlace {
    /// `0x009F3F30`: cast `dir · reach` from `origin`; on a hit the effect
    /// sits at the hit point oriented by `orient` (see `AttrCall::on_hit`).
    Surface { origin: Vec3, dir: AttrDir, reach: f32 },
    /// `0x009F4BA0`: here (attribute 0).
    Here,
}

/// The ray direction of a surface call.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AttrDir {
    /// A world direction (unit).
    World(Vec3),
    /// The owner's root bone −Y (`+0x498` 2; resolved by the caller).
    OwnerDown,
}

/// A request for the attribute system.
#[derive(Debug, Clone, PartialEq)]
pub struct AttrCall {
    pub call: u16,
    pub place: AttrPlace,
    /// The effect's matrix for `Here`; for `Surface` the object's frame
    /// that `on_hit` orients.
    pub matrix: Mat4,
    /// `+0x49C`.
    pub rot: u8,
    /// `+0x38` 0x100000 clear (an attached object without `PART+4`
    /// 0x100000): the surface effect is aligned to the hit normal only
    /// (`0x009E5D90`).
    pub attached: bool,
    pub follow: bool,
}

impl AttrProxy {
    /// `0x009D86D0` (after the shared init). `None` when the init fails
    /// (`FWK` s3 not 0..2).
    pub fn init(o: &mut Esp, b: &Blocks, fwk: &Blk, fvwk: &Blk, spawn: Mat4, bone: Option<&Mat4>) -> Option<AttrProxy> {
        let frame = match (o.attached, bone) {
            (true, Some(m)) => crate::esp::d3d_mul(spawn, *m),
            _ => spawn,
        };
        let _ = b;
        let mut p = AttrProxy { frame, reach: 50.0, call: 0, dir: 0, rot: 0, follow: false, here: 0 };
        if !fwk.is_empty() {
            p.call = fwk.s(0) as i32;
            p.here = match fwk.s(6) {
                0 => 0,
                1 => 1,
                2 => 2,
                _ => return None,
            };
            p.dir = match fwk.s(8) {
                1 => 1,
                2 => 2,
                _ => 0,
            };
            let r = fwk.b(0x11);
            if r <= 4 {
                p.rot = r;
            }
            p.follow = fwk.b(0x10) != 0;
        }
        if !fvwk.is_empty() && fvwk.f(14) > 1e-6 {
            p.reach = fvwk.f(14);
        }
        o.f34 &= !0x0400_0000;
        Some(p)
    }

    /// The update's call (`0x009F3F30` / `0x009F4BA0`), after the shared
    /// step; `None` while the object is stopping (`+0x30` 0x10). The object
    /// dies either way once called.
    pub fn fire(&mut self, o: &mut Esp, b: &Blocks, cam: &Camera) -> Option<AttrCall> {
        if o.f30 & 0x10 != 0 {
            return None;
        }
        o.f30 |= crate::esp::F30_DEAD;
        if self.here != 0 {
            // `0x009F4BA0`: a plain object (`+0x38` 0x100000 and `+0x3C` 1
            // clear): its rotation (X→Y→Z) at its position (+ the sine
            // offset); else its drawn frame (`0x00F207A0`, taken as the
            // oriented quad's; the orientation modes not applied) moved
            // back by the pivot.
            let p = o.wpos.truncate() + o.pssa_off.truncate();
            let plain = o.f38 & 0x10_0000 == 0 && o.f3c & 1 == 0;
            let matrix = if plain {
                let mut m = euler_xyz(o.rot.truncate());
                m.w_axis = p.extend(1.0);
                m
            } else {
                let mut m = o.oriented_matrix(&b.tex, cam, None);
                let piv = Vec3::new(-b.tex.f(5), -b.tex.f(6), 0.0);
                let off = m.transform_vector3(piv);
                m.w_axis += off.extend(0.0);
                m
            };
            return Some(AttrCall { call: self.call as u16, place: AttrPlace::Here, matrix, rot: self.rot, attached: false, follow: self.follow });
        }
        // `0x009F3F30`: an unattached object's frame is its drawn oriented
        // quad (`0x00F20370` with `+0x38` 0x100000, `+0x3C` 0x40).
        if !o.attached {
            o.f38 |= 0x10_0000;
            o.f3c |= 0x40;
            self.frame = o.oriented_matrix(&b.tex, cam, None);
        }
        let attached = o.f38 & 0x10_0000 == 0;
        let origin = o.wpos.truncate();
        let dir = match self.dir {
            1 => AttrDir::World(self.frame.transform_vector3(Vec3::NEG_Y).try_normalize().unwrap_or(Vec3::Y)),
            2 => AttrDir::OwnerDown,
            _ => AttrDir::World(Vec3::NEG_Y),
        };
        Some(AttrCall { call: self.call as u16, place: AttrPlace::Surface { origin, dir, reach: self.reach }, matrix: self.frame, rot: self.rot, attached, follow: self.follow })
    }
}

impl AttrCall {
    /// The effect's matrix for a surface hit at `point` with `normal`
    /// (`0x009F3F30` → `0x009E5D90`); `ray` = the cast's unit direction.
    pub fn on_hit(&self, point: Vec3, normal: Vec3, ray: Vec3) -> Mat4 {
        let up = || Quat::from_rotation_arc(Vec3::Y, normal.try_normalize().unwrap_or(Vec3::Y));
        if self.attached {
            // No matrix: Y turned onto the normal at the point.
            return Mat4::from_rotation_translation(up(), point);
        }
        let m = self.matrix;
        let scale = Vec3::new(m.x_axis.truncate().length(), m.y_axis.truncate().length(), m.z_axis.truncate().length());
        let s = Mat4::from_scale(scale);
        let mut out = match self.rot {
            // The frame as it is.
            0 => m,
            // Its scale only.
            1 => s,
            // Scale, then a yaw facing along the ray (atan2(x, z)).
            2 => Mat4::from_rotation_y(ray.x.atan2(ray.z)) * s,
            // Scale, then Y turned onto the normal (`0x00DE2BC0`).
            3 => Mat4::from_quat(up()) * s,
            // Scale, then pitch / yaw of the normal (*inferred* from a
            // partly garbled decompile: X = π/2 − elevation, Y = heading).
            _ => {
                let n = normal;
                let pitch = std::f32::consts::FRAC_PI_2 - n.y.atan2((n.x * n.x + n.z * n.z).sqrt());
                euler_xyz(Vec3::new(pitch, n.x.atan2(n.z), 0.0)) * s
            }
        };
        out.w_axis = point.extend(1.0);
        out
    }
}
