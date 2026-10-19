//! The enemy lock-on parts list (`cLockonPartsList`: data `+8`, count
//! `+0x0C`, capacity `+0x10`, entries of 0x30 bytes) and the enemy's
//! off-screen timer.
//!
//! Engine reads (node matrices, the screen projection `0x00D9FA80`, the
//! screen size `0x00F98A90` / `0x00F98AA0`, the yaw helpers) come in through
//! [`PickView`]; node pointers are opaque ids.

use bevy::math::{Vec2, Vec3, Vec4};

/// `+6` screen bits written by the pick.
pub mod screen {
    /// The part projects inside the window.
    pub const ON_SCREEN: u16 = 1;
    /// The player stands inside the part's height window.
    pub const IN_HEIGHT: u16 = 2;
}

/// One part (0x30 bytes).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LockonEntry {
    /// `+0`: the bone / node (an opaque id; 0 is none).
    pub node: u32,
    /// `+4`: bit 0 = the near bonus applies.
    pub flags: u16,
    /// `+6`: [`screen`] bits.
    pub screen: u16,
    /// `+8`.
    pub id: i32,
    /// `+0x0C..+0x18`: the offset in the node's frame.
    pub offset: Vec3,
    /// `+0x18`.
    pub priority: i32,
    /// `+0x1C`.
    pub enabled: bool,
    /// `+0x20` / `+0x24`: the height window (both 0 = none).
    pub lo: f32,
    pub hi: f32,
    /// `+0x28`.
    pub word_28: u16,
    /// `+0x2A`: the priority bonus inside `radius`.
    pub bonus: i16,
    /// `+0x2C`.
    pub radius: f32,
}

/// What the pick reads from the engine.
pub struct PickView<'a> {
    /// The screen centre (`width · 0.5`, `height · 0.5`).
    pub centre: Vec2,
    /// `0x00D9FA80`: screen x, y, depth, w.
    pub project: &'a dyn Fn(Vec3) -> Vec4,
    /// The node's matrix applied to the offset as a normal, plus the node's
    /// position (`+0x10` matrix, `+0x40` position).
    pub world: &'a dyn Fn(u32, Vec3) -> Vec3,
    /// The node position `+0x40..+0x4C` (the fallback result).
    pub node_pos: &'a dyn Fn(u32) -> Vec4,
    /// `0x00A7C8A0` + `0x009F8C60`: the yaw of a world point.
    pub yaw: &'a dyn Fn(Vec3) -> f32,
}

/// The pick's yaw window: skip parts whose yaw is more than `max` from
/// `dir`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct YawWindow {
    pub dir: f32,
    pub max: f32,
}

/// The pick's result.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pick {
    /// The entry index, or -1.
    pub index: i32,
    /// The picked node (0 = none).
    pub node: u32,
    /// The part's offset with w = 1 (xyz 0 for the node fallback, w left).
    pub offset: Vec4,
    /// The part's world position (w left as the caller had it).
    pub pos: Vec4,
}

/// `0x00DDBA30`: an angle wrapped into -π..π.
fn wrap(a: f32) -> f32 {
    let t = std::f32::consts::TAU;
    let mut a = a;
    while a < -std::f32::consts::PI {
        a += t;
    }
    while a > std::f32::consts::PI {
        a -= t;
    }
    a
}

/// The parts list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LockonPartsList {
    pub entries: Vec<LockonEntry>,
}

impl LockonPartsList {
    fn find(&mut self, node: u32) -> Option<&mut LockonEntry> {
        self.entries.iter_mut().find(|e| e.node == node)
    }

    /// Sets `+0x1C` of the first part on `node`.
    ///
    /// Original: 0x00A85150
    pub fn set_enabled(&mut self, node: u32, on: bool) {
        if let Some(e) = self.find(node) {
            e.enabled = on;
        }
    }

    /// Gives the first part on `node` the near bonus: flag bit 0, `+0x2A`
    /// and `+0x2C`.
    ///
    /// Original: 0x00A852E0
    pub fn set_bonus(&mut self, node: u32, bonus: i16, radius: f32) {
        if let Some(e) = self.find(node) {
            e.flags |= 1;
            e.bonus = bonus;
            e.radius = radius;
        }
    }

    /// Adds a part unless `node` already has one; the array grows by
    /// `0x0100A290` when full. Enabled, no flags, no bonus.
    ///
    /// Original: 0x00A889E0
    pub fn add(&mut self, node: u32, id: i32, lo: f32, hi: f32, offset: Vec3, priority: i32) {
        if self.entries.iter().any(|e| e.node == node) {
            return;
        }
        self.entries.push(LockonEntry {
            node,
            flags: 0,
            // DEVIATION: the exe stores an uninitialised stack word here; the pick
            // clears `+6` before it reads it.
            screen: 0,
            id,
            offset,
            priority,
            enabled: true,
            lo,
            hi,
            word_28: 0,
            bonus: 0,
            radius: 0.0,
        });
    }

    /// The destructor (`0x00A87DC0`, then the free when bit 0 of the
    /// argument is set): the parts are dropped.
    ///
    /// Original: 0x00A88880
    pub fn destroy(&mut self) {
        self.entries = Vec::new();
    }

    /// The pick with a yaw window.
    ///
    /// Original: 0x00A866A0
    pub fn pick(&mut self, v: &PickView, player: Vec3, half: Vec2, yaw: Option<YawWindow>, pos: Vec4, offset: Vec4) -> Pick {
        self.pick_inner(v, player, half, yaw, pos, offset)
    }

    /// The pick without the yaw window.
    ///
    /// Original: 0x00A86B20
    pub fn pick_any(&mut self, v: &PickView, player: Vec3, half: Vec2, pos: Vec4, offset: Vec4) -> Pick {
        self.pick_inner(v, player, half, None, pos, offset)
    }

    /// Pass 1 marks the enabled parts projecting in front of the camera
    /// strictly inside the centre ± `half` window (and the height window);
    /// with none, no pick. Pass 2 takes, among those (and inside the yaw
    /// window), the part with the highest priority (plus the bonus inside
    /// its radius), the nearer on ties; a strictly higher priority also wins
    /// when farther.
    fn pick_inner(&mut self, v: &PickView, player: Vec3, half: Vec2, yaw: Option<YawWindow>, pos: Vec4, offset: Vec4) -> Pick {
        let c = v.centre;
        let inside = |s: Vec4| s.w > 1.0 && c.x - half.x < s.x && s.x < half.x + c.x && c.y - half.y < s.y && s.y < half.y + c.y;
        let mut any = false;
        for e in self.entries.iter_mut().filter(|e| e.enabled) {
            e.screen = 0;
            let w = (v.world)(e.node, e.offset);
            if inside((v.project)(w)) {
                e.screen |= screen::ON_SCREEN;
                any = true;
            }
            if (e.lo != 0.0 || e.hi != 0.0) && player.y < e.lo + w.y && e.hi + w.y <= player.y {
                e.screen |= screen::IN_HEIGHT;
            }
        }
        let none = Pick { index: -1, node: 0, offset, pos };
        if !any {
            return none;
        }
        let mut node = 0;
        let mut best_d2 = 1_000_000.0f32;
        let mut best_prio = -1;
        let mut idx = -1i32;
        for (i, e) in self.entries.iter().enumerate() {
            if !e.enabled {
                continue;
            }
            let w = (v.world)(e.node, e.offset);
            if !inside((v.project)(w)) {
                continue;
            }
            if let Some(y) = yaw {
                if wrap((v.yaw)(w) - y.dir).abs() > y.max {
                    continue;
                }
            }
            let d2 = (player - w).length_squared();
            let mut prio = e.priority;
            if e.flags & 1 != 0 && d2 < e.radius * e.radius {
                prio += e.bonus as i32;
            }
            if best_prio <= prio {
                let higher = best_prio < prio && e.screen & screen::ON_SCREEN != 0;
                if d2 < best_d2 || higher {
                    node = e.node;
                    idx = i as i32;
                    best_d2 = d2;
                    best_prio = prio;
                }
            }
        }
        if idx >= 0 {
            let e = &self.entries[idx as usize];
            let w = (v.world)(e.node, e.offset);
            return Pick { index: idx, node, offset: e.offset.extend(1.0), pos: w.extend(pos.w) };
        }
        // Not reachable (a node is only taken with its index); kept as the
        // exe has it.
        if node != 0 {
            return Pick { index: -1, node, offset: Vec4::new(0.0, 0.0, 0.0, offset.w), pos: (v.node_pos)(node) };
        }
        Pick { node, ..none }
    }
}

/// What the off-screen timer reads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OffscreenInput {
    /// `DAT_01BEA060`.
    pub debug: u32,
    /// `0x00AC82F0()`: Raiden is in Blade Mode.
    pub blade_mode: bool,
    /// `0x00A12210(0)`'s `+0x40` projected (`0x00D9FA80`), when it exists.
    pub projected: Option<Vec4>,
    /// The screen size (`0x00F98A90`, `0x00F98AA0`).
    pub screen: Vec2,
    /// `0x00E049B0` (after `0x00A92FB0`): the frame time.
    pub dt: f32,
}

/// The enemy's off-screen timer (`+0xBD0`): true when a debug bit
/// (0x2000000, 0x40000000, 0x8000000) is up; false in Blade Mode; a target
/// projecting in front of the camera strictly inside the screen clears the
/// timer (false); otherwise the frame time is added and the timer is
/// compared with `limit`.
///
/// Original: 0x00AC87B0
pub fn offscreen_timer(timer: &mut f32, i: OffscreenInput, limit: f32) -> bool {
    if i.debug & (0x0200_0000 | 0x4000_0000 | 0x0800_0000) != 0 {
        return true;
    }
    if i.blade_mode {
        return false;
    }
    if let Some(s) = i.projected {
        let c = i.screen * 0.5;
        if s.w > 1.0 && c.x - c.x < s.x && s.x < c.x + c.x && c.y - c.y < s.y && s.y < c.y + c.y {
            *timer = 0.0;
            return false;
        }
    }
    *timer += i.dt;
    *timer >= limit
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view<'a>(project: &'a dyn Fn(Vec3) -> Vec4, world: &'a dyn Fn(u32, Vec3) -> Vec3, node_pos: &'a dyn Fn(u32) -> Vec4, yaw: &'a dyn Fn(Vec3) -> f32) -> PickView<'a> {
        PickView { centre: Vec2::new(100.0, 100.0), project, world, node_pos, yaw }
    }

    #[test]
    fn add_set_and_destroy() {
        let mut l = LockonPartsList::default();
        l.add(7, 1, 0.0, 0.0, Vec3::X, 3);
        l.add(7, 2, 0.0, 0.0, Vec3::Y, 9);
        assert_eq!(l.entries.len(), 1, "a node is added once");
        assert!(l.entries[0].enabled);
        l.set_enabled(7, false);
        assert!(!l.entries[0].enabled);
        l.set_bonus(7, 5, 2.0);
        assert_eq!((l.entries[0].flags, l.entries[0].bonus, l.entries[0].radius), (1, 5, 2.0));
        l.set_bonus(8, 1, 1.0);
        l.destroy();
        assert!(l.entries.is_empty());
    }

    #[test]
    fn pick_prefers_priority_then_distance() {
        // Screen x = world x + 100, y = world z + 100, always in front.
        let project = |p: Vec3| Vec4::new(p.x + 100.0, p.z + 100.0, 0.5, 2.0);
        let world = |n: u32, o: Vec3| Vec3::new(n as f32 * 10.0, 0.0, 0.0) + o;
        let node_pos = |_: u32| Vec4::ZERO;
        let yaw = |p: Vec3| p.x.atan2(p.z);
        let v = view(&project, &world, &node_pos, &yaw);
        let half = Vec2::new(50.0, 50.0);
        let mut l = LockonPartsList::default();
        l.add(1, 0, 0.0, 0.0, Vec3::ZERO, 0);
        l.add(2, 0, 0.0, 0.0, Vec3::ZERO, 0);
        l.add(9, 0, 0.0, 0.0, Vec3::ZERO, 5); // x = 90, off screen
        let p = l.pick_any(&v, Vec3::new(25.0, 0.0, 0.0), half, Vec4::ZERO, Vec4::ZERO);
        assert_eq!((p.index, p.node), (1, 2), "the nearer of equal priorities");
        assert_eq!(p.pos, Vec4::new(20.0, 0.0, 0.0, 0.0));
        assert_eq!(p.offset, Vec4::new(0.0, 0.0, 0.0, 1.0));
        l.entries[0].priority = 1;
        let p = l.pick_any(&v, Vec3::new(25.0, 0.0, 0.0), half, Vec4::ZERO, Vec4::ZERO);
        assert_eq!(p.node, 1, "a higher priority wins when farther");
        // The bonus inside the radius lifts node 2 above node 1.
        l.set_bonus(2, 2, 10.0);
        let p = l.pick_any(&v, Vec3::new(25.0, 0.0, 0.0), half, Vec4::ZERO, Vec4::ZERO);
        assert_eq!(p.node, 2);
        assert_eq!(l.entries[2].screen, 0);
        assert_eq!(l.entries[0].screen, screen::ON_SCREEN);
        // The yaw window (yaw of x = 10 / 20 at z = 0 is π/2) drops all.
        let p = l.pick(&v, Vec3::ZERO, half, Some(YawWindow { dir: 0.0, max: 0.5 }), Vec4::ZERO, Vec4::ZERO);
        assert_eq!((p.index, p.node), (-1, 0));
        // Nothing on screen: no pick.
        let p = l.pick_any(&v, Vec3::ZERO, Vec2::new(1.0, 1.0), Vec4::ONE, Vec4::ONE);
        assert_eq!((p.index, p.node, p.pos), (-1, 0, Vec4::ONE));
    }

    #[test]
    fn height_window_bit() {
        let project = |p: Vec3| Vec4::new(p.x + 100.0, p.z + 100.0, 0.5, 2.0);
        let world = |_: u32, o: Vec3| o;
        let node_pos = |_: u32| Vec4::ZERO;
        let yaw = |_: Vec3| 0.0;
        let v = view(&project, &world, &node_pos, &yaw);
        let mut l = LockonPartsList::default();
        l.add(1, 0, 5.0, -5.0, Vec3::ZERO, 0);
        l.pick_any(&v, Vec3::ZERO, Vec2::splat(50.0), Vec4::ZERO, Vec4::ZERO);
        assert_eq!(l.entries[0].screen, screen::ON_SCREEN | screen::IN_HEIGHT);
    }

    #[test]
    fn offscreen_timer_counts() {
        let mut t = 0.0;
        let mut i = OffscreenInput { debug: 0, blade_mode: false, projected: None, screen: Vec2::new(200.0, 100.0), dt: 1.0 };
        assert!(!offscreen_timer(&mut t, i, 2.0));
        assert!(offscreen_timer(&mut t, i, 2.0));
        i.projected = Some(Vec4::new(50.0, 50.0, 0.5, 2.0));
        assert!(!offscreen_timer(&mut t, i, 2.0));
        assert_eq!(t, 0.0);
        i.projected = Some(Vec4::new(250.0, 50.0, 0.5, 2.0));
        offscreen_timer(&mut t, i, 2.0);
        assert_eq!(t, 1.0);
        i.blade_mode = true;
        assert!(!offscreen_timer(&mut t, i, 0.0));
        i.debug = 0x0200_0000;
        assert!(offscreen_timer(&mut t, i, 9.0));
    }
}
