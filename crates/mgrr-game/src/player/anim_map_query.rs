//! The animation map's in-memory record list and its id queries
//! (`Engine: Motion player / animation`, 0x008D7570..0x008D8050).
//!
//! The behaviour keeps a pointer to the loaded map (`+0x75C`); the map holds
//! the record array at `+4` and the record count at `+8`. Each record is 0x3C
//! bytes (15 words) and is found by a linear search on its id word `+0`. The
//! exe does not check for a missing id: the queries read through a null
//! record (the slot query 0x008D7D70 returns the address 8). Here a missing
//! id is `None`.
//!
//! The record words follow the `<unit>` children of `*_animationMap.bxm` in
//! order (see [`super::motion::AnimationMap`]).

use super::motion::{AnimUnit, AnimationMap};
use crate::obj_base_aa::MotionInfo;

/// Seconds per frame (`DAT_0163BB98`, 1 / 60).
pub const SECONDS_PER_FRAME: f32 = 0.016_666_668;

/// One 0x3C-byte animation map record.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AnimMapEntry {
    /// `+0x00`: id.
    pub id: u32,
    /// `+0x04`: the `other` object id (−1 = the map's own).
    pub other: i32,
    /// `+0x08`: the motion name (`name4`); 0x008D7D70 returns its address,
    /// which the callers hand to the layer lookup 0x00E33270.
    pub name: String,
    /// `+0x10`: the word 0x00AA3F60 tests for its 0x8000000 play flag.
    pub w10: i32,
    /// `+0x14`: blend (`interpolate`) in frames, −1 = the caller's default.
    pub blend_frames: i32,
    /// `+0x18`: start frame, −1 = the caller's default.
    pub start_frame: i32,
    /// `+0x1C`: cancel window start (`cancelStartFrame`).
    pub window_start: i32,
    /// `+0x20`: cancel window length (`cancelValidFrame`).
    pub window_len: i32,
    /// `+0x24`: `cancelToFreeFall`.
    pub w24: i32,
    /// `+0x28`: `cancelToLanding`.
    pub w28: i32,
    /// `+0x2C`: `YTranslateEaseOff`.
    pub w2c: i32,
    /// `+0x30`: `ZTranslateEaseOff`.
    pub w30: i32,
    /// `+0x34`: `mirror`.
    pub w34: i32,
}

impl AnimMapEntry {
    /// Builds the record from the port's parsed unit.
    pub fn from_unit(u: &AnimUnit) -> Self {
        let frames = |v: Option<f32>| v.map_or(-1, |f| f as i32);
        Self {
            id: u.id,
            other: u.other,
            name: u.motion.rsplit('_').next().unwrap_or_default().to_string(),
            // inferred: `+0x10` sits between the name and `interpolate`,
            // where the map's `loop` tag is.
            w10: u.looping as i32,
            blend_frames: frames(u.interpolate),
            start_frame: frames(u.start_frame),
            window_start: u.cancel_start,
            window_len: u.cancel_valid,
            w24: u.cancel_to_free_fall as i32,
            w28: u.cancel_to_landing as i32,
            w2c: u.y_translate_ease_off as i32,
            w30: u.z_translate_ease_off as i32,
            w34: u.mirror as i32,
        }
    }
}

/// The record list of a loaded map (`map +4` / `+8`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AnimMapList {
    pub entries: Vec<AnimMapEntry>,
}

/// Frames to seconds with −1 kept (0x008D7DF0 / 0x008D7E50).
fn seconds_or_default(frames: i32) -> f32 {
    if frames as f32 == -1.0 {
        -1.0
    } else {
        frames as f32 * SECONDS_PER_FRAME
    }
}

impl AnimMapList {
    /// Records of the port's parsed map, sorted by id.
    pub fn from_map(map: &AnimationMap) -> Self {
        let mut entries: Vec<_> = map.units.values().map(AnimMapEntry::from_unit).collect();
        entries.sort_by_key(|e| e.id);
        Self { entries }
    }

    /// Original: 0x008D7570 (map load, called through the behaviour's vfunc
    /// +8). Its body is empty in this build: nothing is loaded.
    pub fn load(&mut self) {}

    /// Original: 0x008D7D10. The record with `id`, or none.
    pub fn entry(&self, id: u32) -> Option<&AnimMapEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// Original: 0x008D7D70. The motion name block (`+8`) of `id`.
    pub fn slot_name(&self, id: u32) -> Option<&str> {
        self.entry(id).map(|e| e.name.as_str())
    }

    /// Original: 0x008D7DB0. Word `+0x10`.
    pub fn w10(&self, id: u32) -> Option<i32> {
        self.entry(id).map(|e| e.w10)
    }

    /// Original: 0x008D7DF0. Blend in seconds (−1 kept).
    pub fn blend_seconds(&self, id: u32) -> Option<f32> {
        self.entry(id).map(|e| seconds_or_default(e.blend_frames))
    }

    /// Original: 0x008D7E50. Start in seconds (−1 kept).
    pub fn start_seconds(&self, id: u32) -> Option<f32> {
        self.entry(id).map(|e| seconds_or_default(e.start_frame))
    }

    /// Original: 0x008D7EB0. Window start in seconds.
    pub fn window_start_seconds(&self, id: u32) -> Option<f32> {
        self.entry(id).map(|e| e.window_start as f32 * SECONDS_PER_FRAME)
    }

    /// Original: 0x008D7F00. Window length in seconds.
    pub fn window_len_seconds(&self, id: u32) -> Option<f32> {
        self.entry(id).map(|e| e.window_len as f32 * SECONDS_PER_FRAME)
    }

    /// Original: 0x008D7F50. Word `+0x24`.
    pub fn w24(&self, id: u32) -> Option<i32> {
        self.entry(id).map(|e| e.w24)
    }

    /// Original: 0x008D7F90. Word `+0x28`.
    pub fn w28(&self, id: u32) -> Option<i32> {
        self.entry(id).map(|e| e.w28)
    }

    /// Original: 0x008D7FD0. Word `+0x2C`.
    pub fn w2c(&self, id: u32) -> Option<i32> {
        self.entry(id).map(|e| e.w2c)
    }

    /// Original: 0x008D8010. Word `+0x30`.
    pub fn w30(&self, id: u32) -> Option<i32> {
        self.entry(id).map(|e| e.w30)
    }

    /// Original: 0x008D8050. Word `+0x34`.
    pub fn w34(&self, id: u32) -> Option<i32> {
        self.entry(id).map(|e| e.w34)
    }
}

impl MotionInfo for AnimMapList {
    /// The record's index stands in for the name block address.
    fn resource(&self, id: u32) -> u32 {
        self.entries.iter().position(|e| e.id == id).map_or(0, |i| i as u32 + 1)
    }
    fn flag_fd0(&self, id: u32) -> bool {
        self.w2c(id).unwrap_or(0) != 0
    }
    fn flag_010(&self, id: u32) -> bool {
        self.w30(id).unwrap_or(0) != 0
    }
    fn flag_db0(&self, id: u32) -> bool {
        self.w10(id).unwrap_or(0) != 0
    }
    fn flag_050(&self, id: u32) -> bool {
        self.w34(id).unwrap_or(0) != 0
    }
    fn value_e50(&self, id: u32) -> f32 {
        self.start_seconds(id).unwrap_or(-1.0)
    }
    fn value_df0(&self, id: u32) -> f32 {
        self.blend_seconds(id).unwrap_or(-1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::obj_base_aa::motion_play_flags;

    fn list() -> AnimMapList {
        AnimMapList {
            entries: vec![
                AnimMapEntry { id: 3, blend_frames: -1, start_frame: 30, window_start: 12, window_len: 6, w34: 1, ..Default::default() },
                AnimMapEntry { id: 7, blend_frames: 12, start_frame: -1, w10: 1, w2c: 1, ..Default::default() },
            ],
        }
    }

    #[test]
    fn queries() {
        let l = list();
        assert!(l.entry(5).is_none());
        assert_eq!(l.blend_seconds(3), Some(-1.0));
        assert_eq!(l.blend_seconds(7), Some(12.0 * SECONDS_PER_FRAME));
        assert_eq!(l.start_seconds(3), Some(0.5));
        assert_eq!(l.start_seconds(7), Some(-1.0));
        assert!((l.window_start_seconds(3).unwrap() - 0.2).abs() < 1e-6);
        assert!((l.window_len_seconds(3).unwrap() - 0.1).abs() < 1e-6);
    }

    #[test]
    fn play_flags_from_records() {
        let l = list();
        assert_eq!(motion_play_flags(&l, 3), 0x800_0000 | 0x40);
        assert_eq!(motion_play_flags(&l, 7), 0x10000);
    }
}
