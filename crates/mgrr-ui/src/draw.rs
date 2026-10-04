//! Turns evaluated layouts into UI quads (`mgrr_render::ui::UiDrawList`),
//! following the game's primitive builders: images `0x00CE5440` /
//! `0x00CF9BF0`, 3-/9-grids `0x00CFB8E0`, messages `0x00D1FCF0` (glyph quads
//! `0x00CB1440`), per-vertex gradients `0x00CAF060`.

use crate::layout::{LayoutInstance, MessageSource, NodeEval, Root};
use crate::package::UiLibrary;
use crate::text::{layout_paragraph, layout_string, TextBlock, TextStyle};
use glam::{Mat4, Vec3};
use mgrr_formats::mcd::{Mcd, McdMessage};
use mgrr_formats::uid::{UidDraw, UidGrid, UidImage, UidMessage, UidNode, UidText, UidTextEffect};
use mgrr_render::ui::{UiBlend, UiDrawList, UiQuad, UiTexMode, UiTexture, UI_HEIGHT, UI_WIDTH};

/// Extension `cUIEx0501` (61k nodes, vtable `0x016B741C`): the "glitch"
/// look — the node is drawn in up to three horizontal strips
/// (`cMsgPrimWorkStrip` for text, `0x00D20740`) whose x offsets jump to new
/// random values every few frames (data: strip count, interval, chance in
/// percent, amplitude). DEVIATION: we draw these nodes whole and steady (no
/// strips, no random offsets).
pub const EXT_GLITCH: u32 = 501;

/// Per-vertex colours for gradient `mode` (`0x00CAF060`): 1 top c1 →
/// bottom c2, 2 the reverse, 3 left c1 → right c2, 4 the reverse.
pub fn gradient(mode: u32, mix: f32, c1: [f32; 4], c2: [f32; 4]) -> [[f32; 4]; 4] {
    let lerp = |a: [f32; 4], b: [f32; 4], t: f32| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
    // `+0x64`: >0 pulls colour 2 towards colour 1, <0 colour 1 towards 2.
    let (c1, c2) = if mix > 0.0 {
        (c1, lerp(c2, c1, mix.abs()))
    } else if mix < 0.0 {
        (lerp(c1, c2, mix.abs()), c2)
    } else {
        (c1, c2)
    };
    match mode {
        1 => [c1, c1, c2, c2],
        2 => [c2, c2, c1, c1],
        3 => [c1, c2, c1, c2],
        4 => [c2, c1, c2, c1],
        _ => [c1; 4],
    }
}

fn align_offset(align: u32, size: f32) -> f32 {
    match align {
        1 => -size * 0.5,
        2 => -size,
        _ => 0.0,
    }
}

fn corners(world: &Mat4, x0: f32, y0: f32, x1: f32, y1: f32) -> [[f32; 2]; 4] {
    let p = |x: f32, y: f32| {
        let v = world.transform_point3(Vec3::new(x, y, 0.0));
        [v.x, v.y]
    };
    [p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1)]
}

fn scale_color(c: [f32; 4], a: f32) -> [f32; 4] {
    [c[0], c[1], c[2], c[3] * a]
}

/// Builds quads for one layout instance (and its sub-layouts).
pub struct Builder<'a> {
    pub lib: &'a UiLibrary,
    pub list: &'a mut UiDrawList,
    /// Atlas entries / textures that could not be resolved (debugging).
    pub misses: usize,
}

impl<'a> Builder<'a> {
    pub fn new(lib: &'a UiLibrary, list: &'a mut UiDrawList) -> Self {
        Builder { lib, list, misses: 0 }
    }

    pub fn layout(&mut self, inst: &LayoutInstance) {
        self.layout_under(inst, &Root::default());
    }

    pub fn layout_under(&mut self, inst: &LayoutInstance, root: &Root) {
        let evals = inst.evaluate_under(self.lib, root);
        let uid = inst.uid(self.lib);
        for (i, (node, e)) in uid.nodes.iter().zip(&evals).enumerate() {
            if let Some(child) = inst.children.get(&i) {
                self.layout_under(child, &Root { world: e.world, color: e.color, visible: e.visible });
                continue;
            }
            if !e.visible || e.color[3] <= 1e-3 && e.color2[3] <= 1e-3 {
                continue;
            }
            let o = &inst.overrides[i];
            match &node.draw {
                UidDraw::Image(img) => self.image(&inst.package, node, e, img),
                UidDraw::ThreeGrid(g) => self.grid(&inst.package, node, e, g, false),
                UidDraw::NineGrid(g) => self.grid(&inst.package, node, e, g, true),
                UidDraw::Message(m) => self.message(node, e, m, o.message.as_ref()),
                UidDraw::Text(t) => {
                    if let Some(text) = &o.text {
                        self.string(node, e, t, text);
                    }
                }
                _ => {}
            }
        }
    }

    fn emit(&mut self, _node: &UidNode, tex: UiTexture, blend: UiBlend, mode: UiTexMode, q: UiQuad) {
        self.list.push(tex, blend, mode, &q);
    }

    fn image(&mut self, package: &str, node: &UidNode, e: &NodeEval, img: &UidImage) {
        let blend = UiBlend::from_uid(img.blend);
        let mode = UiTexMode::from_uid(img.tex_mode);
        let colors = gradient(node.gradient, node.gradient_mix, e.color, e.color2);
        if img.screen == 1 {
            let q = UiQuad {
                corners: [[0.0, 0.0], [UI_WIDTH, 0.0], [0.0, UI_HEIGHT], [UI_WIDTH, UI_HEIGHT]],
                uvs: [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]],
                colors,
            };
            self.emit(node, UiTexture::WHITE, blend, mode, q);
            return;
        }
        let entry = if img.uv != 0 { self.lib.uv_entry(package, img.uv) } else { None };
        let (tex, size, uv) = match entry {
            Some(en) => {
                let Some(tex) = self.lib.texture(en.texture).or_else(|| self.lib.texture(img.texture)) else {
                    self.misses += 1;
                    return;
                };
                let [x, y, w, h] = en.rect;
                let [tw, th] = en.texture_size;
                let c = img.crop;
                let (l, t) = (c[0].clamp(0.0, w), c[1].clamp(0.0, h));
                let (r, b) = (c[2].clamp(0.0, w), c[3].clamp(0.0, h));
                let (x, y, w, h) = (x + l, y + t, (w - l - r).max(0.0), (h - t - b).max(0.0));
                let size = if img.use_uv_size { [w, h] } else { img.size };
                let mut uv = [x / tw, y / th, (x + w) / tw, (y + h) / th];
                if img.flip_u() {
                    uv.swap(0, 2);
                }
                if img.flip_v() {
                    uv.swap(1, 3);
                }
                (tex, size, uv)
            }
            None if img.uv == 0 => (UiTexture::WHITE, img.size, [0.0, 0.0, 1.0, 1.0]),
            None => {
                self.misses += 1;
                return;
            }
        };
        let (ox, oy) = (align_offset(img.align[0], size[0]), align_offset(img.align[1], size[1]));
        let q = UiQuad {
            corners: corners(&e.world, ox, oy, ox + size[0], oy + size[1]),
            uvs: [[uv[0], uv[1]], [uv[2], uv[1]], [uv[0], uv[3]], [uv[2], uv[3]]],
            colors,
        };
        self.emit(node, tex, blend, mode, q);
    }

    /// 3-grid (caps left/right) or 9-grid (caps on all sides): caps keep
    /// their texel size under the node's scale, the middle stretches.
    fn grid(&mut self, package: &str, node: &UidNode, e: &NodeEval, g: &UidGrid, nine: bool) {
        let Some(en) = self.lib.uv_entry(package, g.uv) else {
            self.misses += 1;
            return;
        };
        let Some(tex) = self.lib.texture(en.texture).or_else(|| self.lib.texture(g.texture)) else {
            self.misses += 1;
            return;
        };
        let blend = UiBlend::from_uid(g.blend);
        let mode = UiTexMode::from_uid(g.tex_mode);
        let [x, y, w, h] = en.rect;
        let [tw, th] = en.texture_size;
        let sx = e.world.x_axis.truncate().length().max(1e-6);
        let sy = e.world.y_axis.truncate().length().max(1e-6);
        let (gw, gh) = (g.size[0], g.size[1]);
        let (ox, oy) = (align_offset(g.align[0], gw), align_offset(g.align[1], gh));
        // Cap widths in local units (texels / scale), at most half the box.
        let bx = g.border[0].clamp(0.0, w * 0.5);
        let by = if nine { g.border[1].clamp(0.0, h * 0.5) } else { 0.0 };
        let lx = (bx / sx).min(gw * 0.5);
        let ly = (by / sy).min(gh * 0.5);
        let xs = [ox, ox + lx, ox + gw - lx, ox + gw];
        let us = [x / tw, (x + bx) / tw, (x + w - bx) / tw, (x + w) / tw];
        let (ys, vs): (Vec<f32>, Vec<f32>) = if nine {
            (vec![oy, oy + ly, oy + gh - ly, oy + gh], vec![y / th, (y + by) / th, (y + h - by) / th, (y + h) / th])
        } else {
            (vec![oy, oy + gh], vec![y / th, (y + h) / th])
        };
        let colors = gradient(node.gradient, node.gradient_mix, e.color, e.color2);
        for j in 0..ys.len() - 1 {
            for i in 0..3 {
                if xs[i + 1] - xs[i] <= 1e-4 || ys[j + 1] - ys[j] <= 1e-4 {
                    continue;
                }
                let q = UiQuad {
                    corners: corners(&e.world, xs[i], ys[j], xs[i + 1], ys[j + 1]),
                    uvs: [[us[i], vs[j]], [us[i + 1], vs[j]], [us[i], vs[j + 1]], [us[i + 1], vs[j + 1]]],
                    colors,
                };
                self.emit(node, tex, blend, mode, q);
            }
        }
    }

    fn resolve_message(&self, m: &UidMessage, over: Option<&MessageSource>) -> Option<(&'a Mcd, &'a McdMessage)> {
        let lib = self.lib;
        match over {
            Some(MessageSource::Event { package, event }) => {
                let mcd = lib.package(package)?.mcd.as_ref()?;
                Some((mcd, mcd.message_by_event(*event)?))
            }
            Some(MessageSource::Seq { package, seq }) => {
                let mcd = lib.package(package)?.mcd.as_ref()?;
                Some((mcd, mcd.message_by_seq(*seq)?))
            }
            Some(MessageSource::Bank { bank, seq }) => {
                let mcd = &lib.banks.get(bank)?.mcd;
                Some((mcd, mcd.message_by_seq(*seq)?))
            }
            None => {
                if m.message == 0 {
                    return None;
                }
                let mcd = lib.package(&m.layout)?.mcd.as_ref()?;
                let msg = if m.by_event { mcd.message_by_event(m.message) } else { mcd.message_by_seq(m.message) };
                Some((mcd, msg?))
            }
        }
    }

    fn message(&mut self, node: &UidNode, e: &NodeEval, m: &UidMessage, over: Option<&MessageSource>) {
        let Some((mcd, msg)) = self.resolve_message(m, over) else { return };
        let Some(p) = msg.paragraphs.iter().find(|p| p.variant == m.bytes[0] as u32).or(msg.paragraphs.first()) else { return };
        let (spacing, line_spacing) = if m.animate_params {
            (e.params[0].unwrap_or(m.spacing), e.params[1].unwrap_or(m.line_spacing))
        } else {
            (m.spacing, m.line_spacing)
        };
        let style = TextStyle { spacing, line_spacing, align: m.align };
        let block = layout_paragraph(mcd, &self.lib.common, p, &style);
        self.text_block(node, e, &block, &m.effects);
    }

    fn string(&mut self, node: &UidNode, e: &NodeEval, t: &UidText, text: &str) {
        // Byte 0x20 enables channels 16–18 for strings (`0x00CCF520`).
        let spacing = if t.bytes[0] != 0 { e.params[0].unwrap_or(t.spacing) } else { t.spacing };
        let style = TextStyle { spacing, line_spacing: 0.0, align: t.align };
        let block = layout_string(&self.lib.common, t.font, text, &style);
        self.text_block(node, e, &block, &t.effects);
    }

    /// Glyph quads: outline passes (effect colours, glyph alpha only), then
    /// the glyphs in the node colours.
    fn text_block(&mut self, node: &UidNode, e: &NodeEval, block: &TextBlock, effects: &[UidTextEffect; 2]) {
        let colors = gradient(node.gradient, node.gradient_mix, e.color, e.color2);
        let alpha = e.color[3].max(e.color2[3]).min(1.0);
        for fx in effects.iter().filter(|f| f.enabled && f.color[3] > 0.0) {
            let r = fx.size.max(1) as f32;
            let c = scale_color(fx.color, alpha);
            for (dx, dy) in [(-r, 0.0), (r, 0.0), (0.0, -r), (0.0, r), (-r, -r), (r, -r), (-r, r), (r, r)] {
                for gq in &block.glyphs {
                    let Some(tex) = self.lib.texture(gq.texture) else { continue };
                    let [x, y, w, h] = gq.rect;
                    let q = UiQuad {
                        corners: corners(&e.world, x + dx, y + dy, x + dx + w, y + dy + h),
                        uvs: [[gq.uv[0], gq.uv[1]], [gq.uv[2], gq.uv[1]], [gq.uv[0], gq.uv[3]], [gq.uv[2], gq.uv[3]]],
                        colors: [c; 4],
                    };
                    self.emit(node, tex, UiBlend::Alpha, UiTexMode::AlphaOnly, q);
                }
            }
        }
        for gq in &block.glyphs {
            let Some(tex) = self.lib.texture(gq.texture) else {
                self.misses += 1;
                continue;
            };
            let [x, y, w, h] = gq.rect;
            let q = UiQuad {
                corners: corners(&e.world, x, y, x + w, y + h),
                uvs: [[gq.uv[0], gq.uv[1]], [gq.uv[2], gq.uv[1]], [gq.uv[0], gq.uv[3]], [gq.uv[2], gq.uv[3]]],
                colors,
            };
            self.emit(node, tex, UiBlend::Alpha, UiTexMode::Rgba, q);
        }
    }
}

/// Convenience: draws `inst` into `list`; returns the number of unresolved
/// atlas entries / textures.
pub fn draw_layout(lib: &UiLibrary, inst: &LayoutInstance, list: &mut UiDrawList) -> usize {
    let mut b = Builder::new(lib, list);
    b.layout(inst);
    b.misses
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gradients() {
        let (a, b) = ([1.0, 0.0, 0.0, 1.0], [0.0, 0.0, 1.0, 0.5]);
        assert_eq!(gradient(0, 0.0, a, b), [a; 4]);
        assert_eq!(gradient(1, 0.0, a, b), [a, a, b, b]);
        assert_eq!(gradient(3, 0.0, a, b), [a, b, a, b]);
        let g = gradient(1, 1.0, a, b);
        assert_eq!(g[2], a); // fully pulled to colour 1
    }
}
