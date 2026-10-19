//! `StateMachineContextPl0010` teardown and its shared record buffer (records of
//! 0x70 bytes, used by `0x00BF25D0` / `0x00BF1BA0`). The engine's ref-counted
//! allocator becomes a `Vec`; whether the allocator was found and gave memory is an
//! input.

/// Bytes per record.
pub const RECORD_SIZE: u32 = 0x70;

/// Original: 0x00BE6600 (`StateMachineContextPl0010` scalar deleting destructor)
///
/// The base destructor (`0x00BD3340`) always runs; the storage is freed
/// (`0x00DD4920`) when flag bit 0 is set. Returns whether it is freed.
#[allow(dead_code)] // tested pure port; Rust frees the context through Drop
pub fn context_scalar_delete(flags: u8) -> bool {
    flags & 1 != 0
}

/// The buffer: data `+4`, count `+8`, capacity `+0xC` (allocator `+0x10` / ref `+0x14`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecordBuffer<T> {
    pub data: Option<Vec<T>>,
    pub count: u32,
    pub capacity: u32,
}

impl<T: Clone + Default> RecordBuffer<T> {
    /// Original: 0x00BE6CC0 (record buffer release)
    ///
    /// With data: count, data and capacity cleared, the data handed back to the
    /// allocator and the allocator reference dropped. Without data nothing changes.
    #[allow(dead_code)] // tested pure port; the Blade Mode cut lists keep their own Vecs
    pub fn release(&mut self) {
        if self.data.take().is_some() {
            self.count = 0;
            self.capacity = 0;
        }
    }

    /// Original: 0x00BE6D80 (record buffer allocate)
    ///
    /// Releases first, then asks the allocator (`0x004020E0`, vtable `+4`) for
    /// n × 0x70 bytes (32-bit product). On success the capacity is bytes / 0x70 and
    /// the call returns `true`; otherwise `false`, the buffer left released. The exe
    /// only zeroes the count when data was still present after the release (never),
    /// so a count left over without data survives.
    #[allow(dead_code)] // tested pure port; the Blade Mode cut lists keep their own Vecs
    pub fn allocate(&mut self, n: u32, allocator_ok: bool) -> bool {
        self.release();
        if !allocator_ok {
            return false;
        }
        let bytes = n.wrapping_mul(RECORD_SIZE);
        self.capacity = bytes / RECORD_SIZE;
        self.data = Some(vec![T::default(); self.capacity as usize]);
        true
    }
}

/// The shared allocator reference the buffer holds at `+0x14`: the strong
/// count at `+4`, the second (weak) count at `+8`.
#[allow(dead_code)] // tested pure port; the Blade Mode cut lists keep their own Vecs
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AllocatorRef {
    pub refs: i32,
    pub weak: i32,
}

/// What dropping the allocator reference called on it.
#[allow(dead_code)] // tested pure port; the Blade Mode cut lists keep their own Vecs
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RefDrop {
    /// `vtable +4` (the strong count reached 0).
    pub destroyed: bool,
    /// `vtable +8` (the second count reached 0 after that).
    pub freed: bool,
}

impl<T: Clone + Default> RecordBuffer<T> {
    /// Original: 0x00BF25D0 (`lib::AllocatedArray<FreeRunActivity::Info>` destructor)
    ///
    /// Releases the records (`0x00BE6CC0`), drops the allocator reference (the
    /// strong count decremented; at 0 `vtable +4`, then the second count
    /// decremented and at 0 `vtable +8`), then falls into the `lib::Array`
    /// base: capacity and data cleared, the count only when data was still
    /// present after the release (never, so a stale count survives).
    #[allow(dead_code)] // tested pure port; the Blade Mode cut lists keep their own Vecs
    pub fn destroy(&mut self, alloc: Option<&mut AllocatorRef>) -> RefDrop {
        self.release();
        let mut d = RefDrop::default();
        if let Some(a) = alloc {
            a.refs -= 1;
            if a.refs == 0 {
                d.destroyed = true;
                a.weak -= 1;
                d.freed = a.weak == 0;
            }
        }
        let had_data = self.data.take().is_some();
        self.capacity = 0;
        if had_data {
            self.count = 0;
        }
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn destroy_drops_the_allocator_ref() {
        let mut b = RecordBuffer::<u8> { data: Some(vec![0; 4]), count: 2, capacity: 4 };
        let mut a = AllocatorRef { refs: 2, weak: 1 };
        assert_eq!(b.destroy(Some(&mut a)), RefDrop::default());
        assert_eq!((a, b.clone()), (AllocatorRef { refs: 1, weak: 1 }, RecordBuffer::default()));
        assert_eq!(b.destroy(Some(&mut a)), RefDrop { destroyed: true, freed: true });
        let mut a = AllocatorRef { refs: 1, weak: 2 };
        assert_eq!(b.destroy(Some(&mut a)), RefDrop { destroyed: true, freed: false });
        // No data: the stale count survives the base destructor.
        let mut b = RecordBuffer::<u8> { data: None, count: 3, capacity: 5 };
        assert_eq!(b.destroy(None), RefDrop::default());
        assert_eq!((b.count, b.capacity), (3, 0));
    }

    #[test]
    fn scalar_delete_frees_on_bit0() {
        assert!(context_scalar_delete(1));
        assert!(context_scalar_delete(3));
        assert!(!context_scalar_delete(2));
    }

    #[test]
    fn release_clears_only_with_data() {
        let mut b = RecordBuffer::<u8> { data: None, count: 5, capacity: 6 };
        b.release();
        assert_eq!((b.count, b.capacity), (5, 6));
        b.data = Some(vec![0; 6]);
        b.release();
        assert_eq!(b, RecordBuffer::default());
    }

    #[test]
    fn allocate_n_records_of_0x70() {
        let mut b = RecordBuffer::<u8> { count: 2, ..Default::default() };
        assert!(b.allocate(3, true));
        assert_eq!((b.capacity, b.count, b.data.as_ref().map(Vec::len)), (3, 2, Some(3)));
        assert!(!b.allocate(3, false));
        assert_eq!((b.data.as_ref(), b.count, b.capacity), (None, 0, 0));
        // The 32-bit byte count wraps: 0x02492493 × 0x70 = 0x50 bytes → capacity 0.
        assert!(b.allocate(0x0249_2493, true));
        assert_eq!(b.capacity, 0);
    }
}
