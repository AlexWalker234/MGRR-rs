//! `ObjReadSystem` (`Engine: file / object read system`, `0x00E9C100`–
//! `0x00E9FBD0`): the engine's asynchronous file cache. A *file work* is one
//! file being read or held (state machine `0x00E9E630`, two reference counts,
//! an optional listener); an *object work* (`ObjReadSystem::Work`) groups the
//! `.dat` and `.dtt` of one object id and registers the pair with the resource
//! system once both are in. The global instance sits at `0x01DDA840` (file
//! work list `+0x6C`, object work pool `DAT_01DDA8E8`).
//!
//! The file system, allocator and resource callbacks are the port's own
//! (`ReadHooks`; `VfsHooks` reads through `mgrr-vfs`). Debug prints
//! (`0x00DD5650`) are empty in retail and become `log::debug!`.

mod file_work;
mod object_work;
pub mod registry;
mod vfs_hooks;

pub use registry::FileRegistry;
pub use vfs_hooks::VfsHooks;

/// A 32-byte lower-case, zero-padded file name key.
pub type Key = [u8; 32];

/// Capacity of the file work list (`0x400`, `0x00E9CEE0`).
pub const FILE_WORK_CAP: usize = 0x400;
/// Capacity of the object work pool (`0x200`, `0x00E9CD30`).
pub const OBJECT_WORK_CAP: usize = 0x200;

/// File work flags (`+0x3C`).
pub mod fw {
    /// Released: never (re)loaded, freed once unreferenced.
    pub const RELEASED: u32 = 1;
    /// Attached (registered with the file registry / resource system).
    pub const ATTACHED: u32 = 2;
    /// The last allocation failed (out of memory).
    pub const NO_MEMORY: u32 = 4;
    /// Evict (set by the watchdog, `0x00E9C7B0`): drop the data and reload.
    pub const EVICT: u32 = 8;
    /// Keep the data while unreferenced.
    pub const HOLD: u32 = 0x10;
    /// Allocate from the second heap.
    pub const ALT_HEAP: u32 = 0x20;
}

/// Object work flags (`ObjReadSystem::Work +4`).
pub mod ow {
    /// The object has a second (`.dtt`) file.
    pub const TWO_FILES: u32 = 1;
    /// The second file does not exist.
    pub const NO_SECOND: u32 = 2;
    /// The main file is loaded.
    pub const MAIN_LOADED: u32 = 4;
    /// The second file is loaded.
    pub const SECOND_LOADED: u32 = 8;
    /// The pair is registered with the resource system.
    pub const REGISTERED: u32 = 0x8000_0000;
}

/// File work states (`+0x4C`, `0x00E9E630`).
pub mod st {
    pub const FREE: u32 = 0;
    pub const ALLOCATE: u32 = 1;
    pub const START: u32 = 2;
    pub const FINISH: u32 = 3;
    pub const CANCEL: u32 = 4;
    pub const CANCEL_WAIT: u32 = 5;
    pub const LOADED: u32 = 6;
    pub const FAILED: u32 = 7;
    pub const RECHECK_ENTER: u32 = 8;
    pub const RECHECK: u32 = 9;
}

/// Who hears about a file work (`+0x58`, a `FileRead::Listener`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Listener {
    #[default]
    None,
    /// An object work, by its object id.
    Object(u32),
    /// Another listener (effect / sound systems), by an id of the caller's.
    External(u32),
}

/// The record a listener gets (data, size, id, kind, name).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileEvent {
    pub has_data: bool,
    pub size: u32,
    pub id: u32,
    pub kind: u32,
    pub key: Key,
}

/// One file work (0x5C bytes in the exe).
#[derive(Debug, Clone, Default)]
pub struct FileWork {
    /// `+0`: the file system's read handle.
    pub handle: u32,
    /// `+4`: kind (3 = object data; 5 / 7 others; 6 is stored as 7).
    pub kind: u32,
    /// `+8`: the name key.
    pub key: Key,
    /// `+0x28`: id (never 0).
    pub id: u32,
    /// `+0x30`: the data buffer.
    pub data: Option<Vec<u8>>,
    /// `+0x34`: the file size.
    pub size: u32,
    /// `+0x38`: the archive (category table identity, `0x009327D0`).
    pub archive: u32,
    /// `+0x3C`: `fw::*` flags.
    pub flags: u32,
    /// `+0x40`: references.
    pub refs: i32,
    /// `+0x44`: second references (users of a loaded object).
    pub refs2: i32,
    /// `+0x48`: idle frames (loaded kind-3 work with no second reference).
    pub idle: i32,
    /// `+0x4C`: state (`st::*`).
    pub state: u32,
    /// `+0x50`: frames to wait before retrying.
    pub wait: i32,
    /// `+0x54`: read priority (kind 5 → 1, kind 7 → −1, else 0).
    pub priority: i32,
    /// `+0x58`: listener.
    pub listener: Listener,
}

impl FileWork {
    /// Original: 0x00E9F7A0 (file work constructor: everything zero).
    pub fn new() -> Self {
        Self::default()
    }

    fn referenced(&self) -> bool {
        self.flags & fw::RELEASED == 0 && (self.refs > 0 || self.refs2 > 0)
    }

    fn event(&self) -> FileEvent {
        FileEvent { has_data: self.data.is_some(), size: self.size, id: self.id, kind: self.kind, key: self.key }
    }

    /// The name as text (the key up to its first zero).
    pub fn name(&self) -> String {
        key_str(&self.key)
    }
}

/// One object work (`ObjReadSystem::Work`, 0x24 bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectWork {
    /// `+4`: `ow::*` flags.
    pub flags: u32,
    /// `+8`: object id.
    pub obj_id: u32,
    /// `+0xC`: main file work id.
    pub main: u32,
    /// `+0x10`: second file work id.
    pub second: u32,
    /// `+0x14` / `+0x18`: the DAT pair, held as the file works whose data it is.
    pub pair: [Option<u32>; 2],
    /// `+0x1C` / `+0x20`: the sizes of the pair.
    pub sizes: [u32; 2],
}

impl ObjectWork {
    /// Original: 0x00E9F5E0 (constructor: object id −1, no files, empty pair).
    pub fn new() -> Self {
        Self { flags: 0, obj_id: 0xFFFF_FFFF, main: 0, second: 0, pair: [None; 2], sizes: [0; 2] }
    }
}

impl Default for ObjectWork {
    fn default() -> Self {
        Self::new()
    }
}

/// The exe's file system / allocator / resource callbacks.
pub trait ReadHooks {
    /// `0x00DEB980`: size of a file (0 = missing).
    fn file_size(&mut self, name: &str) -> u32;
    /// `0x00DD29B0(size, 0x1000, heap, 0)`: a buffer, `None` = out of memory.
    // DEVIATION: the 0x1000 alignment of the exe's heap is not kept.
    fn alloc(&mut self, size: u32, _heap: u32) -> Option<Vec<u8>> {
        Some(vec![0; size as usize])
    }
    /// `0x00DE9E40`: the read request heap has room.
    fn can_start(&mut self) -> bool {
        true
    }
    /// `0x00DEC420(data, size, name, priority)`: start a read, 0 = failed.
    fn start_read(&mut self, buf: &mut [u8], name: &str, priority: i32) -> u32;
    /// `0x00DEBC80`: the read is still running.
    fn busy(&mut self, handle: u32) -> bool;
    /// `0x00DEBC30`: cancel a read.
    fn cancel(&mut self, handle: u32);
    /// `0x00DEC390`: the file exists.
    fn exists(&mut self, name: &str) -> bool;
    /// `0x00932660`: an attached file goes to the resource system (HKX data).
    fn on_attach(&mut self, _ev: &FileEvent) {}
    /// `0x009326B0` + `0x00F4B4E0`: a detached file leaves the resource system
    /// and any effect pack inside it is dropped.
    fn on_detach(&mut self, _ev: &FileEvent) {}
    /// Slot 1 / 2 / 3 of an external `FileRead::Listener`.
    fn listener_event(&mut self, _listener: u32, _slot: u32, _ev: &FileEvent) {}
    /// `0x00E51D80` + `0x00E00C50`: an object's pair is in (effect pack etc.).
    fn object_registered(&mut self, _obj_id: u32, _pair: [Option<u32>; 2]) {}
    /// `0x00E51DB0` + `0x00E00D60`: an object's pair goes away.
    fn object_unregistered(&mut self, _obj_id: u32, _pair: [Option<u32>; 2]) {}
}

/// The read system (`0x01DDA840`).
#[derive(Debug, Default)]
pub struct ObjReadSystem {
    /// `+0x6C` / `+0x74`: the file works.
    pub works: Vec<FileWork>,
    /// `DAT_01DDA8E8`: the object works.
    pub objects: Vec<ObjectWork>,
    /// `+0x7C`: the last file work id.
    pub next_id: u32,
    /// `+0x80`: watchdog mask (`0x00E9C100` / `0x00E9C110`); 0 = off.
    pub mask: u32,
    /// `+0x84`: frames a starved allocation has waited.
    pub stall: i32,
    /// `+0x88`: the eviction was logged.
    pub stall_logged: bool,
    /// `DAT_01DD0820`: loaded files by path.
    pub registry: FileRegistry,
}

/// Original: 0x00E9C120 (name → 32-byte lower-case key, zero padded; a name
/// of 32 characters or more fills the key without padding).
pub fn make_key(name: &str) -> Key {
    let mut k = [0u8; 32];
    for (d, s) in k.iter_mut().zip(name.bytes()) {
        *d = s.to_ascii_lowercase();
    }
    k
}

/// Original: 0x00E9C170 (32-byte key equality).
pub fn key_eq(a: &Key, b: &Key) -> bool {
    a == b
}

/// A key as text.
pub fn key_str(k: &Key) -> String {
    let end = k.iter().position(|&b| b == 0).unwrap_or(32);
    String::from_utf8_lossy(&k[..end]).into_owned()
}

impl ObjReadSystem {
    /// Original: 0x00E9CEE0 (file work pool + list, counters `+0x7C..+0x9C`
    /// cleared). Original: 0x00E9CD30 (the object work pool). The pools are
    /// `Vec`s here.
    pub fn new() -> Self {
        Self::default()
    }

    /// Original: 0x00E9C100 (set bits of the watchdog mask).
    pub fn set_mask(&mut self, bits: u32) {
        self.mask |= bits;
    }

    /// Original: 0x00E9C110 (clear bits of the watchdog mask).
    pub fn clear_mask(&mut self, bits: u32) {
        self.mask &= !bits;
    }

    /// Original: 0x00E9C8F0 (a live work by name key).
    pub fn find_by_key(&self, key: &Key) -> Option<usize> {
        self.works.iter().position(|w| w.state != st::FREE && key_eq(&w.key, key))
    }

    /// Original: 0x00E9C940 (a live work by id; id 0 → none).
    pub fn find_by_id(&self, id: u32) -> Option<usize> {
        if id == 0 {
            return None;
        }
        self.works.iter().position(|w| w.state != st::FREE && w.id == id)
    }

    /// Original: 0x00E9CF60 ("id not loading": false while the work of that
    /// id is in state 1..5, 8 or 9; true for id 0 or an unknown id).
    pub fn not_loading(&self, id: u32) -> bool {
        match self.find_by_id(id) {
            Some(i) => !matches!(self.works[i].state, 1..=5 | 8 | 9),
            None => true,
        }
    }

    /// Original: 0x00E9D0B0 (data of a loaded work by id).
    pub fn loaded_data(&self, id: u32) -> Option<&[u8]> {
        let w = &self.works[self.find_by_id(id)?];
        if w.state == st::LOADED {
            w.data.as_deref()
        } else {
            None
        }
    }

    /// Data of a file work by id in any state (the pointer the exe keeps).
    pub fn file_data(&self, id: u32) -> Option<&[u8]> {
        self.works.iter().find(|w| w.id == id && id != 0)?.data.as_deref()
    }

    /// Original: 0x00E9D660 (add a reference by id; state 0 → 1).
    pub fn add_ref(&mut self, id: u32) -> bool {
        if let Some(i) = self.find_by_id(id) {
            let w = &mut self.works[i];
            if w.state == st::FREE {
                w.state = st::ALLOCATE;
            }
            w.refs += 1;
            return true;
        }
        log::debug!("ObjReadSystem: add_ref of unknown id {id}");
        false
    }

    /// Original: 0x00E9D6A0 (drop a reference by id; warns on underflow).
    pub fn drop_ref(&mut self, id: u32) {
        if let Some(i) = self.find_by_id(id) {
            let w = &mut self.works[i];
            if w.refs > 0 {
                w.refs -= 1;
            } else {
                log::debug!("ObjReadSystem: {} released too often", w.name());
            }
        }
    }

    /// Original: 0x00E9D710 (add a second reference; warns when the work has
    /// no first reference but adds anyway).
    pub fn add_ref2(&mut self, id: u32) {
        match self.find_by_id(id) {
            Some(i) => {
                let w = &mut self.works[i];
                if w.refs < 1 {
                    log::debug!("ObjReadSystem: {} used while not requested", w.name());
                }
                w.refs2 += 1;
            }
            None => log::debug!("ObjReadSystem: add_ref2 of unknown id {id}"),
        }
    }

    /// Original: 0x00E9D7A0 (drop a second reference).
    pub fn drop_ref2(&mut self, id: u32) {
        match self.find_by_id(id) {
            Some(i) => {
                let w = &mut self.works[i];
                if w.refs2 > 0 {
                    w.refs2 -= 1;
                } else {
                    log::debug!("ObjReadSystem: {} unused too often", w.name());
                }
            }
            None => log::debug!("ObjReadSystem: drop_ref2 of unknown id {id}"),
        }
    }

    /// Original: 0x00E9D860 (clear the listener of a work when it is `l`).
    pub fn clear_listener(&mut self, id: u32, l: Listener) {
        if let Some(i) = self.find_by_id(id) {
            if self.works[i].listener != l {
                log::debug!("ObjReadSystem: listener mismatch");
                return;
            }
            self.works[i].listener = Listener::None;
        }
    }

    /// Original: 0x00E9DBC0 (drop a reference of a file by name).
    pub fn release_by_name(&mut self, name: &str) {
        if let Some(i) = self.find_by_key(&make_key(name)) {
            let w = &mut self.works[i];
            if w.refs > 0 {
                w.refs -= 1;
            } else {
                log::debug!("ObjReadSystem: {} released too often", w.name());
            }
        }
    }

    /// Route a listener slot (1 loaded, 2 released, 3 deleted).
    fn notify(&mut self, h: &mut dyn ReadHooks, l: Listener, slot: u32, ev: &FileEvent) {
        match l {
            Listener::None => {}
            Listener::External(x) => h.listener_event(x, slot, ev),
            Listener::Object(oid) => match slot {
                1 => self.object_file_loaded(h, oid, ev),
                2 => self.object_file_released(h, oid, ev),
                _ => self.object_file_deleted(h, oid, ev),
            },
        }
    }
}

#[cfg(test)]
mod tests;
