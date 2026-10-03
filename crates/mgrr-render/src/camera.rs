//! Orbit camera for the viewer (not the game camera; that comes with gameplay).

use glam::{Mat4, Vec3};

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
        Mat4::look_at_rh(self.eye(), self.target, Vec3::Y)
    }

    pub fn proj(&self, aspect: f32) -> Mat4 {
        let near = (self.distance * 0.01).max(0.005);
        let far = self.distance * 10.0 + 10.0;
        Mat4::perspective_rh(self.fov_y, aspect, near, far)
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
