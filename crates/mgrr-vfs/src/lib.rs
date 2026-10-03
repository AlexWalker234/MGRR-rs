//! Virtual filesystem over the retail game install.
//!
//! Game assets are never copied into this repository; they are read at
//! runtime from the user's own Steam install. The install is found via the
//! `MGRR_GAME_DIR` environment variable, then Steam's `libraryfolders.vdf`.

pub mod object;

use mgrr_formats::cpk::{Cpk, CpkEntry};
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const GAME_FOLDER: &str = "METAL GEAR RISING REVENGEANCE";

#[derive(Debug, thiserror::Error)]
pub enum VfsError {
    #[error("game install not found; set MGRR_GAME_DIR to the folder holding GameData")]
    NotFound,
    #[error("file not found in any CPK: {0}")]
    MissingFile(String),
    #[error(transparent)]
    Format(#[from] mgrr_formats::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, VfsError>;

/// Finds the game install directory.
pub fn find_game_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("MGRR_GAME_DIR") {
        let p = PathBuf::from(d);
        if p.join("GameData").is_dir() {
            return Some(p);
        }
    }
    let mut libs = vec![PathBuf::from(r"C:\Program Files (x86)\Steam")];
    if let Ok(vdf) = std::fs::read_to_string(r"C:\Program Files (x86)\Steam\steamapps\libraryfolders.vdf") {
        for line in vdf.lines() {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix("\"path\"") {
                let p = rest.trim().trim_matches('"').replace("\\\\", "\\");
                libs.push(PathBuf::from(p));
            }
        }
    }
    libs.into_iter()
        .map(|l| l.join("steamapps").join("common").join(GAME_FOLDER))
        .find(|p| p.join("GameData").is_dir())
}

struct Archive {
    path: PathBuf,
    cpk: Cpk,
    file: Mutex<BufReader<File>>,
}

/// A CPK opened on its own (not mounted), addressed by entry index or ID.
pub struct LooseCpk {
    pub path: PathBuf,
    pub cpk: Cpk,
    file: Mutex<BufReader<File>>,
    by_id: HashMap<u32, usize>,
}

impl LooseCpk {
    pub fn open(path: &Path) -> Result<Self> {
        let mut f = BufReader::new(File::open(path)?);
        let cpk = Cpk::open(&mut f)?;
        let by_id = cpk.entries.iter().enumerate().map(|(i, e)| (e.id, i)).collect();
        Ok(LooseCpk { path: path.to_path_buf(), cpk, file: Mutex::new(f), by_id })
    }

    pub fn entry_by_id(&self, id: u32) -> Option<&CpkEntry> {
        self.by_id.get(&id).map(|&i| &self.cpk.entries[i])
    }

    pub fn read_entry(&self, e: &CpkEntry) -> Result<Vec<u8>> {
        let mut f = self.file.lock().unwrap();
        Ok(self.cpk.read(&mut *f, e)?)
    }

    pub fn read_id(&self, id: u32) -> Result<Vec<u8>> {
        let e = self.entry_by_id(id).ok_or_else(|| VfsError::MissingFile(format!("{}#{id}", self.path.display())))?;
        self.read_entry(e)
    }
}

pub struct Vfs {
    pub root: PathBuf,
    archives: Vec<Archive>,
    /// lowercase path -> (archive index, entry index); later archives win.
    index: HashMap<String, (usize, usize)>,
}

impl Vfs {
    pub fn open_default() -> Result<Self> {
        Self::open(&find_game_dir().ok_or(VfsError::NotFound)?)
    }

    /// Mounts `GameData/*.cpk` in name order (data000 .. data108), so patch
    /// and DLC archives with higher numbers override the base ones.
    pub fn open(root: &Path) -> Result<Self> {
        let mut cpks: Vec<PathBuf> = std::fs::read_dir(root.join("GameData"))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("cpk")))
            .collect();
        cpks.sort();
        let mut vfs = Vfs { root: root.to_path_buf(), archives: Vec::new(), index: HashMap::new() };
        for p in cpks {
            vfs.mount(&p)?;
        }
        Ok(vfs)
    }

    pub fn mount(&mut self, path: &Path) -> Result<()> {
        let mut f = BufReader::new(File::open(path)?);
        let cpk = Cpk::open(&mut f)?;
        let ai = self.archives.len();
        for (ei, e) in cpk.entries.iter().enumerate() {
            self.index.insert(e.path.to_ascii_lowercase(), (ai, ei));
        }
        log::info!("mounted {} ({} files)", path.display(), cpk.entries.len());
        self.archives.push(Archive { path: path.to_path_buf(), cpk, file: Mutex::new(f) });
        Ok(())
    }

    pub fn exists(&self, path: &str) -> bool {
        self.index.contains_key(&path.to_ascii_lowercase())
    }

    pub fn read(&self, path: &str) -> Result<Vec<u8>> {
        let &(ai, ei) = self
            .index
            .get(&path.to_ascii_lowercase())
            .ok_or_else(|| VfsError::MissingFile(path.to_string()))?;
        let a = &self.archives[ai];
        let mut f = a.file.lock().unwrap();
        Ok(a.cpk.read(&mut *f, &a.cpk.entries[ei])?)
    }

    /// Reads `path` from the mounted CPKs, falling back to a loose file under
    /// `GameData/` (e.g. `sound/Init.bnk`, `shader.dat`). CPK copies win, as
    /// patch archives carry newer versions of some loose files.
    pub fn read_any(&self, path: &str) -> Result<Vec<u8>> {
        if self.exists(path) {
            return self.read(path);
        }
        let loose = self.root.join("GameData").join(path);
        if loose.is_file() {
            return Ok(std::fs::read(loose)?);
        }
        Err(VfsError::MissingFile(path.to_string()))
    }

    /// Opens a loose CPK under `GameData/` that is not mounted into the
    /// path index (the ID-only `sound/stream*.cpk` archives).
    pub fn open_loose_cpk(&self, path: &str) -> Result<LooseCpk> {
        LooseCpk::open(&self.root.join("GameData").join(path))
    }

    /// All mounted file paths with the archive they resolve to.
    pub fn files(&self) -> impl Iterator<Item = (&str, &Path, &CpkEntry)> {
        let mut v: Vec<_> = self
            .index
            .values()
            .map(|&(ai, ei)| {
                let a = &self.archives[ai];
                let e = &a.cpk.entries[ei];
                (e.path.as_str(), a.path.as_path(), e)
            })
            .collect();
        v.sort_by(|a, b| a.0.cmp(b.0));
        v.into_iter()
    }
}
