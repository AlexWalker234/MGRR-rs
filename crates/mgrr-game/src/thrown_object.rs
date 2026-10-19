//! Thrown / released physics object (0x008714A0, 0x00871630,
//! "Engine: Physics wrappers").
#![allow(dead_code)]

use bevy::prelude::Vec3;

use crate::body_user_data::{update_flag, CollisionUserData};
use crate::camera_core::Mat;

pub struct ThrownObject {
    /// +0x90 active.
    pub active: u32,
    /// +0xA0..+0xDC matrix (translation at +0xD0).
    pub matrix: Mat,
    /// +0xE0 speed, +0xF0 initial speed, +0xF4 damping.
    pub speed: f32,
    pub initial_speed: f32,
    pub damping: f32,
    pub filter: u32,
    pub user_data: Option<CollisionUserData>,
}

impl ThrownObject {
    /// Original: 0x008714A0 (activate). `bone` is the model (+0x5E0) or bone
    /// matrix chosen by the caller; `group` is 0x009F8B40().
    pub fn activate(&mut self, bone: &Mat, group: u32) {
        self.filter = (group << 16) | 3;
        update_flag(Some(&mut self.user_data), 0x20, true);
        update_flag(Some(&mut self.user_data), 0x40, true);
        self.active = 1;
        self.matrix = *bone;
        self.speed = self.initial_speed;
    }

    /// Original: 0x00871630 (update). `start` / `stop` are the +0x34/+0xE4 and
    /// +0xE8 triggers; `step` is 0x00A8B8A0 (speed -> displacement); the
    /// matrix is pushed to the body afterwards (0x00920C60) by the caller.
    pub fn update(&mut self, start: bool, stop: bool, bone: &Mat, group: u32, step: impl Fn(f32) -> Vec3) {
        if self.active == 0 {
            if !start {
                return;
            }
            self.activate(bone, group);
        }
        if stop {
            self.active = 0;
        }
        self.speed *= self.damping;
        let d = step(self.speed);
        self.matrix[12] += d.x;
        self.matrix[13] += d.y;
        self.matrix[14] += d.z;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera_core::IDENTITY;

    #[test]
    fn update_activates_and_moves() {
        let mut t = ThrownObject {
            active: 0,
            matrix: IDENTITY,
            speed: 0.0,
            initial_speed: 2.0,
            damping: 0.5,
            filter: 0,
            user_data: Some(CollisionUserData::default()),
        };
        t.update(false, false, &IDENTITY, 4, |s| Vec3::new(s, 0.0, 0.0));
        assert_eq!(t.active, 0);
        t.update(true, false, &IDENTITY, 4, |s| Vec3::new(s, 0.0, 0.0));
        assert_eq!(t.filter, (4 << 16) | 3);
        assert_eq!(t.matrix[12], 1.0);
        assert_eq!(t.user_data.unwrap().words[0xC], 0x60);
    }
}
