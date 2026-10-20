//! `ReadHooks` over `mgrr-vfs`: the port's replacement for the exe's CRI
//! file system thread (`0x00DEB980` size, `0x00DEC420` read, `0x00DEBC80`
//! busy, `0x00DEC390` exists).

use super::ReadHooks;
use mgrr_vfs::Vfs;
use std::collections::HashMap;

/// Reads through the VFS. The exe builds `pl\pl0010.dat`; the VFS index uses
/// `/`.
// DEVIATION: reads complete synchronously inside `start_read`, so `busy` is
// always false (the exe streams on a file thread).
pub struct VfsHooks<'v> {
    pub vfs: &'v Vfs,
    /// Bytes read for `file_size`, handed over by `start_read`.
    cache: HashMap<String, Vec<u8>>,
    next_handle: u32,
}

fn vfs_path(name: &str) -> String {
    name.replace('\\', "/")
}

impl<'v> VfsHooks<'v> {
    pub fn new(vfs: &'v Vfs) -> Self {
        Self { vfs, cache: HashMap::new(), next_handle: 0 }
    }
}

impl ReadHooks for VfsHooks<'_> {
    fn file_size(&mut self, name: &str) -> u32 {
        let p = vfs_path(name);
        match self.vfs.read(&p) {
            Ok(b) => {
                let n = b.len() as u32;
                self.cache.insert(p, b);
                n
            }
            Err(_) => 0,
        }
    }

    fn start_read(&mut self, buf: &mut [u8], name: &str, _priority: i32) -> u32 {
        let p = vfs_path(name);
        let bytes = match self.cache.remove(&p) {
            Some(b) => b,
            None => match self.vfs.read(&p) {
                Ok(b) => b,
                Err(_) => return 0,
            },
        };
        let n = bytes.len().min(buf.len());
        buf[..n].copy_from_slice(&bytes[..n]);
        self.next_handle = self.next_handle.wrapping_add(1).max(1);
        self.next_handle
    }

    fn busy(&mut self, _handle: u32) -> bool {
        false
    }

    fn cancel(&mut self, _handle: u32) {}

    fn exists(&mut self, name: &str) -> bool {
        self.vfs.exists(&vfs_path(name))
    }
}
