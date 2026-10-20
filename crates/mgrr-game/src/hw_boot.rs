//! Boot / hardware helpers of the `0x00A1D280`..`0x00A1FFE0` range: the
//! virtual pad buttons, the window resolution table and the light table
//! room pass. The window, heaps and locks themselves are replaced by
//! winit / Bevy / the Rust allocator (DEVIATION, see `docs/guide/09-deviations.md`).

/// `DAT_01B77E60`: virtual pad button count (indices 0..=22).
pub const PAD_BUTTONS: usize = 23;
/// Window title (`0x00A1D670`).
pub const WINDOW_TITLE: &str = "METAL GEAR RISING: REVENGEANCE";

/// Original: 0x00A1D280 (held) / 0x00A1D2D0 (pressed): virtual button `i`
/// through the map `DAT_01B77E60` (filled at run time): a negative entry is a
/// mask of the virtual bits (`DAT_01B7B798` held / `DAT_01B7B79C` pressed),
/// else a pad button tested by `pad` (`0x00DD93A0` / `0x00DD9400`).
pub fn pad_button(i: usize, map: &[u32; PAD_BUTTONS], virtual_bits: u32, pad: impl Fn(u32) -> bool) -> bool {
    let Some(&m) = map.get(i) else { return false };
    if (m as i32) < 0 {
        virtual_bits & m & 0x7FFF_FFFF != 0
    } else {
        pad(m)
    }
}

/// Original: 0x00A1D670 (window creation): the resolution of setting
/// `DAT_01B6EFB0` (index 2 and unknown values: 1280×720).
pub fn window_resolution(index: u32) -> (u32, u32) {
    match index {
        0 => (800, 600),
        1 => (1024, 768),
        3 => (1366, 768),
        4 => (1680, 1050),
        5 => (1920, 1080),
        _ => (1280, 720),
    }
}

/// A light record's room fields (`+0x00` id, `+0x04` room, `+0x08` flags of
/// the 0xB0-byte entries).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LightRoom {
    pub id: i32,
    pub room: u32,
    pub flags: u32,
}

/// Light flags.
pub const LIGHT_ON: u32 = 1;
pub const LIGHT_ROOM_OFF: u32 = 4;
pub const LIGHT_OUT_OF_ROOM: u32 = 0x20;

/// Original: 0x00A1FCC0 (light table pass over 256 × 4 lights): an enabled
/// light that is global (room 0 and id under 0xF000) or in the current room
/// (`+0x5A19C` → `+8`) loses [`LIGHT_OUT_OF_ROOM`]; any other gets it, and
/// also loses [`LIGHT_ON`] when it has [`LIGHT_ROOM_OFF`].
pub fn light_room_pass(lights: &mut [LightRoom], current_room: Option<u32>) {
    for l in lights.iter_mut().filter(|l| l.flags & LIGHT_ON != 0) {
        if (l.room == 0 && l.id < 0xF000) || current_room == Some(l.room) {
            l.flags &= !LIGHT_OUT_OF_ROOM;
        } else {
            if l.flags & LIGHT_ROOM_OFF != 0 {
                l.flags &= !LIGHT_ON;
            }
            l.flags |= LIGHT_OUT_OF_ROOM;
        }
    }
}

/// Original: 0x00A1EF10 (light-buffer entry slot): the light record index
/// (`DAT_01BB1E00` + i × 0xB0), `None` for the default `DAT_01BDDE00`.
pub fn light_slot(index: i32) -> Option<usize> {
    (index >= 0).then_some(index as usize)
}

/// Original: 0x00A1EF40 (light-buffer entry scale): 1 without a light.
pub fn light_scale(index: i32, scale: f32) -> f32 {
    if index < 0 {
        1.0
    } else {
        scale
    }
}

/// Original: 0x00A1FFE0 (the current entry: byte `+0xBF0` indexes the
/// 12-byte entries at `+0x1E90`).
pub fn current_entry_offset(index: u8) -> usize {
    0x1E90 + index as usize * 12
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_and_window() {
        let mut map = [0u32; PAD_BUTTONS];
        map[1] = 0x8000_0004;
        map[2] = 7;
        assert!(pad_button(1, &map, 4, |_| false));
        assert!(!pad_button(1, &map, 0x8000_0000, |_| true));
        assert!(pad_button(2, &map, 0, |b| b == 7));
        assert!(!pad_button(30, &map, !0, |_| true));
        assert_eq!(window_resolution(2), (1280, 720));
        assert_eq!(window_resolution(3), (1366, 768));
    }

    #[test]
    fn lights() {
        let mut l = [
            LightRoom { id: 1, room: 0, flags: LIGHT_ON | LIGHT_OUT_OF_ROOM },
            LightRoom { id: 0xF001, room: 0, flags: LIGHT_ON | LIGHT_ROOM_OFF },
            LightRoom { id: 2, room: 5, flags: LIGHT_ON },
            LightRoom { id: 3, room: 6, flags: 0 },
        ];
        light_room_pass(&mut l, Some(5));
        assert_eq!(l[0].flags, LIGHT_ON);
        assert_eq!(l[1].flags, LIGHT_ROOM_OFF | LIGHT_OUT_OF_ROOM);
        assert_eq!(l[2].flags, LIGHT_ON);
        assert_eq!(l[3].flags, 0);
        assert_eq!((light_slot(-1), light_scale(-1, 3.0)), (None, 1.0));
        assert_eq!(current_entry_offset(2), 0x1EA8);
    }
}
