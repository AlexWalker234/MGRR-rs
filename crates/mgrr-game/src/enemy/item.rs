//! Items the enemies drop: the exe's drop roll, the dropped viscera (the
//! "self-repair units" of R-00's radio hint, `pa10_HINT_ITEM`), its pickup
//! and what it gives back.
//!
//! **When an enemy drops** (`docs/enemies.md` "Item drops"): the soldier's
//! deaths call the class drop (vtable `+0x364`, `0x00ACF6E0`) with the class
//! object `0x20010` — at the vanish after a normal death (`0x00B346D0`, from
//! `0x00B3F320` / `0x00B3F750` / `0x00B3F940` / `0x00B359E0`; a cut into
//! pieces goes through `0xB0002`, `0x00B3B110` → `0x00B3F940`, which drops
//! at once), and from the late death `0xB0004` (`0x00B3F9E0`); the Gekko's
//! death explosion (`0x00B67710`) with `0x20030`. `0x00ACF6E0` drops only
//! for an enemy placed by the EnemySet (`+0xA50`), once per set slot (the
//! set manager `0x01C78CB0`'s counter per corps and `SetNo`, `0x00C2A5B0` /
//! `0x00C9EEF0`: the first death of that slot), never when a Zandatsu gut
//! was taken out of it (`+0xBFC`, set by `0x00C5F540` / `0x00AE11F0`: the
//! gut becomes the item itself). Then:
//!
//! * `SetFlag` bit 28: the collectable `Free0` (`0x00957BD0`; not in R-00).
//! * `ItemAlias` (`+0xBA4`) ≠ 0: that item, always (vtable `+0x36C`
//!   `0x00AC4C20` → `0x009577E0`, "ItemAliasCheck"). R-00's `em0142` blade
//!   soldiers carry `0x36F036E1` FallViscera, its Gekkos `0x5E77DF51`
//!   FallVisceraMeca.
//! * else (and `SetFlag` bit 31 clear) the class's rate table
//!   (`<class>_ItemRate.bxm`, `0x00A92A30` → `0x00954780`): the unit whose
//!   `Type` is the class's key (vtable `+0x368`: `Em0010` `0x00B347F0`,
//!   `Em0030` `0x00B67800`), a roll 0..=100 (`0x00DDE2A0`) against the
//!   unit's percentages in order (`0x00950700`), dropped by `0x00957640`
//!   ("ItemDropEmCheck"). R-00's `em0140` soldiers: 30 % InfoChip(S).
//!
//! Every drop is placed by the ground check `0x009568F0`: a ray from 2 m
//! above the enemy's position down to 0.1 m below it; on a hit the item
//! starts 0.5 m above the hit, else at the position itself; then
//! `core_se_sys_item_drop` plays there.
//!
//! **The viscera item** (`cItemStageDropViscera` `0x01650314` around the
//! object `It0500` `0x0169CCEC` / `It0510`, model `it0500` "naizou_syo" with
//! `et0501`'s textures, `0x005E8070`): the splash `0x005EB860` throws it
//! (thrown along or against Raiden's velocity when he moves, else in a
//! random direction; horizontal speed `VisInjXZMin..Max` = 0.06..0.1 m a
//! frame, up `VisInjYMin` 0.05 m a frame), it falls with the item physics
//! `0x005ED850` (fall speed grows by 0.001 m a frame each frame up to 0.2,
//! the defaults `0x0094EAF0`), stops on walls (`0x005EA150`,
//! "ItemSplash_XZ") and lands on the ground (`0x005EC7B0`, "ItemSplash_Y":
//! a cast from 0.401 m above it to its next height − 0.05 m), rechecking the
//! ground every 10 frames. Its `light_mesh` glows cyan (variation 0,
//! `0x005E9110`: `0xFF00FFFF`) with EST 5 of its pack (`0x005E8280`).
//! Picked up (`0x009508B0`) when it lies on the ground (`EnableGetCount` = 1
//! frame after landing, `0x005E86F0`) inside Raiden's pick-up volume
//! (`0x01886C30`, set from his matrix each frame by `0x00D9C9A0`: radius
//! 1.5 m, 2 m high from 0.3 m below his root, `0x00955380`, tested by
//! `0x00D9C6C0`); then (`0x005EC410`) Raiden gains `Viscera_Hp` hit points
//! and `Viscera_En` energy of the difficulty (`ItemCureParam.bxm`: 800 /
//! 400 / 300 / 200 / 200 and 960 / 400 / 300 / 200 / 200), core EST 64
//! flashes at the item and his pack's EST 199 on him,
//! `core_se_sys_item_get` plays and the item goes 60 frames later. Lying
//! there it blinks after `VisKillFlaTime` (20 s, every `VisFlaFrame` = 2
//! frames) and is gone after `VisKillTime` (22 s) (`0x005E8FC0`).
//!
//! DEVIATIONS: the RNG is our own seed of the exe's LCG (`0x00DDE2A0`), not
//! its global stream; the casts are rays against our collision (the exe's
//! linear casts run a frame late and filter by layer); the pick-up message
//! (`0x00CBAC80`: message 0x76 / 0x78 into `cItemGetDisp`) is not drawn;
//! items other than the viscera (InfoChips, grenades, energy packs of the
//! rate tables) are rolled and logged but not spawned; the drop position
//! is the enemy's root (the exe's bone `0x009F8B40` was not traced).

use super::brain::Class;
use crate::audio::{GameAudio, SoundQueue};
use crate::collision::CollisionWorld;
use crate::game::{AppState, GameClock, GameVfs};
use crate::player::controller::{Controller, MAX_HP};
use crate::player::Player;
use crate::render::d3d::Category;
use crate::render::model::{upload_model, GameModel};
use crate::stage::{StageInfo, Uploads};
use anyhow::{Context as ContextExt, Result};
use bevy::prelude::*;
use mgrr_formats::bxm::{Bxm, Node};
use mgrr_formats::wta::TextureSet;
use std::collections::{HashMap, HashSet};

/// `FallViscera` (item 14, `it0500`) and `FallVisceraMeca` (39, `it0510`).
pub const VISCERA: u32 = 0x36F0_36E1;
pub const VISCERA_MECA: u32 = 0x5E77_DF51;
/// Item `Type` 9: dropped viscera (`0x00954A90` → `0x00952DB0`).
pub const TYPE_VISCERA: i32 = 9;
/// Sound objects of items: `ITEM_OBJECT_BASE + n % 16`.
pub const ITEM_OBJECT_BASE: mgrr_audio::GameObject = 340;

/// One `itemlist.bxm` entry (`stItemData`, read by `0x0094CB90`).
#[derive(Debug, Clone, PartialEq)]
pub struct ItemData {
    /// `Id` (`+0`): what the rate tables name.
    pub id: u32,
    /// `Type` (`+4`): the drop object class (`0x00954A90`).
    pub kind: i32,
    /// `Alias` (`+8`): the hash the possessions and `ItemAlias` use.
    pub alias: u32,
    /// `ObjId` (`+0xC`): the model object (`it0500` → `0x70500`).
    pub obj_id: u32,
    pub max_possession: i32,
    pub get_point: i32,
    pub disp_name: String,
    /// `Param_1..4` (`+0x38`, −1 when absent).
    pub params: [f32; 4],
}

/// `core.dat`'s `itemlist.bxm` (`0x00955CB0`).
#[derive(Debug, Clone, Default)]
pub struct ItemList(pub Vec<ItemData>);

impl ItemList {
    pub fn parse(bytes: &[u8]) -> Result<ItemList> {
        let bxm = Bxm::parse(bytes)?;
        let mut out = Vec::new();
        for n in bxm.root.children_named("Item") {
            let text = |k: &str| n.child_text(k).unwrap_or("").trim().to_string();
            let int = |k: &str| text(k).parse::<i32>().ok();
            let mut params = [-1.0; 4];
            for (i, p) in params.iter_mut().enumerate() {
                if let Ok(v) = text(&format!("Param_{}", i + 1)).parse() {
                    *p = v;
                }
            }
            out.push(ItemData {
                id: int("Id").unwrap_or(-1) as u32,
                kind: int("Type").unwrap_or(-1),
                alias: u32::from_str_radix(&text("Alias"), 16).unwrap_or(0),
                obj_id: object_id(&text("ObjId")),
                max_possession: int("MaxPossession").unwrap_or(0),
                get_point: int("GetPoint").unwrap_or(0),
                disp_name: text("DispName"),
                params,
            });
        }
        Ok(ItemList(out))
    }

    /// `0x0094DF20`: by `Id` (the last match wins, as the exe's loop).
    pub fn by_id(&self, id: u32) -> Option<&ItemData> {
        self.0.iter().rev().find(|i| i.id == id)
    }

    /// `0x0094DFD0`: by alias hash.
    pub fn by_alias(&self, alias: u32) -> Option<&ItemData> {
        self.0.iter().find(|i| i.alias == alias)
    }
}

/// `"it0500"` → `0x70500` (`0x009FDE60`: the object prefixes of
/// `set::object_name`).
pub fn object_id(name: &str) -> u32 {
    let lower = name.to_ascii_lowercase();
    if lower.len() < 6 {
        return 0;
    }
    let kind = match &lower[..2] {
        "pl" => 1,
        "em" => 2,
        "wp" => 3,
        "et" => 4,
        "ef" => 5,
        "it" => 7,
        "bg" => 7,
        "ba" => 0xA,
        "bm" => 0xB,
        "bh" => 0xC,
        _ => return 0,
    };
    u32::from_str_radix(&lower[2..6], 16).map_or(0, |n| (kind << 16) | n)
}

/// One entry of a rate unit (8 bytes in the exe: id, percentage, params).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateEntry {
    pub item: u16,
    pub rate: u16,
    /// `ParamSet` `Param_1` / `Param_2` (the exe looks the `ParamSet` up
    /// by name, so every entry of a unit gets the first one's).
    pub params: [u16; 2],
}

/// `<class>_ItemRate.bxm` (`0x00953960` / `0x00953680`): rate units by key.
#[derive(Debug, Clone, Default)]
pub struct ItemRate {
    /// `ObjId` (`Em0010` → `0x20010`).
    pub obj: u32,
    /// (`Type` key, entries).
    pub units: Vec<(u32, Vec<RateEntry>)>,
}

impl ItemRate {
    pub fn parse(bytes: &[u8]) -> Result<ItemRate> {
        let bxm = Bxm::parse(bytes)?;
        let root = &bxm.root;
        let obj = object_id(root.child_text("ObjId").unwrap_or("").trim());
        let count: usize = root.child_text("TypeNum").and_then(|t| t.trim().parse().ok()).unwrap_or(0);
        let mut units = Vec::new();
        for i in 0..count {
            let Some(u) = root.child(&format!("Unit_{i}")) else { continue };
            let num = |n: &Node, k: &str| n.child_text(k).and_then(|t| t.trim().parse::<u32>().ok());
            let key = num(u, "Type").unwrap_or(0);
            let n = num(u, "RateNum").unwrap_or(0) as usize;
            let mut entries = Vec::new();
            if let Some(ru) = u.child("RateUnit") {
                let ps = ru.child("ParamSet");
                let params = [1, 2].map(|k| ps.and_then(|p| num(p, &format!("Param_{k}"))).unwrap_or(0) as u16);
                for k in 1..=n {
                    let item = num(ru, &format!("RateId_{k}")).unwrap_or(0) as u16;
                    let rate = num(ru, &format!("RateParam_{k}")).unwrap_or(0) as u16;
                    entries.push(RateEntry { item, rate, params });
                }
            }
            units.push((key, entries));
        }
        Ok(ItemRate { obj, units })
    }

    /// `0x00950700`: the unit `key`'s entry for a roll of 0..=100 (`roll`
    /// falls in `[sum before, sum before + rate)`), `None` past the last.
    pub fn pick(&self, key: u32, roll: u16) -> Option<RateEntry> {
        let (_, entries) = self.units.iter().find(|(k, _)| *k == key)?;
        let mut acc = 0u16;
        for e in entries {
            if roll >= acc && roll < acc + e.rate {
                return Some(*e);
            }
            acc += e.rate;
        }
        None
    }
}

/// The item objects' physics block (`0x01B373A0 + 0x3C`, defaults by
/// `0x0094EAF0`, `ItemGenericParam.bxm` read by `0x0094B1F0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObjectParams {
    /// `GetCount` (`+0`), `AddRot` (`+4`, the spin in degrees a frame),
    /// `SpAddRot` (`+8`), `VanishFar` (`+0xC`).
    pub get_count: f32,
    pub add_rot: f32,
    pub sp_add_rot: f32,
    pub vanish_far: f32,
    /// `+0x10`: frames between the ground rechecks while lying.
    pub recheck: f32,
    /// `+0x14`: the fall speed's growth (m a frame, a frame).
    pub gravity: f32,
    /// `+0x18`: the largest fall speed (m a frame).
    pub max_fall: f32,
    /// `+0x28`: bounces (the viscera never bounces: `+0x909` stays 0).
    pub bounces: u32,
    /// `EnableGetCount` (`+0x2C`): frames on the ground before it can be
    /// picked up.
    pub enable_get_count: f32,
}

impl Default for ObjectParams {
    /// `0x0094EAF0`.
    fn default() -> Self {
        ObjectParams { get_count: 20.0, add_rot: 2.0, sp_add_rot: 10.0, vanish_far: 100.0, recheck: 10.0, gravity: 0.001, max_fall: 0.2, bounces: 2, enable_get_count: 30.0 }
    }
}

/// The viscera block (`+0x7C`, `0x0094B3D0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VisceraParams {
    /// Seconds lying until it blinks / until it goes.
    pub kill_fla_time: f32,
    pub kill_time: f32,
    /// Frames between blink toggles.
    pub fla_frame: f32,
    /// The splash: horizontal speed range, up speed (m a frame).
    pub inj_xz_min: f32,
    pub inj_xz_max: f32,
    pub inj_y_min: f32,
    pub inj_y_max: f32,
}

impl Default for VisceraParams {
    /// `0x0094EAF0` (`+0x7C..+0x94`).
    fn default() -> Self {
        VisceraParams { kill_fla_time: 6.0, kill_time: 7.0, fla_frame: 2.0, inj_xz_max: 0.06, inj_xz_min: 0.1, inj_y_max: 0.05, inj_y_min: 0.1 }
    }
}

/// `ItemCureParam.bxm` (`0x0094AC80`): what the viscera give per difficulty.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CureParams {
    pub viscera_hp: [i32; 5],
    pub viscera_en: [f32; 5],
}

fn float_of(n: &Node, k: &str) -> Option<f32> {
    n.child_text(k).and_then(|t| t.trim().parse().ok())
}

/// Reads `ItemGenericParam.bxm` over the defaults (`0x0094B5E0`).
pub fn read_generic(bytes: &[u8]) -> Result<(ObjectParams, VisceraParams)> {
    let bxm = Bxm::parse(bytes)?;
    let r = &bxm.root;
    let mut o = ObjectParams::default();
    let mut v = VisceraParams::default();
    for (k, slot) in [("GetCount", &mut o.get_count), ("AddRot", &mut o.add_rot), ("SpAddRot", &mut o.sp_add_rot), ("VanishFar", &mut o.vanish_far), ("EnableGetCount", &mut o.enable_get_count)] {
        if let Some(x) = float_of(r, k) {
            *slot = x;
        }
    }
    for (k, slot) in [
        ("VisKillFlaTime", &mut v.kill_fla_time),
        ("VisKillTime", &mut v.kill_time),
        ("VisFlaFrame", &mut v.fla_frame),
        ("VisInjXZMin", &mut v.inj_xz_min),
        ("VisInjXZMax", &mut v.inj_xz_max),
        ("VisInjYMin", &mut v.inj_y_min),
        ("VisInjYMax", &mut v.inj_y_max),
    ] {
        if let Some(x) = float_of(r, k) {
            *slot = x;
        }
    }
    Ok((o, v))
}

/// Reads `ItemCureParam.bxm`.
pub fn read_cure(bytes: &[u8]) -> Result<CureParams> {
    let bxm = Bxm::parse(bytes)?;
    let r = &bxm.root;
    let mut c = CureParams::default();
    for i in 0..5 {
        c.viscera_hp[i] = float_of(r, &format!("Viscera_Hp_{i}")).unwrap_or(0.0) as i32;
        c.viscera_en[i] = float_of(r, &format!("Viscera_En_{i}")).unwrap_or(0.0);
    }
    Ok(c)
}

/// The exe's LCG (`0x00DDE2A0` / `0x00DDE300`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lcg(pub u32);

impl Lcg {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(0x0019_660D).wrapping_add(0x3C6E_F35F);
        self.0
    }

    /// `0x00DDE2A0`: an integer in `lo..=hi`.
    pub fn int(&mut self, lo: u16, hi: u16) -> u16 {
        let v = self.next();
        ((((u32::from(hi) - u32::from(lo)) + 1) * (v >> 16)) >> 16) as u16 + lo
    }

    /// `0x00DDE300`: `(1 − f)·b + a·f` with `f` in 0..1.
    pub fn float(&mut self, a: f32, b: f32) -> f32 {
        let f = (self.next() >> 8) as f32 / 16_777_216.0;
        (1.0 - f) * b + a * f
    }
}

impl Default for Lcg {
    fn default() -> Self {
        Lcg(0x0001_D0E5)
    }
}

/// The class's drop key (vtable `+0x368`). `Em0010` `0x00B347F0`: by the
/// object id, +1 with flag `+0xDD8` 0x4000 and +2 with `+0xDD4` 0x4000000
/// (`late`: the death `0xB0004`, `0x00B3F9E0`); `Em0030` `0x00B67800`:
/// `+0xE68` 0x20 → +1, 0x40 → +2. The port sets neither of the flags'
/// sources but the late death (*`+0xDD8` 0x4000 not traced*).
pub fn drop_key(class: Class, id: u32, late: bool) -> u32 {
    match class {
        Class::Soldier => {
            let base = match id {
                0x20140 => 0,
                0x20142 => 3,
                0x20144 => 6,
                0x20160 => 9,
                0x20150 => 12,
                0x20152 => 15,
                0x20170 => 18,
                _ => return 0,
            };
            // `0x20140` alone: 1 / 2 from the flags without the base switch.
            base + if late { 2 } else { 0 }
        }
        Class::Gekko => match id {
            0x20033 => 3,
            0x20035 => 6,
            _ => 0,
        },
        _ => 0,
    }
}

/// The class object the drop is asked for (`0x00AC96C0`: `0x20071` /
/// `0x20081` fold onto `0x20070` / `0x20080`).
pub fn class_object(class: Class) -> Option<u32> {
    match class {
        Class::Soldier => Some(0x20010),
        Class::Gekko => Some(0x20030),
        _ => None,
    }
}

/// What a dying enemy asks for (`0x00ACF6E0`).
#[derive(Debug, Clone)]
pub struct DropRequest {
    pub class: Class,
    /// The set slot (corps, `SetNo`); `None` = not from the EnemySet.
    pub slot: Option<(usize, u32)>,
    pub id: u32,
    pub set_flag: u32,
    pub item_alias: u32,
    /// The late death (`+0xDD4` 0x4000000).
    pub late: bool,
    /// A gut was taken out (`+0xBFC`).
    pub gut_taken: bool,
    pub pos: Vec3,
}

/// The drop requests of this tick and the slots that dropped.
#[derive(Resource, Debug, Default)]
pub struct ItemDrops {
    pub requests: Vec<DropRequest>,
    pub dropped: HashSet<(usize, u32)>,
    pub rng: Lcg,
    pub spawned: usize,
    pub picked: usize,
}

/// A loaded item model with the pack of its effects.
#[derive(Clone)]
pub struct ItemModel {
    pub model: GameModel,
    pub pack: Option<mgrr_fx::PackId>,
}

/// Everything the items need, loaded with the enemies.
#[derive(Resource, Clone, Default)]
pub struct ItemAssets {
    pub list: ItemList,
    pub rates: HashMap<u32, ItemRate>,
    pub object: ObjectParams,
    pub viscera: VisceraParams,
    pub cure: CureParams,
    /// By object id (`0x70500` / `0x70510`).
    pub models: HashMap<u32, ItemModel>,
    /// Raiden's effect pack (`0x10010`, his pick-up EST 199).
    pub player_pack: Option<mgrr_fx::PackId>,
}

/// The `cyan` of variation 0 (`0x005E9110`: ARGB `0xFF00FFFF` × 1/255).
const GLOW: Vec4 = Vec4::new(0.0, 1.0, 1.0, 1.0);

/// Loads the item data, the rate tables of the R-00 classes and the
/// viscera models (`it0500` / `it0510` drawn with `et0501`'s textures,
/// `0x005E8070` / `0x005E83E0`).
pub fn load_assets(up: &mut Uploads, stage: &StageInfo, vfs: &GameVfs, fx: &mut crate::fx::Effects, shared: Option<&TextureSet>, player_pack: Option<mgrr_fx::PackId>) -> Result<ItemAssets> {
    let core = vfs.read("core.dat").context("core.dat")?;
    let core = mgrr_formats::dat::Dat::parse(&core)?;
    let list = ItemList::parse(core.get("itemlist.bxm").context("itemlist.bxm")?)?;
    let (object, viscera) = read_generic(core.get("ItemGenericParam.bxm").context("ItemGenericParam.bxm")?)?;
    let cure = read_cure(core.get("ItemCureParam.bxm").context("ItemCureParam.bxm")?)?;
    let mut rates = HashMap::new();
    for (dat, file) in [("em/em0012.dat", "em0010_ItemRate.bxm"), ("em/em003f.dat", "em0030_ItemRate.bxm")] {
        let loaded = vfs.read(dat).map_err(anyhow::Error::from).and_then(|b| {
            let d = mgrr_formats::dat::Dat::parse(&b)?;
            ItemRate::parse(d.get(file).with_context(|| format!("{file} not in {dat}"))?)
        });
        match loaded {
            Ok(r) => {
                rates.insert(r.obj, r);
            }
            Err(e) => warn!("item rates {file}: {e:#}"),
        }
    }
    let mut models = HashMap::new();
    for (name, tex_from) in [("it0500", "et/et0501.dat"), ("it0510", "et/et0520.dat")] {
        let path = format!("it/{name}.dat");
        let loaded = mgrr_vfs::object::ObjectFiles::load(vfs, &path).map_err(|e| anyhow::anyhow!("{e:#}")).and_then(|f| {
            let (wmb, tex) = f.model()?;
            let other = mgrr_vfs::object::ObjectFiles::load(vfs, tex_from).ok();
            let other_tex = other.as_ref().and_then(|o| o.model().ok()).map(|(_, t)| t);
            let mut sets: Vec<&TextureSet> = vec![&tex];
            sets.extend(other_tex.as_ref());
            sets.extend(shared);
            let mut u = up.upload(&stage.lighting, Some(&stage.scene), Category::Object);
            let mut model = upload_model(&mut u, name, &wmb, &sets, false);
            tint_light_mesh(&mut u, &mut model);
            Ok(model)
        });
        match loaded {
            Ok(model) => {
                let pack = fx.lib.add_dat(vfs, &path).ok().flatten();
                models.insert(object_id(name), ItemModel { model, pack });
            }
            Err(e) => warn!("item model {path}: {e:#}"),
        }
    }
    info!(
        "items: {} in the list, rate tables {:x?}, viscera {:?}, cure {:?}, models {:x?}",
        list.0.len(),
        rates.keys().collect::<Vec<_>>(),
        viscera,
        cure,
        models.keys().collect::<Vec<_>>()
    );
    Ok(ItemAssets { list, rates, object, viscera, cure, models, player_pack })
}

/// `0x005E9110`: the `light_mesh`'s colour multiplier = the variation's
/// colour (DEVIATION: put in the shader's `prefogcolor_enhance`, the
/// mapping the Zandatsu gut uses, *inferred*).
fn tint_light_mesh(u: &mut crate::render::model::ModelUpload, model: &mut GameModel) {
    let glow: Vec<usize> = model.draws.iter().enumerate().filter(|(_, d)| model.mesh_names.get(d.mesh_index).is_some_and(|n| n == "light_mesh")).map(|(i, _)| i).collect();
    let Some(&first) = glow.first() else { return };
    let Some(d3d) = u.d3d.as_mut() else { return };
    let mi = model.draws[first].material;
    let shader = model.material_info.get(mi).map(|m| m.shader_name.clone()).unwrap_or_default();
    let reg = d3d.shaders.for_material(d3d.assets, &shader).and_then(|t| t.ps_ctab.constants.iter().find(|c| c.name == "prefogcolor_enhance").map(|c| c.register as usize));
    if let (Some(reg), Some(mut mat)) = (reg, u.materials.get(&model.materials[mi]).cloned()) {
        mat.ps[reg] = GLOW;
        model.materials.push(u.materials.add(mat));
        let tinted = model.materials.len() - 1;
        for i in glow {
            model.draws[i].material = tinted;
        }
    }
}

/// `0x009568F0` for the drops: a ray from 2 m above `pos` to 0.1 m below
/// it; a hit → 0.5 m above the hit (`0x00957640`), else `pos`.
pub fn drop_position(world: &CollisionWorld, pos: Vec3) -> Vec3 {
    let start = pos + Vec3::Y * 2.0;
    match world.raycast(start, Vec3::NEG_Y, 2.1) {
        Some(h) => h.point + Vec3::Y * 0.5,
        None => pos,
    }
}

/// A dropped viscera (`It0500` / `It0510` with its `cItemStageDropViscera`).
#[derive(Component, Debug, Clone)]
pub struct Viscera {
    pub alias: u32,
    pub obj_id: u32,
    pub pos: Vec3,
    /// The model's rotation (a dropped gut's).
    pub rot: Quat,
    /// The splash direction (degrees, `+0x8C0`) and speeds (`+0x8D0`
    /// horizontal, `+0x8C8` vertical; m a frame).
    pub angle: f32,
    pub speed: f32,
    pub vy: f32,
    /// `+0x8CC`: the fall speed's growth so far.
    pub fall: f32,
    /// `+0x908`: lying on the ground.
    pub landed: bool,
    /// `+0x618`: 1 thrown, 2 landed.
    pub state: u8,
    /// `+0x8D4`: frames since the last ground recheck.
    pub recheck: f32,
    /// `+0x8D8`: frames until it can be picked up.
    pub get_wait: f32,
    /// `+0x928` (seconds lying) / `+0x92C` (frames of the blink).
    pub lying: f32,
    pub blink: f32,
    /// `+0x944`: the glow is off (blinking).
    pub dark: bool,
    /// `+0x938` (touched), `+0x93C` (taken), `+0x940` (frames left).
    pub touched: bool,
    pub taken: bool,
    pub leave: f32,
    pub object: mgrr_audio::GameObject,
    pub pack: Option<mgrr_fx::PackId>,
}

impl Viscera {
    /// `0x005EB6A0` (init) + `0x005EB860` (the splash, `splash` = Some):
    /// the splash's `away` = Raiden's horizontal velocity when he moves
    /// (`+0xC20` / `+0xC28`, *inferred*). Without the splash (a dropped
    /// gut, `0x00951970`) it keeps the init's state 0 and up speed and only
    /// falls.
    #[allow(clippy::too_many_arguments)]
    pub fn new(alias: u32, obj_id: u32, pos: Vec3, obj: &ObjectParams, vis: &VisceraParams, splash: Option<Option<Vec2>>, rng: &mut Lcg, object: mgrr_audio::GameObject, pack: Option<mgrr_fx::PackId>) -> Viscera {
        // The init's roll (its result unused) and `+0x8C8`.
        rng.int(0, 5);
        let init_vy = rng.float(vis.inj_y_min, vis.inj_y_min);
        let Some(away) = splash else {
            return Viscera {
                alias,
                obj_id,
                pos,
                rot: Quat::IDENTITY,
                angle: 0.0,
                speed: 0.0,
                vy: init_vy,
                fall: 0.0,
                landed: false,
                state: 0,
                recheck: 0.0,
                get_wait: obj.enable_get_count,
                lying: 0.0,
                blink: 0.0,
                dark: false,
                touched: false,
                taken: false,
                leave: 0.0,
                object,
                pack,
            };
        };
        let angle = match away {
            Some(v) => {
                let flip = rng.int(0, 1) == 1;
                let (x, z) = if flip { (v.x, v.y) } else { (-v.x, -v.y) };
                x.atan2(z).to_degrees()
            }
            None => rng.float(-180.0, 180.0),
        };
        let speed = rng.float(vis.inj_xz_min, vis.inj_xz_max);
        let vy = rng.float(vis.inj_y_min, vis.inj_y_min);
        Viscera {
            alias,
            obj_id,
            pos,
            rot: Quat::IDENTITY,
            angle,
            speed,
            vy,
            fall: 0.0,
            landed: false,
            state: 1,
            recheck: 0.0,
            get_wait: obj.enable_get_count,
            lying: 0.0,
            blink: 0.0,
            dark: false,
            touched: false,
            taken: false,
            leave: 0.0,
            object,
            pack,
        }
    }

    /// `0x005E86F0`: on the ground and its wait over.
    pub fn pickable(&self) -> bool {
        self.landed && self.get_wait <= 0.0
    }

    /// One frame of physics (`dt` frames): `0x005ED850`, the landing cast
    /// `0x005EC7B0`, the move `0x005EB7E0` / `0x005EA150`.
    pub fn step(&mut self, world: &CollisionWorld, obj: &ObjectParams, dt: f32) {
        if self.landed {
            self.get_wait = (self.get_wait - dt).max(0.0);
        }
        if !self.landed {
            self.fall += dt * obj.gravity;
            self.vy -= self.fall;
            if self.vy < 0.0 && self.vy.abs() > obj.max_fall {
                self.vy = -obj.max_fall;
                self.fall = 0.0;
            }
        } else {
            self.vy = 0.0;
            if self.state != 1 {
                self.recheck += 1.0;
                if obj.recheck <= self.recheck {
                    self.recheck = 0.0;
                    self.landed = false;
                    self.vy = -obj.gravity;
                }
            }
        }
        let (s, c) = self.angle.to_radians().sin_cos();
        let vel = Vec3::new(self.speed * s, self.vy, self.speed * c);
        // The landing cast: from 0.401 m above to the next height − 0.05 m.
        if self.vy <= -obj.gravity || self.vy > 0.0 {
            let top = self.pos.y + 0.4 + obj.gravity;
            let bottom = top + vel.y * dt - 0.45 - obj.gravity;
            let from = Vec3::new(self.pos.x, top, self.pos.z);
            if let Some(h) = world.raycast(from, Vec3::NEG_Y, (top - bottom).max(0.0)) {
                if self.vy < 0.0 {
                    // `0x005E8780` (no bounce for the viscera).
                    self.landed = true;
                    self.vy = 0.0;
                    self.speed = 0.0;
                    self.fall = 0.0;
                    self.pos.y = h.point.y;
                    return;
                }
            }
        }
        // `0x005EB7E0`: the height, and while thrown the horizontal move
        // stopped by walls (`0x005EA150`).
        self.pos.y += self.vy * dt;
        if self.state == 1 {
            let delta = Vec3::new(vel.x, 0.0, vel.z) * dt;
            if delta.length_squared() > 0.0 {
                let len = delta.length();
                if let Some(h) = world.raycast(self.pos, delta / len, len) {
                    self.pos.x = h.point.x;
                    self.pos.z = h.point.z;
                    self.speed = 0.0;
                } else {
                    self.pos += delta;
                }
            }
            if self.landed {
                self.state = 2;
            }
        }
    }
}

/// `0x00D9C6C0` with the volume `0x00955380` sets: Raiden's pick-up
/// cylinder (radius 1.5 m, from 0.3 m below his root up 2 m; the two cap
/// plane tests of `0x00D95AC0` keep it between its ends).
pub fn in_pickup_volume(root: Vec3, item: Vec3) -> bool {
    let base = root + Vec3::Y * -0.3;
    let h = item.y - base.y;
    (0.0..=2.0).contains(&h) && Vec2::new(item.x - base.x, item.z - base.z).length() < 1.5
}

/// `0x00BDA060`: energy into the gauge (the prologue's single value up to
/// its maximum, else the cells in order, overflowing into the next).
pub fn add_energy(e: &mut crate::player::blade::Energy, amount: f32) {
    if e.prologue {
        e.prologue_value = (e.prologue_value + amount).min(e.prologue_max);
        return;
    }
    let mut left = amount;
    for c in e.cells.iter_mut() {
        if c.0 < c.1 {
            c.0 += left;
            if c.0 <= c.1 {
                return;
            }
            left = c.0 - c.1;
            c.0 = c.1;
        }
    }
}

pub struct ItemPlugin;

impl Plugin for ItemPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ItemDrops>()
            .init_resource::<crate::ui::pickup::PickupMarks>()
            .add_systems(
                FixedUpdate,
                (drop_items.after(super::enemy_tick), viscera_tick.after(drop_items).after(crate::player::player_tick))
                    .in_set(crate::game::GameSet::Objects)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(OnExit(AppState::InGame), |mut d: ResMut<ItemDrops>| *d = ItemDrops::default());
    }
}

/// `0x00ACF6E0` for this tick's requests, then the spawns.
#[allow(clippy::too_many_arguments)]
pub fn drop_items(
    mut commands: Commands,
    clock: Res<GameClock>,
    mut drops: ResMut<ItemDrops>,
    assets: Option<Res<ItemAssets>>,
    world: Option<Res<CollisionWorld>>,
    status: Res<crate::player::PlayerStatus>,
    mut last_player: Local<Option<Vec3>>,
    mut fx: Option<ResMut<crate::fx::Effects>>,
    (mut queue, audio): (ResMut<SoundQueue>, Option<Res<GameAudio>>),
) {
    // Raiden's velocity for the splash direction (m a frame).
    let away = last_player.map(|p| Vec2::new(status.position.x - p.x, status.position.z - p.z)).filter(|v| v.length_squared() > 1e-8);
    *last_player = status.active.then_some(status.position);
    let requests = std::mem::take(&mut drops.requests);
    let Some(assets) = assets else { return };
    let empty = CollisionWorld::default();
    let world = world.as_deref().unwrap_or(&empty);
    let now = clock.seconds();
    for r in requests {
        let Some(slot) = r.slot else { continue };
        if r.gut_taken || r.set_flag & 0x1000_0000 != 0 {
            if r.set_flag & 0x1000_0000 != 0 {
                info!("item drop: corps {} #{} drops its collectable (not ported)", slot.0, slot.1);
            }
            continue;
        }
        // Once per set slot (`0x00C9EEF0`).
        if !drops.dropped.insert(slot) {
            continue;
        }
        let item = if r.item_alias != 0 {
            assets.list.by_alias(r.item_alias)
        } else if r.set_flag & 0x8000_0000 == 0 {
            let Some(rate) = class_object(r.class).and_then(|o| assets.rates.get(&o)) else { continue };
            let key = drop_key(r.class, r.id, r.late);
            let roll = drops.rng.int(0, 100);
            let pick = rate.pick(key, roll);
            debug!("item roll: {:#x} key {key} roll {roll} → {pick:?}", r.id);
            pick.and_then(|p| assets.list.by_id(u32::from(p.item)))
        } else {
            None
        };
        let Some(item) = item else { continue };
        let pos = drop_position(world, r.pos);
        let object = next_object(&mut drops);
        if let Some(a) = audio.as_ref() {
            a.lock().set_position(object, pos);
        }
        queue.post("core_se_sys_item_drop", object, now);
        if item.kind != TYPE_VISCERA {
            info!("item drop: {} ({:#x}, type {}) at {pos:.2?} — this item kind is not ported", item.disp_name, item.alias, item.kind);
            continue;
        }
        let item = item.clone();
        spawn_viscera(&mut commands, &assets, &mut drops, fx.as_deref_mut(), &item, pos, Quat::IDENTITY, Some(away), object);
        info!("item drop: {} ({:#x}) from {:#x} corps {} #{} at {pos:.2?}", item.disp_name, item.alias, r.id, slot.0, slot.1);
    }
}

/// Spawns a viscera item `item` at `pos` (`0x00952DB0` + the splash
/// `0x005EB860` when `splash` is Some) with its glow (vtable `+0x30C`,
/// `0x005E8280`: EST 5 for variation 0); `object` = its sound object.
#[allow(clippy::too_many_arguments)]
pub fn spawn_viscera(commands: &mut Commands, assets: &ItemAssets, drops: &mut ItemDrops, fx: Option<&mut crate::fx::Effects>, item: &ItemData, pos: Vec3, rot: Quat, splash: Option<Option<Vec2>>, object: mgrr_audio::GameObject) -> Option<Entity> {
    let m = assets.models.get(&item.obj_id)?;
    let mut v = Viscera::new(item.alias, item.obj_id, pos, &assets.object, &assets.viscera, splash, &mut drops.rng, object, m.pack);
    v.rot = rot;
    let tf = Transform::from_translation(pos).with_rotation(rot);
    let e = commands.spawn((v, tf, Visibility::Visible, crate::stage::StageEntity, DespawnOnExit(AppState::InGame), Name::new(item.disp_name.clone()))).id();
    crate::render::spawn_model_draws(commands, e, &m.model, None, true);
    if let (Some(fx), Some(pack)) = (fx, m.pack) {
        fx.spawn_owned(pack, 5, Mat4::from_translation(pos), Some(crate::fx::owner_of(e)));
    }
    Some(e)
}

/// The next item sound object (`ITEM_OBJECT_BASE + n % 16`).
pub fn next_object(drops: &mut ItemDrops) -> mgrr_audio::GameObject {
    let n = drops.spawned;
    drops.spawned += 1;
    ITEM_OBJECT_BASE + (n % 16) as mgrr_audio::GameObject
}

/// The viscera's frames: physics, the pick-up test (`0x009508B0`), the
/// pick-up (`0x005EC410`), the blink and the end (`0x005E8FC0`).
#[allow(clippy::too_many_arguments)]
pub fn viscera_tick(
    mut commands: Commands,
    clock: Res<GameClock>,
    time: Res<crate::blade::TimeScale>,
    world: Option<Res<CollisionWorld>>,
    assets: Option<Res<ItemAssets>>,
    mut items: Query<(Entity, &mut Viscera, &mut Transform, &mut Visibility), Without<Player>>,
    mut player: Query<&mut Controller, With<Player>>,
    mut drops: ResMut<ItemDrops>,
    mut marks: ResMut<crate::ui::pickup::PickupMarks>,
    mut fx: Option<ResMut<crate::fx::Effects>>,
    (mut queue, audio): (ResMut<SoundQueue>, Option<Res<GameAudio>>),
) {
    marks.0.clear();
    let Some(assets) = assets else { return };
    let empty = CollisionWorld::default();
    let world = world.as_deref().unwrap_or(&empty);
    let dt = time.world;
    let now = clock.seconds();
    let mut ctl = player.single_mut().ok();
    for (e, mut v, mut tf, mut vis) in &mut items {
        let owner = crate::fx::owner_of(e);
        if v.taken {
            // `0x005E8FC0`: gone 60 frames after the pick-up.
            v.leave -= dt;
            if v.leave < 0.0 {
                commands.entity(e).despawn();
            }
            continue;
        }
        v.step(world, &assets.object, dt);
        // `0x0094D560` (vtable `+0x28` of the item manager's update
        // `0x009508B0`): an item not yet touched (`0x005E9460`) registers its
        // pick-up marker (`ui::pickup`) while Raiden can pick things up.
        if !v.touched && ctl.is_some() {
            marks.0.push(crate::ui::pickup::Mark { key: e.to_bits(), world: v.pos });
        }
        tf.translation = v.pos;
        tf.rotation = v.rot;
        if let Some(a) = audio.as_ref() {
            a.lock().set_position(v.object, v.pos);
        }
        if let (Some(fx), true) = (fx.as_mut(), !v.dark) {
            fx.set_owner_transform(owner, Mat4::from_translation(v.pos));
        }
        // `0x009508B0`: inside Raiden's volume while pickable → "get".
        if let Some(c) = ctl.as_deref() {
            if v.pickable() && in_pickup_volume(c.body.pos, v.pos) {
                v.touched = true;
            }
        }
        if v.touched && v.landed {
            if let Some(c) = ctl.as_deref_mut() {
                let d = usize::from(c.difficulty).min(4);
                let hp = assets.cure.viscera_hp[d];
                let en = assets.cure.viscera_en[d];
                // `0x00BE8310` → `0x00BDA060`, `0x00B94770` → `0x00B877B0`.
                add_energy(&mut c.energy, en);
                c.hp = (c.hp + hp).min(MAX_HP);
                c.life = c.hp as f32 / MAX_HP as f32;
                info!("item get: viscera {:#x}: +{hp} hit points ({} / {MAX_HP}), +{en} energy", v.alias, c.hp);
                if let Some(fx) = fx.as_mut() {
                    fx.spawn(mgrr_fx::CORE_PACK, 0x40, Mat4::from_translation(v.pos));
                    if let Some(pp) = assets.player_pack {
                        fx.spawn(pp, 199, Mat4::from_translation(c.body.pos + Vec3::Y));
                    }
                    fx.stop_id(owner, 5, 0.0, 0.0);
                }
                queue.post("core_se_sys_item_get", crate::player::PLAYER_OBJECT, now);
                *vis = Visibility::Hidden;
                v.taken = true;
                v.leave = 60.0;
                drops.picked += 1;
                continue;
            }
        }
        // `0x005E8FC0`: lying, it blinks then goes.
        if v.pickable() {
            v.lying += dt / 60.0;
            if assets.viscera.kill_fla_time < v.lying {
                v.blink += dt;
                if assets.viscera.fla_frame < v.blink {
                    v.blink = 0.0;
                    if v.dark {
                        v.dark = false;
                        *vis = Visibility::Visible;
                        if let (Some(fx), Some(pack)) = (fx.as_mut(), v.pack) {
                            fx.spawn_owned(pack, 5, Mat4::from_translation(v.pos), Some(owner));
                        }
                    } else {
                        v.dark = true;
                        *vis = Visibility::Hidden;
                        if let Some(fx) = fx.as_mut() {
                            fx.stop_id(owner, 5, 0.0, 0.0);
                        }
                    }
                }
            }
            if assets.viscera.kill_time < v.lying {
                if let Some(fx) = fx.as_mut() {
                    fx.stop_id(owner, 5, 0.0, 0.0);
                }
                commands.entity(e).despawn();
            }
        } else {
            if v.dark {
                if let (Some(fx), Some(pack)) = (fx.as_mut(), v.pack) {
                    fx.spawn_owned(pack, 5, Mat4::from_translation(v.pos), Some(owner));
                }
                *vis = Visibility::Visible;
                v.dark = false;
            }
            v.lying = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lcg_ranges() {
        let mut r = Lcg::default();
        for _ in 0..1000 {
            let v = r.int(0, 100);
            assert!(v <= 100);
            let f = r.float(0.06, 0.1);
            assert!((0.06..=0.1).contains(&f));
        }
    }

    #[test]
    fn rate_pick_order() {
        let r = ItemRate {
            obj: 0x20010,
            units: vec![(8, vec![RateEntry { item: 33, rate: 95, params: [500, 0] }, RateEntry { item: 34, rate: 5, params: [500, 0] }]), (0, vec![RateEntry { item: 5, rate: 30, params: [300, 0] }])],
        };
        assert_eq!(r.pick(8, 0).map(|e| e.item), Some(33));
        assert_eq!(r.pick(8, 94).map(|e| e.item), Some(33));
        assert_eq!(r.pick(8, 95).map(|e| e.item), Some(34));
        assert_eq!(r.pick(8, 100), None);
        assert_eq!(r.pick(0, 29).map(|e| e.item), Some(5));
        assert_eq!(r.pick(0, 30), None);
        assert_eq!(r.pick(3, 0), None);
    }

    #[test]
    fn object_ids() {
        assert_eq!(object_id("it0500"), 0x70500);
        assert_eq!(object_id("Em0010"), 0x20010);
    }

    #[test]
    fn pickup_volume() {
        assert!(in_pickup_volume(Vec3::ZERO, Vec3::new(1.0, 0.2, 0.5)));
        assert!(!in_pickup_volume(Vec3::ZERO, Vec3::new(1.6, 0.2, 0.0)));
        assert!(!in_pickup_volume(Vec3::ZERO, Vec3::new(0.0, 1.8, 0.0)));
    }

    #[test]
    #[ignore = "needs the game install"]
    fn r00_data() {
        let vfs = mgrr_vfs::Vfs::open_default().unwrap();
        let core_bytes = vfs.read("core.dat").unwrap();
        let core = mgrr_formats::dat::Dat::parse(&core_bytes).unwrap();
        let list = ItemList::parse(core.get("itemlist.bxm").unwrap()).unwrap();
        let v = list.by_alias(VISCERA).unwrap();
        assert_eq!((v.id, v.kind, v.obj_id), (14, TYPE_VISCERA, 0x70500));
        let cure = read_cure(core.get("ItemCureParam.bxm").unwrap()).unwrap();
        assert_eq!(cure.viscera_hp, [800, 400, 300, 200, 200]);
        let (o, vis) = read_generic(core.get("ItemGenericParam.bxm").unwrap()).unwrap();
        assert_eq!(o.enable_get_count, 1.0);
        assert_eq!((vis.kill_fla_time, vis.kill_time, vis.inj_xz_min, vis.inj_y_min), (20.0, 22.0, 0.06, 0.05));
        let em_bytes = vfs.read("em/em0012.dat").unwrap();
        let d = mgrr_formats::dat::Dat::parse(&em_bytes).unwrap();
        let r = ItemRate::parse(d.get("em0010_ItemRate.bxm").unwrap()).unwrap();
        assert_eq!(r.obj, 0x20010);
        assert_eq!(r.pick(0, 10).map(|e| e.item), Some(5));
        assert!(r.pick(3, 0).is_none());
    }
}
