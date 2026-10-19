//! Havok group filter collision bits (`0x01132310`, `0x01132380`).
//!
//! The filter keeps 32 words at +0x34; bit `j` of word `i` set means
//! layers `i` and `j` collide.

/// The 32 collision words of the group filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupFilter {
    pub bits: [u32; 32],
}

impl GroupFilter {
    /// Original: 0x01132310 (enable collisions between layers `a` and `b`).
    pub fn enable_pair(&mut self, a: u32, b: u32) {
        self.bits[a as usize] |= 1 << b;
        self.bits[b as usize] |= 1 << a;
    }

    /// Original: 0x01132380 (disable collisions between every layer of
    /// mask `ma` and every layer of mask `mb`).
    pub fn disable_masks(&mut self, ma: u32, mb: u32) {
        for i in 0..32 {
            if ma & (1 << i) != 0 {
                self.bits[i] &= !mb;
            }
            if mb & (1 << i) != 0 {
                self.bits[i] &= !ma;
            }
        }
    }

    pub fn collides(&self, a: u32, b: u32) -> bool {
        self.bits[a as usize] & (1 << b) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enable_then_disable() {
        let mut f = GroupFilter { bits: [0; 32] };
        f.enable_pair(3, 5);
        f.enable_pair(3, 6);
        assert!(f.collides(5, 3) && f.collides(3, 6));
        f.disable_masks(1 << 3, 1 << 5);
        assert!(!f.collides(3, 5) && !f.collides(5, 3));
        assert!(f.collides(3, 6) && f.collides(6, 3));
    }
}
