//! Wwise object names and ids.
//!
//! Wwise ids of named objects (events, switch groups, switches, states,
//! buses, game parameters) are the 32-bit FNV-1 hash of the lowercase name.
//! The game ships its sound designers' cue lists in `data002.cpk`
//! (`Debug/sound/**/*.txt`, tab separated, Shift-JIS notes) and the
//! generated `Debug/sound/Wwise_IDs.h`; both give names for ids, and the cue
//! lists also name media (wem) ids.

use std::collections::HashMap;

/// 32-bit FNV-1 (multiply, then xor) of the lowercased name: the Wwise
/// `AK::SoundEngine::GetIDFromString` hash.
pub fn fnv1_32(name: &str) -> u32 {
    let mut h: u32 = 0x811C_9DC5;
    for b in name.bytes() {
        h = h.wrapping_mul(0x0100_0193);
        h ^= b.to_ascii_lowercase() as u32;
    }
    h
}

/// What a named id is, as far as the cue list says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NameKind {
    Event,
    SwitchGroup,
    Switch,
    StateGroup,
    State,
    GameParameter,
    Bus,
    /// A media (wem) id from the "In Memory Audio" / "Streamed Audio" sections.
    Media,
    Other,
}

#[derive(Debug, Clone)]
pub struct NameEntry {
    pub name: String,
    pub kind: NameKind,
    /// The cue list that named it (`pl/pl0010` for `Debug/sound/pl/pl0010.txt`).
    pub list: String,
}

/// id → name table built from the cue lists.
#[derive(Debug, Default, Clone)]
pub struct Names {
    pub by_id: HashMap<u32, NameEntry>,
}

fn section_kind(header: &str) -> NameKind {
    match header {
        "Event" => NameKind::Event,
        "Switch Group" => NameKind::SwitchGroup,
        "Switch" => NameKind::Switch,
        "State Group" => NameKind::StateGroup,
        "State" => NameKind::State,
        "Game Parameter" => NameKind::GameParameter,
        "Bus" | "Auxiliary Bus" => NameKind::Bus,
        "In Memory Audio" | "Streamed Audio" => NameKind::Media,
        _ => NameKind::Other,
    }
}

impl Names {
    /// Adds one `Debug/sound/...txt` cue list. `list` is a short label.
    pub fn add_cue_list(&mut self, list: &str, bytes: &[u8]) {
        let (text, _, _) = encoding_rs::SHIFT_JIS.decode(bytes);
        let mut kind = NameKind::Other;
        for line in text.lines() {
            if line.is_empty() {
                continue;
            }
            if !line.starts_with('\t') {
                kind = section_kind(line.split('\t').next().unwrap_or(""));
                continue;
            }
            let mut cols = line.split('\t').skip(1);
            let (Some(id), Some(name)) = (cols.next(), cols.next()) else { continue };
            let Ok(id) = id.trim().parse::<u32>() else { continue };
            let name = name.trim();
            if name.is_empty() {
                continue;
            }
            // Media and objects can share id space only by accident; keep the
            // first non-media name for an id.
            let e = NameEntry { name: name.to_string(), kind, list: list.to_string() };
            match self.by_id.get(&id) {
                Some(old) if old.kind != NameKind::Media || kind == NameKind::Media => {}
                _ => {
                    self.by_id.insert(id, e);
                }
            }
        }
    }

    /// Adds the generated `Wwise_IDs.h` (`static const AkUniqueID NAME = 123U;`).
    pub fn add_ids_header(&mut self, text: &str) {
        let mut ns = Vec::<String>::new();
        for line in text.lines() {
            let t = line.trim();
            if let Some(n) = t.strip_prefix("namespace ") {
                ns.push(n.trim().to_string());
            } else if t.starts_with('}') {
                ns.pop();
            } else if let Some(rest) = t.strip_prefix("static const AkUniqueID ") {
                let Some((name, val)) = rest.split_once('=') else { continue };
                let Ok(id) = val.trim().trim_end_matches(';').trim_end_matches('U').parse::<u32>() else { continue };
                let kind = match ns.get(1).map(String::as_str) {
                    Some("EVENTS") => NameKind::Event,
                    Some("SWITCHES") if ns.len() > 3 => NameKind::Switch,
                    Some("SWITCHES") => NameKind::SwitchGroup,
                    Some("STATES") if ns.len() > 3 => NameKind::State,
                    Some("STATES") => NameKind::StateGroup,
                    Some("GAME_PARAMETERS") => NameKind::GameParameter,
                    Some("BUSSES") => NameKind::Bus,
                    _ => NameKind::Other,
                };
                self.by_id.entry(id).or_insert(NameEntry {
                    name: name.trim().to_ascii_lowercase(),
                    kind,
                    list: "Wwise_IDs.h".into(),
                });
            }
        }
    }

    /// Loads every cue list under `Debug/sound/` and `Wwise_IDs.h` from the VFS.
    pub fn load(vfs: &mgrr_vfs::Vfs) -> Self {
        let mut n = Names::default();
        let paths: Vec<String> = vfs
            .files()
            .map(|f| f.0.to_string())
            .filter(|p| p.starts_with("Debug/sound/") && p.ends_with(".txt"))
            .collect();
        for p in paths {
            if let Ok(b) = vfs.read(&p) {
                let label = p.trim_start_matches("Debug/sound/").trim_end_matches(".txt").to_string();
                n.add_cue_list(&label, &b);
            }
        }
        if let Ok(b) = vfs.read("Debug/sound/Wwise_IDs.h") {
            n.add_ids_header(&String::from_utf8_lossy(&b));
        }
        n
    }

    pub fn name(&self, id: u32) -> Option<&str> {
        self.by_id.get(&id).map(|e| e.name.as_str())
    }

    /// `name` or the decimal id.
    pub fn label(&self, id: u32) -> String {
        self.name(id).map_or_else(|| id.to_string(), str::to_string)
    }

    /// Resolves an event given as a decimal id or a name (hashed with FNV-1).
    pub fn resolve(&self, s: &str) -> u32 {
        s.parse::<u32>().unwrap_or_else(|_| fnv1_32(s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv_matches_cue_list_ids() {
        // From Debug/sound/pl/pl0010.txt.
        assert_eq!(fnv1_32("pl0010_se_footstep_run"), 557_954_248);
        assert_eq!(fnv1_32("PL0010_SE_FOOTSTEP_RUN"), 557_954_248);
        assert_eq!(fnv1_32("RigidAttrTypes"), 39_575_490);
        assert_eq!(fnv1_32("conc"), 3_720_716_446);
    }

    #[test]
    fn cue_list_rows() {
        let txt = b"Event\tID\tName\t\t\tWwise Object Path\tNotes\n\t557954248\tpl0010_se_footstep_run\t\t\t\\pl\\x\t\n\nSwitch\tID\tName\n\t3720716446\tconc\tRigidAttrTypes\n";
        let mut n = Names::default();
        n.add_cue_list("pl/pl0010", txt);
        assert_eq!(n.name(557_954_248), Some("pl0010_se_footstep_run"));
        assert_eq!(n.by_id[&3_720_716_446].kind, NameKind::Switch);
    }
}
