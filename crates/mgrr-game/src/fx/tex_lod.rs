//! Two effect-system frame members: the texture LOD entries' needed-texel
//! update (`0x00EC8050`) and the per-frame camera block copy
//! (`0x00F416F0`). The engine queries they make are passed in.

use bevy::prelude::*;

use crate::camera_core::Mat;

/// One texture LOD entry (`0x88` bytes).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TexLodEntry {
    /// `+0x18`: the texture queried with `0x00F9A380`.
    pub texture: u32,
    /// `+0x1C`, `+0x20`: the object's world width and height.
    pub size: Vec2,
    /// `+0x30`: the object's position.
    pub pos: Vec4,
    /// `+0x40`, `+0x44`: the screen width and height in pixels.
    pub screen: Vec2,
    /// `+0x48`: the vertical field of view (radians).
    pub fov: f32,
    /// `+0x4C`: the aspect ratio.
    pub aspect: f32,
    /// `+0x50`: the camera eye.
    pub eye: Vec4,
    /// `+0x60`: the camera target.
    pub target: Vec4,
    /// `+0x70`: the loaded texel count.
    pub loaded: f32,
    /// `+0x74`: the needed texel count.
    pub needed: f32,
    /// `+0x78`: loaded / needed in 0..1; −1 = still to compute.
    pub ratio: f32,
    /// `+0x7C..+0x84`: the values used while the texture has nothing loaded.
    pub fallback: [f32; 3],
}

/// The pending marker of [`TexLodEntry::ratio`].
pub const PENDING: f32 = -1.0;

impl TexLodEntry {
    /// The distance used for the projected size: the plain eye distance when
    /// eye and target coincide, else the depth along the view direction
    /// (0 when the object sits at the eye).
    fn view_depth(&self) -> f32 {
        if self.eye == self.target {
            return (self.eye - self.pos).truncate().length();
        }
        let dir = (self.target - self.eye).truncate().normalize_or_zero();
        if self.eye != self.pos {
            (self.pos - self.eye).truncate().dot(dir)
        } else {
            0.0
        }
    }
}

/// Fill every pending entry's needed / loaded counts and ratio.
///
/// `loaded(texture)` is `0x00F9A380` (0 = nothing loaded: the fallback
/// triple is copied instead); `msaa` is `0x00F99150`, which multiplies the
/// needed count when it is 2, 4 or 8.
///
/// Original: 0x00EC8050
pub fn update_tex_lod(entries: &mut [TexLodEntry], loaded: &dyn Fn(u32) -> u32, msaa: u32) {
    for e in entries.iter_mut().filter(|e| e.ratio == PENDING) {
        let have = loaded(e.texture);
        if have == 0 {
            [e.loaded, e.needed, e.ratio] = e.fallback;
            continue;
        }
        let h = 2.0 * (e.fov * 0.5).tan() * e.view_depth();
        let w = e.aspect * h;
        let ry = if h != 0.0 { e.size.y / h } else { 0.0 };
        let rx = if w != 0.0 { e.size.x / w } else { 0.0 };
        let mut needed = (e.screen.x * rx).trunc() * (e.screen.y * ry).trunc();
        if matches!(msaa, 2 | 4 | 8) {
            needed *= msaa as f32;
        }
        e.needed = needed;
        e.loaded = have as f32;
        e.ratio = if needed != 0.0 { (have as f32 / needed).clamp(0.0, 1.0) } else { 0.0 };
    }
}

/// The ten category bits `0x00F416F0` merges into each mask word:
/// `0x8000_0000 >> i` for `i` in `0..10`.
pub const CATEGORY_BITS: u32 = 0xFFC0_0000;

/// The per-frame camera block the effect renderer reads.
#[derive(Debug, Clone, PartialEq)]
pub struct CameraBlock {
    /// `+0x00`.
    pub view: Mat,
    /// `+0x40`.
    pub eye: Vec3,
    /// `+0x50`.
    pub target: Vec3,
    /// `+0x60`, `+0x64`, `+0x68`: `0x00E9FEF0()+4`, `0x00F98A90()`,
    /// `0x00F98AA0()`.
    pub near_far: [f32; 3],
    /// `+0x6C`: eased 10 % a frame towards `DAT_01BE942C`.
    pub eased: f32,
    /// `+0x70`.
    pub proj: Mat,
    /// `+0x1E74`: `0x00E9FE60()`.
    pub frame_tag: u32,
    /// `+0x1ECC`.
    pub flag_1ecc: u32,
    /// `+0x1ED0`: 1.0 while `+0x1ECC` is set.
    pub flag_1ed0: f32,
    /// `+0x1EFC`: 1 below a 0.6 view pitch sine, fading to 0 at straight
    /// up / down.
    pub pitch_fade: f32,
    /// `+0xDB38..+0xDB70`: the 15 category words, three groups of five.
    pub categories: [u32; 15],
    /// `+0xDB2C`, `+0xDB30`, `+0xDB34`: the OR of each group.
    pub masks: [u32; 3],
}

impl Default for CameraBlock {
    fn default() -> Self {
        Self {
            view: crate::camera_core::IDENTITY,
            eye: Vec3::ZERO,
            target: Vec3::ZERO,
            near_far: [0.0; 3],
            eased: 0.0,
            proj: crate::camera_core::IDENTITY,
            frame_tag: 0,
            flag_1ecc: 0,
            flag_1ed0: 0.0,
            pitch_fade: 1.0,
            categories: [0; 15],
            masks: [0; 3],
        }
    }
}

/// The inputs of [`CameraBlock::update`] the exe reads from globals.
#[derive(Debug, Clone, PartialEq)]
pub struct CameraFrame {
    pub view: Mat,
    pub proj: Mat,
    pub eye: Vec3,
    pub target: Vec3,
    pub near_far: [f32; 3],
    /// `DAT_01BE942C`.
    pub ease_goal: f32,
    pub frame_tag: u32,
}

/// The fade of view pitch: `s` = |sin(pitch)|; 1 up to 0.6, then down to 0
/// at 1.
fn pitch_fade(eye: Vec3, target: Vec3) -> f32 {
    let d = target - eye;
    let pitch = d.y.atan2((d.x * d.x + d.z * d.z).sqrt());
    let s = pitch.sin().abs();
    if s <= 0.6 {
        return 1.0;
    }
    let f = (s.min(1.0) - 0.6) / 0.4;
    if f <= 0.0 {
        1.0
    } else if f <= 1.0 {
        1.0 - f
    } else {
        0.0
    }
}

impl CameraBlock {
    /// Refresh the block for this frame. `pre` is `0x009CE4A0`; `fill`
    /// is the vfunc `+0x14` of the object at `+0x1E70`, which fills the
    /// category words after they are cleared.
    ///
    /// Original: 0x00F416F0
    pub fn update(&mut self, cam: &CameraFrame, pre: &mut dyn FnMut(), fill: &mut dyn FnMut(&mut [u32; 15])) {
        self.flag_1ed0 = if self.flag_1ecc != 0 { 1.0 } else { 0.0 };
        pre();
        self.pitch_fade = pitch_fade(cam.eye, cam.target);
        self.categories = [0; 15];
        self.masks = [0; 3];
        self.view = cam.view;
        self.eye = cam.eye;
        self.target = cam.target;
        self.near_far = cam.near_far;
        self.proj = cam.proj;
        self.eased += (cam.ease_goal - self.eased) * 0.1;
        self.frame_tag = cam.frame_tag;
        fill(&mut self.categories);
        // The merge walks bits 0..10 of word 0 of each mask (bit `i` is
        // `0x8000_0000 >> i`) and sets the bit when any of the group's five
        // words has it; the low 22 bits never reach the masks.
        for (m, group) in self.masks.iter_mut().zip(self.categories.chunks(5)) {
            *m |= group.iter().fold(0, |a, w| a | w) & CATEGORY_BITS;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry() -> TexLodEntry {
        TexLodEntry {
            texture: 1,
            size: Vec2::new(2.0, 2.0),
            pos: Vec4::new(0.0, 0.0, -10.0, 1.0),
            screen: Vec2::new(1280.0, 720.0),
            fov: std::f32::consts::FRAC_PI_2,
            aspect: 16.0 / 9.0,
            eye: Vec4::new(0.0, 0.0, 0.0, 1.0),
            target: Vec4::new(0.0, 0.0, -1.0, 1.0),
            loaded: 0.0,
            needed: 0.0,
            ratio: PENDING,
            fallback: [7.0, 8.0, 0.25],
        }
    }

    #[test]
    fn tex_lod_needed_and_ratio() {
        let mut v = [entry()];
        update_tex_lod(&mut v, &|_| 1000, 1);
        // depth 10, h = 2*tan(45deg)*10 = 20, w = 35.55..
        let rx = 2.0 / (16.0 / 9.0 * 20.0f32);
        let need = (1280.0 * rx).trunc() * (720.0f32 * 0.1).trunc();
        assert_eq!(v[0].needed, need);
        assert_eq!(v[0].loaded, 1000.0);
        assert!((v[0].ratio - (1000.0 / need).min(1.0)).abs() < 1e-6);
        let mut m = [entry()];
        update_tex_lod(&mut m, &|_| 1000, 4);
        assert_eq!(m[0].needed, need * 4.0);
        let mut m3 = [entry()];
        update_tex_lod(&mut m3, &|_| 1000, 3);
        assert_eq!(m3[0].needed, need);
    }

    #[test]
    fn tex_lod_fallback_and_skip() {
        let mut v = [entry(), TexLodEntry { ratio: 0.5, ..entry() }];
        update_tex_lod(&mut v, &|_| 0, 1);
        assert_eq!([v[0].loaded, v[0].needed, v[0].ratio], [7.0, 8.0, 0.25]);
        assert_eq!(v[1].ratio, 0.5);
        // Eye on the object along a view direction: zero depth, zero need.
        let mut z = [TexLodEntry { pos: Vec4::new(0.0, 0.0, 0.0, 1.0), ..entry() }];
        update_tex_lod(&mut z, &|_| 5, 1);
        assert_eq!((z[0].needed, z[0].ratio), (0.0, 0.0));
        // Eye == target: plain distance.
        let mut d = [TexLodEntry { target: Vec4::new(0.0, 0.0, 0.0, 1.0), ..entry() }];
        update_tex_lod(&mut d, &|_| 5, 1);
        assert!(d[0].needed > 0.0);
    }

    #[test]
    fn camera_block_update() {
        let mut b = CameraBlock { flag_1ecc: 1, ..Default::default() };
        let cam = CameraFrame {
            view: crate::camera_core::IDENTITY,
            proj: crate::camera_core::IDENTITY,
            eye: Vec3::ZERO,
            target: Vec3::new(1.0, 0.0, 0.0),
            near_far: [1.0, 2.0, 3.0],
            ease_goal: 10.0,
            frame_tag: 42,
        };
        let mut pre = 0;
        b.update(&cam, &mut || pre += 1, &mut |c| {
            c[0] = 0x8000_0001;
            c[4] = 0x0040_0000;
            c[7] = 0x0020_0000;
            c[14] = 0x1000_0000;
        });
        assert_eq!(pre, 1);
        assert_eq!(b.flag_1ed0, 1.0);
        assert_eq!(b.pitch_fade, 1.0);
        // Only bits 31..22 merge: bit 21 (c[7]) and bit 0 (c[0]) are dropped.
        assert_eq!(b.masks, [0x8040_0000, 0, 0x1000_0000]);
        assert_eq!(b.eased, 1.0);
        assert_eq!(b.frame_tag, 42);
        // Straight up fades out; 0.8 sine is half way.
        assert!(pitch_fade(Vec3::ZERO, Vec3::Y) < 1e-6);
        let t = Vec3::new(0.6, 0.8, 0.0);
        assert!((pitch_fade(Vec3::ZERO, t) - 0.5).abs() < 1e-5);
    }
}
