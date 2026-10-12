//! RAY's roof stream (`+0x2268` modes 1 / 2, `docs/re/ray_followups.md` §5).
//!
//! After the action switch, the roof dispatcher (`0x00559860`) runs
//! `0x00551D10` when `+0x2268` is 1 and `0x00552BE0` when it is 2. Both fire
//! shoulder missiles (`0x3B002`, bullet kind 9, BulletId `0x57`, battle
//! parameter 0x1C, range 800) from pods `0x800 + n` along a five-point path:
//! the launch point, a point ahead of the pod, then three points in
//! `NEWTOWER`'s bone 1 frame (`0x00547990`), fitted into cubic Bézier
//! segments by `0x00ADD9D0` with tangent length 1.
//!
//! Callers (2026-10-12): the restore `0x0054AAD0` starts mode 1, stream 2
//! `0x005483F0` mode 2 (action 0x13's step 4), `0x0054A690` stops it at
//! 90 m (`enemy/ray/tower.rs`). `Ray::newtower` is `NEWTOWER`'s bone 1
//! matrix from `boss/newtower.rs`; without the object a point stays as given,
//! as in the exe. Shots go to `Ray::stream_shots`.

use bevy::prelude::*;

use crate::player::combo::Lcg;

/// The stream's state on `Em020a`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stream {
    /// `+0x2268`: 0 off, 1 `0x00551D10`, 2 `0x00552BE0`.
    pub mode: u8,
    /// `+0x226C`: frames to the next shot.
    pub timer: f32,
    /// `+0x2270`: the pod (0..5) of the next shot.
    pub pod: u32,
    /// `+0x2274` / `+0x2278`: mode 2's second timer and its path index.
    pub timer2: f32,
    pub pod2: u32,
    /// The game's generator (`0x00DDE2D0`) for mode 2's second path 0.
    /// *Inferred*: the exe draws from the global generator; ours is
    /// RAY's own, seeded 0.
    pub lcg: Lcg,
}

impl Default for Stream {
    fn default() -> Self {
        Stream { mode: 0, timer: 0.0, pod: 0, timer2: 0.0, pod2: 0, lcg: Lcg(0) }
    }
}

/// One shot of the stream.
#[derive(Debug, Clone, PartialEq)]
pub struct StreamShot {
    /// Shoulder pod bone `0x800 + pod`.
    pub pod: u32,
    /// `0x00416E30`'s speed (m a frame) and range.
    pub speed: f32,
    pub range: f32,
    /// Raiden's matrix position (`+0xA84 +0x40`).
    pub target: Vec3,
    /// The five path points (P0 the launch point).
    pub points: [Vec3; 5],
    /// `0x00ADD9D0`'s control polygon (P0, c1, c2, P1, …), `None` when the
    /// exe gives the bullet no path (mode 2 pod 5 on Easy / Normal).
    pub path: Option<Vec<Vec3>>,
}

/// Battle parameter, bullet kind and BulletId of every stream shot.
pub const PARAM: u32 = 0x1C;
pub const BULLET_KIND: u32 = 9;
pub const BULLET_ID: u32 = 0x57;
pub const RANGE: f32 = 800.0;

/// Original: 0x00551D10 — speeds (m a frame) by pod.
pub const MODE1_SPEED: [f32; 6] = [1.3, 1.1, 0.9, 0.5, 0.4, 0.3];

/// Original: 0x00551D10 — the three `NEWTOWER` points by pod (pod 5 repeats
/// pod 2's, read from the listing).
pub const MODE1_POINTS: [[Vec3; 3]; 6] = [
    [Vec3::new(1.8, 64.0, 1.7), Vec3::new(1.0, 182.0, 0.7), Vec3::new(1.0, 183.0, -0.7)],
    [Vec3::new(0.0, 84.0, 1.7), Vec3::new(0.0, 182.0, 0.7), Vec3::new(0.0, 183.0, -0.7)],
    [Vec3::new(-1.8, 64.0, 1.5), Vec3::new(-1.0, 182.0, 0.5), Vec3::new(-1.0, 183.0, -0.5)],
    [Vec3::new(1.8, 64.0, 1.5), Vec3::new(1.0, 182.0, 0.5), Vec3::new(1.0, 183.0, -0.5)],
    [Vec3::new(0.0, 84.0, 1.5), Vec3::new(0.0, 182.0, 0.5), Vec3::new(0.0, 183.0, -0.5)],
    [Vec3::new(-1.8, 64.0, 1.5), Vec3::new(-1.0, 182.0, 0.5), Vec3::new(-1.0, 183.0, -0.5)],
];

/// Original: 0x00547990 — a point in `NEWTOWER`'s bone 1 frame; unchanged
/// when the tower is missing.
pub fn tower_point(tower: Option<Mat4>, p: Vec3) -> Vec3 {
    tower.map_or(p, |m| m.transform_point3(p))
}

/// Original: 0x00ADD9D0 — the point list as cubic Bézier segments: P0,
/// then per segment c1, c2, P(i+1) with c2 = P(i+1) + L·dir(P(i+1) −
/// P(i+2)) (the last segment: dir(P(i) − P(i+1))) and c1 = P(i) +
/// L·dir(c2 − P(i)); a zero direction becomes (0, 1, 0) (the exe warns).
pub fn bezier_path(points: &[Vec3], len: f32) -> Vec<Vec3> {
    let dir = |v: Vec3| v.try_normalize().unwrap_or(Vec3::Y);
    let mut out = Vec::with_capacity(points.len() * 3);
    let Some(&first) = points.first() else { return out };
    out.push(first);
    for i in 0..points.len().saturating_sub(1) {
        let (a, b) = (points[i], points[i + 1]);
        let away = match points.get(i + 2) {
            Some(&c) => b - c,
            None => a - b,
        };
        let c2 = b + dir(away) * len;
        let c1 = a + dir(c2 - a) * len;
        out.extend([c1, c2, b]);
    }
    out
}

/// A point on `bezier_path`'s curve: `u` in 0..1 over all segments, each the
/// same share. *Inferred*: the cubic form and the even split (how
/// `0x00A5E090`'s curve is walked is not read).
pub fn bezier_point(path: &[Vec3], u: f32) -> Vec3 {
    let segs = path.len().saturating_sub(1) / 3;
    if segs == 0 {
        return path.first().copied().unwrap_or(Vec3::ZERO);
    }
    let s = (u.clamp(0.0, 1.0) * segs as f32).min(segs as f32 - 1e-4);
    let i = s as usize;
    let t = s - i as f32;
    let [p0, p1, p2, p3] = [path[i * 3], path[i * 3 + 1], path[i * 3 + 2], path[i * 3 + 3]];
    let m = 1.0 - t;
    p0 * (m * m * m) + p1 * (3.0 * m * m * t) + p2 * (3.0 * m * t * t) + p3 * (t * t * t)
}

/// The five points from the pod matrix, the local offset ahead of the pod
/// and three tower points.
fn points(pod: Mat4, ahead: Vec3, tower: Option<Mat4>, rest: [Vec3; 3]) -> [Vec3; 5] {
    let p0 = pod.w_axis.truncate();
    [p0, p0 + pod.transform_vector3(ahead), tower_point(tower, rest[0]), tower_point(tower, rest[1]), tower_point(tower, rest[2])]
}

impl Stream {
    /// Original: 0x0054AAD0 (its stream part) — mode 1 from pod 0, at once.
    pub fn start1(&mut self) {
        self.timer = 0.0;
        self.mode = 1;
        self.pod = 0;
    }

    /// Original: 0x005483F0 — mode 2: timers and pod cleared, path index 3.
    pub fn start2(&mut self) {
        self.mode = 2;
        self.timer = 0.0;
        self.pod = 0;
        self.timer2 = 0.0;
        self.pod2 = 3;
    }

    /// `0x0054A690` (Raiden at or below 90 m): the stream off.
    pub fn stop(&mut self) {
        self.timer = 0.0;
        self.mode = 0;
        self.pod = 0;
    }

    /// One frame of `dt` (`+0x910`). `pod_world` gives pod `n`'s bone
    /// matrix (`0x00A12210(0x800 + n)`); a missing pod skips its shot (the
    /// exe would read a null matrix).
    pub fn tick(&mut self, dt: f32, difficulty: u32, target: Vec3, tower: Option<Mat4>, pod_world: impl Fn(u32) -> Option<Mat4>) -> Vec<StreamShot> {
        match self.mode {
            1 => self.mode1(dt, target, tower, pod_world).into_iter().collect(),
            2 => self.mode2(dt, difficulty, target, tower, pod_world),
            _ => Vec::new(),
        }
    }

    /// Original: 0x00551D10 — a shot every 5 frames (30 after pod 2, at
    /// once after pods 3 / 4, 60 after pod 5), pod by pod.
    fn mode1(&mut self, dt: f32, target: Vec3, tower: Option<Mat4>, pod_world: impl Fn(u32) -> Option<Mat4>) -> Option<StreamShot> {
        self.timer -= dt;
        if self.timer >= 0.0 {
            return None;
        }
        let pod = self.pod.min(5);
        self.timer = match pod {
            2 => 30.0,
            3 | 4 => 0.0,
            5 => 60.0,
            _ => 5.0,
        };
        let shot = pod_world(pod).map(|m| {
            let points = points(m, Vec3::new(0.0, 0.0, 10.0), tower, MODE1_POINTS[pod as usize]);
            StreamShot { pod, speed: MODE1_SPEED[pod as usize], range: RANGE, target, points, path: Some(bezier_path(&points, 1.0)) }
        });
        self.pod = if self.pod + 1 > 5 { 0 } else { self.pod + 1 };
        shot
    }

    /// Original: 0x00552BE0 — a shot every 15 frames pod by pod; above Easy
    /// a second one every 8 frames (`+0x2274`) from the next pod along path
    /// `+0x2278`. All at 1 m a frame.
    fn mode2(&mut self, dt: f32, difficulty: u32, target: Vec3, tower: Option<Mat4>, pod_world: impl Fn(u32) -> Option<Mat4>) -> Vec<StreamShot> {
        let mut out = Vec::new();
        self.timer -= dt;
        if self.timer < 0.0 {
            self.timer = 15.0;
            let pod = self.pod.min(5);
            // Pods 2 / 5: z 4.2 on Easy, else 0.8.
            let z = if difficulty == 0 { 4.2 } else { 0.8 };
            let (ahead, rest) = match pod {
                0 => (Vec3::new(3.0, 0.0, 10.0), [Vec3::new(3.8, 44.0, 6.8), Vec3::new(3.0, 72.0, 5.8), Vec3::new(2.0, 183.0, 5.8)]),
                1 => (Vec3::new(0.0, 0.0, 10.0), [Vec3::new(5.0, 63.0, 1.8), Vec3::new(5.0, 90.0, 0.8), Vec3::new(1.0, 183.0, 0.8)]),
                2 => (Vec3::new(-3.0, 0.0, 10.0), [Vec3::new(-2.8, 44.0, z + 1.0), Vec3::new(2.8, 74.0, z), Vec3::new(-2.0, 183.0, z)]),
                3 => (Vec3::new(3.0, 0.0, 8.0), [Vec3::new(5.8, 44.0, 4.8), Vec3::new(-5.0, 72.0, 3.8), Vec3::new(2.0, 183.0, 3.8)]),
                4 => (Vec3::new(0.0, 0.0, 8.0), [Vec3::new(0.0, 44.0, 3.8), Vec3::new(0.0, 72.0, 2.8), Vec3::new(-1.0, 183.0, 2.8)]),
                _ => (Vec3::new(-3.0, 0.0, 8.0), [Vec3::new(-2.0, 44.0, z + 1.0), Vec3::new(-5.0, 72.0, z), Vec3::new(2.0, 183.0, z)]),
            };
            if let Some(m) = pod_world(pod) {
                let points = points(m, ahead, tower, rest);
                // Pod 5's path is fitted only above Normal.
                let path = (pod != 5 || difficulty > 1).then(|| bezier_path(&points, 1.0));
                out.push(StreamShot { pod, speed: 1.0, range: RANGE, target, points, path });
            }
            self.pod = if self.pod + 1 > 5 { 0 } else { self.pod + 1 };
        }
        if difficulty > 0 {
            self.timer2 -= dt;
            if self.timer2 < 0.0 {
                self.timer2 = 8.0;
                // The launch pod is the (already advanced) `+0x2270`.
                let pod = self.pod.min(5);
                let rest = match self.pod2.min(5) {
                    0 => {
                        let a = self.lcg.range(5, 0) as f32 - 4.5;
                        let b = self.lcg.range(5, 0) as f32 - 4.0;
                        [Vec3::new(0.8, 44.0, 6.8), Vec3::new(a, 72.0, 5.8), Vec3::new(b, 183.0, 5.8)]
                    }
                    1 => {
                        let z = if difficulty == 1 { 6.3 } else { 0.8 };
                        [Vec3::new(-5.7, 63.0, z + 1.0), Vec3::new(-5.7, 90.0, z), Vec3::new(-5.7, 183.0, z)]
                    }
                    2 => {
                        let z = if difficulty == 1 { 8.3 } else { 0.8 };
                        [Vec3::new(-4.8, 44.0, z + 1.0), Vec3::new(-4.8, 74.0, z), Vec3::new(-4.8, 183.0, z)]
                    }
                    3 => [Vec3::new(-4.8, 44.0, 4.8), Vec3::new(-4.8, 72.0, -6.2), Vec3::new(-4.8, 183.0, -6.2)],
                    4 => [Vec3::new(2.0, 44.0, 3.8), Vec3::new(2.0, 72.0, -7.2), Vec3::new(-3.0, 183.0, -7.2)],
                    _ => [Vec3::new(-4.5, 44.0, 2.8), Vec3::new(-4.5, 72.0, -1.2), Vec3::new(-4.5, 183.0, -1.2)],
                };
                let ahead = match self.pod2.min(5) {
                    0 => Vec3::new(3.0, 0.0, 10.0),
                    1 => Vec3::new(0.0, 0.0, 10.0),
                    2 => Vec3::new(-3.0, 0.0, 10.0),
                    3 => Vec3::new(3.0, 0.0, 8.0),
                    4 => Vec3::new(0.0, 0.0, 8.0),
                    _ => Vec3::new(-3.0, 0.0, 8.0),
                };
                if let Some(m) = pod_world(pod) {
                    let points = points(m, ahead, tower, rest);
                    out.push(StreamShot { pod, speed: 1.0, range: RANGE, target, points, path: Some(bezier_path(&points, 1.0)) });
                }
                self.pod2 = if self.pod2 + 1 > 5 { 0 } else { self.pod2 + 1 };
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_layout() {
        let pts = [Vec3::ZERO, Vec3::new(0.0, 0.0, 10.0), Vec3::new(0.0, 10.0, 10.0)];
        let p = bezier_path(&pts, 1.0);
        assert_eq!(p.len(), 7);
        // Segment 0: c2 = P1 + dir(P1 − P2) = (0, −1, 10); c1 toward it.
        assert!((p[2] - Vec3::new(0.0, -1.0, 10.0)).length() < 1e-5);
        assert!((p[1] - (Vec3::new(0.0, -1.0, 10.0)).normalize()).length() < 1e-5);
        // The last segment: c2 = P2 + dir(P1 − P2).
        assert!((p[5] - Vec3::new(0.0, 9.0, 10.0)).length() < 1e-5);
        assert_eq!(bezier_point(&p, 0.0), Vec3::ZERO);
        assert!((bezier_point(&p, 1.0) - pts[2]).length() < 1e-3);
    }

    #[test]
    fn callers_set_the_exes_state() {
        // `0x0054AAD0`'s stream part, `0x005483F0`, and the stop of `0x0054A690`.
        let mut s = Stream { timer: 9.0, pod: 4, timer2: 3.0, pod2: 1, ..Stream::default() };
        s.start1();
        assert_eq!((s.mode, s.timer, s.pod), (1, 0.0, 0));
        s.timer = 7.0;
        s.pod = 2;
        s.start2();
        assert_eq!((s.mode, s.timer, s.pod, s.timer2, s.pod2), (2, 0.0, 0, 0.0, 3));
        s.stop();
        assert_eq!((s.mode, s.pod), (0, 0));
    }

    #[test]
    fn tower_frame_moves_path_points() {
        let m = Mat4::from_translation(Vec3::new(100.0, 0.0, 0.0));
        assert_eq!(tower_point(Some(m), Vec3::new(1.0, 2.0, 3.0)), Vec3::new(101.0, 2.0, 3.0));
        assert_eq!(tower_point(None, Vec3::ONE), Vec3::ONE);
    }

    #[test]
    fn mode1_timing() {
        let mut s = Stream::default();
        s.start1();
        let mut shots = Vec::new();
        for f in 0..200 {
            for sh in s.tick(1.0, 2, Vec3::ZERO, None, |_| Some(Mat4::IDENTITY)) {
                shots.push((f, sh.pod, sh.speed));
            }
        }
        // Pods 0..5 at frames 0, 6, 12, 43, 44, 45, then pod 0 after 61.
        let frames: Vec<i32> = shots.iter().take(7).map(|s| s.0).collect();
        assert_eq!(frames, [0, 6, 12, 43, 44, 45, 106]);
        assert_eq!(shots[5].2, 0.3);
    }

    #[test]
    fn mode2_second_timer() {
        let mut s = Stream::default();
        s.start2();
        let easy: usize = (0..60).map(|_| s.tick(1.0, 0, Vec3::ZERO, None, |_| Some(Mat4::IDENTITY)).len()).sum();
        let mut s = Stream::default();
        s.start2();
        let hard: Vec<StreamShot> = (0..60).flat_map(|_| s.tick(1.0, 2, Vec3::ZERO, None, |_| Some(Mat4::IDENTITY))).collect();
        assert_eq!(easy, 4);
        assert!(hard.len() > easy);
        // The first second shot uses path 3 from the advanced pod 1.
        assert_eq!(hard[1].pod, 1);
        assert_eq!(hard[1].points[2], Vec3::new(-4.8, 44.0, 4.8));
    }
}
