//! Material shader names → render pipeline choice.
//!
//! WMB4 materials name their shader with an 11-character string such as
//! `ois00_xbxeX`: a three-letter family (`ois`, `skn`, `har`, `eye`, ...), a
//! two-digit variant, `_`, and five feature letters (`x`/`X` = feature off).
//! The compiled D3D9 pixel shader lives in `GameData/shader.dat` as
//! `modelshader<family><variant>_<flags>.pso` where the flags are lower-cased
//! and the second letter (`b`, needs tangents) is always `x` — that letter
//! only selects the vertex shader. See `docs/re/shaders.md`.

/// Parsed material shader name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShaderName {
    /// Three letters, e.g. `ois`.
    pub family: String,
    /// Two digits, e.g. `00`.
    pub variant: String,
    /// Five feature letters as written in the WMB (case preserved).
    pub flags: [u8; 5],
}

impl ShaderName {
    pub fn parse(name: &str) -> Option<Self> {
        let b = name.as_bytes();
        if b.len() != 11 || b[5] != b'_' || !b[..3].iter().all(u8::is_ascii_alphabetic) {
            return None;
        }
        Some(ShaderName {
            family: name[..3].to_ascii_lowercase(),
            variant: name[3..5].to_string(),
            flags: [b[6], b[7], b[8], b[9], b[10]],
        })
    }

    /// Feature letter at `i`, lower-cased, `None` when off (`x`/`X`).
    pub fn flag(&self, i: usize) -> Option<u8> {
        let c = self.flags[i].to_ascii_lowercase();
        (c != b'x').then_some(c)
    }

    /// Name of the matching pixel shader member in `GameData/shader.dat`
    /// (without the `ev` environment variant).
    pub fn d3d9_pixel_shader(&self) -> String {
        let mut f: Vec<u8> = self.flags.iter().map(u8::to_ascii_lowercase).collect();
        f[1] = b'x';
        let f = String::from_utf8_lossy(&f);
        if self.family == "max" {
            // `max*` materials have no modelshader; their flag sets match the
            // generic `gbuffer_<flags>.pso` family instead (guess).
            return format!("gbuffer_{f}.pso");
        }
        format!("modelshader{}{}_{f}.pso", self.family, self.variant)
    }
}

/// Which wgpu pipeline (fixed-function state) a material is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PipelineKind {
    /// Back-face culled, depth write, no blending.
    Opaque,
    /// Alpha test (discard below 0.5), double-sided.
    Cutout,
    /// Alpha blended, double-sided, depth test without depth write.
    Blend,
    /// `wtr` water surfaces (effect models such as R-00's sea `ef0100`):
    /// opaque, double-sided, procedural animated waves (`fs_water`).
    Water,
}

/// Shading style inside the shared fragment shader.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadingParams {
    pub pipeline: PipelineKind,
    /// Use slot 2 as a tangent-space normal map.
    pub normal_map: bool,
    /// Specular intensity (0 = no specular term).
    pub specular: f32,
    pub shininess: f32,
    /// Wrap-lighting amount for soft materials (skin, hair, eyes); the
    /// originals have a half-Lambert `hll_rate` constant.
    pub wrap: f32,
    /// Albedo alpha masks the specular term.
    pub alpha_is_spec_mask: bool,
    /// Albedo only, no lighting (`cnm` shaders have no light constants).
    pub unlit: bool,
    /// False when the family is not in the table below (drawn as `ois`).
    pub known: bool,
}

/// Families seen in WMB materials (318 distinct shader names install-wide)
/// with what the D3D9 constant tables suggest they are.
pub const FAMILIES: &[(&str, &str)] = &[
    ("ois", "standard object shader (characters, armour, weapons, props)"),
    ("sis", "stage / static object shader"),
    ("siv", "stage shader, no normal map / point lights"),
    ("skn", "skin (half-Lambert `hll_rate`, `Incidence_param`, triple mask)"),
    ("har", "hair (anisotropic specular, spec-power + specular maps)"),
    ("eye", "eyes (cube map reflection, `eyeLightDir`)"),
    ("gla", "glass"),
    ("css", "cut cross-sections (`sectionParam`)"),
    ("cnm", "unlit (no light constants in the shader)"),
    ("his", "unknown"),
    ("its", "items (second colour sampler for `s` flag 3)"),
    ("clt", "unknown (cloth?)"),
    ("max", "generic gbuffer material (5 materials)"),
    ("wtr", "water surface (effect models, e.g. R-00 sea ef0100; effectwater*.pso)"),
];

/// Maps a material's shader name to pipeline + shading parameters.
///
/// Flag letters (position: meaning, from diffing the D3D9 constant tables of
/// the `modelshader*.pso` variants; see docs/re/shaders.md):
/// * 0 `s`: pixel shader has no normal map (`x` = normal-mapped), `w` rare;
/// * 1 `b`: vertex shader outputs tangents (not part of the pixel shader name);
/// * 2 `c`: cube-map reflection, `m`: triple-mask sampler, `w`: both, `f`/`v` rare;
/// * 3 `e`: specular, `t`: specular + specular-power map, `s`: second colour map;
/// * 4 `v`/`b`: unknown.
///
/// Alpha testing is a D3D9 render state, not part of the shader; where the
/// game decides it is not known yet, so only hair is drawn as cutout.
pub fn classify(shader_name: &str) -> ShadingParams {
    let mut p = ShadingParams {
        pipeline: PipelineKind::Opaque,
        normal_map: true,
        specular: 0.0,
        shininess: 40.0,
        wrap: 0.0,
        alpha_is_spec_mask: false,
        unlit: false,
        known: false,
    };
    let Some(s) = ShaderName::parse(shader_name) else {
        return p;
    };
    p.known = FAMILIES.iter().any(|(f, _)| *f == s.family);
    if s.flag(0) == Some(b's') {
        p.normal_map = false;
    }
    match s.flag(3) {
        Some(b'e') => {
            p.specular = 0.3;
            p.alpha_is_spec_mask = true;
        }
        Some(b't') => p.specular = 0.3,
        _ => {}
    }
    match s.family.as_str() {
        "skn" => {
            p.specular = 0.12;
            p.shininess = 16.0;
            p.wrap = 0.35;
        }
        "har" => {
            p.pipeline = PipelineKind::Cutout;
            p.specular = 0.2;
            p.shininess = 24.0;
            p.wrap = 0.3;
        }
        "eye" => {
            p.specular = 0.5;
            p.shininess = 80.0;
            p.wrap = 0.2;
        }
        "gla" => p.pipeline = PipelineKind::Blend,
        "wtr" => {
            p.pipeline = PipelineKind::Water;
            p.specular = 1.0;
            p.shininess = 200.0;
        }
        "cnm" => p.unlit = true,
        _ => {}
    }
    p
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        let s = ShaderName::parse("ois00_xbxeX").unwrap();
        assert_eq!(s.family, "ois");
        assert_eq!(s.d3d9_pixel_shader(), "modelshaderois00_xxxex.pso");
        assert_eq!(ShaderName::parse("har00_sbXtX").unwrap().d3d9_pixel_shader(), "modelshaderhar00_sxxtx.pso");
        assert_eq!(ShaderName::parse("eye00_sbXxv").unwrap().d3d9_pixel_shader(), "modelshadereye00_sxxxv.pso");
        assert!(ShaderName::parse("bogus").is_none());
        assert_eq!(classify("har00_sbXtX").pipeline, PipelineKind::Cutout);
        assert_eq!(classify("ois02_xbxtX").pipeline, PipelineKind::Opaque);
        assert!(!classify("eye00_sbXxv").normal_map);
        assert!(classify("ois00_xbxeX").normal_map && classify("ois00_xbxeX").specular > 0.0);
        assert_eq!(classify("ois00_xbxeX").pipeline, PipelineKind::Opaque);
    }
}
