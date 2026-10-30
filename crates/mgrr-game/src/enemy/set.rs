//! `<phase>_EnemySet.bxm`: where a phase's enemies stand and how they start
//! (read at phase load by `0x00C2A370`, root `NewEmSetRoot`; one `SetInfo` by
//! `0x00CA1790`).
//!
//! ```text
//! NewEmSetRoot
//!   Corps ×32                  a squad; <Setting Name read loading..>
//!     CorpsRoot/MemberList
//!       GroupList GROUP_00..15  <Setting Difficulty=bits Flag GenerateType..>
//!         diffInfo diff=..
//!           EnemyList/SetInfo   one enemy (attributes below), <SetNo>
//!     GeneratePos / GroupAreaList / PathList
//! ```
//!
//! `SetInfo` attributes (stored on the object as `cObj` fields, names from
//! the MGR plugin SDK): `Id` the object id (`0x20142` = `em0142`), `Trans`
//! the position, `Rotation` the yaw (radians), `SetType` (+0x4A0, the
//! soldier's weapons), `Type` (+0x4A4), `SetFlag` (+0x4A8), `SetRtn` (+0x4AC,
//! the starting routine), `Hp` (−1 = the battle parameters'), `ReflexView*` /
//! `ScoutView*` (sight: yaw half-angle°, pitch°, distance m).
//!
//! The record `0x00CA1790` fills (offsets): `Trans` `+0x1C`, `Rotation`
//! `+0x40`, `SetType` `+0x44`, `Type` `+0x48`, `SetRtn` `+0x4C`, `SetFlag`
//! `+0x50`, `PathNo` `+0x58`, `WaypointNo` `+0x5C`, `SetWait` `+0x60`,
//! `ParentId` `+0x64`, `PartsNo` `+0x68`, `HashNo` `+0x6C`, `Param` `+0x70`,
//! `BezierNo` `+0x74`, `ItemId` `+0x7C`, `GroupPos` `+0x80`, `InitialRtn`
//! `+0xD4`, `InitialTime` `+0xD8`, `InitialPos` `+0xDC`, `InitialPosDirY`
//! `+0xE8`, `ItemAlias` `+0xF4`, `Free0` / drops `+0xF8..+0xFB`, the views
//! `+0xFC..+0x110`. Defaults the reader writes first: `+0x0C`, `+0x64`,
//! `+0x68`, `+0x74`, `+0x78`, `+0x7C` = -1, `PathNo` and most others 0;
//! `WaypointNo` / `SetWait` keep the caller's record (not traced). A
//! missing `PathNo` reads 0 as in the exe (`+0x58` = 0 before the reads;
//! only the Gekko's placement `0x00B69F50` reads it: `0x00AA0BA0(PathNo,
//! corps)` and the route start when `PathNo` != -1 and `SetRtn` = 1). An enemy keeps the record at
//! `+0xAB0` (`ItemAlias` → `+0xBA4`, the views → `+0xBAC`), so the Gekko's
//! placement reads `SetRtn` at `+0xAFC`, `PathNo` `+0xB08`, `WaypointNo`
//! `+0xB0C`, `BezierNo` `+0xB24`, `InitialRtn` `+0xB84`, `InitialPos` `+0xB8C`.
//!
//! The group `Setting Difficulty` is a bit mask of the difficulties a group
//! appears on: the reader `0x00CA6270` keeps a group only when
//! `Difficulty & (1 << difficulty)` (the difficulty from `0x00C18770`, 0 Easy
//! .. 4 Revengeance) — pa10: 7 = Easy / Normal / Hard, 24 = Very Hard /
//! Revengeance (the Gekkos), 31 = all. Inside a group the `diffInfo` whose
//! `diff` is nearest the difficulty wins (ties toward Hard). The sub-phase's `EnemyRequest`
//! names the corps the phase starts with (pa10 `start`: corps 0, "初期イベント用",
//! the opening event's three blade soldiers).

use bevy::prelude::*;
use mgrr_formats::bxm::{Bxm, Node};

/// Difficulty index (the battle parameters' columns and the group bits).
pub const NORMAL: u32 = 1;

/// One `SetInfo`.
#[derive(Debug, Clone, PartialEq)]
pub struct SetInfo {
    pub corps: usize,
    pub group: usize,
    pub set_no: u32,
    /// Object id (`0x20142` = `em0142`).
    pub id: u32,
    pub trans: Vec3,
    pub rotation: f32,
    pub set_type: i32,
    pub kind: i32,
    pub set_flag: u32,
    pub set_rtn: i32,
    pub hp: i32,
    /// `PathNo` (record `+0x58`, the enemy's `+0xB08`; 0 when absent, -1
    /// none).
    pub path_no: i32,
    /// `BezierNo` (record `+0x74`, the enemy's `+0xB24`; default -1).
    pub bezier_no: i32,
    /// `InitialRtn` (record `+0xD4`, the enemy's `+0xB84`).
    pub initial_rtn: i32,
    /// `InitialPos` (record `+0xDC`, the enemy's `+0xB8C`).
    pub initial_pos: Vec3,
    /// Sight: (yaw half-angle°, pitch°, distance m).
    pub reflex_view: (f32, f32, f32),
    pub scout_view: (f32, f32, f32),
    /// `ItemAlias` (record `+0xF4`, the enemy's `+0xBA4`): the alias hash
    /// of the item the enemy drops instead of its class's rate table
    /// (`0x00ACF6E0` → vtable `+0x36C` `0x00AC4C20`); R-00: `0x36F036E1`
    /// FallViscera on the soldiers, `0x5E77DF51` FallVisceraMeca on the
    /// Gekkos, 0 = none.
    pub item_alias: u32,
    /// `Free0` (byte `+0xF8`, the enemy's `+0xBA8`): the collectable's
    /// index when `SetFlag` bit 28 is set (`0x00957BD0`).
    pub free0: i32,
    /// `DropItemNormal` / `DropItemStealth` / `VisceraTableNo` (bytes
    /// `+0xF9..+0xFB`; not read by the R-00 classes' drops).
    pub drop_item_normal: i32,
    pub drop_item_stealth: i32,
    pub viscera_table_no: i32,
}

impl SetInfo {
    /// `em0142` for id `0x20142`.
    pub fn object_name(&self) -> String {
        object_name(self.id)
    }
}

/// `<prefix><hex>` of an object id: `0x2xxxx` = `em`, `0x3xxxx` = `wp`.
pub fn object_name(id: u32) -> String {
    let prefix = match id >> 16 {
        1 => "pl",
        2 => "em",
        3 => "wp",
        4 => "et",
        5 => "ef",
        6 => "it",
        7 => "bg",
        0xA => "ba",
        0xB => "bm",
        0xC => "bh",
        _ => "ob",
    };
    format!("{prefix}{:04x}", id & 0xFFFF)
}

/// A corps (squad).
#[derive(Debug, Clone, Default)]
pub struct Corps {
    pub index: usize,
    pub name: String,
    /// (group index, difficulty bits, members).
    pub groups: Vec<(usize, u32, Vec<SetInfo>)>,
}

/// The whole file.
#[derive(Debug, Clone, Default)]
pub struct EnemySet {
    pub corps: Vec<Corps>,
}

fn v3(s: Option<&str>) -> Vec3 {
    let v: Vec<f32> = s.map(|s| s.split_whitespace().filter_map(|x| x.parse().ok()).collect()).unwrap_or_default();
    if v.len() == 3 {
        Vec3::new(v[0], v[1], v[2])
    } else {
        Vec3::ZERO
    }
}

fn num<T: std::str::FromStr>(n: &Node, k: &str) -> Option<T> {
    n.attr(k).and_then(|v| v.trim().parse().ok())
}

impl EnemySet {
    pub fn parse(bytes: &[u8]) -> anyhow::Result<EnemySet> {
        let bxm = Bxm::parse(bytes)?;
        let root = &bxm.root;
        let mut out = EnemySet::default();
        for (ci, corps) in root.children_named("Corps").enumerate() {
            let mut c = Corps { index: ci, ..Default::default() };
            if let Some(s) = corps.child("Setting") {
                c.name = s.attr("Name").unwrap_or("").to_string();
            }
            let Some(members) = corps.find("MemberList") else {
                out.corps.push(c);
                continue;
            };
            for (gi, group) in members.children_named("GroupList").enumerate() {
                let bits = group.child("Setting").and_then(|s| num::<u32>(s, "Difficulty")).unwrap_or(0);
                let mut list = Vec::new();
                for diff in group.children_named("diffInfo") {
                    let Some(el) = diff.child("EnemyList") else { continue };
                    for s in el.children_named("SetInfo") {
                        let view = |a: &str, x: &str, d: &str| (num(s, a).unwrap_or(60.0), num(s, x).unwrap_or(15.0), num(s, d).unwrap_or(15.0));
                        list.push(SetInfo {
                            corps: ci,
                            group: gi,
                            set_no: s.child_text("SetNo").and_then(|t| t.trim().parse().ok()).unwrap_or(0),
                            id: num::<u64>(s, "Id").unwrap_or(0) as u32,
                            trans: v3(s.attr("Trans")),
                            rotation: num(s, "Rotation").unwrap_or(0.0),
                            set_type: num(s, "SetType").unwrap_or(0),
                            kind: num(s, "Type").unwrap_or(0),
                            set_flag: num::<u64>(s, "SetFlag").unwrap_or(0) as u32,
                            set_rtn: num(s, "SetRtn").unwrap_or(0),
                            hp: num(s, "Hp").unwrap_or(-1),
                            path_no: num(s, "PathNo").unwrap_or(0),
                            bezier_no: num(s, "BezierNo").unwrap_or(-1),
                            initial_rtn: num(s, "InitialRtn").unwrap_or(0),
                            initial_pos: v3(s.attr("InitialPos")),
                            reflex_view: view("ReflexViewAngY", "ReflexViewAngX", "ReflexViewDist"),
                            scout_view: view("ScoutViewAngY", "ScoutViewAngX", "ScoutViewDist"),
                            item_alias: num::<u64>(s, "ItemAlias").unwrap_or(0) as u32,
                            free0: num(s, "Free0").unwrap_or(-1),
                            drop_item_normal: num(s, "DropItemNormal").unwrap_or(0),
                            drop_item_stealth: num(s, "DropItemStealth").unwrap_or(0),
                            viscera_table_no: num(s, "VisceraTableNo").unwrap_or(0),
                        });
                    }
                }
                if !list.is_empty() {
                    c.groups.push((gi, bits, list));
                }
            }
            out.corps.push(c);
        }
        Ok(out)
    }

    /// The enemies of corps `corps` on difficulty `difficulty` (0 Easy, 1
    /// Normal, 2 Hard, 3 Very Hard, 4 Revengeance).
    pub fn members(&self, corps: usize, difficulty: u32) -> Vec<SetInfo> {
        let Some(c) = self.corps.get(corps) else { return Vec::new() };
        c.groups.iter().filter(|(_, bits, _)| bits & (1 << difficulty) != 0).flat_map(|(_, _, l)| l.iter().cloned()).collect()
    }
}

/// `EnemyRequest` of a sub-phase in `<phase>_sub.bxm` (the corps it starts).
pub fn enemy_request(sub_bxm: &[u8], subphase: &str) -> Option<usize> {
    let bxm = Bxm::parse(sub_bxm).ok()?;
    let list = bxm.root.find("InfoList")?;
    let sp = list.children_named("SubPhase").find(|s| s.attr("name") == Some(subphase))?;
    sp.child_text("EnemyRequest")?.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(object_name(0x20142), "em0142");
        assert_eq!(object_name(0x30030), "wp0030");
    }

    /// R-00's opening corps: three blade soldiers (em0142) on Normal.
    #[test]
    #[ignore]
    fn pa10_corps_0() {
        let vfs = mgrr_vfs::Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
        let bytes = vfs.read("pha/pa10.dat").unwrap();
        let dat = mgrr_formats::dat::Dat::parse(&bytes).unwrap();
        let set = EnemySet::parse(dat.get("pa10_EnemySet.bxm").unwrap()).unwrap();
        assert_eq!(set.corps.len(), 32);
        let m = set.members(0, NORMAL);
        assert_eq!(m.len(), 3, "{m:?}");
        assert!(m.iter().all(|s| s.id == 0x20142 && s.set_rtn == 6 && s.set_type == 0));
        assert_eq!(m[0].scout_view, (60.0, 20.0, 25.0));
        assert_eq!(enemy_request(dat.get("pa10_sub.bxm").unwrap(), "start"), Some(0));
        // Corps 1: one blade soldier and two rifle soldiers, then Gekko on Very Hard+.
        let c1 = set.members(1, NORMAL);
        assert_eq!(c1.iter().map(|s| s.set_type).collect::<Vec<_>>(), vec![0, 1, 1]);
        // Corps 10's Gekko is in a `Difficulty` 24 group: Very Hard / Revengeance.
        assert!(set.members(10, NORMAL).iter().all(|s| s.id != 0x20030));
        assert!(set.members(10, 3).iter().any(|s| s.id == 0x20030 && s.set_type == 1));
    }

    /// No Gekko anywhere in the retail R-00 below Very Hard: of the phases the
    /// game plays (`pa10`, `pa15`, `pa50`, `pa70`, the ones with BGM banks and
    /// subtitles; `pa20`..`pa90` are old-format `EmSetRoot` prototypes the
    /// retail flow never loads — `pa40`'s trigger script is the one calling
    /// `prologGekkoAppearEvent`), only `pa10` places Gekkos, all in
    /// `Difficulty` 24 groups (bits 3 / 4: Very Hard / Revengeance).
    #[test]
    #[ignore]
    fn r00_gekkos_only_on_very_hard_and_up() {
        let vfs = mgrr_vfs::Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
        let mut seen = Vec::new();
        for phase in ["pa10", "pa15", "pa50", "pa70"] {
            let bytes = vfs.read(&format!("pha/{phase}.dat")).unwrap();
            let dat = mgrr_formats::dat::Dat::parse(&bytes).unwrap();
            let set = EnemySet::parse(dat.get(&format!("{phase}_EnemySet.bxm")).unwrap()).unwrap();
            for corps in 0..set.corps.len() {
                for difficulty in 0..5 {
                    let gekkos = set.members(corps, difficulty).iter().filter(|s| (0x20030..=0x20035).contains(&s.id)).count();
                    if gekkos > 0 {
                        assert!(difficulty >= 3, "{phase} corps {corps}: {gekkos} Gekko(s) on difficulty {difficulty}");
                        seen.push((phase, corps, difficulty));
                    }
                }
            }
        }
        assert!(seen.contains(&("pa10", 10, 3)) && seen.contains(&("pa10", 21, 4)), "{seen:?}");
    }

    /// Which start routines (`SetRtn`, `+0x4AC`) R-00's phases use on Normal.
    #[test]
    #[ignore]
    fn r00_start_routines() {
        let vfs = mgrr_vfs::Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
        let mut seen = std::collections::BTreeMap::new();
        for phase in ["pa10", "pa15", "pa50", "pa70"] {
            let bytes = vfs.read(&format!("pha/{phase}.dat")).unwrap();
            let dat = mgrr_formats::dat::Dat::parse(&bytes).unwrap();
            let set = EnemySet::parse(dat.get(&format!("{phase}_EnemySet.bxm")).unwrap()).unwrap();
            for corps in 0..set.corps.len() {
                for s in set.members(corps, NORMAL) {
                    if (0x20010..=0x20015).contains(&s.id) || (0x20140..=0x20145).contains(&s.id) {
                        *seen.entry((phase, s.id, s.set_rtn, s.set_type)).or_insert(0) += 1;
                    }
                }
            }
        }
        eprintln!("{seen:?}");
    }

    /// The Gekkos' `SetRtn` / `PathNo` in R-00 (every difficulty's groups):
    /// the route start of `0x00B69F50` needs `PathNo` != -1 and `SetRtn` 1.
    #[test]
    #[ignore]
    fn r00_gekko_routes() {
        let vfs = mgrr_vfs::Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
        let mut seen = std::collections::BTreeMap::new();
        for phase in ["pa10", "pa15", "pa50", "pa70"] {
            let bytes = vfs.read(&format!("pha/{phase}.dat")).unwrap();
            let dat = mgrr_formats::dat::Dat::parse(&bytes).unwrap();
            let set = EnemySet::parse(dat.get(&format!("{phase}_EnemySet.bxm")).unwrap()).unwrap();
            for c in &set.corps {
                for (_, _, list) in &c.groups {
                    for s in list.iter().filter(|s| s.id == 0x20030) {
                        *seen.entry((phase, s.set_rtn, s.path_no, s.bezier_no)).or_insert(0) += 1;
                    }
                }
            }
        }
        eprintln!("{seen:?}");
        // pa10's four Gekkos name `PathNo` -1 and `SetRtn` 0: no route
        // start in R-00, the `PathNo` default never applies.
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), vec![(("pa10", 0, -1, -1), 4)]);
    }
}
