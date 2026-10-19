//! The debug output of `TargetManagerImplement` (`DAT_01BEA108`): vt+0x10
//! lists the target ids, vt+0x14 marks the targets on screen.
//!
//! Both go through the engine's debug print (`0x00F96550`) and debug circle
//! (`0x00F95EB0`), whose bodies are empty in the retail exe, so nothing shows
//! in the shipped game. The port returns the commands instead of drawing
//! them; a caller may route them to a debug overlay.

use bevy::prelude::*;

use crate::obj_id::{id_class_prefix, id_serial_hex};

/// One debug print (`0x00F96550(x, y, fmt, …)`), already formatted.
#[derive(Debug, Clone, PartialEq)]
pub struct DebugText {
    pub x: f32,
    pub y: f32,
    pub text: String,
}

/// One debug circle (`0x00F95EB0(x, y, radius, argb)`), in screen space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DebugCircle {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub argb: u32,
}

/// `0x009F92A0` + `0x009F92F0`: an id as class prefix and `%04x` serial.
fn id_label(id: u32) -> String {
    // DEVIATION: for an id without a class prefix the exe's buffer is not
    // checked here; it is printed as an empty prefix.
    format!("{}{}", id_class_prefix(id).unwrap_or(""), id_serial_hex(id))
}

/// The id list: `"ref"` at (400, 85) (format `"%s"`), then for each entry of
/// the global target list (`0x00A7CA30`, array `+4`, count `+8`) its id
/// (`entry+0x24`) as prefix + serial (`"%s%s"`) at (400, 100 + 15·n).
///
/// Original: 0x00C26680 (TargetManagerImplement vt+0x10)
pub fn debug_list(entry_ids: &[u32]) -> Vec<DebugText> {
    let mut out = vec![DebugText { x: 400.0, y: 85.0, text: "ref".into() }];
    for (n, &id) in entry_ids.iter().enumerate() {
        out.push(DebugText { x: 400.0, y: n as f32 * 15.0 + 100.0, text: id_label(id) });
    }
    out
}

/// A target list entry for [`debug_draw`]: the object it resolves to
/// (`0x00A7C8A0`), or `None` for a null entry or no object.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawTarget {
    /// The object's position (its vt+0x68).
    pub pos: Vec4,
    /// `obj+0x690` (`piVar[0x1A4]`) is non-zero.
    pub flagged: bool,
}

/// A remembered slot (B `+0x14`/`+0x18` or C `+0x1C`/`+0x20`) for
/// [`debug_draw`]: the object's bone 3 (`0x00A12290(3)`, its `+0x40`) if it
/// has one, else the object's own `+0x40`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawSlot {
    pub bone3: Option<Vec4>,
    pub pos: Vec4,
}

impl DrawSlot {
    fn point(&self) -> Vec4 {
        self.bone3.unwrap_or(self.pos)
    }
}

pub const RED: u32 = 0xFFFF_0000;
pub const GREEN: u32 = 0xFF00_FF00;
pub const BLUE: u32 = 0xFF00_00FF;

/// The on-screen marks. `project` is `0x00D9FA80` (world → screen x, y).
/// * each list entry with an object: radius 5 at (|x|, y), red when its
///   `+0x690` is set, else green;
/// * slot A (`+0x0C`, when `+0x10` is set; its position from `0x00A7C8B0`):
///   radius 20, red;
/// * slot C (`+0x1C`, when `+0x20` is set): radius 10, blue;
/// * slot B (`+0x14`, when `+0x18` is set): radius 15, green.
///
/// The ids the exe formats alongside (`0x009F92A0` / `0x009F92F0`) are not
/// used by the circles.
///
/// Original: 0x00C26760 (TargetManagerImplement vt+0x14)
pub fn debug_draw(
    list: &[Option<DrawTarget>],
    slot_a: Option<Vec4>,
    slot_c: Option<DrawSlot>,
    slot_b: Option<DrawSlot>,
    project: &mut dyn FnMut(Vec4) -> Vec2,
) -> Vec<DebugCircle> {
    let mut out = Vec::new();
    let mut circle = |p: Vec2, radius: f32, argb: u32| out.push(DebugCircle { x: p.x, y: p.y, radius, argb });
    for t in list.iter().flatten() {
        let s = project(t.pos);
        circle(Vec2::new(s.x.abs(), s.y), 5.0, if t.flagged { RED } else { GREEN });
    }
    if let Some(p) = slot_a {
        circle(project(p), 20.0, RED);
    }
    if let Some(s) = slot_c {
        circle(project(s.point()), 10.0, BLUE);
    }
    if let Some(s) = slot_b {
        circle(project(s.point()), 15.0, GREEN);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_rows() {
        let ids = [0x0002_0031, 0x0001_0010];
        let out = debug_list(&ids);
        assert_eq!(out.len(), 3);
        assert_eq!(out[0], DebugText { x: 400.0, y: 85.0, text: "ref".into() });
        assert_eq!(out[1].y, 100.0);
        assert_eq!(out[2].y, 115.0);
        assert!(out[1].text.ends_with("0031"));
        assert_eq!(out[1].text, format!("{}0031", id_class_prefix(0x0002_0031).unwrap_or("")));
    }

    #[test]
    fn draw_marks() {
        let list = [
            Some(DrawTarget { pos: Vec4::new(-3.0, 4.0, 0.0, 1.0), flagged: true }),
            None,
            Some(DrawTarget { pos: Vec4::new(1.0, 2.0, 0.0, 1.0), flagged: false }),
        ];
        let c = DrawSlot { bone3: Some(Vec4::new(7.0, 8.0, 0.0, 1.0)), pos: Vec4::ZERO };
        let b = DrawSlot { bone3: None, pos: Vec4::new(9.0, 10.0, 0.0, 1.0) };
        let out = debug_draw(&list, Some(Vec4::new(5.0, 6.0, 0.0, 1.0)), Some(c), Some(b), &mut |p| p.truncate().truncate());
        assert_eq!(
            out,
            vec![
                DebugCircle { x: 3.0, y: 4.0, radius: 5.0, argb: RED },
                DebugCircle { x: 1.0, y: 2.0, radius: 5.0, argb: GREEN },
                DebugCircle { x: 5.0, y: 6.0, radius: 20.0, argb: RED },
                DebugCircle { x: 7.0, y: 8.0, radius: 10.0, argb: BLUE },
                DebugCircle { x: 9.0, y: 10.0, radius: 15.0, argb: GREEN },
            ]
        );
        assert!(debug_draw(&[], None, None, None, &mut |_| Vec2::ZERO).is_empty());
    }
}
