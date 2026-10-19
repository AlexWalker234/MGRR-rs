//! Screen-shot filter shader setters (`0x00FCDF50`, `0x00FCE0E0`,
//! `0x00FCDFC0`) and the pre-texture loader of the shader gather filter
//! (`0x00EAF700`).
//!
//! DEVIATION: the samplers and float constants are plain fields here; the
//! wgpu side binds them itself.

/// Sampler slots of a FilterScrShot object (+0x28 and +0x34).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScrShotSamplers {
    pub s28: Option<u32>,
    pub s34: Option<u32>,
}

/// Original: 0x00FCDF50 (both samplers get texture 0x00FA0740(0)).
pub fn set_both_samplers(s: &mut ScrShotSamplers, texture0: u32) {
    s.s28 = Some(texture0);
    s.s34 = Some(texture0);
}

/// Original: 0x00FCE0E0 (only the +0x28 sampler).
pub fn set_first_sampler(s: &mut ScrShotSamplers, texture0: u32) {
    s.s28 = Some(texture0);
}

/// Original: 0x00FCDFC0 (four float constants at +0x34, +0x40, +0x4C,
/// +0x58, in argument order).
pub fn set_constants(dst: &mut [f32; 4], a: f32, b: f32, c: f32, d: f32) {
    *dst = [a, b, c, d];
}

/// Names probed by 0x00EAF700.
pub const PRE_TEXTURE_WTA: &str = "pre_texture.wta";
pub const PRE_TEXTURE_WTP: &str = "pre_texture.wtp";
pub const PRE_TEXTURE_WTB: &str = "pre_texture.wtb";

/// Which texture load 0x00EAF700 makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreTexture {
    /// 0x00FA4D00(wta, wtp).
    Pair,
    /// 0x00FA25D0(wtb).
    Wtb,
    /// Neither form present: nothing loaded.
    None,
}

/// Original: 0x00EAF700 (FilterShaderGather pre-texture): a wta+wtp pair
/// wins over a wtb (0x00DE4500 lookups).  On a successful load the exe
/// sets +0x1C = 1.
pub fn pre_texture_source(exists: impl Fn(&str) -> bool) -> PreTexture {
    if exists(PRE_TEXTURE_WTA) && exists(PRE_TEXTURE_WTP) {
        PreTexture::Pair
    } else if exists(PRE_TEXTURE_WTB) {
        PreTexture::Wtb
    } else {
        PreTexture::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samplers_and_pre_texture() {
        let mut s = ScrShotSamplers::default();
        set_first_sampler(&mut s, 3);
        assert_eq!(s, ScrShotSamplers { s28: Some(3), s34: None });
        set_both_samplers(&mut s, 4);
        assert_eq!(s.s34, Some(4));
        let mut c = [0.0; 4];
        set_constants(&mut c, 1.0, 2.0, 3.0, 4.0);
        assert_eq!(c, [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(pre_texture_source(|n| n != PRE_TEXTURE_WTP), PreTexture::Wtb);
        assert_eq!(pre_texture_source(|_| true), PreTexture::Pair);
        assert_eq!(pre_texture_source(|_| false), PreTexture::None);
    }
}
