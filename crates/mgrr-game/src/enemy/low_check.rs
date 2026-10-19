//! The "Xcombo Low Check" sweep (`0x00C61BC0`): a layer-6 Havok sphere cast with an
//! all-hits collector. The cast itself (`0x0090EEA0`, filter `(0x009F8B40() << 16) | 6`)
//! is middleware and comes in as a closure.

use bevy::prelude::*;

/// The cast's name, passed to `0x0090EEA0` for the debug draw.
pub const LOW_CHECK_NAME: &str = "Xcombo Low Check";
/// The collision layer in the low 16 bits of the filter.
pub const LOW_CHECK_LAYER: u32 = 6;

/// Original: 0x00C61BC0 (Xcombo low check)
///
/// `true` = blocked. With no physics world (`DAT_01bea100` `vfunc 0x28(0)`) or no player
/// (`0x00A7C8A0`) it is blocked. Otherwise `cast(from, radius, dir)` sweeps and returns
/// `None` on a miss, else the owner (`0x008F7780`) of the first hit after the sort
/// `0x0112BCF0` (`None` inside when the hit's kind byte `+0x18` is neither 1 nor 2). The
/// sort and the owner test only run with `ignore` set: a first hit owned by `ignore`
/// counts as a miss.
pub fn xcombo_low_check(
    world: bool,
    player: bool,
    from: Vec3,
    radius: f32,
    dir: Vec3,
    ignore: Option<Entity>,
    cast: &mut dyn FnMut(Vec3, f32, Vec3) -> Option<Option<Entity>>,
) -> bool {
    if !world || !player {
        return true;
    }
    match cast(from, radius, dir) {
        None => false,
        Some(owner) => ignore.is_none() || owner != ignore,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_check_ignore_rule() {
        let e = Entity::from_raw_u32(7).unwrap();
        let f = Entity::from_raw_u32(8).unwrap();
        let mut hit = |o: Option<Entity>| move |_: Vec3, _: f32, _: Vec3| Some(o);
        assert!(xcombo_low_check(false, true, Vec3::ZERO, 0.1, Vec3::Z, None, &mut |_, _, _| None));
        assert!(!xcombo_low_check(true, true, Vec3::ZERO, 0.1, Vec3::Z, None, &mut |_, _, _| None));
        assert!(xcombo_low_check(true, true, Vec3::ZERO, 0.1, Vec3::Z, None, &mut hit(Some(e))));
        assert!(!xcombo_low_check(true, true, Vec3::ZERO, 0.1, Vec3::Z, Some(e), &mut hit(Some(e))));
        assert!(xcombo_low_check(true, true, Vec3::ZERO, 0.1, Vec3::Z, Some(e), &mut hit(Some(f))));
        assert!(xcombo_low_check(true, true, Vec3::ZERO, 0.1, Vec3::Z, Some(e), &mut hit(None)));
    }
}
