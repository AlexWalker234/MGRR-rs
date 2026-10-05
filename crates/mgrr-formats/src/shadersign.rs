//! `ShaderSign.dat`: one 40-byte feature record per `shadersetting.bxm`
//! `<Work>` row (record `k` ↔ row `k`, no header; 757 records = 30,280 bytes
//! in the retail install).
//!
//! The engine reads it once at boot (`0x00FB73D0` "createShaderSetting") and
//! derives every shader setting's register / sampler layout, its draw pass
//! and the switches the per-draw constant code tests. The bits below are the
//! ones whose consumers are traced (`docs/re/shaders.md`); everything else is
//! kept as raw bytes.

use crate::{Error, Result};

/// Size of one record.
pub const RECORD_SIZE: usize = 40;

/// One shader setting's feature bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShaderSign {
    pub bytes: [u8; RECORD_SIZE],
}

impl ShaderSign {
    fn bit(&self, byte: usize, mask: u8) -> bool {
        self.bytes[byte] & mask != 0
    }

    /// Setting `+0x38` (`0x00FAE630`): the per-draw lights use the light
    /// work's category-4 scales (`0x00FAF0B0`, `0x00FAF2F0`).
    pub fn scale4(&self) -> bool {
        self.bit(4, 0x01) || self.bit(9, 0x08)
    }

    /// Setting `+0x7BC` (`0x00FB73D0`): draw pass 1, the lights use the
    /// category-5 scales.
    pub fn scale5(&self) -> bool {
        self.bit(8, 0x08)
    }

    /// Setting `+0x7C0` (`0x00FAE630`): light-mapped stage shader — the
    /// ambient register gets the GAD `m_LightMapShadowPow` and the material's
    /// first register `1 − m_LightMapShadowPow` (`0x00FAF0B0`).
    pub fn light_map_shadow(&self) -> bool {
        self.bit(8, 0x01)
    }

    /// Setting `+0x04` (`0x00FB73D0`): skinned (bone palette in the vertex
    /// shader).
    pub fn skinned(&self) -> bool {
        self.bit(10, 0x01)
    }

    /// Setting `+0x44` (`0x00FAE630`): UV-scrolled material (`0x00FAEF10`
    /// animates `+0x320..` from the material's scroll parameters).
    pub fn uv_scroll(&self) -> bool {
        self.bit(4, 0x04) || self.bit(4, 0x02)
    }

    /// Setting `+0x10` (`0x00FAE630`): alpha-tested ("nuki") shadow / Z-map
    /// shaders.
    pub fn nuki(&self) -> bool {
        ((self.bit(1, 0x08) || self.bit(1, 0x04) || self.bit(4, 0x20)) && !self.bit(5, 0x02)) || self.bit(10, 0x10)
    }

    /// Setting `+0x2C` (`0x00FAE630`).
    pub fn nuki2(&self) -> bool {
        self.bit(1, 0x10) || self.bit(9, 0x02)
    }

    /// Setting `+0x60` (`0x00FAE630`).
    pub fn plus60(&self) -> bool {
        self.bit(3, 0x20) || self.bit(8, 0x80)
    }

    /// Setting `+0x28` (`0x00FAE630`, in its order): the material casts
    /// shadows (`0x00A085E0` gives it a shadow-caster shader only then).
    pub fn casts_shadow(&self) -> bool {
        let mut c = true;
        if self.bit(1, 0x08) || self.bit(4, 0x20) || self.bit(8, 0x20) {
            c = false;
        }
        if (self.bit(1, 0x08) || self.bit(1, 0x04) || self.bit(4, 0x20)) && !self.bit(5, 0x02) {
            c = false;
        }
        if self.bit(3, 0x20) {
            c = true;
        }
        if self.bit(8, 0x80) {
            c = false;
        }
        if self.bit(2, 0x04) {
            c = false;
        }
        if self.bit(10, 0x10) {
            c = false;
        }
        c
    }

    /// The material is drawn into the Z map (`0x00A085E0`: none with
    /// setting `+0x40`, nor in play for `+0x10` without `+0x60`).
    pub fn in_zmap(&self, event: bool) -> bool {
        !self.bit(3, 0x80) && (event || !self.nuki() || self.plus60())
    }

    /// Draw pass the setting is sorted into (`0x00FB73D0`, the value handed
    /// to `0x00FAEC90`): 0 ordinary, 1 / 5 / 6 / 7 / 5 by the bits tested in
    /// this order (the last test wins).
    pub fn pass(&self) -> u8 {
        let mut p = 0;
        if self.bit(5, 0x08) {
            p = if self.bit(5, 0x40) { 5 } else { 7 };
        }
        if self.bit(3, 0x04) {
            p = 5;
        }
        if self.bit(1, 0x20) {
            p = 6;
        }
        if self.bit(8, 0x08) {
            p = 1;
        }
        p
    }
}

/// Every record of `ShaderSign.dat`.
pub fn parse(data: &[u8]) -> Result<Vec<ShaderSign>> {
    if !data.len().is_multiple_of(RECORD_SIZE) {
        return Err(Error::Invalid(format!("ShaderSign.dat: {} bytes is not a multiple of {RECORD_SIZE}", data.len())));
    }
    Ok(data.as_chunks::<RECORD_SIZE>().0.iter().map(|b| ShaderSign { bytes: *b }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_records() {
        let mut d = vec![0u8; RECORD_SIZE * 2];
        d[RECORD_SIZE + 8] = 0x09;
        let r = parse(&d).unwrap();
        assert_eq!(r.len(), 2);
        assert!(!r[0].scale5());
        assert!(r[1].scale5() && r[1].light_map_shadow());
        assert_eq!(r[1].pass(), 1);
        assert!(parse(&[0u8; 41]).is_err());
    }
}
