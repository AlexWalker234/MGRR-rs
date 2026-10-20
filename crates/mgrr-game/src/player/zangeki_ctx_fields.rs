//! The Zangeki context fields the root execute `0x00BD2570` counts and the
//! small writers around them: the slash exits' chain counters `+0x30C` /
//! `+0x314`, the root enter's `+0x504` / `+0x508` timer and `+0x3F4`,
//! Raiden's `+0x40C4` timer, the aim-yaw gate of Raiden's facing (`+0x378`)
//! and the jump Zandatsu's placement override `+0x360`.

use super::blade_states::ZangekiCtx;

/// Original: 0x00BB8640 (ZangekiTate exit, `+0x314` = 1), 0x00BB88D0
/// (ZangekiYoko exit, `+0x30C` = 1). Their `+0x2F8` = 0, motion stops,
/// `+0x3C0` = 0 and hit-stop restore stay with the port's slash flow.
pub fn slash_exit(ctx: &mut ZangekiCtx, yoko: bool) {
    if yoko {
        ctx.f30c = 1;
    } else {
        ctx.f314 = 1;
    }
}

/// Original: 0x00BF1210 (Zangeki enter, the counters): `+0x308..+0x314` = 0
/// (the line indices `+0x308` / `+0x310` are `Blade`'s).
pub fn zangeki_enter_counters(ctx: &mut ZangekiCtx) {
    ctx.f30c = 0;
    ctx.f314 = 0;
}

/// Original: 0x00BD2570 (the counter part after `0x00BBB500`): `+0x3F4` =
/// (`+0x564` < 2) at the top; `+0x314` / `+0x30C` −1 while non-zero;
/// while `+0x504` is set its timer `+0x508` −1 and, below 0, both 0.
pub fn root_counters(ctx: &mut ZangekiCtx) {
    ctx.root.f3f4 = (ctx.root.f564 < 2) as u32;
    if ctx.f314 != 0 {
        ctx.f314 -= 1;
    }
    if ctx.f30c != 0 {
        ctx.f30c -= 1;
    }
    if ctx.root.f504 != 0 {
        ctx.root.f508 -= 1.0;
        if ctx.root.f508 < 0.0 {
            ctx.root.f508 = 0.0;
            ctx.root.f504 = 0;
        }
    }
}

/// Original: 0x00BD2570 (the tail): Raiden's `+0x40C4` while above 0 loses
/// the world delta `0x00A93060` (the group's rate / 60); below 0 it is 0.
pub fn raiden_40c4_tick(t: &mut f32, world_dt: f32) {
    if *t > 0.0 {
        *t -= world_dt;
        if *t < 0.0 {
            *t = 0.0;
        }
    }
}

/// Raiden's kinds `+0x40C8` for which the root execute leaves his facing.
pub const FACE_KEEP_KINDS: [i32; 7] = [4, 9, 0xC, 0xF, 0xE, 0xD, 8];

/// Original: 0x00BD2570: with no Zandatsu started (`+0x2F4` = 0) and a kind
/// outside [`FACE_KEEP_KINDS`], Raiden's rotation (vtable `+0x84` /
/// `+0x88`) takes the aim yaw `+0x378` as its y (x / z kept).
pub fn faces_aim(f2f4: bool, kind_40c8: i32) -> bool {
    !f2f4 && !FACE_KEEP_KINDS.contains(&kind_40c8)
}

/// Original: 0x00BEF4C0 (the landing phase's first frame): a non-zero
/// context `+0x360` xyz is taken as Raiden's position (vtable `+0x7C`) in
/// place of the landing rays, and reset to (0, 0, 0, 1).
pub fn take_land_override(ctx: &mut ZangekiCtx) -> Option<[f32; 3]> {
    let [x, y, z, _] = ctx.f360;
    if x == 0.0 && y == 0.0 && z == 0.0 {
        return None;
    }
    ctx.f360 = [0.0, 0.0, 0.0, 1.0];
    Some([x, y, z])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctor_values() {
        let c = ZangekiCtx::new();
        assert_eq!((c.f5cc, c.f5d0, c.f574), (-1.0, 0.3, 2.6));
        assert_eq!(c.f360, [0.0, 0.0, 0.0, 1.0]);
        assert!(c.ev.f32c);
        assert_eq!((c.block.w102, c.block.w103, c.block.w11e), (-1, -1, 1));
        assert_eq!(f32::from_bits(c.block.w11c), 30f32.to_radians());
        assert_eq!((c.block.pairs[0].a[3], c.block.pairs[0].b[3], c.block.pairs[1].a[3], c.block.pairs[1].b[3]), (1.0, 1.0, 1.0, 0.0));
        assert_eq!(c.block.v124, [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn counters() {
        let mut c = ZangekiCtx::new();
        slash_exit(&mut c, true);
        slash_exit(&mut c, false);
        assert_eq!((c.f30c, c.f314), (1, 1));
        c.root.f504 = 1;
        c.root.f508 = 1.0;
        root_counters(&mut c);
        assert_eq!((c.f30c, c.f314, c.root.f504, c.root.f3f4), (0, 0, 1, 1));
        assert_eq!(c.root.f508, 0.0);
        root_counters(&mut c);
        assert_eq!((c.f30c, c.root.f504, c.root.f508), (0, 0, 0.0));
        c.f30c = 3;
        zangeki_enter_counters(&mut c);
        assert_eq!(c.f30c, 0);
        let mut t = 0.02;
        raiden_40c4_tick(&mut t, 1.0 / 60.0);
        assert!(t > 0.0);
        raiden_40c4_tick(&mut t, 1.0 / 60.0);
        assert_eq!(t, 0.0);
        assert!(faces_aim(false, 0) && faces_aim(false, 2) && !faces_aim(true, 0) && !faces_aim(false, 0xF));
        assert_eq!(take_land_override(&mut c), None);
        c.f360 = [1.0, 2.0, 3.0, 1.0];
        assert_eq!(take_land_override(&mut c), Some([1.0, 2.0, 3.0]));
        assert_eq!(c.f360, [0.0, 0.0, 0.0, 1.0]);
    }
}
