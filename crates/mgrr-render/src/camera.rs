//! Viewer cameras (not the game camera; that comes with gameplay) and the
//! view/projection + frustum helpers the renderer consumes.
//!
//! Projection: **reversed-Z with an infinite far plane** (depth 1 at the near
//! plane, 0 at infinity, compare `Greater`). DEVIATION: the original D3D9
//! renderer uses a conventional near/far projection; reversed-Z keeps depth
//! precision over the multi-kilometre stage sky domes.

use glam::{Mat4, Vec3, Vec4};

/// Right-handed view matrix (glam 0.33 moved `Mat4::look_at_rh` here).
pub fn look_at(eye: Vec3, target: Vec3, up: Vec3) -> Mat4 {
    glam::camera::rh::view::look_at_mat4(eye, target, up)
}

/// Right-handed, reversed-Z, infinite-far perspective with the D3D / WebGPU
/// clip range z in [0, 1] (formerly `Mat4::perspective_infinite_reverse_rh`).
pub fn perspective_infinite_reverse(fov_y: f32, aspect: f32, near: f32) -> Mat4 {
    glam::camera::rh::proj::directx::perspective_infinite_reverse(fov_y, aspect, near)
}

/// What the renderer needs from any camera.
#[derive(Debug, Clone, Copy)]
pub struct ViewParams {
    pub view: Mat4,
    pub proj: Mat4,
    pub eye: Vec3,
}

impl ViewParams {
    pub fn new(eye: Vec3, target: Vec3, fov_y: f32, aspect: f32, near: f32) -> Self {
        ViewParams { view: look_at(eye, target, Vec3::Y), proj: perspective_infinite_reverse(fov_y, aspect, near), eye }
    }

    pub fn view_proj(&self) -> Mat4 {
        self.proj * self.view
    }

    /// Unit vector the camera looks along.
    pub fn forward(&self) -> Vec3 {
        // Third row of the view matrix is -forward for a right-handed look_at.
        -Vec3::new(self.view.x_axis.z, self.view.y_axis.z, self.view.z_axis.z)
    }
}

/// Side + near planes of a view-projection (`xyz·p + w >= 0` inside).
#[derive(Debug, Clone, Copy)]
pub struct Frustum {
    planes: [Vec4; 5],
}

impl Frustum {
    pub fn from_view_proj(m: Mat4) -> Self {
        let r = |i: usize| m.row(i);
        let (r0, r1, r2, r3) = (r(0), r(1), r(2), r(3));
        // Reversed-Z: clip z/w in [0, 1] with the near plane at 1, so
        // "inside the near plane" is z <= w. The far plane is at infinity.
        let planes = [r3 + r0, r3 - r0, r3 + r1, r3 - r1, r3 - r2].map(|p| p / p.truncate().length().max(1e-12));
        Frustum { planes }
    }

    /// Conservative test of a world-space AABB given as centre + half extents.
    pub fn intersects_aabb(&self, centre: Vec3, half: Vec3) -> bool {
        self.planes.iter().all(|p| {
            let n = p.truncate();
            n.dot(centre) + n.abs().dot(half) + p.w >= 0.0
        })
    }
}

/// World-space AABB (centre, half extents) of a local box under `m`.
pub fn transform_aabb(m: &Mat4, lo: Vec3, hi: Vec3) -> (Vec3, Vec3) {
    let c = (lo + hi) * 0.5;
    let e = (hi - lo) * 0.5;
    let wc = m.transform_point3(c);
    let ax = m.x_axis.truncate().abs() * e.x;
    let ay = m.y_axis.truncate().abs() * e.y;
    let az = m.z_axis.truncate().abs() * e.z;
    (wc, ax + ay + az)
}

#[derive(Debug, Clone, Copy)]
pub struct OrbitCamera {
    pub target: Vec3,
    /// Rotation around +Y in radians; 0 = camera on the +Z side looking at
    /// the model's front (WMB4 characters face +Z).
    pub yaw: f32,
    /// Elevation in radians, positive = above the target.
    pub pitch: f32,
    pub distance: f32,
    /// Vertical field of view in radians.
    pub fov_y: f32,
}

impl OrbitCamera {
    /// Frames an axis-aligned box `min..max`: looks at its centre from
    /// `yaw`/`pitch` at the smallest distance where all eight corners fit in
    /// `fill` (0..1) of the view.
    pub fn frame_bounds(min: Vec3, max: Vec3, aspect: f32, yaw: f32, pitch: f32) -> Self {
        let mut cam = OrbitCamera { target: (min + max) * 0.5, yaw, pitch, distance: 1.0, fov_y: 35f32.to_radians() };
        cam.distance = cam.fit_distance(min, max, aspect, 0.95);
        cam
    }

    /// Distance at which the box `min..max` fits in `fill` of the view for
    /// this camera's direction and target.
    pub fn fit_distance(&self, min: Vec3, max: Vec3, aspect: f32, fill: f32) -> f32 {
        let ty = (self.fov_y * 0.5).tan() * fill;
        let tx = ty * aspect;
        // Camera basis: `back` points from the target to the eye.
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let back = Vec3::new(sy * cp, sp, cy * cp);
        let right = Vec3::Y.cross(back).normalize();
        let up = back.cross(right);
        let mut d: f32 = 0.05;
        for i in 0..8 {
            let c = Vec3::new(
                if i & 1 == 0 { min.x } else { max.x },
                if i & 2 == 0 { min.y } else { max.y },
                if i & 4 == 0 { min.z } else { max.z },
            ) - self.target;
            let (x, y, z) = (c.dot(right), c.dot(up), c.dot(back));
            d = d.max(z + x.abs() / tx).max(z + y.abs() / ty);
        }
        d
    }

    pub fn eye(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        self.target + Vec3::new(sy * cp, sp, cy * cp) * self.distance
    }

    pub fn view(&self) -> Mat4 {
        look_at(self.eye(), self.target, Vec3::Y)
    }

    /// Reversed-Z infinite projection (see the module docs).
    pub fn proj(&self, aspect: f32) -> Mat4 {
        let near = (self.distance * 0.01).max(0.005);
        perspective_infinite_reverse(self.fov_y, aspect, near)
    }

    pub fn view_params(&self, aspect: f32) -> ViewParams {
        ViewParams { view: self.view(), proj: self.proj(aspect), eye: self.eye() }
    }

    /// Mouse-drag rotation in radians.
    pub fn rotate(&mut self, dyaw: f32, dpitch: f32) {
        self.yaw += dyaw;
        self.pitch = (self.pitch + dpitch).clamp(-1.5, 1.5);
    }

    /// Wheel zoom: positive `steps` moves closer.
    pub fn zoom(&mut self, steps: f32) {
        self.distance = (self.distance * 0.9f32.powf(steps)).max(0.05);
    }
}

/// Free-flying camera (stage viewer): position + yaw/pitch.
#[derive(Debug, Clone, Copy)]
pub struct FlyCamera {
    pub position: Vec3,
    /// Heading in radians around +Y; 0 looks along −Z.
    pub yaw: f32,
    /// Radians, positive looks up.
    pub pitch: f32,
    pub fov_y: f32,
    pub near: f32,
}

impl FlyCamera {
    pub fn new(position: Vec3, yaw: f32, pitch: f32) -> Self {
        FlyCamera { position, yaw, pitch, fov_y: 55f32.to_radians(), near: 0.1 }
    }

    /// Camera at `eye` looking at `target`.
    pub fn looking_at(eye: Vec3, target: Vec3) -> Self {
        let d = (target - eye).normalize_or(Vec3::NEG_Z);
        FlyCamera::new(eye, (-d.x).atan2(-d.z), d.y.clamp(-1.0, 1.0).asin())
    }

    pub fn forward(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(-sy * cp, sp, -cy * cp)
    }

    pub fn right(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        Vec3::new(cy, 0.0, -sy)
    }

    pub fn view_params(&self, aspect: f32) -> ViewParams {
        ViewParams::new(self.position, self.position + self.forward(), self.fov_y, aspect, self.near)
    }

    pub fn rotate(&mut self, dyaw: f32, dpitch: f32) {
        self.yaw += dyaw;
        self.pitch = (self.pitch + dpitch).clamp(-1.55, 1.55);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fly_camera_looks_at_target() {
        let c = FlyCamera::looking_at(Vec3::new(0.0, 2.0, 10.0), Vec3::new(5.0, 2.0, 0.0));
        let want = (Vec3::new(5.0, 0.0, -10.0)).normalize();
        assert!(c.forward().distance(want) < 1e-5);
        let v = c.view_params(1.0);
        assert!(v.forward().distance(want) < 1e-5);
    }

    #[test]
    fn frustum_culls_behind() {
        let v = ViewParams::new(Vec3::ZERO, Vec3::NEG_Z, 1.0, 1.0, 0.1);
        let f = Frustum::from_view_proj(v.view_proj());
        assert!(f.intersects_aabb(Vec3::new(0.0, 0.0, -10.0), Vec3::ONE));
        assert!(!f.intersects_aabb(Vec3::new(0.0, 0.0, 10.0), Vec3::ONE));
        assert!(!f.intersects_aabb(Vec3::new(100.0, 0.0, -10.0), Vec3::ONE));
        assert!(f.intersects_aabb(Vec3::new(0.0, 0.0, -1e6), Vec3::ONE));
    }
}
