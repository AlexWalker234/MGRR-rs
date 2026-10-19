//! Raiden's parry / view target gathering (`0x00BE9E40`) and the view ray
//! (`0x00BEA700`).
//!
//! The engine queries (the cone pick `0x00C25110`, the cone collector
//! `0x00A93220`, the lock-on parts collector `0x00C4D5F0`, the Havok sphere
//! cast `0x0090EEA0`) are the caller's; this module holds their exe
//! arguments and the list rules applied to their results.

/// The cone pick `0x00C25110` (with `+0x2570`): half-angle (60°) and range.
pub const PICK_CONE: (f32, f32) = (1.047_197_6, 40.0);
/// The collector `0x00A93220` after the pick (with `+0x2570`): 80°, 40.
pub const NEAR_CONE: (f32, f32) = (1.396_263_4, 40.0);
/// The lock-on parts and entity collectors with `+0x2598`: π, 40.
pub const WIDE_CONE: (f32, f32) = (std::f32::consts::PI, 40.0);
/// Each collector's capacity (`lib::StaticArray<.., 32>`).
pub const COLLECT_MAX: usize = 32;

/// The target list at `+0x1044` (begin), `+0x1048` (capacity), `+0x104C`
/// (count). `None` is an empty entry (the exe appends those too from the
/// first two passes).
#[derive(Debug, Clone, PartialEq)]
pub struct TargetList<T> {
    pub items: Vec<Option<T>>,
    pub capacity: usize,
}

impl<T: Copy + PartialEq> TargetList<T> {
    pub fn new(capacity: usize) -> Self {
        Self { items: Vec::new(), capacity }
    }

    fn contains(&self, t: T) -> bool {
        self.items.iter().any(|x| *x == Some(t))
    }

    /// Appends `t` unless it is already there (a `None` is never "there")
    /// while the count is under the capacity.
    fn add(&mut self, t: Option<T>) {
        if let Some(v) = t {
            if self.contains(v) {
                return;
            }
        }
        if self.items.len() < self.capacity {
            self.items.push(t);
        }
    }
}

/// The results of the engine queries `0x00BE9E40` runs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Gathered<T> {
    /// With `+0x2570`: the cone pick's hit and whether `0x00BC4610(hit)` is 0.
    pub pick: Option<(T, bool)>,
    /// With `+0x2570`: the 80° collector's entities.
    pub near: Vec<Option<T>>,
    /// With `+0x2598`: the lock-on parts' objects, then the π collector's.
    pub parts: Vec<Option<T>>,
    pub wide: Vec<Option<T>>,
}

/// Original: 0x00BE9E40 (Raiden: gather parry targets) -- the list is not
/// cleared; with `+0x2570` the pick is kept as the current target (returned)
/// and the 80° entities are added, with `+0x2598` the lock-on parts' objects
/// and the π entities (skipping empty ones in that last pass).
pub fn gather<T: Copy + PartialEq>(
    list: &mut TargetList<T>,
    has_2570: bool,
    has_2598: bool,
    g: &Gathered<T>,
) -> Option<T> {
    let mut current = None;
    if has_2570 {
        if let Some((t, true)) = g.pick {
            current = Some(t);
        }
        for t in &g.near {
            list.add(*t);
        }
    }
    if has_2598 {
        for t in &g.parts {
            list.add(*t);
        }
        for t in g.wide.iter().flatten() {
            list.add(Some(*t));
        }
    }
    current
}

/// The view ray's sphere cast: radius and the filter's low byte (the high
/// half is `0x009F8B40()`), named "Pl0000 ViewRay".
pub const VIEW_RAY_RADIUS: f32 = 0.3;
pub const VIEW_RAY_LAYER: u32 = 6;

/// Original: 0x00BEA700 (Raiden: view ray blocked) -- `cast` is the sphere
/// cast's result (non-zero: hit), `owners` the first hit's two body owners
/// (`0x008F7780`); hitting `ignore` itself does not count.
pub fn view_ray_blocked<T: Copy + PartialEq>(cast: i32, owners: [Option<T>; 2], ignore: Option<T>) -> i32 {
    if cast != 0 {
        if let Some(i) = ignore {
            if owners.iter().any(|o| *o == Some(i)) {
                return 0;
            }
        }
    }
    cast
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gather_dedups_and_caps() {
        let mut l = TargetList::new(4);
        l.items.push(Some(7u32));
        let g = Gathered {
            pick: Some((9, true)),
            near: vec![Some(7), Some(1), None],
            parts: vec![Some(1), Some(2)],
            wide: vec![None, Some(3), Some(4)],
        };
        assert_eq!(gather(&mut l, true, true, &g), Some(9));
        assert_eq!(l.items, vec![Some(7), Some(1), None, Some(2)]);
        let mut l = TargetList::new(8);
        assert_eq!(gather(&mut l, false, true, &g), None);
        assert_eq!(l.items, vec![Some(1), Some(2), Some(3), Some(4)]);
        let g = Gathered { pick: Some((9, false)), ..g };
        assert_eq!(gather(&mut l, true, false, &g), None);
        assert_eq!(PICK_CONE.0.to_degrees().round(), 60.0);
        assert_eq!(NEAR_CONE.0.to_degrees().round(), 80.0);
        assert_eq!((WIDE_CONE.1, COLLECT_MAX), (40.0, 32));
    }

    #[test]
    fn view_ray_ignores_its_target() {
        assert_eq!(view_ray_blocked(1, [Some(5u32), None], Some(5)), 0);
        assert_eq!(view_ray_blocked(1, [None, Some(5u32)], Some(5)), 0);
        assert_eq!(view_ray_blocked(1, [Some(4u32), None], Some(5)), 1);
        assert_eq!(view_ray_blocked(1, [Some(4u32), None], None), 1);
        assert_eq!(view_ray_blocked(0, [Some(5u32), None], Some(5)), 0);
        assert_eq!((VIEW_RAY_RADIUS, VIEW_RAY_LAYER), (0.3, 6));
    }
}
