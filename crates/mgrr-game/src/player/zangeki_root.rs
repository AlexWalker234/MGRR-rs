//! The Blade Mode root state (`Zangeki`) enter: the context fields it resets and
//! the camera / velocity requests, as a pure function for `Controller::zangeki_enter`.

/// The Zangeki context fields the root enter writes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ZangekiRootCtx {
    /// `+0x504` input-held flag.
    pub f504: u32,
    /// `+0x508`.
    pub f508: f32,
    /// `+0x3F4`.
    pub f3f4: u32,
    /// `+0x564`.
    pub f564: u32,
    /// `+0x570`.
    pub f570: u32,
}

/// What the root enter asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ZangekiRootOut {
    /// Run the Blade Mode aim `0x00BD7640` ([`super::blade_aim::blade_aim`]).
    pub aim: bool,
    /// Raiden's velocity `+0x890..+0x898` cleared.
    pub clear_velocity: bool,
    /// The camera (an `Et0006`, RTTI `DAT_01B35260`) takes mode 0 (`0x005CA1A0(0)`).
    pub camera_mode0: bool,
}

/// Original: 0x00BE5120 (Zangeki root enter)
///
/// Only on the first entry (node `+0x20` = 0): the aim, `+0x504` = 1 (the exe first
/// tests the right stick `+0x3BD4` / `+0x3BD8` × 0.001 against 0.1 but then sets 1
/// either way), node `+0x48` = 30 and `+0x508` = 30, `+0x3F4` = 1, `+0x564` /
/// `+0x570` = 0, the velocity cleared and, with a slow mode (`+0x528`) and an Et0006
/// camera, camera mode 0. The base enter `0x00D82220` always follows (the caller's).
pub fn zangeki_root_enter(
    first: bool,
    stick: (f32, f32),
    slow_mode: bool,
    camera_is_et0006: bool,
    node_f48: &mut f32,
    ctx: &mut ZangekiRootCtx,
) -> ZangekiRootOut {
    if !first {
        return ZangekiRootOut::default();
    }
    ctx.f504 = 0;
    let (x, y) = (stick.0 * 0.001, 0.001 * stick.1);
    if (y * y + x * x).sqrt() > 0.1 {
        ctx.f504 = 1;
    }
    *node_f48 = 30.0;
    ctx.f504 = 1;
    ctx.f508 = 30.0;
    ctx.f3f4 = 1;
    ctx.f564 = 0;
    ctx.f570 = 0;
    ZangekiRootOut { aim: true, clear_velocity: true, camera_mode0: slow_mode && camera_is_et0006 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_entry_resets_context() {
        let mut ctx = ZangekiRootCtx { f564: 7, f570: 8, ..Default::default() };
        let mut f48 = 0.0;
        let o = zangeki_root_enter(true, (0.0, 0.0), true, true, &mut f48, &mut ctx);
        assert_eq!(ctx, ZangekiRootCtx { f504: 1, f508: 30.0, f3f4: 1, f564: 0, f570: 0 });
        assert_eq!(f48, 30.0);
        assert_eq!(o, ZangekiRootOut { aim: true, clear_velocity: true, camera_mode0: true });
        let o = zangeki_root_enter(true, (200.0, 0.0), false, true, &mut f48, &mut ctx);
        assert!(!o.camera_mode0);
        let mut ctx2 = ZangekiRootCtx::default();
        assert_eq!(zangeki_root_enter(false, (0.0, 0.0), true, true, &mut f48, &mut ctx2), ZangekiRootOut::default());
        assert_eq!(ctx2, ZangekiRootCtx::default());
    }
}
