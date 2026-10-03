//! CRI CPK archives (`GameData/data*.cpk`, `GameData/sound/stream*.cpk`).
//!
//! A CPK starts with `"CPK "`, a LE u32 table size at 0x08 and an `@UTF`
//! header table at 0x10. The header's `TocOffset` points at a `"TOC "`
//! chunk whose `@UTF` table lists every file; file offsets in it are
//! relative to `min(TocOffset, ContentOffset)`.

use crate::error::{check_magic, Error, Result};
use crate::utf::UtfTable;
use byteorder::{ByteOrder, LittleEndian as LE};
use std::io::{Read, Seek, SeekFrom};

#[derive(Debug, Clone)]
pub struct CpkEntry {
    /// Full path with `/` separators, e.g. `pl/pl0010.dat`.
    pub path: String,
    pub id: u32,
    /// Absolute offset in the .cpk file.
    pub offset: u64,
    /// Stored (possibly compressed) size.
    pub size: u64,
    pub extract_size: u64,
}

impl CpkEntry {
    pub fn is_compressed(&self) -> bool {
        self.extract_size != self.size
    }
}

#[derive(Debug, Clone)]
pub struct Cpk {
    pub header: UtfTable,
    pub entries: Vec<CpkEntry>,
}

fn read_chunk<R: Read + Seek>(r: &mut R, off: u64, magic: &'static [u8; 4]) -> Result<UtfTable> {
    let mut hdr = [0u8; 0x10];
    r.seek(SeekFrom::Start(off))?;
    r.read_exact(&mut hdr)?;
    check_magic(&hdr, magic, std::str::from_utf8(magic).unwrap_or("chunk"))?;
    let size = LE::read_u64(&hdr[8..]) as usize;
    let mut buf = vec![0u8; size];
    r.read_exact(&mut buf)?;
    UtfTable::parse(&buf)
}

impl Cpk {
    pub fn open<R: Read + Seek>(r: &mut R) -> Result<Self> {
        let header = read_chunk(r, 0, b"CPK ")?;
        let toc_off = header.get_u64(0, "TocOffset").unwrap_or(0);
        let content_off = header.get_u64(0, "ContentOffset").unwrap_or(toc_off);
        let mut entries = Vec::new();
        if toc_off != 0 {
            let toc = read_chunk(r, toc_off, b"TOC ")?;
            let base = toc_off.min(content_off);
            for row in 0..toc.rows.len() {
                let dir = toc.get_str(row, "DirName").unwrap_or("");
                let file = toc.get_str(row, "FileName").unwrap_or("");
                let path = if dir.is_empty() { file.to_string() } else { format!("{dir}/{file}") };
                let size = toc.get_u64(row, "FileSize").unwrap_or(0);
                entries.push(CpkEntry {
                    path,
                    id: toc.get_u64(row, "ID").unwrap_or(row as u64) as u32,
                    offset: base + toc.get_u64(row, "FileOffset").unwrap_or(0),
                    size,
                    extract_size: toc.get_u64(row, "ExtractSize").unwrap_or(size),
                });
            }
        } else {
            let itoc_off = header.get_u64(0, "ItocOffset").unwrap_or(0);
            if itoc_off == 0 {
                return Err(Error::Invalid("CPK without TOC or ITOC".into()));
            }
            let itoc = read_chunk(r, itoc_off, b"ITOC")?;
            let align = header.get_u64(0, "Align").unwrap_or(1).max(1);
            entries = Self::itoc_entries(&itoc, content_off, align)?;
        }
        Ok(Cpk { header, entries })
    }

    /// ID-only archives (`GameData/sound/stream*.cpk`): the `ITOC` table holds
    /// two nested tables, `DataL` (u16 sizes) and `DataH` (u32 sizes), each with
    /// `ID`, `FileSize`, `ExtractSize`. Files follow `ContentOffset` in ID
    /// order, each start aligned to `Align`. Entries are named by decimal ID.
    fn itoc_entries(itoc: &UtfTable, content_off: u64, align: u64) -> Result<Vec<CpkEntry>> {
        let mut files: Vec<(u32, u64, u64)> = Vec::new();
        for name in ["DataL", "DataH"] {
            if let Some(crate::utf::Value::Data(blob)) = itoc.get(0, name) {
                if blob.is_empty() {
                    continue;
                }
                let t = UtfTable::parse(blob)?;
                for row in 0..t.rows.len() {
                    let id = t.get_u64(row, "ID").unwrap_or(0) as u32;
                    let size = t.get_u64(row, "FileSize").unwrap_or(0);
                    let ext = t.get_u64(row, "ExtractSize").unwrap_or(size);
                    files.push((id, size, ext));
                }
            }
        }
        files.sort_by_key(|f| f.0);
        let mut off = content_off;
        let mut entries = Vec::with_capacity(files.len());
        for (id, size, extract_size) in files {
            entries.push(CpkEntry { path: id.to_string(), id, offset: off, size, extract_size });
            off += size;
            off = off.div_ceil(align) * align;
        }
        Ok(entries)
    }

    pub fn find(&self, path: &str) -> Option<&CpkEntry> {
        self.entries.iter().find(|e| e.path.eq_ignore_ascii_case(path))
    }

    /// Reads and, if needed, decompresses an entry.
    pub fn read<R: Read + Seek>(&self, r: &mut R, e: &CpkEntry) -> Result<Vec<u8>> {
        let mut buf = vec![0u8; e.size as usize];
        r.seek(SeekFrom::Start(e.offset))?;
        r.read_exact(&mut buf)?;
        if crate::crilayla::is_compressed(&buf) {
            return crate::crilayla::decompress(&buf);
        }
        Ok(buf)
    }
}
