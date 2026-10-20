//! Motion-event glue of the `0x009312F0`..`0x009335E0` range: the custom
//! effect controller (`Animation::EspCtrlCustom` / `EspCtrlCustomImpl`),
//! the `SeTrack` sound decision, the effect attach work defaults and the
//! time group's seconds. The remaining rows of the range are empty slots,
//! stubs and forwarders (TSV `replaced`).

use bevy::math::Mat4;

/// Original: 0x009313F0 (the time group's `+0x7C` frames as seconds).
pub fn group_seconds(frames: f32) -> f32 {
    frames * 0.016_666_668
}

/// `EspCtrlCustomImpl`'s effect slots.
pub const ESP_SLOTS: usize = 8;

/// `EspCtrlCustomImpl` (`0x00932E50` constructor: eight effect slots, each
/// `0x00EAA060`; `0x00932EE0` destructor: each `0x00EAA9B0`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EspCtrlCustomImpl {
    pub slots: [Option<u32>; ESP_SLOTS],
}

impl EspCtrlCustomImpl {
    /// Original: 0x00932EC0 (+4): the slot block (`+0x10`) for an index
    /// above 8, else none — the exe's test is inverted against its eight
    /// slots, kept as is.
    pub fn slot_block(&self, index: i32) -> Option<&[Option<u32>; ESP_SLOTS]> {
        (index > 8).then_some(&self.slots)
    }
}

/// What a motion `SeTrack` event does (`0x00932F40`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeTrack {
    /// Flag 0x80: stop the resolved event.
    Stop,
    /// Post at the bone `+0x30`; with a foot (the first of flag bits 0..1)
    /// the `RigidAttrTypes` switch comes from that foot's ground contact
    /// (vfunc +0xF4 → `0x009CB9F0`).
    Post { foot: Option<u32> },
}

/// Original: 0x00932F40 (motion `SeTrack` sound) for the event flags `+0x34`.
pub fn se_track(flags: u32) -> SeTrack {
    if flags & 0x80 != 0 {
        return SeTrack::Stop;
    }
    SeTrack::Post { foot: (0..2).find(|b| flags & (1 << b) != 0) }
}

/// The effect attach work (`0x009335E0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectAttach {
    pub bone: u32,
    pub id: u32,
    pub flags: u32,
    pub matrix: Mat4,
}

impl Default for EffectAttach {
    /// Original: 0x009335E0 (bone 0xFFF, id 0xFFFF, identity matrix).
    fn default() -> Self {
        EffectAttach { bone: 0xFFF, id: 0xFFFF, flags: 0, matrix: Mat4::IDENTITY }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glue() {
        assert!((group_seconds(60.0) - 1.0).abs() < 1e-6);
        assert_eq!(se_track(0x81), SeTrack::Stop);
        assert_eq!(se_track(2), SeTrack::Post { foot: Some(1) });
        assert_eq!(se_track(4), SeTrack::Post { foot: None });
        assert!(EspCtrlCustomImpl::default().slot_block(9).is_some());
        assert!(EspCtrlCustomImpl::default().slot_block(3).is_none());
        assert_eq!(EffectAttach::default().bone, 0xFFF);
    }
}
