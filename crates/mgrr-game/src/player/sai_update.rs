//! Sai (thrown weapon) per-frame update: `0x00BEC5A0`.

use super::thrown_weapon::ThrownWeapon;

/// Which phase handler the update dispatches to (switch on `+0x618`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaiPhaseCall {
    /// 0: `0x00BDC120`.
    Bdc120,
    /// 1: `0x00BDC370`.
    Bdc370,
    /// 2: `0x00B90050`.
    B90050,
    /// 3: `0x00BA5E90`.
    Ba5e90,
}

/// Original: 0x00BEC5A0 (Sai weapon update)
///
/// `0x00A92FB0` runs first, then the frame step (`0x00E049B0`, passed in as
/// `frame_dt`) is stored at `+0xB74`; `0x00AA9D00` and vtable `+0x64` follow (engine
/// calls the caller performs), `+0x988` is cleared and `+0x618` picks the handler.
/// Any other value calls nothing.
pub fn sai_update(w: &mut ThrownWeapon, state_618: u32, frame_dt: f32) -> Option<SaiPhaseCall> {
    w.dt = frame_dt;
    w.f988 = 0;
    match state_618 {
        0 => Some(SaiPhaseCall::Bdc120),
        1 => Some(SaiPhaseCall::Bdc370),
        2 => Some(SaiPhaseCall::B90050),
        3 => Some(SaiPhaseCall::Ba5e90),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatch_and_fields() {
        let mut w = ThrownWeapon { f988: 7, ..Default::default() };
        assert_eq!(sai_update(&mut w, 2, 0.5), Some(SaiPhaseCall::B90050));
        assert_eq!(w.dt, 0.5);
        assert_eq!(w.f988, 0);
        assert_eq!(sai_update(&mut w, 0, 1.0), Some(SaiPhaseCall::Bdc120));
        assert_eq!(sai_update(&mut w, 1, 1.0), Some(SaiPhaseCall::Bdc370));
        assert_eq!(sai_update(&mut w, 3, 1.0), Some(SaiPhaseCall::Ba5e90));
        assert_eq!(sai_update(&mut w, 4, 1.0), None);
    }
}
