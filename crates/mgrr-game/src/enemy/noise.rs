//! The noise list the soldiers hear (`0x01D61B20`): two 0x30-entry buffers,
//! one filled this frame by the adder `0x00C601E0` (with `0x00C60180`) and one
//! read by the hearing code `0x00C46EF0` (see [`super::search::noise_count`]).
//! Init `0x00C5BDF0`, flip `0x00C5BE80`, shutdown `0x00C54770`.
//!
//! Not found: any caller of the adders. `0x00C601E0` and `0x00C60180` have no
//! code xrefs in the exe, so no event (steps, running, attacks, blasts, cuts)
//! posts noise in the shipped game and the hearing is always fed an empty
//! list. (No byte-level scan for function pointers was done.)

use super::search::NoiseSource;

/// Entries per buffer.
pub const CAPACITY: usize = 0x30;

/// Original: 0x01D61B20
#[derive(Debug, Default, Clone)]
pub struct NoiseBuffer {
    write: Vec<NoiseSource>,
    read: Vec<NoiseSource>,
}

impl NoiseBuffer {
    /// Adds a source for the next flip; false when the buffer is full.
    /// Original: 0x00C601E0
    pub fn post(&mut self, s: NoiseSource) -> bool {
        if self.write.len() >= CAPACITY {
            return false;
        }
        self.write.push(s);
        true
    }

    /// Swaps the buffers and empties the new write side.
    /// Original: 0x00C5BE80
    pub fn flip(&mut self) {
        std::mem::swap(&mut self.write, &mut self.read);
        self.write.clear();
    }

    /// The sources the hearing code reads this frame.
    pub fn heard(&self) -> &[NoiseSource] {
        &self.read
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::Vec3;

    fn s(x: f32) -> NoiseSource {
        NoiseSource { pos: Vec3::new(x, 0.0, 0.0), vel: Vec3::X, radius: 1.0 }
    }

    #[test]
    fn posts_show_after_flip_only() {
        let mut n = NoiseBuffer::default();
        assert!(n.post(s(1.0)));
        assert!(n.heard().is_empty());
        n.flip();
        assert_eq!(n.heard().len(), 1);
        n.flip();
        assert!(n.heard().is_empty());
    }

    #[test]
    fn capacity_is_0x30() {
        let mut n = NoiseBuffer::default();
        for i in 0..CAPACITY {
            assert!(n.post(s(i as f32)));
        }
        assert!(!n.post(s(0.0)));
    }
}
