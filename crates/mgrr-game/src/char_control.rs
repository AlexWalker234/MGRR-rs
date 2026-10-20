//! CharacterControl: the engine's wrapper around a Havok character proxy or
//! rigid body (0x008E0AE0..0x008EA0B0, "Engine: Physics wrappers").
//!
//! The exe object keeps its own copy of the shape sizes, the collision filter
//! pieces (group / sub-layer) and the positions, and pushes every change to a
//! Havok proxy (flag 4 clear) or rigid body (flag 4 set). Havok itself is
//! middleware, so the port models the parts of the Havok body this wrapper
//! reads and writes in [`CharBody`]; the wrapper logic around it is ported.
//!
//! Children (+0x54 array, +0x58 count) receive every recursive call the exe
//! forwards to them.
#![allow(dead_code)]

use bevy::prelude::Vec3;

use crate::body_user_data::CollisionUserData;
use crate::camera_core::{transform_normal, Mat, IDENTITY};
use crate::engine_math::{asin_clamped, euler_matrix};

pub type Vec4 = [f32; 4];

/// State bits at +0x168.
pub const STATE_DISABLED: u32 = 1;
pub const STATE_SUSPENDED: u32 = 2;
pub const STATE_MARKED: u32 = 4;

/// Flag bits at +0x16C.
pub const FLAG_ENABLED: u32 = 1;
pub const FLAG_REGISTERED: u32 = 2;
pub const FLAG_RIGID_BODY: u32 = 4;
pub const FLAG_WRITE_FIELD_10: u32 = 8;

/// Havok shape kind byte (shape +8) as switched on by the wrapper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    Sphere,
    Cylinder,
    Capsule,
    Other(u8),
}

impl ShapeKind {
    pub fn from_byte(b: u8) -> Self {
        match b {
            0 => ShapeKind::Sphere,
            1 => ShapeKind::Cylinder,
            4 => ShapeKind::Capsule,
            o => ShapeKind::Other(o),
        }
    }
}

/// The Havok shape fields this wrapper writes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CharShape {
    pub kind: ShapeKind,
    /// Shape +0x10: radius.
    pub radius: f32,
    /// Cylinder / capsule end points (+0x20 / +0x30).
    pub vertex_a: Vec4,
    pub vertex_b: Vec4,
    /// Cylinder padding (0x0112D300's last argument).
    pub padding: f32,
}

impl CharShape {
    /// Original: 0x008E5E20 (CharacterControl::makeShape). Builds a new shape
    /// of the current kind from radius / height; with `keep` set the keep
    /// distance is added to the radius and twice to the height. Kinds other
    /// than sphere / cylinder / capsule reuse the current shape.
    pub fn build(kind: ShapeKind, radius: f32, height: f32, keep: Option<f32>) -> Option<Self> {
        let (mut r, mut h) = (radius, height);
        if let Some(k) = keep {
            r += k;
            h += k + k;
        }
        let zero = [0.0; 4];
        match kind {
            ShapeKind::Sphere => Some(CharShape { kind, radius: r, vertex_a: zero, vertex_b: zero, padding: 0.0 }),
            ShapeKind::Cylinder => {
                let half = h * 0.5;
                Some(CharShape {
                    kind,
                    radius: r,
                    vertex_a: [0.0, half, 0.0, 0.0],
                    vertex_b: [0.0, -half, 0.0, 0.0],
                    padding: 0.05,
                })
            }
            ShapeKind::Capsule => {
                let half = (h - (r + r)) * 0.5;
                Some(CharShape {
                    kind,
                    radius: r,
                    vertex_a: [0.0, -half, 0.0, 0.0],
                    vertex_b: [0.0, half, 0.0, 0.0],
                    padding: 0.0,
                })
            }
            ShapeKind::Other(_) => None,
        }
    }
}

/// The Havok-side state the wrapper touches (middleware stand-in).
#[derive(Clone, Debug)]
pub struct CharBody {
    pub position: Vec4,
    pub transform: Mat,
    /// Collidable +0x2C collision filter info.
    pub filter: u32,
    /// Collidable +0xC user data.
    pub user_data: Option<CollisionUserData>,
    /// User data of the proxy's phantom collidable.
    pub phantom_user_data: Option<CollisionUserData>,
    /// Proxy keep distance (0x01269700) / rigid body (+8)->+0x3C.
    pub keep_distance: f32,
    pub shape: CharShape,
    /// Number of filter refreshes pushed to the world (0x01194C70 / 0x01194EF0).
    pub refreshes: u32,
    /// Phantom removed from the world (0x00905E50 on +0x160).
    pub phantom_removed: bool,
    /// Proxy data +0x70 (the up vector `0x008E29C0` stores).
    pub vec_70: Vec4,
}

impl Default for CharBody {
    fn default() -> Self {
        CharBody {
            position: [0.0; 4],
            transform: IDENTITY,
            filter: 0,
            user_data: None,
            phantom_user_data: None,
            keep_distance: 0.0,
            shape: CharShape { kind: ShapeKind::Sphere, radius: 0.0, vertex_a: [0.0; 4], vertex_b: [0.0; 4], padding: 0.0 },
            refreshes: 0,
            phantom_removed: false,
            vec_70: [0.0; 4],
        }
    }
}

/// Owner object fields read by the wrapper.
#[derive(Clone, Debug)]
pub struct CharOwner {
    /// owner +0x10 world matrix.
    pub matrix: Mat,
    /// owner +0xB0 rotation matrix.
    pub rotation: Mat,
    /// owner +0xE0 translation added to height shifts.
    pub offset: Vec4,
    /// owner +0x4B0 name (error logs).
    pub name: String,
}

/// A collector slot (+0x128..+0x130): released with vtable[0](1).
pub trait Collector {
    fn release(&mut self);
}

pub struct CharacterControl {
    pub children: Vec<CharacterControl>,
    pub centre: Vec4,
    pub position: Vec4,
    pub centre_offset: Vec4,
    pub velocity: Vec4,
    pub owner: Option<CharOwner>,
    pub gravity_y5: f32,
    pub height: f32,
    pub radius: f32,
    pub group: u32,
    pub flag_10c: u32,
    pub sub_layer: u32,
    pub collision_on: u32,
    pub saved_layer: u32,
    pub field_120: u32,
    pub field_124: u32,
    pub collectors: [Option<Box<dyn Collector>>; 3],
    pub stored_shape: Option<CharShape>,
    pub state: u32,
    pub flags: u32,
    pub field_10: u32,
    pub field_194: f32,
    pub field_198: f32,
    pub field_19c: f32,
    pub prev_pos: Vec4,
    pub cur_pos: Vec4,
    pub field_1c0: u32,
    pub field_1c4: u32,
    pub field_1c8: u32,
    pub field_1cc: u32,
    pub field_1d0: u32,
    pub body: CharBody,
    /// +0x140 up vector.
    pub up: Vec4,
    /// +0x164.
    pub field_164: u32,
    /// Error log lines the exe sends to its debug print.
    pub log: Vec<String>,
}

fn len3(v: &[f32]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

impl CharacterControl {
    pub fn new(kind: ShapeKind, radius: f32, height: f32) -> Self {
        let mut body = CharBody::default();
        body.shape = CharShape::build(kind, radius, height, None).unwrap_or(body.shape);
        CharacterControl {
            children: Vec::new(),
            centre: [0.0; 4],
            position: [0.0; 4],
            centre_offset: [0.0; 4],
            velocity: [0.0; 4],
            owner: None,
            gravity_y5: 0.0,
            height,
            radius,
            group: 0,
            flag_10c: 0,
            sub_layer: 0,
            collision_on: 1,
            saved_layer: 0,
            field_120: 0,
            field_124: 0,
            collectors: [None, None, None],
            stored_shape: None,
            state: 0,
            flags: 0,
            field_10: 0,
            field_194: 1.0,
            field_198: 1000.0,
            field_19c: 1000.0,
            prev_pos: [0.0; 4],
            cur_pos: [0.0; 4],
            field_1c0: 0,
            field_1c4: 0,
            field_1c8: 0,
            field_1cc: 0,
            field_1d0: 0,
            body,
            up: [0.0; 4],
            field_164: 0,
            log: Vec::new(),
        }
    }

    fn is_rigid(&self) -> bool {
        self.flags & FLAG_RIGID_BODY != 0
    }

    /// Original: 0x008E0AE0 (set +0x10C).
    pub fn set_flag_10c(&mut self, v: u32) {
        self.flag_10c = v;
    }
    /// Original: 0x008E0B70 (set +0x1C0).
    pub fn set_1c0(&mut self, v: u32) {
        self.field_1c0 = v;
    }
    /// Original: 0x008E0B80 (set +0x1C4 / +0x1C8).
    pub fn set_1c4(&mut self, a: u32, b: u32) {
        self.field_1c4 = a;
        self.field_1c8 = b;
    }
    /// Original: 0x008E0BA0 (set +0x1CC).
    pub fn set_1cc(&mut self, v: u32) {
        self.field_1cc = v;
    }
    /// Original: 0x008E0BB0 (set +0x1D0).
    pub fn set_1d0(&mut self, v: u32) {
        self.field_1d0 = v;
    }
    /// Original: 0x008E0BE0 (clear velocity).
    pub fn clear_velocity(&mut self) {
        self.velocity = [0.0; 4];
    }
    /// Original: 0x008E0C00 (set velocity).
    pub fn set_velocity(&mut self, v: Vec4) {
        self.velocity = v;
    }
    /// Original: 0x008E0C30 (set horizontal velocity: x and z only).
    pub fn set_velocity_xz(&mut self, v: Vec4) {
        self.velocity[0] = v[0];
        self.velocity[2] = v[2];
    }
    /// Original: 0x008E0CE0 (frame movement: cur - prev, all four lanes).
    pub fn frame_delta(&self) -> Vec4 {
        let mut o = [0.0; 4];
        for i in 0..4 {
            o[i] = self.cur_pos[i] - self.prev_pos[i];
        }
        o
    }
    /// Original: 0x008E0DC0 (release the three collectors).
    pub fn release_collectors(&mut self) {
        for c in self.collectors.iter_mut() {
            if let Some(c) = c.as_mut() {
                c.release();
            }
            *c = None;
        }
    }
    /// Original: 0x008E0E30 (half radius).
    pub fn half_radius(&self) -> f32 {
        self.radius * 0.5
    }

    /// Original: 0x008E1C60 (mark: state |= 4).
    pub fn mark(&mut self) {
        self.state |= STATE_MARKED;
    }
    /// Original: 0x008E1C70 (suspend).
    pub fn suspend(&mut self) {
        self.body.phantom_removed = true;
        self.state |= STATE_SUSPENDED;
        for c in &mut self.children {
            c.suspend();
        }
    }
    /// Original: 0x008E1CC0 (resume).
    pub fn resume(&mut self) {
        self.state &= !STATE_SUSPENDED;
        for c in &mut self.children {
            c.resume();
        }
    }
    /// Original: 0x008E1D30 (shape of the rigid body or proxy).
    pub fn shape(&self) -> &CharShape {
        &self.body.shape
    }
    /// Original: 0x008E1D50 (body position).
    pub fn body_position(&self) -> Vec4 {
        self.body.position
    }
    /// Original: 0x008E1E10 (set body position).
    pub fn set_body_position(&mut self, p: Vec4) {
        self.body.position = p;
    }
    /// Original: 0x008E24A0 (user data word 3 & mask; 0 without user data).
    pub fn user_word3(&self, mask: u32) -> u32 {
        self.body.user_data.as_ref().map_or(0, |u| u.words[3] & mask)
    }
    /// Original: 0x008E2520 (set collision filter info, refresh, recurse).
    pub fn set_filter(&mut self, filter: u32) {
        self.body.filter = filter;
        self.body.refreshes += 1;
        for c in &mut self.children {
            c.set_filter(filter);
        }
    }
    /// Original: 0x008E2620 (collision filter info).
    pub fn filter(&self) -> u32 {
        self.body.filter
    }
    /// Original: 0x008E26E0 (setGroup).
    pub fn set_group(&mut self, group: u32) {
        self.group = group;
        let f = (self.body.filter & 0xFFFF) | (group << 16);
        self.body.filter = f;
        self.body.refreshes += 1;
        for c in &mut self.children {
            c.set_group(group);
        }
    }
    /// Original: 0x008E2760 (write 2 to +0x10 when flag 8 is set).
    pub fn apply_field_10(&mut self) {
        if self.flags & FLAG_WRITE_FIELD_10 != 0 {
            self.field_10 = 2;
        }
    }
    /// Original: 0x008E29F0 (enabled flag).
    pub fn is_enabled(&self) -> u32 {
        self.flags & FLAG_ENABLED
    }

    /// Original: 0x008E3C10 (disable).
    pub fn disable(&mut self) {
        self.state |= STATE_DISABLED;
        self.body.phantom_removed = true;
        self.body.filter = (self.group << 16) | 0x1F;
        self.body.refreshes += 1;
        self.velocity = [0.0; 4];
        self.flag_10c = 0;
        self.field_120 = 0;
        self.field_124 = 0;
        for c in &mut self.children {
            c.disable();
        }
    }

    /// The world-space centre offset shared by 0x008E3CF0 / 0x008E4020.
    fn centre_shift(&self) -> Option<Vec3> {
        let keep = self.body.keep_distance;
        let o = self.centre_offset;
        let m = self.owner.as_ref().map_or(IDENTITY, |w| w.matrix);
        match self.body.shape.kind {
            ShapeKind::Sphere => {
                let off = Vec3::new(o[0], self.radius + keep + o[1], o[2]);
                let (l0, l1, l2) = (len3(&m[0..3]), len3(&m[4..7]), len3(&m[8..11]));
                let ax = (m[6] / l2).atan2(m[10] / l2);
                let ay = asin_clamped(-m[2] / l2);
                let az = (m[1] / l1).atan2(m[0] / l0);
                let r = euler_matrix(Vec3::new(ax, ay, az), 5);
                Some(transform_normal(off, &r))
            }
            ShapeKind::Cylinder | ShapeKind::Capsule => {
                let off = Vec3::new(o[0], self.height * 0.5 + keep + o[1], o[2]);
                Some(transform_normal(off, &m))
            }
            ShapeKind::Other(_) => None,
        }
    }

    /// Original: 0x008E3CF0 (body centre for a foot position). `None` for
    /// kinds the exe leaves the output untouched for.
    pub fn centre_from_position(&self, pos: Vec4) -> Option<Vec4> {
        self.centre_shift().map(|v| [pos[0] + v.x, pos[1] + v.y, pos[2] + v.z, pos[3]])
    }

    /// Original: 0x008E4020 (foot position for a body centre).
    pub fn position_from_centre(&self, c: Vec4) -> Option<Vec4> {
        self.centre_shift().map(|v| [c[0] - v.x, c[1] - v.y, c[2] - v.z, c[3]])
    }

    /// Original: 0x008E43F0 (teleport with rotation).
    pub fn teleport_rot(&mut self, pos: Vec4, rot: &Mat) {
        for c in &mut self.children {
            c.teleport_rot(pos, rot);
        }
        let centre = self.centre_from_position(pos).unwrap_or(pos);
        let mut t = *rot;
        t[12] += pos[0];
        t[13] += pos[1];
        t[14] += pos[2];
        self.body.transform = t;
        self.centre = centre;
        self.position = pos;
    }

    /// Original: 0x008E4580 (setPosition).
    pub fn set_position(&mut self, pos: Vec4, clear_velocity: bool) {
        if clear_velocity {
            self.velocity = [0.0; 4];
        }
        for c in &mut self.children {
            c.set_position(pos, true);
        }
        let centre = self.centre_from_position(pos).unwrap_or(pos);
        self.body.position = centre;
        self.centre = centre;
        self.position = pos;
        self.cur_pos = pos;
    }

    /// Original: 0x008E4780 (CharacterControl::setRadius).
    pub fn set_radius(&mut self, r: f32) {
        if r == self.radius {
            return;
        }
        if r <= 0.0 {
            self.log.push("CharacterControl::setRadius".into());
            return;
        }
        match self.body.shape.kind {
            ShapeKind::Sphere => {
                self.body.position[1] += r - self.radius;
                self.radius = r;
                self.body.shape.radius = r;
            }
            ShapeKind::Cylinder => {
                self.radius = r;
                self.body.shape.radius = r;
            }
            ShapeKind::Capsule => {
                let half_h = self.height * 0.5;
                if half_h <= r {
                    let name = self.owner.as_ref().map_or(String::new(), |o| o.name.clone());
                    self.log.push(format!("CharacterControl::setRadius {name}"));
                    return;
                }
                self.radius = r;
                let half = half_h - r;
                self.body.shape.radius = r;
                self.body.shape.vertex_a = [0.0, half, 0.0, r];
                self.body.shape.vertex_b = [0.0, -half, 0.0, r];
            }
            ShapeKind::Other(_) => {
                self.log.push("CharacterControl::setRadius".into());
                return;
            }
        }
        self.stored_shape = Some(self.body.shape);
    }

    fn height_shift(&self, h: f32) -> Vec4 {
        let (rot, off) = self.owner.as_ref().map_or((IDENTITY, [0.0; 4]), |o| (o.rotation, o.offset));
        let d = transform_normal(Vec3::new(0.0, (h - self.height) * 0.5, 0.0), &rot);
        [d.x + off[0], d.y + off[1], d.z + off[2], 0.0]
    }

    /// Original: 0x008E49E0 (CharacterControl::setHeight).
    pub fn set_height(&mut self, mut h: f32) {
        if h == self.height || h <= 0.0 {
            return;
        }
        match self.body.shape.kind {
            ShapeKind::Cylinder => {
                let d = self.height_shift(h);
                for i in 0..3 {
                    self.body.position[i] += d[i];
                }
                self.height = h;
                self.body.shape.vertex_a = [0.0, h * 0.5, 0.0, 0.0];
                self.body.shape.vertex_b = [0.0, -h * 0.5, 0.0, 0.0];
            }
            ShapeKind::Capsule => {
                let r = self.radius;
                if h * 0.5 < r {
                    h = r + r + 0.01;
                }
                let d = self.height_shift(h);
                for i in 0..3 {
                    self.body.position[i] += d[i];
                }
                self.height = h;
                if h <= r + r {
                    self.height = h + 0.01;
                }
                let half = self.height * 0.5 - r;
                self.body.shape.vertex_a = [0.0, half, 0.0, r];
                self.body.shape.vertex_b = [0.0, -half, 0.0, r];
                self.body.shape.radius = r;
            }
            _ => {
                self.log.push("CharacterControl::setHeight".into());
                return;
            }
        }
        self.stored_shape = Some(self.body.shape);
    }

    /// Original: 0x008E4F60 (user data word 4, or 0).
    pub fn user_word4(&self) -> u32 {
        self.body.user_data.as_ref().map_or(0, |u| u.words[4])
    }

    fn edit_user<F: Fn(&mut CollisionUserData)>(&mut self, f: &F) {
        if let Some(u) = self.body.user_data.as_mut() {
            f(u);
        }
        self.body.refreshes += 1;
        for c in &mut self.children {
            c.edit_user(f);
        }
    }

    /// Original: 0x008E5270 (user flags word 2 |= v).
    pub fn set_user_flags(&mut self, v: u32) {
        self.edit_user(&|u: &mut CollisionUserData| u.set_bits(2, v, true));
    }
    /// Original: 0x008E5370 (user flags word 2 &= !v).
    pub fn clear_user_flags(&mut self, v: u32) {
        self.edit_user(&|u: &mut CollisionUserData| u.set_bits(2, v, false));
    }
    /// Original: 0x008E5610 (user word 0xC |= v).
    pub fn set_user_word_c(&mut self, v: u32) {
        self.edit_user(&|u: &mut CollisionUserData| u.set_bits(0xC, v, true));
    }
    /// Original: 0x008E5720 (user word 0xC &= !v).
    pub fn clear_user_word_c(&mut self, v: u32) {
        self.edit_user(&|u: &mut CollisionUserData| u.set_bits(0xC, v, false));
    }
    /// Original: 0x008E59C0 (user word 3 |= v).
    pub fn set_user_word3(&mut self, v: u32) {
        self.edit_user(&|u: &mut CollisionUserData| u.set_bits(3, v, true));
    }
    /// Original: 0x008E5AC0 (user word 3 &= !v).
    pub fn clear_user_word3(&mut self, v: u32) {
        self.edit_user(&|u: &mut CollisionUserData| u.set_bits(3, v, false));
    }
    /// Original: 0x008E7400 (user word 5 = v).
    pub fn set_user_word5(&mut self, v: u32) {
        self.edit_user(&|u: &mut CollisionUserData| u.set_word(5, v));
    }

    /// Original: 0x008E6FE0. On both the proxy and its phantom: word 2 |= 0x40
    /// and word 4 |= v; then refresh and recurse.
    pub fn set_user_word4_tagged(&mut self, v: u32) {
        for u in [self.body.user_data.as_mut(), self.body.phantom_user_data.as_mut()].into_iter().flatten() {
            u.set_bits(2, 0x40, true);
            u.set_bits(4, v, true);
        }
        self.body.refreshes += 1;
        for c in &mut self.children {
            c.set_user_word4_tagged(v);
        }
    }

    /// Original: 0x008E5C50 (setSubLayer).
    pub fn set_sub_layer(&mut self, v: u32) {
        self.sub_layer = v;
        let f = (self.filter() & !0x1F) | (v & 0x1F);
        self.set_filter(f);
    }

    /// Original: 0x008E6C60 (setCollision).
    pub fn set_collision(&mut self, on: u32) {
        if self.collision_on == on {
            return;
        }
        if on != 0 {
            self.set_sub_layer(self.saved_layer);
            self.collision_on = on;
        } else {
            self.saved_layer = self.sub_layer;
            self.set_sub_layer(0x1F);
            self.collision_on = 0;
        }
    }

    /// Original: 0x008E6D00 (enable / reset). `owner_pose` is the owner's
    /// position (+0x50) and its composed rotation (see the partial note in
    /// docs/re/physics_wrappers_partial.md).
    pub fn reset(&mut self, owner_pose: Option<(Vec4, Mat)>) {
        self.state &= !STATE_DISABLED;
        if let Some((pos, rot)) = owner_pose {
            self.teleport_rot(pos, &rot);
            self.prev_pos = pos;
            self.cur_pos = pos;
        }
        self.saved_layer = self.sub_layer;
        self.set_filter((self.group << 16) | (self.sub_layer & 0x1F));
        self.velocity = [0.0; 4];
        self.field_194 = 1.0;
        self.flag_10c = 1;
        self.field_120 = 0;
        self.field_19c = 1000.0;
        self.field_124 = 0;
        self.field_198 = 1000.0;
        for c in &mut self.children {
            c.reset(None);
        }
    }
}

/// Original: 0x008E1970 (CharacterProxyListener constructor).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharacterProxyListener {
    pub ref_count: u16,
    pub control: u32,
}

impl CharacterProxyListener {
    pub fn new(control: u32) -> Self {
        CharacterProxyListener { ref_count: 1, control }
    }
}

/// Original: 0x008E1B90 (contact filter). The exe forwards the contact to the
/// default proxy handler (0x0112BC60) unless the last collidable of the chain
/// carries user data with flag 0x2000 in word 2. Returns whether it forwards.
pub fn proxy_contact_forwards(last_user_data: Option<&CollisionUserData>) -> bool {
    match last_user_data {
        Some(u) => u.words[2] & 0x2000 == 0,
        None => true,
    }
}

/// Original: 0x008E90C0 (proxy cinfo defaults): max slope 1.2217304 rad
/// (70 deg), 0.02, and +0x10 = 0.2.
pub const PROXY_MAX_SLOPE: f32 = 1.221_730_4;
pub const PROXY_DEFAULT_02: f32 = 0.02;
pub const PROXY_DEFAULT_10: f32 = 0.2;

/// Original: 0x008EA0B0 (clear +4 when +0x14 > 0x1F).
pub fn clamp_layer_slot(field_14: u32, field_4: &mut u32) {
    if field_14 > 0x1F {
        *field_4 = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctl(kind: ShapeKind) -> CharacterControl {
        let mut c = CharacterControl::new(kind, 0.5, 2.0);
        c.body.user_data = Some(CollisionUserData::default());
        c
    }

    #[test]
    fn group_and_sub_layer_build_filter() {
        let mut c = ctl(ShapeKind::Capsule);
        c.children.push(ctl(ShapeKind::Sphere));
        c.set_group(7);
        c.set_sub_layer(0x25);
        assert_eq!(c.filter(), (7 << 16) | 5);
        assert_eq!(c.children[0].filter(), (7 << 16) | 5);
    }

    #[test]
    fn collision_toggle_restores_layer() {
        let mut c = ctl(ShapeKind::Capsule);
        c.set_sub_layer(3);
        c.set_collision(0);
        assert_eq!(c.filter() & 0x1F, 0x1F);
        c.set_collision(1);
        assert_eq!(c.filter() & 0x1F, 3);
    }

    #[test]
    fn disable_sets_layer_31_and_clears() {
        let mut c = ctl(ShapeKind::Capsule);
        c.group = 2;
        c.velocity = [1.0; 4];
        c.disable();
        assert_eq!(c.filter(), (2 << 16) | 0x1F);
        assert_eq!(c.velocity, [0.0; 4]);
        assert!(c.state & STATE_DISABLED != 0);
    }

    #[test]
    fn capsule_centre_is_half_height_up() {
        let c = ctl(ShapeKind::Capsule);
        let p = c.centre_from_position([1.0, 0.0, 0.0, 1.0]).unwrap();
        assert!((p[1] - 1.0).abs() < 1e-6 && (p[0] - 1.0).abs() < 1e-6);
        let back = c.position_from_centre(p).unwrap();
        assert!(back[1].abs() < 1e-6);
    }

    #[test]
    fn sphere_centre_is_radius_up() {
        let c = ctl(ShapeKind::Sphere);
        let p = c.centre_from_position([0.0; 4]).unwrap();
        assert!((p[1] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn capsule_radius_rejected_when_too_big() {
        let mut c = ctl(ShapeKind::Capsule);
        c.set_radius(1.0);
        assert_eq!(c.radius, 0.5);
        c.set_radius(0.25);
        assert_eq!(c.body.shape.vertex_a, [0.0, 0.75, 0.0, 0.25]);
    }

    #[test]
    fn capsule_height_clamped_to_radius() {
        let mut c = ctl(ShapeKind::Capsule);
        c.set_height(0.5);
        assert!((c.height - 1.01).abs() < 1e-6);
        assert!((c.body.position[1] - (1.01 - 2.0) * 0.5).abs() < 1e-6);
    }

    #[test]
    fn user_flag_setters_mark_dirty() {
        let mut c = ctl(ShapeKind::Capsule);
        c.set_user_flags(0x10);
        c.set_user_word_c(0x4);
        let u = c.body.user_data.as_ref().unwrap();
        assert_eq!(u.words[0], 1 | 0x400);
        assert_eq!(u.words[2], 0x10);
        assert_eq!(c.user_word3(0xFF), 0);
        c.clear_user_flags(0x10);
        assert_eq!(c.body.user_data.as_ref().unwrap().words[2], 0);
    }

    #[test]
    fn makeshape_padding_and_keep() {
        let s = CharShape::build(ShapeKind::Cylinder, 0.5, 2.0, Some(0.1)).unwrap();
        assert!((s.radius - 0.6).abs() < 1e-6);
        assert!((s.vertex_a[1] - 1.1).abs() < 1e-6);
        assert_eq!(s.padding, 0.05);
        assert!(CharShape::build(ShapeKind::Other(2), 1.0, 1.0, None).is_none());
    }

    #[test]
    fn contact_filter_skips_flag_2000() {
        let mut u = CollisionUserData::default();
        assert!(proxy_contact_forwards(Some(&u)));
        u.words[2] = 0x2000;
        assert!(!proxy_contact_forwards(Some(&u)));
        assert!(proxy_contact_forwards(None));
    }
}
