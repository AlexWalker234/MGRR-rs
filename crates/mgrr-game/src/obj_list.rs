//! Object handle accessors and the object list manager
//! (0x00A5C570, 0x00A7C740..0x00A7F7B0, "object handles").
//!
//! An engine object keeps its handle at `+0x2C`, its transform work at
//! `+0x3C` (position `+0x50`, scale `+0x70`, rotation `+0x90`), its motion
//! owner at `+0x40`, its behaviour at `+0x48` and its id at `+0x24`. The
//! manager (`DAT_01BE9A70`) keeps the live objects in a list (`+0x4C..+0x50`)
//! under a critical section.
#![allow(dead_code)]

use crate::obj_id::{id_class_prefix, id_serial_hex};

pub type Vec4 = [f32; 4];

/// The transform work at `+0x3C`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ObjWork {
    pub position: Vec4,
    pub scale: Vec4,
    pub rotation: Vec4,
}

/// The motion owner at `+0x40` (only its `+0xE0` scale is touched here).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MotionOwnerRef {
    pub scale_e0: f32,
}

/// Original: 0x00A7C740 (motion owner `+0xE0` = v when it differs).
pub fn set_owner_scale(o: &mut MotionOwnerRef, v: f32) {
    if v != o.scale_e0 {
        o.scale_e0 = v;
    }
}

/// The fields of an engine object the accessors read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EngineObj {
    /// `+0x24` id.
    pub id: u32,
    /// `+0x2C` handle.
    pub handle: u32,
    /// `+0x38`.
    pub field_38: u32,
    /// `+0x3C`.
    pub work: Option<ObjWork>,
    /// `+0x40`.
    pub motion_owner: Option<MotionOwnerRef>,
    /// `+0x48`.
    pub behaviour: u32,
    /// `+0x54`: already registered elsewhere (skips `0x00A7D000`).
    pub field_54: u32,
    /// `+0xE0`.
    pub field_e0: u32,
    pub log: Vec<String>,
}

/// The zero vector `DAT_01BE9A50` accessors return without a work.
pub const ZERO: Vec4 = [0.0; 4];

impl EngineObj {
    /// Original: 0x00A7C7F0 (the handle).
    pub fn handle(&self) -> u32 {
        self.handle
    }
    /// Original: 0x00A7C800 (the work, `+0x3C`).
    pub fn work(&self) -> Option<&ObjWork> {
        self.work.as_ref()
    }
    /// Original: 0x00A7C890 (the motion owner).
    pub fn motion_owner(&self) -> Option<&MotionOwnerRef> {
        self.motion_owner.as_ref()
    }
    /// Original: 0x00A7C8A0 (the behaviour, `+0x48`).
    pub fn behaviour(&self) -> u32 {
        self.behaviour
    }
    /// Original: 0x00A7C8B0 (position, or zero).
    pub fn position(&self) -> Vec4 {
        self.work.map(|w| w.position).unwrap_or(ZERO)
    }
    /// Original: 0x00A7C8D0 (rotation `+0x90`, or zero).
    pub fn rotation(&self) -> Vec4 {
        self.work.map(|w| w.rotation).unwrap_or(ZERO)
    }
    /// Original: 0x00A7C8F0 (scale `+0x70`, or zero).
    pub fn scale(&self) -> Vec4 {
        self.work.map(|w| w.scale).unwrap_or(ZERO)
    }
    /// Original: 0x00A7CA20 (`+0x38`).
    pub fn field_38(&self) -> u32 {
        self.field_38
    }
    /// Original: 0x00A7CA30 (`+0xE0`).
    pub fn field_e0(&self) -> u32 {
        self.field_e0
    }
    /// Original: 0x00A7C910 (identity accessor: returns the object itself).
    pub fn this(&self) -> &Self {
        self
    }

    /// Original: 0x00A7C810 (create the motion owner, 0x344 bytes,
    /// `0x00E35080`): an existing one → a warning and true.
    pub fn create_motion_owner(&mut self, alloc_ok: bool) -> bool {
        if self.motion_owner.is_some() {
            self.log.push("motion owner already created".into());
            return true;
        }
        self.motion_owner = alloc_ok.then(MotionOwnerRef::default);
        self.motion_owner.is_some()
    }

    /// Original: 0x00A7CE60 (destroy the motion owner, `0x00E35190`).
    pub fn destroy_motion_owner(&mut self) {
        self.motion_owner = None;
    }

    /// Original: 0x00A7CE90 (set the position).
    pub fn set_position(&mut self, p: Vec4) {
        if let Some(w) = self.work.as_mut() {
            w.position = p;
        }
    }

    /// Original: 0x00A7CEC0 (add to the position).
    pub fn add_position(&mut self, d: Vec4) {
        if let Some(w) = self.work.as_mut() {
            for i in 0..4 {
                w.position[i] += d[i];
            }
        }
    }

    /// Original: 0x00A7CF00 (set the rotation `+0x90`).
    pub fn set_rotation(&mut self, r: Vec4) {
        if let Some(w) = self.work.as_mut() {
            w.rotation = r;
        }
    }

    /// Original: 0x00A7CF90 (set the scale; the motion owner's `+0xE0`
    /// follows the x scale).
    pub fn set_scale(&mut self, s: Vec4) {
        if let Some(w) = self.work.as_mut() {
            w.scale = s;
            if let Some(o) = self.motion_owner.as_mut() {
                set_owner_scale(o, s[0]);
            }
        }
    }
}

/// The object list manager.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObjList {
    pub objects: Vec<EngineObj>,
    /// `+0x100 / +0x104` request queue count and capacity, `+0xF8` the queue.
    pub queue: Vec<u32>,
    pub queue_cap: usize,
    /// Registered objects (`0x00A7D000`'s array) and the `0x00D89E60(0xD)`
    /// notifications it sent.
    pub registered: Vec<u32>,
    pub notifications: u32,
    pub log: Vec<String>,
}

fn dist3(a: &Vec4, b: &Vec4) -> f32 {
    ((a[2] - b[2]) * (a[2] - b[2]) + (a[1] - b[1]) * (a[1] - b[1]) + (a[0] - b[0]) * (a[0] - b[0])).sqrt()
}

/// The serials `0x00A7D000` registers per class prefix.
const BM_SERIALS: &[&str] = &[
    "0020", "0022", "0023", "0024", "0025", "0027", "0041", "0042", "0043", "0045", "0051", "0052", "0053", "0054", "0057", "0060", "0061", "0062", "0063", "0064", "0068", "0072", "0073",
    "0074", "0080", "0081", "0082", "0084", "0090", "0091",
];
const BH_SERIALS: &[&str] =
    &["0010", "0011", "0013", "0012", "0020", "0022", "0023", "0024", "0025", "0026", "0027", "0028", "0029", "0040", "0070", "0080", "0090", "0091"];
const BA_SERIALS: &[&str] = &["0010", "0020", "0022", "0023", "0024", "0025", "0026", "0040", "0041", "0080", "0081"];
const WP_SERIALS: &[&str] = &["0200", "0201", "b002", "b003"];

/// Whether `0x00A7D000` registers an object id: every `em`; `db` f000
/// (no class of the prefix table `0x01890198` is "db", so never); the
/// listed `bm`, `bh`, `ba` and `wp` serials.
pub fn registers(id: u32) -> bool {
    let Some(prefix) = id_class_prefix(id) else { return false };
    let serial = id_serial_hex(id);
    let list: &[&str] = match prefix {
        "em" => return true,
        "db" => return serial == "f000",
        "bm" => BM_SERIALS,
        "bh" => BH_SERIALS,
        "ba" => BA_SERIALS,
        "wp" => WP_SERIALS,
        _ => return false,
    };
    list.contains(&serial.as_str())
}

impl ObjList {
    /// Original: 0x00A7D000 (register an object, under the lock, unless
    /// `+0x54` is set: ids [`registers`] accepts are added once and the
    /// `0x00D89E60(0xD)` notification sent).
    pub fn register(&mut self, obj: &EngineObj) {
        if obj.field_54 != 0 || !registers(obj.id) {
            return;
        }
        if !self.registered.contains(&obj.handle) {
            self.registered.push(obj.handle);
            self.notifications += 1;
        }
    }

    /// Original: 0x00A7F3B0 (push a request; full → a warning and false).
    pub fn push_request(&mut self, r: u32) -> bool {
        if self.queue.len() >= self.queue_cap {
            self.log.push("object request queue full".into());
            return false;
        }
        self.queue.push(r);
        true
    }

    /// Original: 0x00A7F440 (visit every object with `id`; the visitor's
    /// count is returned).
    pub fn visit(&self, id: u32, mut f: impl FnMut(&EngineObj)) -> usize {
        let mut n = 0;
        for o in self.objects.iter().filter(|o| o.id == id) {
            f(o);
            n += 1;
        }
        n
    }

    /// Original: 0x00A7F600 (first object with `id`).
    pub fn find(&self, id: u32) -> Option<&EngineObj> {
        self.objects.iter().find(|o| o.id == id)
    }

    /// Original: 0x00A7F660 (first object with `id` within `range` of `p`).
    pub fn find_within(&self, id: u32, p: &Vec4, range: f32) -> Option<&EngineObj> {
        self.objects.iter().find(|o| o.id == id && dist3(&o.position(), p) <= range)
    }

    /// Original: 0x00A7F7B0 (nearest object with `id`, closer than 10000).
    pub fn nearest(&self, id: u32, p: &Vec4) -> Option<&EngineObj> {
        let mut best = None;
        let mut d = 10000.0;
        for o in self.objects.iter().filter(|o| o.id == id) {
            let e = dist3(&o.position(), p);
            if e < d {
                d = e;
                best = Some(o);
            }
        }
        best
    }
}

/// Original: 0x00A7F2B0 (free the manager `DAT_01BE9A70`).
pub fn free_manager(m: &mut Option<ObjList>) {
    *m = None;
}

/// One queued record of `0x00A5C570` (0x30 bytes, five slots).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct QueuedRecord {
    pub a: Vec4,
    pub b: Vec4,
    pub used: bool,
    pub key: u32,
}

/// The five-slot record queue `DAT_01B77CF0` and its per-slot sent flags.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecordQueue {
    pub slots: [QueuedRecord; 5],
    pub sent: [bool; 5],
    pub log: Vec<String>,
}

impl RecordQueue {
    /// Original: 0x00A5C570 (queue a record by key: a used slot with the
    /// key is overwritten, else the first free slot takes it, else a
    /// warning; the slot's sent flag is cleared). With `DAT_01BEA060` bit
    /// 0x40 the record goes straight to the listeners (`0x0095F000`): the
    /// return is true then.
    pub fn push(&mut self, direct: bool, key: u32, a: Vec4, b: Vec4) -> bool {
        if direct {
            return true;
        }
        let i = self.slots.iter().position(|s| s.used && s.key == key).or_else(|| self.slots.iter().position(|s| !s.used));
        match i {
            Some(i) => {
                self.slots[i] = QueuedRecord { a, b, used: true, key };
                self.sent[i] = false;
            }
            None => self.log.push("record queue full".into()),
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(id: u32, x: f32) -> EngineObj {
        EngineObj { id, handle: id + 1, work: Some(ObjWork { position: [x, 0.0, 0.0, 1.0], ..Default::default() }), ..Default::default() }
    }

    #[test]
    fn accessors_and_scale() {
        let mut o = obj(1, 2.0);
        assert!(o.create_motion_owner(true));
        o.set_scale([3.0, 1.0, 1.0, 1.0]);
        assert_eq!(o.motion_owner().unwrap().scale_e0, 3.0);
        o.add_position([1.0, 0.0, 0.0, 0.0]);
        assert_eq!(o.position()[0], 3.0);
        assert!(o.create_motion_owner(false));
        assert_eq!(o.log.len(), 1);
        assert_eq!(EngineObj::default().position(), ZERO);
    }

    #[test]
    fn list_queries() {
        let l = ObjList { objects: vec![obj(5, 10.0), obj(5, 3.0), obj(6, 0.0)], ..Default::default() };
        assert_eq!(l.find(5).unwrap().position()[0], 10.0);
        assert_eq!(l.find_within(5, &ZERO, 3.0).unwrap().position()[0], 3.0);
        assert_eq!(l.nearest(5, &ZERO).unwrap().position()[0], 3.0);
        assert_eq!(l.visit(5, |_| {}), 2);
    }

    #[test]
    fn registration_rules() {
        assert!(registers(0x2_0123));
        assert!(registers(0xD_0091));
        assert!(registers(0x3_b003));
        assert!(!registers(0xE_0041));
        assert!(!registers(0x1_0010));
        let mut l = ObjList::default();
        let o = EngineObj { id: 0x2_0010, handle: 7, ..Default::default() };
        l.register(&o);
        l.register(&o);
        assert_eq!((l.registered.len(), l.notifications), (1, 1));
    }

    #[test]
    fn record_queue_keys() {
        let mut q = RecordQueue::default();
        q.push(false, 1, ZERO, ZERO);
        q.push(false, 1, [1.0; 4], ZERO);
        assert_eq!(q.slots[0].a, [1.0; 4]);
        assert!(!q.slots[1].used);
        for k in 2..7 {
            q.push(false, k, ZERO, ZERO);
        }
        assert_eq!(q.log.len(), 1);
    }
}
