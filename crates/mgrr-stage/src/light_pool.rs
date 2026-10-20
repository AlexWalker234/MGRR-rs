//! The light manager's raw pool records (`+0x20E0`, 0x400 × 0xB0 bytes)
//! and the GAD room-light record they are filled from: reset, copies,
//! allocation and the room-light add (`0x00A2D8E0`, `0x00A2D9A0`,
//! `0x00A36040`, `0x00A36510`, `0x00A380B0`, `0x00A40C60`). `light.rs`
//! keeps the reduced `PoolLight` the renderer uses.

/// Pool size (`0x00A36510`).
pub const POOL_LIGHTS: usize = 0x400;

/// A 0xB0-byte pool light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PoolRecord {
    /// `+0x00`
    pub pos: [f32; 4],
    /// `+0x10..+0x1C` (not touched by the reset / fill).
    pub w10: [u32; 4],
    /// `+0x20`: rgb × intensity, a.
    pub color: [f32; 4],
    /// `+0x30`
    pub distance: [f32; 4],
    /// `+0x40`
    pub dir_ang: [f32; 3],
    /// `+0x4C..+0x5C`
    pub w4c: [u32; 5],
    /// `+0x60` (−1 after a reset).
    pub w60: i32,
    /// `+0x64`
    pub b64: u8,
    /// `+0x65` (`m_group`)
    pub group: u8,
    /// `+0x66` (`m_applyFlag`, category mask; 0x1F after a reset)
    pub apply_flag: u8,
    /// `+0x67`
    pub light_type: u8,
    /// `+0x68`
    pub option_flag: u32,
    /// `+0x6C`
    pub effective_dist: f32,
    /// `+0x70`: the room.
    pub room: i32,
    /// `+0x74`
    pub w74: f32,
    /// `+0x78`: bit 0 used, bit 3 room light, bit 5 `+0x74` set.
    pub flags: u32,
    /// `+0x7C`
    pub priority: i32,
    /// `+0x80` (not copied by `0x00A2D9A0`).
    pub w80: u32,
    /// `+0x84..+0x98`
    pub apply_scale: [f32; 6],
    /// `+0x9C..+0xA4`: animation cycle / range / phase.
    pub anm: [f32; 3],
    /// `+0xA8`
    pub wa8: f32,
    /// `+0xAC`
    pub wac: u32,
}

impl Default for PoolRecord {
    fn default() -> Self {
        let mut r = PoolRecord {
            pos: [0.0; 4],
            w10: [0; 4],
            color: [0.0; 4],
            distance: [0.0; 4],
            dir_ang: [0.0; 3],
            w4c: [0; 5],
            w60: 0,
            b64: 0,
            group: 0,
            apply_flag: 0,
            light_type: 0,
            option_flag: 0,
            effective_dist: 0.0,
            room: 0,
            w74: 0.0,
            flags: 0,
            priority: 0,
            w80: 0,
            apply_scale: [0.0; 6],
            anm: [0.0; 3],
            wa8: 0.0,
            wac: 0,
        };
        r.reset();
        r
    }
}

/// The GAD room-light record a pool light is filled from (`m_RoomLightWork`,
/// see `gad.rs` `RoomLight`; 0x88 bytes).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RoomLightRecord {
    pub w00: u32,
    /// `+0x04` `m_flag`
    pub flag: u32,
    /// `+0x08` `m_priority`
    pub priority: i32,
    pub w0c: u32,
    /// `+0x10` `m_pos`
    pub pos: [f32; 4],
    /// `+0x20` `m_color` (a = intensity)
    pub color: [f32; 4],
    /// `+0x30` `m_distance`
    pub distance: [f32; 4],
    /// `+0x40` `m_DirAng`
    pub dir_ang: [f32; 3],
    /// `+0x4C` / `+0x50` / `+0x54`: attach object id / number / bone.
    pub attach: [i32; 3],
    /// `+0x58` `m_group`, `+0x59` `m_applyFlag`, `+0x5A` `m_lightType`
    pub group: u8,
    pub apply_flag: u8,
    pub light_type: u8,
    /// `+0x5C` `m_lightOptionFlag`
    pub option_flag: u32,
    /// `+0x60` `m_effectiveDist`
    pub effective_dist: f32,
    /// `+0x64` (not copied by `0x00A36040`).
    pub w64: u32,
    /// `+0x68` `m_applyScale`
    pub apply_scale: [f32; 6],
    /// `+0x80` / `+0x84` `m_anmParam`
    pub anm: [f32; 2],
}

impl RoomLightRecord {
    /// Original: 0x00A36040 (copy every field from `+0x04` to `+0x84`
    /// except `+0x64`).
    pub fn copy_from(&mut self, s: &RoomLightRecord) {
        let (w00, w64) = (self.w00, self.w64);
        *self = *s;
        self.w00 = w00;
        self.w64 = w64;
    }
}

impl PoolRecord {
    /// Original: 0x00A2D8E0 (reset a pool light): position (0, 0, 0, 1),
    /// colour (0, 0, 0, 1), distance (1, 0, ..), apply flag 0x1F, apply
    /// scales 1, `+0xA8` = 1, `+0x60` = −1, the rest of the reset words 0.
    pub fn reset(&mut self) {
        self.apply_flag = 0x1F;
        self.effective_dist = 0.0;
        self.pos = [0.0, 0.0, 0.0, 1.0];
        self.flags = 0;
        self.priority = 0;
        self.color = [0.0, 0.0, 0.0, 1.0];
        self.distance[0] = 1.0;
        self.distance[1] = 0.0;
        self.dir_ang = [0.0; 3];
        self.group = 0;
        self.apply_scale = [1.0; 6];
        self.light_type = 0;
        self.option_flag = 0;
        self.w60 = -1;
        self.anm = [0.0; 3];
        self.wa8 = 1.0;
    }

    /// Original: 0x00A2D9A0 (copy a pool light: every field but `+0x80`
    /// and `+0xAC`).
    pub fn copy_from(&mut self, s: &PoolRecord) {
        let (w80, wac) = (self.w80, self.wac);
        *self = *s;
        self.w80 = w80;
        self.wac = wac;
    }

    /// Original: 0x00A380B0 (fill from a room light): flags `m_flag | 8`,
    /// colour rgb × a with a = 1, the rest field by field.
    pub fn fill_room(&mut self, s: &RoomLightRecord) {
        self.flags = s.flag | 8;
        self.priority = s.priority;
        self.apply_flag = s.apply_flag;
        self.pos = s.pos;
        let a = s.color[3];
        self.color = [a * s.color[0], a * s.color[1], a * s.color[2], 1.0];
        self.distance = s.distance;
        self.dir_ang = s.dir_ang;
        self.group = s.group;
        self.apply_scale = s.apply_scale;
        self.light_type = s.light_type;
        self.option_flag = s.option_flag;
        self.effective_dist = s.effective_dist;
        self.anm[0] = s.anm[0];
        self.anm[1] = s.anm[1];
    }
}

/// The pool with its optional lock (`+0x5BFC0` set → critical section
/// `+0x5BFA8`; `&mut` stands for it here).
#[derive(Clone, Debug, PartialEq)]
pub struct LightPool {
    pub lights: Vec<PoolRecord>,
}

impl Default for LightPool {
    fn default() -> Self {
        LightPool { lights: vec![PoolRecord { flags: 0, ..PoolRecord::default() }; POOL_LIGHTS] }
    }
}

impl LightPool {
    /// Original: 0x00A36510 (allocate a pool light): the first record with
    /// bit 0 clear is reset and marked used; `None` (the `DAT_01660EA0`
    /// warning) when all 0x400 are used.
    pub fn alloc(&mut self) -> Option<usize> {
        let i = self.lights.iter().position(|l| l.flags & 1 == 0)?;
        let l = &mut self.lights[i];
        l.reset();
        l.flags |= 1;
        Some(i)
    }

    /// Original: 0x00A40C60 (add a room light): allocate, fill (`0x00A380B0`),
    /// room (−1 = the current room `DAT_01BE8E40`), `+0x74` = `w74` with flag
    /// 0x20 unless it equals the manager's `+0x18` or is 0. A light attached
    /// to an object bone (`+0x4C` not 0 / −1) is placed by `attach`: the
    /// object (`0x00E77510`) and bone (`0x00A12210`) lookups and the bone
    /// transform; `None` there gives the `DAT_01661794` / `DAT_01661764`
    /// warnings and keeps the unattached position.
    pub fn add_room_light(
        &mut self,
        src: &RoomLightRecord,
        room: i32,
        current_room: i32,
        w74: f32,
        mgr_18: f32,
        attach: impl FnOnce(&RoomLightRecord) -> Option<[f32; 4]>,
    ) -> Option<usize> {
        let i = self.alloc()?;
        let l = &mut self.lights[i];
        l.fill_room(src);
        l.room = if room == -1 { current_room } else { room };
        l.w74 = w74;
        if w74 == mgr_18 || w74 == 0.0 {
            l.flags &= !0x20;
        } else {
            l.flags |= 0x20;
        }
        let id = src.attach[0];
        if id != -1 && id != 0 {
            if let Some(p) = attach(src) {
                l.pos = p;
            }
        }
        Some(i)
    }
}

/// Original: 0x00A4C6C0 (returns 4).
pub fn constant_4() -> u32 {
    4
}

/// Original: 0x00A381F0 (an object's GAD light set): the position is the
/// object's `+0x50`, or, when the object (or its parent `+0x360`) has
/// `+0x358` > 0 and an attach target `+0x350`, that target's `+0x40`; the
/// area containing it (`0x00EB1C20`) gives the set (`+8`) and slot (`+0xA`),
/// else the default set (`0x00A4D610(0)`) and slot 0; the handle comes from
/// `0x00EB3F70` and is stored at the object's `+0x378`.
pub fn object_light_set(
    pos: [f32; 4],
    area: impl FnOnce(&[f32; 4]) -> Option<(u16, u16)>,
    default_set: impl FnOnce() -> u32,
    handle: impl FnOnce(u32, u32) -> u32,
) -> u32 {
    let (set, slot) = match area(&pos) {
        Some((set, slot)) => (set as u32, slot as u32),
        None => (default_set(), 0),
    };
    handle(set, slot)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alloc_first_free_and_full() {
        let mut p = LightPool::default();
        assert_eq!(p.alloc(), Some(0));
        assert_eq!(p.alloc(), Some(1));
        assert_eq!(p.lights[1].apply_flag, 0x1F);
        for l in &mut p.lights {
            l.flags |= 1;
        }
        assert_eq!(p.alloc(), None);
    }

    #[test]
    fn fill_room_premultiplies_and_flags() {
        let mut p = LightPool::default();
        let s = RoomLightRecord { flag: 1, color: [1.0, 0.5, 0.25, 2.0], attach: [0; 3], ..Default::default() };
        let i = p.add_room_light(&s, -1, 0xA00, 3.0, 1.0, |_| None).unwrap();
        let l = &p.lights[i];
        assert_eq!(l.color, [2.0, 1.0, 0.5, 1.0]);
        assert_eq!(l.flags, 1 | 8 | 0x20);
        assert_eq!(l.room, 0xA00);
    }

    #[test]
    fn copies_skip_fields() {
        let mut a = PoolRecord { w80: 7, ..Default::default() };
        let b = PoolRecord { w80: 9, priority: 3, ..Default::default() };
        a.copy_from(&b);
        assert_eq!((a.w80, a.priority), (7, 3));
        let mut r = RoomLightRecord { w64: 1, ..Default::default() };
        r.copy_from(&RoomLightRecord { w64: 5, flag: 2, ..Default::default() });
        assert_eq!((r.w64, r.flag), (1, 2));
    }
}
