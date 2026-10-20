//! Raiden / Zangeki: cuttable-prop wake, special-cut tests, container helpers and the
//! `Pl0000` tear-down (`0x00BBC000`..`0x00BBCEE0`). Pure functions over the few fields
//! each reads; engine calls (object lists, allocator frees, listeners) stay with the
//! caller.

use bevy::prelude::Vec3;

/// Object kinds `0x00BBC000` wakes: the cuttable props.
pub const CUTTABLE_KINDS: [u32; 3] = [0x000F_0086, 0x000F_0087, 0x000F_0089];

/// Original: 0x00BBC000 (wake cuttable props)
///
/// Of the objects `(kind, position)` returns the indices of the cuttable props
/// (kinds `0xF0086` / `0xF0087` / `0xF0089`) strictly closer to Raiden than the work's
/// `+0x574` (the caller then runs `0x00C5BC40(obj, 1)` on each).
pub fn wake_cuttable_props(
    raiden_pos: Vec3,
    radius_574: f32,
    objects: impl IntoIterator<Item = (u32, Vec3)>,
) -> Vec<usize> {
    objects
        .into_iter()
        .enumerate()
        .filter(|(_, (kind, pos))| {
            CUTTABLE_KINDS.contains(kind) && (raiden_pos - *pos).length() < radius_574
        })
        .map(|(i, _)| i)
        .collect()
}

/// Raiden's kind `+0x40C8` of an event QTE and of the second event kind.
const KIND_EVENT_QTE: u32 = 8;
const KIND_EVENT_12: u32 = 0x12;

/// The special-cut gate shared by `0x00BBC5F0` / `0x00BBC680`: Raiden's kind `+0x40C8`
/// is 8 or 0x12, or the work state `+0x330` is 3, 4 or 5.
fn special_cut_gate(kind_40c8: u32, work_330: i32) -> bool {
    kind_40c8 == KIND_EVENT_QTE || matches!(work_330, 3..=5) || kind_40c8 == KIND_EVENT_12
}

/// Original: 0x00BBC5F0 (special-cut test, value 1): 1 when the gate holds, else 0.
pub fn special_cut_one(kind_40c8: u32, work_330: i32) -> u32 {
    u32::from(special_cut_gate(kind_40c8, work_330))
}

/// Original: 0x00BBC680 (special-cut test, value 2): 2 when the gate holds, else 0
/// (the Hold's motion slot `+0x3C`, see `0x00BE2410`).
pub fn special_cut_two(kind_40c8: u32, work_330: i32) -> u32 {
    if special_cut_gate(kind_40c8, work_330) {
        2
    } else {
        0
    }
}

/// Original: 0x00BBC710 / 0x00BBC780 (event kind test; the two units are identical):
/// Raiden's kind `+0x40C8` is 8 or 0x12.
pub fn event_kind_test(kind_40c8: u32) -> bool {
    kind_40c8 == KIND_EVENT_QTE || kind_40c8 == KIND_EVENT_12
}

/// Original: 0x00BBC850 (air / special stance test)
///
/// The Blade Mode units take their air set when Raiden's kind `+0x40C8` is
/// 9 / 0xC / 0xD / 0xF, the context's `+0x404` handle is live
/// (`0x00A81330`), he is not standing (`0x00BBB570`: vtable `+0x320(1/60)`)
/// or the context's `+0xE0` is set.
pub fn air_stance(kind_40c8: i32, handle_404: bool, standing: bool, ctx_e0: bool) -> bool {
    matches!(kind_40c8, 0x9 | 0xC | 0xD | 0xF) || handle_404 || !standing || ctx_e0
}

/// Original: 0x00BBCC50 (call `vtable +8` up to `n` times while it succeeds)
///
/// `clear_count` is set when the container's `+4` flag is non-zero (its `+8` count is
/// then zeroed first). Returns true when all `n` calls succeeded (also for `n` = 0).
pub fn call_up_to(
    clear_flag_4: bool,
    count_8: &mut u32,
    mut n: i32,
    mut call: impl FnMut() -> bool,
) -> bool {
    if clear_flag_4 {
        *count_8 = 0;
    }
    while n != 0 {
        n -= 1;
        if !call() {
            return false;
        }
    }
    true
}

/// Original: 0x00BBCD20 (erase from a 0x20-byte array)
///
/// `idx` is the erased element's index (the iterator's offset >> 5). Later elements
/// shift down one; returns the index of the element that now follows the erased one
/// (equal to the new length when the last was erased). The original shifts while
/// `idx < len - 1` and then decrements the count. An out-of-range `idx` only drops the
/// count in the original; here it is a no-op (DEVIATION: no raw memory).
pub fn erase_32<T>(entries: &mut Vec<T>, idx: usize) -> usize {
    if idx < entries.len() {
        entries.remove(idx);
    }
    idx
}

/// Per-type id of `0x00BBCE40`'s typed read, registered once from the counter
/// `DAT_01884314` (the first call takes the counter's value and increments it).
#[derive(Debug, Default)]
pub struct TypeIdCell(Option<u32>);

impl TypeIdCell {
    pub fn get(&mut self, counter: &mut u32) -> u32 {
        *self.0.get_or_insert_with(|| {
            let id = *counter;
            *counter += 1;
            id
        })
    }
}

/// Original: 0x00BBCE40 (typed read)
///
/// `begin(id)` is the stream's `vtable +0x10` (false ends the read with 0); `body` is
/// `0x00D83770` on the stream; `end(id)` is `vtable +0x14`. Returns `body`'s value.
pub fn typed_read<T: Default>(
    id: u32,
    begin: impl FnOnce(u32) -> bool,
    body: impl FnOnce() -> T,
    end: impl FnOnce(u32),
) -> T {
    if !begin(id) {
        return T::default();
    }
    let v = body();
    end(id);
    v
}

/// Original: 0x00BF2680 (typed read, byte variant)
///
/// The same shape as [`typed_read`] with its own id cell (`DAT_01BE9F00`, flag
/// `DAT_01BE9F04`, registered from the same counter) and the body `0x00BC9930`,
/// whose byte it returns (0 when `begin` refuses).
#[allow(dead_code)] // tested pure port; the port has no typed stream reader
pub fn typed_read_byte(
    cell: &mut TypeIdCell,
    counter: &mut u32,
    begin: impl FnOnce(u32) -> bool,
    body: impl FnOnce() -> u8,
    end: impl FnOnce(u32),
) -> u8 {
    let id = cell.get(counter);
    typed_read(id, begin, body, end)
}

/// What the `Pl0000` tear-down (`0x00BBCEE0`, slot 17) changes in the port's state.
#[derive(Debug, Clone, PartialEq)]
pub struct Teardown {
    /// Blade Mode was active (`+0x7CC` non-zero): its work flag `+0x5DC` is set on the
    /// Blade Mode object (`+0x7D0`, when present) and `0x00B8A040(1)` ends it.
    pub end_blade_mode: bool,
    /// Light scales (`0x00E03A70`, groups 0..=2) back to 1.0.
    pub light_scales: [f32; 3],
    /// `DAT_01BEA090 &= ~0x40`.
    pub flags_1bea090_mask: u32,
    /// `DAT_01BE8E54` / `DAT_01BE8E58` cleared.
    pub globals_cleared: bool,
}

/// Original: 0x00BBCEE0 (Pl0000 slot 17: tear-down)
///
/// The observable part: Blade Mode ended, light scales 1, globals cleared, bit 6 of
/// `DAT_01BEA090` cleared. The rest (casts `+0x26A8`, listeners `+0x41A0` / `+0x41A4`
/// for events 0xE / 0x11, `+0x5090`, `+0x40D4`, the pool arrays `+0x1058`, `+0x67C`,
/// `+0x2BE0`, `+0x2C4C`, `+0x1044`, `+0x3820`, `+0x2850`, `+0x297C`, `+0xF68`, `+0x7B0`,
/// `+0x5070`, `0x00A92A00` / `0x00A931B0` / `0x00A944D0` / `0x00A9D8A0` / `0x00900CA0`
/// / `0x00DB8150(0)` / `0x00A8C820` / `0x00A5DC60` / `0x00AC1F70` / `0x00A9D130`) is
/// allocator / handle release that Rust ownership performs on drop.
/// TODO 0x00BBCEE0: the per-call releases of the engine services above once ported.
pub fn teardown(blade_mode_active_7cc: bool) -> Teardown {
    Teardown {
        end_blade_mode: blade_mode_active_7cc,
        light_scales: [1.0; 3],
        flags_1bea090_mask: !0x40,
        globals_cleared: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn air_stance_cases() {
        assert!(!air_stance(0, false, true, false));
        assert!(air_stance(0xF, false, true, false) && air_stance(9, false, true, false));
        assert!(air_stance(8, true, true, false));
        assert!(air_stance(0, false, false, false) && air_stance(2, false, true, true));
    }

    #[test]
    fn special_cut_gates() {
        assert_eq!(special_cut_one(0, 0), 0);
        assert_eq!(special_cut_one(8, 0), 1);
        assert_eq!(special_cut_two(0, 4), 2);
        assert_eq!(special_cut_two(0x12, 9), 2);
        assert_eq!(special_cut_two(1, 6), 0);
        assert!(event_kind_test(8) && event_kind_test(0x12) && !event_kind_test(9));
    }

    #[test]
    fn wake_and_erase() {
        let o = [
            (0xF0086, Vec3::new(1.0, 0.0, 0.0)),
            (0xF0086, Vec3::new(9.0, 0.0, 0.0)),
            (5, Vec3::ZERO),
        ];
        assert_eq!(wake_cuttable_props(Vec3::ZERO, 2.0, o), vec![0]);
        let mut v = vec![1, 2, 3];
        assert_eq!(erase_32(&mut v, 1), 1);
        assert_eq!(v, vec![1, 3]);
    }

    #[test]
    fn call_up_to_stops() {
        let mut n = 0;
        let mut c = 5;
        assert!(!call_up_to(true, &mut c, 3, || {
            n += 1;
            n < 2
        }));
        assert_eq!((n, c), (2, 0));
        let mut cell = TypeIdCell::default();
        let mut ctr = 7;
        assert_eq!((cell.get(&mut ctr), cell.get(&mut ctr), ctr), (7, 7, 8));
    }

    #[test]
    fn byte_read_registers_its_id_once() {
        let (mut cell, mut ctr) = (TypeIdCell::default(), 3);
        let mut ended = None;
        assert_eq!(typed_read_byte(&mut cell, &mut ctr, |id| id == 3, || 9, |id| ended = Some(id)), 9);
        assert_eq!((ended, ctr), (Some(3), 4));
        assert_eq!(typed_read_byte(&mut cell, &mut ctr, |_| false, || 9, |_| panic!()), 0);
        assert_eq!(ctr, 4);
    }
}
