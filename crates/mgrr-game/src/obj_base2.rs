//! Small `cObj` member functions from `Blade engine: Object base`
//! (0x00A8B6D0..0x00A8FE70): action words, hit points, invincibility timer,
//! hit history, local direction vectors and the difficulty-indexed value.
#![allow(dead_code)]

use crate::camera_core::{euler5, transform_normal, Mat};
use bevy::prelude::Vec3;

/// Action words `+0x618..+0x624` and their previous copies `+0x628..+0x634`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActionWords {
    pub cur: [i32; 4],
    pub prev: [i32; 4],
}

impl ActionWords {
    /// Original: 0x00A8CAB0, 0x00A8CAC0, 0x00A8CAD0, 0x00A8CAE0 (read word
    /// `i` of `+0x618..+0x624`).
    pub fn get(&self, i: usize) -> i32 {
        self.cur[i]
    }

    /// Original: 0x00A8CAF0 (copy the four words to `+0x628` and set new
    /// ones).
    pub fn set_all(&mut self, words: [i32; 4]) {
        self.prev = self.cur;
        self.cur = words;
    }

    /// Original: 0x00A8CB50 (`+0x618`), 0x00A8CB60 (`+0x61C`): set one word
    /// without touching the previous copy.
    pub fn set(&mut self, i: usize, v: i32) {
        self.cur[i] = v;
    }

    /// Original: 0x00A8CBE0 (`+0x618` equals `v`).
    pub fn is(&self, v: i32) -> bool {
        self.cur[0] == v
    }

    /// Original: 0x00A8CCA0 (`+0x618`), 0x00A8CCB0 (`+0x61C`), 0x00A8CCC0
    /// (`+0x620`): add `d` to one word.
    pub fn add(&mut self, i: usize, d: i32) {
        self.cur[i] = self.cur[i].wrapping_add(d);
    }
}

/// Hit points `+0x870` and maximum `+0x874`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hp {
    pub hp: i32,
    pub max: i32,
}

impl Hp {
    /// Original: 0x00A8EDF0 (set both hit points and maximum).
    pub fn init(&mut self, v: i32) {
        self.max = v;
        self.hp = v;
    }

    /// Original: 0x00A8EE20 (set hit points).
    pub fn set(&mut self, v: i32) {
        self.hp = v;
    }

    /// Original: 0x00A8EE30 (subtract `dmg`, floor at 0; with `keep_one`
    /// the floor is 1).
    pub fn damage(&mut self, dmg: i32, keep_one: bool) {
        self.hp = self.hp.wrapping_sub(dmg);
        if self.hp < 1 {
            self.hp = 0;
        }
        if keep_one && self.hp < 1 {
            self.hp = 1;
        }
    }

    /// Original: 0x00A8EE70 (add a non-negative amount, capped at the
    /// maximum; a negative amount is ignored).
    pub fn heal(&mut self, v: i32) {
        if v >= 0 {
            self.hp = self.hp.wrapping_add(v);
            if self.max < self.hp {
                self.hp = self.max;
            }
        }
    }

    /// Original: 0x00A8EEA0 (hit points).
    pub fn hp(&self) -> i32 {
        self.hp
    }

    /// Original: 0x00A8EEB0 (maximum).
    pub fn max(&self) -> i32 {
        self.max
    }
}

/// Original: 0x00A8EED0 (set the invincibility timer `+0x8D8`).
pub fn set_invincible(timer_8d8: &mut f32, t: f32) {
    *timer_8d8 = t;
}

/// Original: 0x00A8EEE0 (count the timer down by `dt` while it is positive;
/// it may go below zero on the last step).
pub fn tick_invincible(timer_8d8: &mut f32, dt: f32) {
    if 0.0 < *timer_8d8 {
        *timer_8d8 -= dt;
    }
}

/// Original: 0x00A8EF10 (timer is positive).
pub fn is_invincible(timer_8d8: f32) -> bool {
    0.0 < timer_8d8
}

/// Original: 0x00A8F040 (record the attack id `+0x88` of a hit). Returns
/// whether the id was already among the last eight; the history at
/// `+0x8B8..+0x8D4` shifts down by one and the id goes in front either way.
pub fn record_hit(history_8b8: &mut [i32; 8], id: i32) -> bool {
    let seen = history_8b8.contains(&id);
    history_8b8.copy_within(0..7, 1);
    history_8b8[0] = id;
    seen
}

/// Original: 0x00A8B6D0 (empty).
pub fn empty_a8b6d0() {}

/// The inputs of the local direction helpers: rotation `+0x90`, world
/// matrix `+0xB0`, offset `+0xE0..+0xE8`.
pub struct DirFrame<'a> {
    pub rot_90: Vec3,
    pub world_b0: &'a Mat,
    pub offset_e0: Vec3,
}

impl DirFrame<'_> {
    /// Original: 0x00A8BDD0 (rotate `v` by `euler5(+0x90)`, then by the
    /// world matrix `+0xB0`, then add `+0xE0`).
    pub fn local_to_world(&self, v: Vec3) -> Vec3 {
        transform_normal(transform_normal(v, &euler5(self.rot_90)), self.world_b0) + self.offset_e0
    }

    /// Shared body of 0x00A8B8A0 / 0x00A8B9B0 / 0x00A8BAC0: `out.xyz` gets
    /// `local_to_world(unit)`; then all four components of `out` (the `w`
    /// is whatever the caller's buffer held) are multiplied by `scale`.
    fn axis(&self, unit: Vec3, out: &mut [f32; 4], scale: f32) {
        let p = self.local_to_world(unit);
        out[0] = p.x * scale;
        out[1] = p.y * scale;
        out[2] = p.z * scale;
        out[3] *= scale;
    }

    /// Original: 0x00A8B8A0 (local +Z).
    pub fn front(&self, out: &mut [f32; 4], scale: f32) {
        self.axis(Vec3::Z, out, scale);
    }

    /// Original: 0x00A8B9B0 (local +X).
    pub fn side(&self, out: &mut [f32; 4], scale: f32) {
        self.axis(Vec3::X, out, scale);
    }

    /// Original: 0x00A8BAC0 (local +Y).
    pub fn up(&self, out: &mut [f32; 4], scale: f32) {
        self.axis(Vec3::Y, out, scale);
    }
}

/// Original: 0x00A8FE70 (value for the current difficulty from the table
/// object `+0x754`): difficulty from 0x00B7EC80 picks vtable +0x5C (0),
/// +0x64 (2), +0x6C (3) or +0x74 (4); 1, any other value or no table give 0.
pub fn by_difficulty(table: Option<&dyn Fn(u32) -> f32>, difficulty: u32) -> f32 {
    let Some(call) = table else { return 0.0 };
    match difficulty {
        0 => call(0x5C),
        2 => call(0x64),
        3 => call(0x6C),
        4 => call(0x74),
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_words() {
        let mut a = ActionWords::default();
        a.set_all([1, 2, 3, 4]);
        a.set_all([5, 6, 7, 8]);
        assert_eq!(a.prev, [1, 2, 3, 4]);
        a.add(2, -7);
        a.set(1, 9);
        assert_eq!(a.cur, [5, 9, 0, 8]);
        assert!(a.is(5));
    }

    #[test]
    fn hp_rules() {
        let mut h = Hp::default();
        h.init(100);
        h.damage(150, true);
        assert_eq!(h.hp(), 1);
        h.damage(5, false);
        assert_eq!(h.hp(), 0);
        h.heal(-3);
        assert_eq!(h.hp(), 0);
        h.heal(500);
        assert_eq!(h.hp(), 100);
    }

    #[test]
    fn invincible_and_history() {
        let mut t = 0.0;
        set_invincible(&mut t, 0.5);
        tick_invincible(&mut t, 0.75);
        assert!(!is_invincible(t));
        assert_eq!(t, -0.25);
        let mut h = [0; 8];
        assert!(!record_hit(&mut h, 7));
        assert!(record_hit(&mut h, 7));
        assert_eq!(&h[..3], &[7, 7, 0]);
    }

    #[test]
    fn direction_identity() {
        let id: Mat = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];
        let f = DirFrame { rot_90: Vec3::ZERO, world_b0: &id, offset_e0: Vec3::new(1., 0., 0.) };
        let mut out = [0.0, 0.0, 0.0, 3.0];
        f.front(&mut out, 2.0);
        assert_eq!(out, [2.0, 0.0, 2.0, 6.0]);
        assert_eq!(by_difficulty(Some(&|o| o as f32), 3), 108.0);
        assert_eq!(by_difficulty(Some(&|o| o as f32), 1), 0.0);
    }
}
