//! The soldiers' hearing and the search run's arrival / end rules
//! (`0x00C46EF0`, `0x00D92360`, `0x00B3FF10`, `0x00B40AF0`).
//!
//! Only what the exe shows is built. Not built: the noise sources' writers
//! (the manager at the enemy's `+0x4F0`, list at `+0x40`, 0x44-byte entries),
//! the run itself (navigation `0x00AA09C0`, `0x00A8D380`, the look units),
//! and the drop of the caution level (not in these functions: the stack's
//! entries are search kinds 2..5, and `0x00A88B50(4, 0)` only sets level 4).

use bevy::math::Vec3;

use super::caution::SearchStack;

/// A noise source (one 0x44-byte entry of the list at the manager's `+0x40`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoiseSource {
    /// `+0x10`.
    pub pos: Vec3,
    /// `+0x20`: moved per frame.
    pub vel: Vec3,
    /// `+0x30`.
    pub radius: f32,
}

/// The enemy's hearing sphere (`0x00A89560` passes 10.0).
pub const HEARING_RANGE: f32 = 10.0;

/// `0x00D92360`: a sphere of radius `r0 + r1` round the point `p` met by the
/// segment `a0 → a1` (the relative sweep; a quadratic whose roots must lie
/// in 0..1). A source that does not move (`a0 == a1`) never meets: the
/// exe returns 0 for a zero relative speed.
/// Original: 0x00D92360
pub fn sweep_hits_sphere(a0: Vec3, a1: Vec3, r0: f32, p: Vec3, r1: f32) -> bool {
    let d0 = p - a0;
    let v = (p - a1) - d0;
    let a = v.length_squared();
    if a == 0.0 {
        return false;
    }
    let b = v.dot(d0);
    let rr = r0 + r1;
    let disc = b * b - (d0.length_squared() - rr * rr) * a;
    if disc < 0.0 {
        return false;
    }
    let s = disc.sqrt();
    let t1 = (s - b) / a;
    let t2 = (-b - s) / a;
    (0.0..=1.0).contains(&t1) || (0.0..=1.0).contains(&t2)
}

/// `0x00C46EF0`: how many sources (not the listener's own) sweep through
/// the listener's `range` sphere over `frames` of motion (the exe's last
/// argument; `0x00A89560` passes 1.0, *inferred*: the decompiler dropped it).
/// Original: 0x00C46EF0
pub fn noise_count(sources: &[NoiseSource], listener: Vec3, range: f32, frames: f32) -> usize {
    sources.iter().filter(|s| sweep_hits_sphere(s.pos, s.pos + s.vel * frames, s.radius, listener, range)).count()
}

/// `0x00B3FF10`'s arrival test at the search point (stack top 2 or 5):
/// within 0.5 m (2.5 m for target kind 3), or facing it within 90° under
/// 1 m. `yaw_diff` is the bearing to the point minus the body's yaw, wrapped.
/// Original: 0x00B3FF10
pub fn arrived(dist2: f32, yaw_diff: f32, kind3: bool) -> bool {
    let r = if kind3 { 2.5 } else { 0.5 };
    dist2 <= r * r || (yaw_diff * yaw_diff < std::f32::consts::FRAC_PI_2 * std::f32::consts::FRAC_PI_2 && dist2 <= 1.0)
}

/// What arriving does with the stack (`0x00B3FF10`, after the pop
/// `0x00A87BA0`): the new top 3 runs the vtable `+0x34C` step; 4 sets the
/// caution row 4 (`0x00A88B50(4, 0)`), runs `+0x34C` and, with the unit
/// owner `+0xF64` set, the unit 0x23. Anything else only re-aims.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrival {
    Aim,
    Step,
    StepLevel4,
}

/// Pops the stack on arrival and says what follows.
/// Original: 0x00B3FF10
pub fn on_arrival(stack: &mut SearchStack) -> Arrival {
    stack.pop();
    match stack.top() {
        Some(3) => Arrival::Step,
        Some(4) => Arrival::StepLevel4,
        _ => Arrival::Aim,
    }
}

/// The search action's end (`0x00B40AF0`, its phase 3): the entries pushed
/// by the type `+0x1710` (`InitialRtn`): 1 → (4, 600) then (2, 600);
/// 2 → (3, 600) then (2, 600).
/// Original: 0x00B40AF0
pub fn push_end(stack: &mut SearchStack, initial_rtn: i32) {
    match initial_rtn {
        1 => {
            stack.push(4, 600.0);
            stack.push(2, 600.0);
        }
        2 => {
            stack.push(3, 600.0);
            stack.push(2, 600.0);
        }
        _ => {}
    }
}

/// The units of the search end: the look before (phase 0) `0x44B`
/// (`0x4` for type 1) and after (phase 2) `0x44C` (`0x24E`); the closing
/// action `0x13` (type 1) or `0x20005`; the second wait is 10 frames.
/// Original: 0x00B40AF0
pub fn end_units(initial_rtn: i32) -> (u32, u32, u32) {
    if initial_rtn == 1 { (0x4, 0x24E, 0x13) } else { (0x44B, 0x44C, 0x20005) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sweep_needs_motion() {
        let p = Vec3::ZERO;
        assert!(!sweep_hits_sphere(Vec3::new(5.0, 0.0, 0.0), Vec3::new(5.0, 0.0, 0.0), 0.0, p, 10.0));
        assert!(sweep_hits_sphere(Vec3::new(30.0, 0.0, 0.0), Vec3::new(5.0, 0.0, 0.0), 0.0, p, 10.0));
        assert!(!sweep_hits_sphere(Vec3::new(30.0, 0.0, 0.0), Vec3::new(20.0, 0.0, 0.0), 0.0, p, 10.0));
    }

    #[test]
    fn arrival_and_stack() {
        assert!(arrived(0.2, 3.0, false));
        assert!(!arrived(0.5, 3.0, false));
        assert!(arrived(0.9, 0.5, false));
        assert!(arrived(5.0, 3.0, true));
        let mut s = SearchStack::default();
        push_end(&mut s, 1);
        assert_eq!(s.top(), Some(2));
        assert_eq!(on_arrival(&mut s), Arrival::StepLevel4);
    }
}
