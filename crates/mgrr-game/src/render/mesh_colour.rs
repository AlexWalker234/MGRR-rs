//! A mesh's colour on screen (the Zandatsu gut's glow, `0x00AC6A70`).
//!
//! The exe's chain, per 0x70-byte mesh record of a model:
//!
//! 1. Writers set the source colours `+0x10..+0x1C` (RGBA) and
//!    `+0x20..+0x2C` (multiplier); `0x00A08F70` starts both at 1.
//! 2. Each frame `0x00A19070` → `0x00A0BFF0` → `0x00A09090`
//!    (`model_draw::batches::group_color`) copies them to `+0x40..+0x5C`,
//!    scales the first by the model's colour-table row and the second
//!    alpha by the model alpha `+0x45C`.
//! 3. The draw record keeps a pointer to `+0x40` (`0x00A0ACC0` → item
//!    `+4`, `0x00A0AD80`); the draw `0x00A16950` passes it to the shader
//!    setting's upload (`0x00FC9CE0`), whose `0x00FB0190` writes
//!    `prefogcolor_enhance` (PS c77) = colour × multiplier.
//!
//! Here an object whose meshes are tinted gets its own copy of each tinted
//! draw's material and the result is written into that copy's c77.

use super::fade::PREFOG_ENHANCE;
use super::material::D3dMaterial;
use crate::model_draw::batches::{group_color, GroupView};
use bevy::prelude::*;

/// What `0x00FB0190` reads besides the mesh colours.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnhanceInput {
    /// Shader setting byte `+0x78A`: < 0 the multiply form, else the row of
    /// the block whose first float lerps the colour toward 1.
    pub lerp_index: i8,
    /// The first float of that row (block `+index · 0x10`).
    pub lerp: f32,
    /// Shader setting `+0x7B8` (`finalcolor` form: c79 from block `+0x300`).
    pub w7b8: u32,
    /// Shader setting `+0x44`: scale the RGB by block `+0x320..+0x328`.
    pub w44: u32,
    /// Shader setting `+0x2C`, `+0x10`, `+0x54`: keep the alpha.
    pub w2c: u32,
    pub w10: u32,
    pub w54: u32,
    /// `DAT_01BE1F40` (keeps the alpha too).
    pub global_1f40: u32,
    /// Block `+0x36C` (bit 0x2000: the blended draw, keeps the alpha).
    pub block_36c: u32,
    /// Block `+0x330..+0x33C` (copied to c76 `g_All_Offset`).
    pub offset: [f32; 4],
    /// Block `+0x320..+0x328`.
    pub scale: [f32; 3],
    /// Block `+0x300..+0x30C`.
    pub b300: [f32; 4],
}

impl Default for EnhanceInput {
    fn default() -> Self {
        Self { lerp_index: -1, lerp: 0.0, w7b8: 0, w44: 0, w2c: 0, w10: 0, w54: 0, global_1f40: 0, block_36c: 0, offset: [0.0; 4], scale: [1.0; 3], b300: [0.0; 4] }
    }
}

/// Block `+0x200..+0x23C` as `0x00FB0190` leaves it (`None`: not written).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EnhanceOut {
    /// `+0x200` (c76).
    pub offset: [f32; 4],
    /// `+0x210` (c77 `prefogcolor_enhance`).
    pub prefog: [f32; 4],
    /// `+0x220` (c78).
    pub second: Option<[f32; 4]>,
    /// `+0x230` (c79).
    pub third: Option<[f32; 4]>,
}

/// The enhance colours of one draw from the mesh's `+0x40..+0x5C`
/// (`c`: colour, multiplier).
///
/// Original: 0x00FB0190
pub fn prefog_enhance(c: &[f32; 8], s: &EnhanceInput) -> EnhanceOut {
    let mut out = EnhanceOut { offset: s.offset, ..Default::default() };
    if s.lerp_index < 0 {
        if s.w7b8 == 0 {
            for k in 0..4 {
                out.prefog[k] = c[4 + k] * c[k];
            }
            if s.w44 != 0 {
                for k in 0..3 {
                    out.prefog[k] *= s.scale[k];
                }
            }
            let keep = s.block_36c & 0x2000 != 0 || s.w2c != 0 || s.w10 != 0 || s.w54 != 0 || s.global_1f40 != 0;
            if !keep && out.prefog[3] == 1.0 {
                out.prefog[3] = 0.0;
            }
            return out;
        }
        out.prefog = [c[0], c[1], c[2], c[3]];
    } else {
        let l = s.lerp;
        for k in 0..3 {
            out.prefog[k] = l + c[k] * (1.0 - l);
        }
        out.prefog[3] = c[3];
    }
    let mut second = [c[4], c[5], c[6], c[7]];
    if s.w44 != 0 {
        for k in 0..3 {
            second[k] *= s.scale[k];
        }
    }
    out.second = Some(second);
    if s.w7b8 != 0 {
        out.third = Some(s.b300);
    }
    out
}

/// c77 of a mesh whose source colour (`+0x10`) is `rgba` and multiplier 1
/// (`0x00A08F70`), through `0x00A09090` (model alpha 1, no colour-table
/// row) and the multiply form of `0x00FB0190`; `blended` is block `+0x36C`
/// bit 0x2000.
///
/// DEVIATION (*inferred*): the shader setting's words (`+0x78A`, `+0x7B8`,
/// `+0x44`, `+0x2C`, `+0x10`, `+0x54`) are not decoded per shader; the
/// multiply form with none of them set is used, as in `render::d3d`. The
/// model's colour-table row (`0x00A19070` argument) was not traced for
/// the gut objects: none.
pub fn mesh_enhance(rgba: [f32; 4], blended: bool) -> Vec4 {
    let mut g = GroupView { color: [rgba[0], rgba[1], rgba[2], rgba[3], 1.0, 1.0, 1.0, 1.0], flags: 1, ..Default::default() };
    group_color(&mut g, None, 1.0);
    let s = EnhanceInput { block_36c: if blended { 0x2000 } else { 0 }, ..Default::default() };
    Vec4::from_array(prefog_enhance(&g.color_out, &s).prefog)
}

/// The tinted draws of one object and their own material copies.
#[derive(Component, Debug, Clone, Default)]
pub struct MeshTint {
    /// The draw entities whose mesh takes the tint.
    pub draws: Vec<Entity>,
    handles: Vec<Handle<D3dMaterial>>,
    last: Option<[f32; 4]>,
}

impl MeshTint {
    pub fn new(draws: Vec<Entity>) -> Self {
        Self { draws, ..Default::default() }
    }

    /// Writes the mesh colour `rgba` (`+0x10`) of every tinted draw into
    /// its c77; the first call gives each draw its own material copy.
    pub fn apply(&mut self, rgba: [f32; 4], draws: &mut Query<&mut MeshMaterial3d<D3dMaterial>>, materials: &mut Assets<D3dMaterial>) {
        if self.last == Some(rgba) {
            return;
        }
        if self.handles.is_empty() {
            for &e in &self.draws {
                let Ok(mut d) = draws.get_mut(e) else { continue };
                let Some(m) = materials.get(&d.0).cloned() else { continue };
                let h = materials.add(m);
                d.0 = h.clone();
                self.handles.push(h);
            }
        }
        for h in &self.handles {
            if let Some(mut m) = materials.get_mut(h) {
                let blended = matches!(m.state.alpha, AlphaMode::Blend);
                m.ps[PREFOG_ENHANCE] = mesh_enhance(rgba, blended);
            }
        }
        self.last = Some(rgba);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiply_form_zeroes_opaque_alpha() {
        let c = [0.0, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0, 1.0];
        let o = prefog_enhance(&c, &EnhanceInput::default());
        assert_eq!(o.prefog, [0.0, 1.0, 1.0, 0.0]);
        assert_eq!(o.second, None);
        let o = prefog_enhance(&c, &EnhanceInput { block_36c: 0x2000, ..Default::default() });
        assert_eq!(o.prefog[3], 1.0);
    }

    #[test]
    fn lerp_and_finalcolor_forms() {
        let c = [0.0, 0.5, 1.0, 0.25, 2.0, 2.0, 2.0, 1.0];
        let o = prefog_enhance(&c, &EnhanceInput { lerp_index: 2, lerp: 0.5, w44: 1, scale: [0.5, 1.0, 1.0], ..Default::default() });
        assert_eq!(o.prefog, [0.5, 0.75, 1.0, 0.25]);
        assert_eq!(o.second, Some([1.0, 2.0, 2.0, 1.0]));
        let o = prefog_enhance(&c, &EnhanceInput { w7b8: 1, b300: [9.0; 4], ..Default::default() });
        assert_eq!(o.prefog, [0.0, 0.5, 1.0, 0.25]);
        assert_eq!(o.third, Some([9.0; 4]));
    }

    #[test]
    fn gut_glow_reaches_c77() {
        // Colour 1 (red) of `0x00AC6A70` on an opaque and a blended draw.
        let rgba = crate::blade::datsu_gut::glow_rgba(crate::blade::datsu_gut::glow_colour(1, 0.0));
        assert_eq!(mesh_enhance(rgba, false), Vec4::new(1.0, 0.0, 0.0, 0.0));
        assert_eq!(mesh_enhance(rgba, true), Vec4::new(1.0, 0.0, 0.0, 1.0));
    }
}
