//! The file registry (`DAT_01DD0820`, `0x00DE4420`–`0x00DE4C10`): every
//! attached file of kind 1..3 by its path, so `dir/file.dat/member` style
//! lookups (`0x00DE4850`) can reach its members.

use mgrr_formats::dat_query::DatPair;

/// One entry (data, size, 32-character name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegEntry {
    /// The file work whose data this is (the exe keeps the data pointer).
    pub file: u32,
    pub size: u32,
    pub name: String,
}

#[derive(Debug, Default)]
pub struct FileRegistry {
    pub entries: Vec<RegEntry>,
}

impl RegEntry {
    /// Original: 0x00DE47A0 (match the entry's name as a prefix of `path`,
    /// `\` and `/` alike: the whole path → the file itself; else the member
    /// named by the rest after one separator, looked up in the file).
    pub fn lookup<'a>(&self, path: &str, data: Option<&'a [u8]>) -> Option<&'a [u8]> {
        let e = self.name.as_bytes();
        let p = path.as_bytes();
        let slash = |c: u8| c == b'\\' || c == b'/';
        let mut n = 0;
        while n < e.len() {
            let c2 = p.get(n).copied().unwrap_or(0);
            if c2 == 0 || (e[n] != c2 && !(slash(e[n]) && slash(c2))) {
                return None;
            }
            n += 1;
        }
        if n >= p.len() {
            return data;
        }
        // inferred: the second word of the exe's local pair is cleared.
        DatPair::new(data, None).name_data_any(path.get(n + 1..).unwrap_or(""))
    }
}

impl FileRegistry {
    /// Original: 0x00DE4420 (add an entry; the name is cut to 31 characters).
    pub fn add(&mut self, file: u32, size: u32, name: &str) -> bool {
        let name: String = name.chars().take(31).collect();
        self.entries.push(RegEntry { file, size, name });
        true
    }

    /// Original: 0x00DE48A0 (remove the entry of a file).
    pub fn remove(&mut self, file: u32) {
        if let Some(i) = self.entries.iter().position(|e| e.file == file) {
            self.entries.remove(i);
        }
    }

    /// Original: 0x00DE4C10 (free every entry).
    pub fn free_all(&mut self) {
        self.entries.clear();
    }

    /// Original: 0x00DE4820 (clear the registry when it has entries).
    pub fn clear(&mut self) {
        if !self.entries.is_empty() {
            self.free_all();
        }
    }

    /// Original: 0x00DE4850 (find a loaded file or member by path; the first
    /// entry that resolves wins). `data_of` gives a file's data.
    pub fn find<'a>(&self, path: &str, data_of: impl Fn(u32) -> Option<&'a [u8]>) -> Option<&'a [u8]> {
        self.entries.iter().find_map(|e| e.lookup(path, data_of(e.file)))
    }
}
