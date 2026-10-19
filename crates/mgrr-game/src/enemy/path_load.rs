//! Loading a phase's waypoint graphs (`_path.bin`, `_path_navi.bin`,
//! `_path00.bin`..`_path03.bin`) into the graph slots.
//!
//! The graph set keeps one base graph at offset 0, four layer graphs at
//! `(n + 1)·400` and the navi graph at `+0x58AA8` (see
//! [`super::path_walker::layer_offset`]). Each file is wrapped in a
//! `lib::InputBinaryArchive`, the slot is reset by 0x00C75110 with the heap
//! allocator `DAT_01B7BD48` and then serialized by 0x00C74490; both come in
//! through the `load` closure.
#![allow(dead_code)]

/// The graph slot a file loads into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathSlot {
    /// Offset 0: `<phase>_path.bin`.
    Base,
    /// `+0x58AA8`: `_path_navi.bin` from the global file table.
    Navi,
    /// `(n + 1)·400`: `<phase>_path%02x.bin`, `n` in `0..4`.
    Layer(u32),
}

impl PathSlot {
    /// The layer number the exe stores at the slot's `+0x20` after a load.
    pub fn layer_id(self) -> i32 {
        match self {
            PathSlot::Base | PathSlot::Navi => -1,
            PathSlot::Layer(n) => n as i32,
        }
    }
}

/// The layer file name (`"_path%02x.bin"`, so lowercase hex).
pub fn layer_file_name(n: u32) -> String {
    format!("_path{n:02x}.bin")
}

/// Original: 0x00C75F70
///
/// Loads every graph file the phase has. `phase_file(name)` is 0x00A54AE0 on
/// the phase archive (`param_2`), `global_file(name)` is
/// 0x00DE4550 / 0x00DE46D0 (data and size); a file only counts when it
/// exists with a positive size. `load(slot, bytes)` resets and fills the
/// slot; afterwards `set_layer(slot, id)` writes the slot's `+0x20`.
pub fn load_phase_paths<'a>(
    mut phase_file: impl FnMut(&str) -> Option<&'a [u8]>,
    mut global_file: impl FnMut(&str) -> Option<&'a [u8]>,
    mut load: impl FnMut(PathSlot, &'a [u8]),
    mut set_layer: impl FnMut(PathSlot, i32),
) {
    let mut take = |slot: PathSlot, bytes: Option<&'a [u8]>| {
        if let Some(b) = bytes.filter(|b| !b.is_empty()) {
            load(slot, b);
            set_layer(slot, slot.layer_id());
        }
    };
    take(PathSlot::Base, phase_file("_path.bin"));
    take(PathSlot::Navi, global_file("_path_navi.bin"));
    for n in 0..4 {
        take(PathSlot::Layer(n), phase_file(&layer_file_name(n)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_present_files_in_exe_order() {
        let data = [1u8, 2, 3];
        let empty: [u8; 0] = [];
        let mut loaded = Vec::new();
        let mut layers = Vec::new();
        load_phase_paths(
            |n| match n {
                "_path.bin" | "_path01.bin" => Some(&data[..]),
                "_path02.bin" => Some(&empty[..]),
                _ => None,
            },
            |n| (n == "_path_navi.bin").then_some(&data[..]),
            |s, b| loaded.push((s, b.len())),
            |s, id| layers.push((s, id)),
        );
        assert_eq!(loaded, vec![(PathSlot::Base, 3), (PathSlot::Navi, 3), (PathSlot::Layer(1), 3)]);
        assert_eq!(layers, vec![(PathSlot::Base, -1), (PathSlot::Navi, -1), (PathSlot::Layer(1), 1)]);
        assert_eq!(layer_file_name(3), "_path03.bin");
    }
}
