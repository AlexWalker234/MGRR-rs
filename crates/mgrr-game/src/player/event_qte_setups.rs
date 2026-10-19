//! The bare event-QTE set-ups of the `0x00BE2090` table (see the "Event-QTE
//! types" table in `docs/re/functions.md`). They place nothing and play no
//! unit; each only runs the common prologue:
//!
//! * the work (`param_2`, class `DAT_01BE9EF4`) and its owner (work `+0xC`,
//!   class `DAT_01BE9DB8`, Raiden) are cast;
//! * the `Et000d` handle at `0x01D61AB8` is resolved (`0x00A81330`); when it
//!   resolves, the state's `+0x30` = its object (`0x00A7C8A0`);
//! * with a target in `+0x30`, the work's `+0x534` = the handle at the
//!   target's `+0x4F0` object `+0x2C` (`0x00A7C7F0` / `0x00A7C960`);
//! * on Raiden's collision proxy (`+0x764`): `+0x1C0` = 0 (`0x008E0B70(0)`),
//!   cleared (`0x008E3C10`) and sub-layer 0x1F (`0x008E5C50(0x1F)`).
//!
//! The "keep yaw" group also stores Raiden's yaw (owner `vtable +0x84`, the
//! rotation's `+4`) in the state's `+0x1B4`.
//!
//! The two groups call the three proxy functions in a different order
//! (`+0x1C0` first vs. last); the three touch disjoint fields (`+0x1C0`;
//! `+0x168` / `+0x160` / `+0xD0` / `+0x10C` / `+0x120` / `+0x124`; `+0x110`),
//! so the order is kept but has no effect on the result.
//!
//! The proxy calls and the handle table are engine pieces the port does not
//! have for Raiden yet; they go through [`EventSetupHost`]. None of these
//! event types is raised in R-00 (R-00 raises 8 / 9 / 0x16 / 0x24), so there
//! is no caller.

/// The sub-layer the prologue selects on Raiden's proxy.
#[allow(dead_code)] // tested pure port; these event types are not raised in R-00
pub const SETUP_SUB_LAYER: u32 = 0x1F;

/// Engine calls the set-ups make (not available in the port; trait calls).
#[allow(dead_code)] // tested pure port; these event types are not raised in R-00
pub trait EventSetupHost {
    /// `0x00A81330` on `0x01D61AB8`, then `0x00A7C8A0`: the `Et000d` object, if alive.
    fn resolve_et000d(&mut self) -> Option<u32>;
    /// The handle at `target +0x4F0` object `+0x2C`.
    fn target_link_handle(&mut self, target: u32) -> u32;
    /// `0x008E0B70`: Raiden proxy `+0x1C0`.
    fn proxy_set_1c0(&mut self, value: u32);
    /// `0x008E3C10`: Raiden proxy cleared.
    fn proxy_clear(&mut self);
    /// `0x008E5C50`: Raiden proxy sub-layer.
    fn proxy_sub_layer(&mut self, layer: u32);
    /// Raiden `vtable +0x84` rotation, `+4` (yaw).
    fn raiden_yaw(&mut self) -> f32;
}

/// The fields the set-ups write.
#[allow(dead_code)] // tested pure port; these event types are not raised in R-00
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EventSetupState {
    /// State `+0x30`: the target object (0 = none). Kept when the handle
    /// does not resolve.
    pub target: u32,
    /// Work `+0x534`: the target's link handle.
    pub work_534: u32,
    /// State `+0x1B4`: the yaw kept by the "keep yaw" group.
    pub yaw_1b4: f32,
}

#[allow(dead_code)] // tested pure port; these event types are not raised in R-00
fn take_target<H: EventSetupHost>(s: &mut EventSetupState, host: &mut H) {
    if let Some(t) = host.resolve_et000d() {
        s.target = t;
    }
    if s.target != 0 {
        s.work_534 = host.target_link_handle(s.target);
    }
}

/// Original: 0x00BB3700 (event 0x23), 0x00BB3A90 (0xA), 0x00BB43B0 (0x12),
/// 0x00BB5240 (0x20), 0x00BB55E0 (any other type); all five are identical.
#[allow(dead_code)] // tested pure port; these event types are not raised in R-00
pub fn setup_bare<H: EventSetupHost>(s: &mut EventSetupState, host: &mut H) {
    take_target(s, host);
    host.proxy_set_1c0(0);
    host.proxy_clear();
    host.proxy_sub_layer(SETUP_SUB_LAYER);
}

/// Original: 0x00BB4560 (event 0x14), 0x00BB4630 (0x15), 0x00BB49C0 (0x19),
/// 0x00BB4BA0 (0x1A); all four are identical.
#[allow(dead_code)] // tested pure port; these event types are not raised in R-00
pub fn setup_keep_yaw<H: EventSetupHost>(s: &mut EventSetupState, host: &mut H) {
    take_target(s, host);
    host.proxy_clear();
    host.proxy_sub_layer(SETUP_SUB_LAYER);
    host.proxy_set_1c0(0);
    s.yaw_1b4 = host.raiden_yaw();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Host {
        et000d: Option<u32>,
        link: u32,
        calls: Vec<&'static str>,
        c1c0: Option<u32>,
        layer: Option<u32>,
        yaw: f32,
    }

    impl EventSetupHost for Host {
        fn resolve_et000d(&mut self) -> Option<u32> {
            self.et000d
        }
        fn target_link_handle(&mut self, _target: u32) -> u32 {
            self.calls.push("link");
            self.link
        }
        fn proxy_set_1c0(&mut self, value: u32) {
            self.calls.push("1c0");
            self.c1c0 = Some(value);
        }
        fn proxy_clear(&mut self) {
            self.calls.push("clear");
        }
        fn proxy_sub_layer(&mut self, layer: u32) {
            self.calls.push("layer");
            self.layer = Some(layer);
        }
        fn raiden_yaw(&mut self) -> f32 {
            self.yaw
        }
    }

    #[test]
    fn bare_takes_target_and_link() {
        let mut h = Host { et000d: Some(0x1234), link: 0x55, ..Default::default() };
        let mut s = EventSetupState { yaw_1b4: 9.0, ..Default::default() };
        setup_bare(&mut s, &mut h);
        assert_eq!(s.target, 0x1234);
        assert_eq!(s.work_534, 0x55);
        assert_eq!(s.yaw_1b4, 9.0);
        assert_eq!(h.calls, ["link", "1c0", "clear", "layer"]);
        assert_eq!(h.c1c0, Some(0));
        assert_eq!(h.layer, Some(0x1F));
    }

    #[test]
    fn bare_keeps_old_target_when_unresolved() {
        let mut h = Host { link: 7, ..Default::default() };
        let mut s = EventSetupState { target: 0x99, ..Default::default() };
        setup_bare(&mut s, &mut h);
        assert_eq!(s.target, 0x99);
        assert_eq!(s.work_534, 7);
    }

    #[test]
    fn bare_no_target_no_link() {
        let mut h = Host { link: 7, ..Default::default() };
        let mut s = EventSetupState { work_534: 3, ..Default::default() };
        setup_bare(&mut s, &mut h);
        assert_eq!(s.work_534, 3);
        assert_eq!(h.calls, ["1c0", "clear", "layer"]);
    }

    #[test]
    fn keep_yaw_stores_yaw_and_order() {
        let mut h = Host { et000d: Some(1), link: 2, yaw: 1.25, ..Default::default() };
        let mut s = EventSetupState::default();
        setup_keep_yaw(&mut s, &mut h);
        assert_eq!(s, EventSetupState { target: 1, work_534: 2, yaw_1b4: 1.25 });
        assert_eq!(h.calls, ["link", "clear", "layer", "1c0"]);
        assert_eq!(h.c1c0, Some(0));
        assert_eq!(h.layer, Some(0x1F));
    }
}
