//! The objective table behind the radar's destination markers.
//!
//! Original: 0x00C1C170 (load `<phase>_ObjectivePos.bxm`, `ObjectiveList`), 0x00C1C0D0
//! (shown / hidden by id), 0x00C1BFF0 (type by id), 0x00C80390
//! (`Trigger::cActObjectivePosSet`, the only caller of both), 0x00C2D880 (per frame: the
//! shown records go to the radar manager), 0x00C1C060 (clear). The table lives at
//! `0x01D60B70` (64 records of 0x20 bytes, count at `0x01D61370`).
//!
//! From the exe: a record is the position (`ePos`, four floats; the radar reads x and z),
//! the id (`eId`), the room (`eRoom`), the type (`+0x18`, 0 when loaded) and the flags
//! (`+0x1C`, bit 0 = shown). The trigger action sets the shown bit when its second
//! argument is 1 (else clears it) and writes its third argument as the type; an id that is
//! not in the file fails (logged, the type is not written). Each frame, while Raiden
//! exists (`PlayerManager` slot `+0x28(0)`), the shown records in table order go to the
//! radar manager: type 1 to the second list (the "Free" part, `0x00C1D2F0`), every other
//! type to the first (the "Dest" part, `0x00C1D240`), at most ten of each.
//!
//! R-00: only `pa10` and `pa15` use the action; their records are two each and every
//! type argument is 0, so the markers are all of the first list ("Dest",
//! `hud0513`); the second list is never fed.

use mgrr_formats::bxm::Bxm;

/// The table holds 64 records (`0x00C1C060` clears 64).
pub const MAX_RECORDS: usize = 64;
/// The radar manager takes ten of each list (`0x00C2D880`).
pub const MAX_MARKERS: usize = 10;

#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    /// `ePos` (x, y, z, w).
    pub pos: [f32; 4],
    pub id: i32,
    pub room: i32,
    /// `+0x18`: 1 = the second list ("Free" part), else the first ("Dest" part).
    pub kind: i32,
    pub shown: bool,
}

/// The records of the phase's `ObjectivePos.bxm`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ObjectiveTable {
    pub records: Vec<Record>,
}

/// The points handed to the radar this frame: (first list, second list), world x and z.
pub type Points = (Vec<[f32; 2]>, Vec<[f32; 2]>);

impl ObjectiveTable {
    /// `0x00C1C170`: the `ObjectiveList` of `<phase>_ObjectivePos.bxm`.
    pub fn parse(bytes: &[u8]) -> anyhow::Result<ObjectiveTable> {
        let bxm = Bxm::parse(bytes)?;
        let mut records = Vec::new();
        // The file's root is itself an `ObjectiveList`; the exe reads the child of that name.
        if let Some(list) = bxm.root.child("ObjectiveList").or(Some(&bxm.root)) {
            for n in list.children_named("Objective").take(MAX_RECORDS) {
                let f = n.child("ePos").map(|p| p.floats()).unwrap_or_default();
                let at = |i: usize| f.get(i).copied().unwrap_or(0.0);
                let int = |k: &str| n.child_text(k).and_then(|t| t.trim().parse().ok()).unwrap_or(-1);
                records.push(Record { pos: [at(0), at(1), at(2), at(3)], id: int("eId"), room: int("eRoom"), kind: 0, shown: false });
            }
        }
        Ok(ObjectiveTable { records })
    }

    /// `0x00C80390`: shown (`on`) or hidden by id and the type; false when the id is not in the
    /// table (the exe logs and leaves the type alone).
    pub fn apply(&mut self, id: u32, on: bool, kind: u32) -> bool {
        let Some(r) = self.records.iter_mut().find(|r| r.id == id as i32) else { return false };
        r.shown = on;
        r.kind = kind as i32;
        true
    }

    /// `0x00C2D880`: the shown records for the radar, in table order.
    pub fn points(&self) -> Points {
        let (mut first, mut second) = (Vec::new(), Vec::new());
        for r in self.records.iter().filter(|r| r.shown) {
            let (list, p) = if r.kind == 1 { (&mut second, [r.pos[0], r.pos[2]]) } else { (&mut first, [r.pos[0], r.pos[2]]) };
            if list.len() < MAX_MARKERS {
                list.push(p);
            }
        }
        (first, second)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> ObjectiveTable {
        let rec = |id, x, z, kind| Record { pos: [x, 5.0, z, 1.0], id, room: 1, kind, shown: false };
        ObjectiveTable { records: vec![rec(0, 1.0, 2.0, 0), rec(1, 3.0, 4.0, 0), rec(2, 5.0, 6.0, 0)] }
    }

    #[test]
    fn shown_by_id_and_type() {
        let mut t = table();
        assert_eq!(t.points(), (vec![], vec![]));
        assert!(t.apply(1, true, 0));
        assert!(t.apply(2, true, 1));
        assert_eq!(t.points(), (vec![[3.0, 4.0]], vec![[5.0, 6.0]]));
        // Hidden again with the second argument not 1.
        assert!(t.apply(1, false, 0));
        assert_eq!(t.points().0, Vec::<[f32; 2]>::new());
        // An unknown id fails and writes nothing.
        assert!(!t.apply(9, true, 1));
    }

    #[test]
    fn ten_of_each() {
        let mut t = ObjectiveTable::default();
        for i in 0..12 {
            t.records.push(Record { pos: [i as f32, 0.0, 0.0, 1.0], id: i, room: -1, kind: 0, shown: true });
        }
        assert_eq!(t.points().0.len(), MAX_MARKERS);
    }

    #[test]
    #[ignore]
    fn r00_files() {
        let vfs = mgrr_vfs::Vfs::open_default().expect("install");
        for (phase, ids) in [("pa10", [0, 1]), ("pa15", [0, 1])] {
            let bytes = vfs.read(&format!("ph{}/{phase}.dat", &phase[1..2])).unwrap();
            let dat = mgrr_formats::dat::Dat::parse(&bytes).unwrap();
            let t = ObjectiveTable::parse(dat.get(&format!("{phase}_ObjectivePos.bxm")).unwrap()).unwrap();
            assert_eq!(t.records.iter().map(|r| r.id).collect::<Vec<_>>(), ids);
            assert!(t.records.iter().all(|r| r.kind == 0 && !r.shown));
        }
    }
}
