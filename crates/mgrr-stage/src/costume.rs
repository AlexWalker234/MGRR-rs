//! Raiden's costumes: which models the game spawns for the player, and how
//! they are put together (`docs/re/player.md`).
//!
//! Reverse-engineered from the retail exe:
//!
//! * `0x00C13DE0` maps the phase number to a **player category**: R-00
//!   (`0xAxx`, the prologue) is 1, Jetstream Sam's DLC (`0xCxx`) 8, Blade
//!   Wolf's (`0xDxx`) 9, VR missions (`0xExx`) 6 / 7, title and menu phases
//!   (`0xF01`, `0xF04`, `0xF06`, ...) 2, `0x380` 3, `0x740` 4, `0x750` 5,
//!   every other story phase 0.
//! * `0x00C23E90` (phase start, `0x00A53AE0` step 1) picks the costume from
//!   the category: the saved costume for 0 / 4 (3 / 5: the Custom Body
//!   becomes costume 13), costume 0 for VR missions, 15 / 16 for the DLC
//!   characters, and **costume 14 for everything else — the prologue**.
//!   Category 1 also sets the prologue flag (`0x01BEA090` bit 31) that hides
//!   the body's `saya_arm` mesh.
//! * The costume table at `0x018A9828` holds five object ids per costume:
//!   body, hair, helmet (visor), sheath, face (`-1` = none). Costume 14 is
//!   the MGS4-style **Standard Body**: `pl0100` + hair `pl0101` + visor
//!   `pl0104` + sheath `pl0103` + face `pl0106`; costume 0 is the Custom
//!   Body `pl1010` the game switches to after the prologue (costume 7 is the
//!   Standard Body as a costume choice, with the Custom Body's sheath).
//! * `0x009C7E10` picks the blade: index 9 of the table at `0x018A99C0`
//!   (`pl0102`) in the prologue, the saved one (default `pl1012`, the HF
//!   blade) otherwise.
//! * `0x00BBD320` connects the parts to the body (bone links, see
//!   `mgrr_anim::attach`) and hides meshes: the body's `face*` / `eye_blow*`
//!   when a face part is attached, `_dam1` / `_dam2` on `pl0100`,
//!   `saya_arm` in the prologue, the sheath's `connect`.
//! * Hair textures come from a "wig" object (`0x018A9980`, 4 per hair group;
//!   `pl10f7` for the Standard Body): `0x00C13FF0` / `0x00C140A0` replace the
//!   body's 16×16 placeholders `<body><name>` by the wig's `<wig><name>` for
//!   the names at `0x018A9A80` (`pl0100_hair_a_al`, `_b_al`, `_c_al`).
//!   Texture ids are `crc32(name) & 0x7FFFFFFF`.

use mgrr_anim::BoneLink;

/// Object id meaning "no part".
const NONE: u32 = 0xFFFF_FFFF;

/// The costume table (`0x018A9828`): body, hair, helmet, sheath, face.
pub const COSTUMES: [[u32; 5]; 17] = [
    [0x11010, 0x11011, 0x11014, 0x11013, 0x11017], // 0 Custom Body
    [0x11030, 0x11031, 0x11014, 0x11013, 0x11037], // 1
    [0x11040, 0x11041, 0x11014, 0x11013, 0x11047], // 2
    [0x11050, 0x11051, 0x11014, 0x11013, 0x11057], // 3
    [0x11080, 0x11081, 0x11084, 0x11083, 0x11087], // 4
    [0x11070, 0x11071, NONE, 0x11013, 0x11077],    // 5
    [0x11060, 0x11061, 0x11014, 0x11013, 0x11067], // 6
    [0x10100, 0x10101, 0x10104, 0x11013, 0x10106], // 7 Standard Body (costume choice)
    [0x110A0, 0x110A1, 0x110A4, 0x11013, 0x110A7], // 8
    [0x11300, NONE, NONE, 0x11013, NONE],          // 9
    [0x11200, 0x11201, 0x11014, 0x11013, 0x11207], // 10
    [0x11220, 0x11221, 0x11014, 0x11013, 0x11227], // 11
    [0x11210, 0x11211, 0x11014, 0x11013, 0x11217], // 12
    [0x11090, 0x11091, 0x11014, 0x11013, 0x11097], // 13
    [0x10100, 0x10101, 0x10104, 0x10103, 0x10106], // 14 Standard Body, prologue
    [0x11406, 0x11401, 0x11402, 0x11404, 0x11405], // 15 Jetstream Sam (DLC)
    [0x11505, NONE, NONE, NONE, NONE],             // 16 Blade Wolf (DLC)
];

/// The prologue costume.
pub const PROLOGUE_COSTUME: usize = 14;

/// Blades (`0x018A99C0`), indexed by the equipped-blade number.
pub const BLADES: [u32; 12] = [0x11012, 0x13001, 0x13000, 0x13002, 0x13003, 0x13005, 0x11301, 0x13004, 0x13007, 0x10102, 0x11403, 0x11501];

/// Wig (hair texture) objects (`0x018A9980`): `[group * 4 + wig]`.
pub const WIGS: [u32; 12] = [0x110F3, 0x110F0, 0x110F1, 0x110F2, 0x110F7, 0x110F4, 0x110F5, 0x110F6, 0x110FB, 0x110F8, 0x110F9, 0x110FA];

/// Hair texture names per hair group (`0x018A9A80`), three per group.
pub const HAIR_TEXTURES: [&str; 12] = [
    "pl0010_hair0_def_al",
    "",
    "",
    "pl0100_hair_a_al",
    "pl0100_hair_b_al",
    "pl0100_hair_c_al",
    "pl0100_hair_a_al",
    "pl0100_hair_b_al",
    "",
    "",
    "",
    "",
];

/// The phase number of a phase name: `pa10` → `0xA10` (the game's
/// `p%03x` naming, as in `bgm_pstart_p%03x_%s`).
pub fn phase_number(name: &str) -> Option<u32> {
    let hex = name.strip_prefix('p')?;
    (hex.len() == 3).then(|| u32::from_str_radix(hex, 16).ok()).flatten()
}

/// `0x00C13DE0`: the player category of a phase.
pub fn player_category(phase: u32) -> u32 {
    match phase & 0xF00 {
        0xC00 => return 8,
        0xD00 => return 9,
        0xE00 => {
            return match phase {
                0xE40 => 7,
                0xEF3 | 0xEF4 => 1,
                _ => 6,
            }
        }
        0xA00 => return 1,
        _ => {}
    }
    match phase {
        0x380 => 3,
        0x740 => 4,
        0x750 => 5,
        0xF01 | 0xF04 | 0xF06 | 0xF09 | 0xF0A | 0xF0B | 0xF15 | 0xF30..=0xF34 => 2,
        _ => 0,
    }
}

/// What the save file selects (customization menu).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaveLoadout {
    /// Costume index (`0x01BE9FB4`), 0 = Custom Body.
    pub costume: usize,
    /// Wig (`0x01BE9FB0`): 0 = the default hair, 1..3 the wigs, −1 none.
    pub wig: i32,
    /// Equipped blade number (index into `BLADES`).
    pub blade: usize,
    /// Equipped custom (sub) weapon, slot 2 (`0x01B7588C`): index into
    /// [`WEP2_IDS`] (3 = the Sai, `wp2030`).
    pub wep2: i32,
    /// Slot 3 (`0x01B75890`; Sam's / Wolf's DLC saves `0x01B75990` /
    /// `0x01B759A4`): index into [`WEP3_IDS`].
    pub wep3: i32,
    /// Slot 3 of the Jetstream Sam / Blade Wolf saves (`0x01B75990` / `0x01B759A4`).
    pub wep3_sam: i32,
    pub wep3_wolf: i32,
}

impl Default for SaveLoadout {
    /// A new game: Custom Body, default hair, HF blade.
    fn default() -> Self {
        SaveLoadout { costume: 0, wig: 0, blade: 0, wep2: 0, wep3: 0, wep3_sam: 0, wep3_wolf: 0 }
    }
}

/// The player models the game spawns for a phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Loadout {
    pub category: u32,
    pub costume: usize,
    /// Index into `BLADES`.
    pub blade: usize,
    /// Wig index (−1 = none) and hair group (`0x01BE9FAC`).
    pub wig: i32,
    pub hair_group: usize,
    /// Category 1: the prologue flag (`0x01BEA090` bit 31).
    pub prologue: bool,
    /// Weapon slot 2 / 3 indices (`0x01BE9FD8` / `0x01BE9FEC`), bit 31 set
    /// for the DLC categories 8 / 9 (`0x00C23E90`).
    pub wep2: i32,
    pub wep3: i32,
}

/// Weapon slot 2 object ids (`0x018A99F0`, read by `0x00C245E0` channel 0):
/// `wp10f0`, `wp2010`, `wp2000`, `wp2030` (the Sai, `cPl0000SaiWeapon`),
/// `wp2020`, `wp2040`.
pub const WEP2_IDS: [u32; 6] = [0x310F0, 0x32010, 0x32000, 0x32030, 0x32020, 0x32040];
/// Weapon slot 3 object ids (`0x018A9A08`).
pub const WEP3_IDS: [u32; 12] = [
    0x31000, 0x31010, 0x31030, 0x31040, 0x31050, 0x31000, 0x310E0, 0x310A0, 0x310B0, 0x310C0, 0x11503, 0x1D503,
];

/// Original: 0x009C7E10 (the slot 2 / slot 3 outputs `[1]` / `[2]`) and
/// 0x00C23E90 (bit 31 for categories 8 / 9).
///
/// Slot 2: the saved one; category 1 (the prologue) 0; 4 / 5 / 7 → 5; 8 / 9 → 0.
/// Slot 3: the saved one (category 8 / 9: the DLC save's; the exe also picks
/// those while `0x00D46780` / `0x00D467A0` report a DLC character, which only
/// the DLC categories run: inferred); 1 / 4 / 5 / 6 / 7 → 0.
pub fn weapon_slots(category: u32, save: &SaveLoadout) -> (i32, i32) {
    let mut w2 = save.wep2;
    let mut w3 = match category {
        8 => save.wep3_sam,
        9 => save.wep3_wolf,
        _ => save.wep3,
    };
    match category {
        1 | 8 | 9 => w2 = 0,
        4 | 5 | 7 => w2 = 5,
        _ => {}
    }
    if matches!(category, 1 | 4 | 5 | 6 | 7) {
        w3 = 0;
    }
    if matches!(category, 8 | 9) {
        w2 |= i32::MIN;
        w3 |= i32::MIN;
    }
    (w2, w3)
}

/// The slot 2 object id `0x00C245E0` channel 0 loads for index `i`: the exe
/// adds `i × 4` to the table address in 32 bits, so bit 31 drops out.
pub fn wep2_object(i: i32) -> Option<u32> {
    if i == -1 {
        return None;
    }
    WEP2_IDS.get((i as u32).wrapping_mul(4) as usize / 4).copied()
}

impl Loadout {
    /// `0x00C23E90` + `0x009C7E10` for `phase` with the saved choices.
    pub fn for_phase(phase: u32, save: &SaveLoadout) -> Loadout {
        let category = player_category(phase);
        let (costume, wig) = match category {
            0 | 4 => (save.costume, save.wig),
            3 | 5 => (if save.costume == 0 { 13 } else { save.costume }, save.wig),
            6 | 7 => (0, 0),
            8 | 9 => (category as usize + 7, -1),
            _ => (PROLOGUE_COSTUME, 0),
        };
        let blade = match category {
            1 => 9,
            5 => 5,
            6 | 7 => 0,
            8 => 10,
            9 => 11,
            _ if save.blade == 8 => 0,
            _ => save.blade,
        };
        let (wep2, wep3) = weapon_slots(category, save);
        Loadout { wep2, wep3, ..Loadout::with_costume(category, costume.min(COSTUMES.len() - 1), wig, blade) }
    }

    /// A loadout for an explicit costume (costume previews, `--costume`).
    pub fn with_costume(category: u32, costume: usize, wig: i32, blade: usize) -> Loadout {
        let hair_group = match costume {
            5 | 7 | 14 => 1,
            8 => 2,
            9 => 3,
            _ => 0,
        };
        let wig = if costume >= 15 { -1 } else { wig };
        Loadout { category, costume, blade: blade.min(BLADES.len() - 1), wig, hair_group, prologue: category == 1, wep2: 0, wep3: 0 }
    }

    fn part(&self, slot: usize) -> Option<u32> {
        COSTUMES.get(self.costume).map(|c| c[slot]).filter(|&id| id != NONE)
    }

    pub fn body(&self) -> u32 {
        self.part(0).unwrap_or(0x10100)
    }

    pub fn blade_id(&self) -> u32 {
        BLADES[self.blade]
    }

    /// The slot 2 (custom weapon) object id.
    pub fn wep2_id(&self) -> Option<u32> {
        wep2_object(self.wep2)
    }

    /// The wig object whose textures replace the hair placeholders.
    pub fn wig_id(&self) -> Option<u32> {
        (self.wig >= 0).then(|| WIGS.get(self.hair_group * 4 + self.wig as usize).copied()).flatten()
    }

    /// The parts besides the body, with their bone links (`0x00BBD320`).
    pub fn parts(&self) -> Vec<Part> {
        let mut out = Vec::new();
        if let Some(id) = self.part(1) {
            out.push(Part { kind: PartKind::Hair, id, links: vec![BoneLink::new(4, 0), BoneLink::new(5, 1)] });
        }
        if let Some(id) = self.part(2) {
            let links = match id {
                0x10104 => vec![BoneLink::new(5, 5)],
                0x110A4 => vec![BoneLink::new(5, 1), BoneLink::new(4, 0)],
                _ => vec![BoneLink::new(5, 0)],
            };
            out.push(Part { kind: PartKind::Helmet, id, links });
        }
        if let Some(id) = self.part(3) {
            let bone = if self.costume == PROLOGUE_COSTUME { 0x711 } else { 0x710 };
            out.push(Part { kind: PartKind::Sheath, id, links: vec![BoneLink::new(bone, 0)] });
        }
        if let Some(id) = self.part(4) {
            let mut links = vec![BoneLink::new(3, 3), BoneLink::new(4, 4), BoneLink::new(5, 5)];
            if id == 0x10106 {
                links.extend([BoneLink::new(6, 6), BoneLink::new(10, 10), BoneLink::new(0x500, 0x500)]);
            }
            out.push(Part { kind: PartKind::Face, id, links });
        }
        out
    }

    /// Whether a mesh of the body is drawn (`0x00BBD320`), on top of the
    /// default damage rules.
    pub fn body_mesh_visible(&self, name: &str) -> bool {
        if self.part(4).is_some() && (name.contains("face") || name.contains("eye_blow")) {
            return false;
        }
        if self.body() == 0x10100 && (name.contains("_dam1") || name.contains("_dam2")) {
            return false;
        }
        !(self.prologue && name == "saya_arm")
    }

    /// (placeholder texture id, replacement texture id) pairs: the body's
    /// hair textures replaced by the wig's.
    pub fn hair_texture_swaps(&self) -> Vec<(u32, u32)> {
        let Some(wig) = self.wig_id() else { return Vec::new() };
        let (Some(body), Some(wig)) = (object_name(self.body()), object_name(wig)) else { return Vec::new() };
        HAIR_TEXTURES[self.hair_group * 3..self.hair_group * 3 + 3]
            .iter()
            .filter(|n| !n.is_empty())
            .map(|n| (texture_id(&format!("{body}{n}")), texture_id(&format!("{wig}{n}"))))
            .collect()
    }
}

/// The wig's textures under the ids of the placeholders they replace, to be
/// searched before the models' own sets.
pub fn hair_override<'a>(swaps: &[(u32, u32)], wig: &mgrr_formats::wta::TextureSet<'a>) -> mgrr_formats::wta::TextureSet<'a> {
    let textures = swaps
        .iter()
        .filter_map(|&(from, to)| wig.get(to).map(|t| mgrr_formats::wta::Texture { id: from, flags: t.flags, dds: t.dds }))
        .collect();
    mgrr_formats::wta::TextureSet { textures }
}

/// A part of a costume.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub kind: PartKind,
    pub id: u32,
    pub links: Vec<BoneLink>,
}

impl Part {
    /// Whether a mesh of this part is drawn: the sheath's `connect` mesh is
    /// hidden (`0x00BBD320`).
    pub fn mesh_visible(&self, name: &str) -> bool {
        !(self.kind == PartKind::Sheath && name == "connect")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartKind {
    Hair,
    Helmet,
    Sheath,
    Face,
}

/// `0x10100` → `pl0100` (object ids: type in bits 16+, `pl` = 1, `em` = 2,
/// `wp` = 3).
pub fn object_name(id: u32) -> Option<String> {
    let prefix = match id >> 16 {
        1 => "pl",
        2 => "em",
        3 => "wp",
        _ => return None,
    };
    Some(format!("{prefix}{:04x}", id & 0xFFFF))
}

/// VFS path of an object's DAT: `0x10100` → `pl/pl0100.dat`.
pub fn object_path(id: u32) -> Option<String> {
    let name = object_name(id)?;
    Some(format!("{}/{name}.dat", &name[..2]))
}

/// Texture / UI ids: `crc32(name) & 0x7FFFFFFF`.
pub fn texture_id(name: &str) -> u32 {
    mgrr_formats::mcd::crc32(name.as_bytes()) & 0x7FFF_FFFF
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prologue_is_the_standard_body() {
        assert_eq!(phase_number("pa10"), Some(0xA10));
        assert_eq!(player_category(0xA10), 1);
        let l = Loadout::for_phase(0xA10, &SaveLoadout::default());
        assert_eq!(l.costume, PROLOGUE_COSTUME);
        assert!(l.prologue);
        assert_eq!(object_path(l.body()).as_deref(), Some("pl/pl0100.dat"));
        assert_eq!(object_name(l.blade_id()).as_deref(), Some("pl0102"));
        let parts: Vec<String> = l.parts().iter().filter_map(|p| object_name(p.id)).collect();
        assert_eq!(parts, ["pl0101", "pl0104", "pl0103", "pl0106"]);
        assert_eq!(l.parts()[2].links, vec![BoneLink::new(0x711, 0)]);
        assert_eq!(l.wig_id().and_then(object_name).as_deref(), Some("pl10f7"));
        assert!(!l.body_mesh_visible("face_dam0") && !l.body_mesh_visible("eye_blow_dam0") && !l.body_mesh_visible("saya_arm"));
        assert!(l.body_mesh_visible("body") && l.body_mesh_visible("gurd"));
    }

    #[test]
    fn later_phases_use_the_saved_costume() {
        let l = Loadout::for_phase(0x100, &SaveLoadout::default());
        assert_eq!(l.category, 0);
        assert_eq!(object_name(l.body()).as_deref(), Some("pl1010"));
        assert_eq!(object_name(l.blade_id()).as_deref(), Some("pl1012"));
        assert!(!l.prologue);
        // R-03 (0x380) swaps the default Custom Body for costume 13.
        assert_eq!(Loadout::for_phase(0x380, &SaveLoadout::default()).costume, 13);
        assert_eq!(Loadout::for_phase(0xC10, &SaveLoadout::default()).costume, 15);
    }

    #[test]
    fn hair_swaps_match_the_retail_ids() {
        // pl0100's 16×16 placeholders → pl10f7's 128×128 hair (WTA ids).
        let l = Loadout::for_phase(0xA10, &SaveLoadout::default());
        assert_eq!(l.hair_texture_swaps(), vec![(0x5D09295A, 0x554C7EF2), (0x4FBC86B4, 0x47F9D11C), (0x7700E1D1, 0x7F45B679)]);
    }

    #[test]
    fn weapon_slots_by_category() {
        let save = SaveLoadout { wep2: 3, wep3: 2, ..SaveLoadout::default() };
        // The prologue: slot 2 index 0 (wp10f0), never the Sai.
        let l = Loadout::for_phase(0xA10, &save);
        assert_eq!((l.wep2, l.wep3), (0, 0));
        assert_eq!(l.wep2_id(), Some(0x310F0));
        // A story chapter keeps the saved Sai.
        let l = Loadout::for_phase(0x100, &save);
        assert_eq!(l.wep2_id(), Some(0x32030));
        assert_eq!(l.wep3, 2);
        assert_eq!(weapon_slots(5, &save), (5, 0));
        assert_eq!(weapon_slots(8, &save), (i32::MIN, i32::MIN));
        assert_eq!(wep2_object(i32::MIN), Some(0x310F0));
    }

}
