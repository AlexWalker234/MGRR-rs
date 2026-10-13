//! Turns evaluated layouts into UI quads (`mgrr_render::ui::UiDrawList`),
//! following the game's primitive builders: images `0x00CE5440` /
//! `0x00CF9BF0`, 3-/9-grids `0x00CFB8E0`, messages `0x00D1FCF0` (glyph quads
//! `0x00CB1440`), per-vertex gradients `0x00CAF060`; nodes with the strip
//! extensions `cUIEx0003` / `cUIEx0501` are cut into jittering rows and drawn
//! with the extension's shader program (`strip.rs`).

use crate::layout::{LayoutInstance, MessageSource, NodeEval, Root};
use crate::package::UiLibrary;
pub use crate::strip::EXT_GLITCH;
/// `cUIEx0500`: an image node that shows a model rendered by code (the
/// radio face of `hud0016`, the codec windows).
pub const EXT_MODEL: u32 = 500;
/// `cUIEx1000`: a quad drawn from the frame behind it (`0x00CEA020`).
pub const EXT_SCREEN: u32 = 1000;
use crate::strip::StripState;
use crate::text::{layout_paragraph_icons, layout_string, TextBlock, TextStyle};
use glam::{Mat4, Vec3};
use mgrr_formats::mcd::{Mcd, McdMessage};
use mgrr_formats::uid::{UidDraw, UidGrid, UidImage, UidMessage, UidNode, UidText, UidTextEffect};
use mgrr_render::ui::{UiBlend, UiDrawList, UiProgram, UiQuad, UiTexMode, UiTexture, UI_HEIGHT, UI_WIDTH};

/// Depth of node `i` in its layout's tree (0 = a root node).
fn depth(uid: &mgrr_formats::uid::Uid, i: usize) -> usize {
    let mut p = uid.nodes[i].parent;
    let mut d = 0;
    while p >= 0 && (p as usize) < uid.nodes.len() && d < 64 {
        p = uid.nodes[p as usize].parent;
        d += 1;
    }
    d
}

/// The mask state of the layout walk `0x00CF9000`: once a `cUIDrawMask`
/// node is reached, every later node down to the next one shallower than
/// the mask is drawn with a mask render state: with mask mode byte 0 set
/// (`+0x04`) state `0xB`, the scissor rectangle the mask stored
/// (`0x00CFB4D0` → `0x01DC2CF0`, applied by `0x00CCBA80`); otherwise the
/// mask's children write a stencil (states 2/4/7/9) and its later
/// siblings test it (5/10).
struct MaskWalk {
    /// Depth of the active mask, its scissor rectangle (`None`: stencil).
    active: Option<(usize, Option<[f32; 4]>)>,
}

/// What the walk does with a node.
enum MaskState {
    /// Drawn normally.
    Free,
    /// Drawn clipped to the rectangle (state `0xB`).
    Scissor([f32; 4]),
    /// A stencil-writing child of a stencil mask: not drawn as colour.
    StencilWrite,
    /// A node after a stencil mask (stencil test).
    StencilTest,
}

impl MaskWalk {
    /// The state of node `i` (`0x00CF9000`'s `local_154`), before the node
    /// itself is looked at as a new mask.
    fn state(&mut self, uid: &mgrr_formats::uid::Uid, i: usize) -> MaskState {
        let d = depth(uid, i);
        let Some((md, rect)) = self.active else { return MaskState::Free };
        if d < md {
            self.active = None;
            return MaskState::Free;
        }
        match rect {
            Some(r) => MaskState::Scissor(r),
            None if d > md && self.writing(uid, i, md) => MaskState::StencilWrite,
            None => MaskState::StencilTest,
        }
    }

    /// Whether `i` descends from the mask node itself (rather than from a
    /// later sibling of it).
    fn writing(&self, uid: &mgrr_formats::uid::Uid, i: usize, md: usize) -> bool {
        let mut p = uid.nodes[i].parent;
        while p >= 0 && (p as usize) < uid.nodes.len() {
            let n = &uid.nodes[p as usize];
            if depth(uid, p as usize) == md {
                return matches!(n.draw, UidDraw::Mask { .. });
            }
            p = n.parent;
        }
        false
    }

    /// Records node `node` as the active mask when it is one and no mask is
    /// active (`local_154 == 0`). The rectangle: the node's position, the
    /// mask size (`+0x18`, `+0x1C`) times the lengths of the world matrix's
    /// x / y rows, moved by the alignment (`+0x10`, `+0x14`: 1 centre, 2
    /// right / bottom).
    fn record(&mut self, uid: &mgrr_formats::uid::Uid, i: usize, node: &UidNode, e: &NodeEval, free: bool) {
        let UidDraw::Mask { mode, values } = &node.draw else { return };
        if !free {
            return;
        }
        let rect = (mode[0] != 0).then(|| {
            let w = f32::from_bits(values[2]) * e.world.x_axis.truncate().length();
            let h = f32::from_bits(values[3]) * e.world.y_axis.truncate().length();
            let mut x = e.world.w_axis.x;
            let mut y = e.world.w_axis.y;
            match values[0] {
                1 => x -= w * 0.5,
                2 => x -= w,
                _ => {}
            }
            match values[1] {
                1 => y -= h * 0.5,
                2 => y -= h,
                _ => {}
            }
            [x, y, w, h]
        });
        self.active = Some((depth(uid, i), rect));
    }
}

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

/// Builds quads for one layout instance (and its sub-layouts).
pub struct Builder<'a> {
    pub lib: &'a UiLibrary,
    pub list: &'a mut UiDrawList,
    /// Atlas entries / textures that could not be resolved (debugging).
    pub misses: usize,
}

/// A quad in node space before the node's world matrix: rect (x0, y0, x1,
/// y1), UVs (u0, v0, u1, v1), corner colours, texel size of the texture.
struct LocalQuad {
    rect: [f32; 4],
    uv: [f32; 4],
    colors: [[f32; 4]; 4],
    tex_size: [f32; 2],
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
        // A sub-layout inherits the clip of the node it hangs from.
        let inherited = self.list.scissor;
        let mut masks = MaskWalk { active: None };
        for (i, (node, e)) in uid.nodes.iter().zip(&evals).enumerate() {
            let state = match inherited {
                Some(r) => MaskState::Scissor(r),
                None => masks.state(uid, i),
            };
            if e.visible {
                masks.record(uid, i, node, e, matches!(state, MaskState::Free) && inherited.is_none());
            }
            self.list.set_scissor(match state {
                MaskState::Scissor(r) => Some(r),
                _ => None,
            });
            if let Some(child) = inst.children.get(&i) {
                self.layout_under(child, &Root { world: e.world, color: e.color, visible: e.visible });
                continue;
            }
            if !e.visible || e.color[3] <= 1e-3 && e.color2[3] <= 1e-3 {
                continue;
            }
            // Stencil masks: the mask's children write the stencil and are
            // not drawn as colour. DEVIATION: the stencil itself (states
            // 2/4/7/9 write, 5/10 test, `0x00CCBA80`) is not reproduced, the
            // later siblings are drawn unclipped.
            if matches!(state, MaskState::StencilWrite) {
                continue;
            }
            let o = &inst.overrides[i];
            let strip = inst.strips.get(i).and_then(Option::as_ref);
            match &node.draw {
                // `cUIEx0500`: the node shows a model rendered by code; without
                // one (no override texture) there is nothing to draw.
                UidDraw::Image(img) if node.extension == EXT_MODEL => {
                    if let Some(tex) = o.texture {
                        self.model_image(node, e, img, tex);
                    }
                }
                // `cUIEx1000` (draw `0x00CEA020`): the quad samples the
                // frame itself (texel size 1/w, 1/h, render state 0x67 /
                // 0x3E: a screen-copy shader, the message window's
                // backdrop). DEVIATION: not drawn yet; drawn as a plain image
                // it tinted the whole screen.
                UidDraw::Image(_) if node.extension == EXT_SCREEN => {}
                UidDraw::Image(img) => self.image(&inst.package, node, e, img, strip),
                UidDraw::ThreeGrid(g) => self.grid(&inst.package, node, e, g, false, strip),
                UidDraw::NineGrid(g) => self.grid(&inst.package, node, e, g, true, strip),
                UidDraw::Message(m) => self.message(node, e, m, o.message.as_ref(), strip),
                UidDraw::Text(t) => {
                    if let Some(text) = &o.text {
                        self.string(node, e, t, text, strip);
                    }
                }
                _ => {}
            }
        }
        self.list.set_scissor(inherited);
    }

    /// Emits a node-space quad: whole, or (strip nodes) cut into rows that
    /// are shifted sideways, every vertex in the first corner's colour, drawn
    /// with the extension's program (`strip.rs`).
    #[allow(clippy::too_many_arguments)]
    fn quad(&mut self, world: &Mat4, tex: UiTexture, blend: UiBlend, mode: UiTexMode, q: &LocalQuad, strip: Option<&StripState>, max_rows: usize) {
        let [x0, y0, x1, y1] = q.rect;
        let [u0, v0, u1, v1] = q.uv;
        let Some(s) = strip else {
            self.list.push(tex, blend, mode, &UiQuad { corners: corners(world, x0, y0, x1, y1), uvs: [[u0, v0], [u1, v0], [u0, v1], [u1, v1]], colors: q.colors });
            return;
        };
        let p = &s.params;
        let program = match (p.ext, p.grid) {
            (EXT_GLITCH, true) => UiProgram::Grid,
            (EXT_GLITCH, false) => UiProgram::Light,
            _ => UiProgram::Base,
        };
        let red = if p.red_offset != 0.0 && q.tex_size[0] > 0.0 && q.tex_size[1] > 0.0 {
            [p.red_offset / q.tex_size[0], p.red_offset / q.tex_size[1]]
        } else {
            [0.0, 0.0]
        };
        let rows = s.rows().min(max_rows).max(2);
        let c = q.colors[0];
        let pt = |x: f32, y: f32| {
            let v = world.transform_point3(Vec3::new(x, y, 0.0));
            [v.x, v.y]
        };
        for k in 0..rows - 1 {
            let (fa, fb) = (k as f32 / (rows - 1) as f32, (k + 1) as f32 / (rows - 1) as f32);
            let (ya, yb) = (y0 + (y1 - y0) * fa, y0 + (y1 - y0) * fb);
            let (va, vb) = (v0 + (v1 - v0) * fa, v0 + (v1 - v0) * fb);
            let (oa, ob) = (s.offset(k), s.offset(k + 1));
            let quad = UiQuad {
                corners: [pt(x0 + oa, ya), pt(x1 + oa, ya), pt(x0 + ob, yb), pt(x1 + ob, yb)],
                uvs: [[u0, va], [u1, va], [u0, vb], [u1, vb]],
                colors: [c; 4],
            };
            self.list.push_program(tex, blend, mode, program, &quad, red);
        }
    }

    fn image(&mut self, package: &str, node: &UidNode, e: &NodeEval, img: &UidImage, strip: Option<&StripState>) {
        let blend = UiBlend::from_uid(img.blend);
        let mode = UiTexMode::from_uid(img.tex_mode);
        let colors = gradient(node.gradient, node.gradient_mix, e.color, e.color2);
        if img.screen == 1 {
            let q = UiQuad {
                corners: [[0.0, 0.0], [UI_WIDTH, 0.0], [0.0, UI_HEIGHT], [UI_WIDTH, UI_HEIGHT]],
                uvs: [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]],
                colors,
            };
            self.list.push(UiTexture::WHITE, blend, mode, &q);
            return;
        }
        let entry = if img.uv != 0 { self.lib.uv_entry(package, img.uv) } else { None };
        let (tex, size, uv, tex_size) = match entry {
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
                (tex, size, uv, [tw, th])
            }
            None if img.uv == 0 => (UiTexture::WHITE, img.size, [0.0, 0.0, 1.0, 1.0], [1.0, 1.0]),
            None => {
                self.misses += 1;
                return;
            }
        };
        let (ox, oy) = (align_offset(img.align[0], size[0]), align_offset(img.align[1], size[1]));
        let q = LocalQuad { rect: [ox, oy, ox + size[0], oy + size[1]], uv, colors, tex_size };
        self.quad(&e.world, tex, blend, mode, &q, strip, usize::MAX);
    }

    /// A `cUIEx0500` node: the code's model texture over the node's box.
    fn model_image(&mut self, node: &UidNode, e: &NodeEval, img: &UidImage, tex: UiTexture) {
        let colors = gradient(node.gradient, node.gradient_mix, e.color, e.color2);
        let size = img.size;
        let (ox, oy) = (align_offset(img.align[0], size[0]), align_offset(img.align[1], size[1]));
        let q = LocalQuad { rect: [ox, oy, ox + size[0], oy + size[1]], uv: [0.0, 0.0, 1.0, 1.0], colors, tex_size: [size[0], size[1]] };
        self.quad(&e.world, tex, UiBlend::from_uid(img.blend), UiTexMode::Rgba, &q, None, usize::MAX);
    }

    /// 3-grid (caps left/right) or 9-grid (caps on all sides): caps keep
    /// their texel size under the node's scale, the middle stretches.
    ///
    /// Original: 0x00CFB8E0 (3-grid draw). It always builds its primitive
    /// with draw mode 0 (`uibaseshader`) and never reads the node's
    /// extension: the 0501 dispatcher `0x00D29DF0` only handles images
    /// (`0x00CE8F90`) and text (`0x00D20740`, `0x00CE93D0`, `0x00CE97D0`).
    /// So a grid under `cUIEx0501` is drawn whole, without the scanline
    /// grid shader or the strip rows (the panels read opaque).
    /// (The 9-grid draw is taken to match: inferred, same dispatcher.)
    fn grid(&mut self, package: &str, node: &UidNode, e: &NodeEval, g: &UidGrid, nine: bool, _strip: Option<&StripState>) {
        let strip: Option<&StripState> = None;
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
                let q = LocalQuad { rect: [xs[i], ys[j], xs[i + 1], ys[j + 1]], uv: [us[i], vs[j], us[i + 1], vs[j + 1]], colors, tex_size: [tw, th] };
                self.quad(&e.world, tex, blend, mode, &q, strip, usize::MAX);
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
            Some(MessageSource::BankEvent { bank, event }) => {
                let mcd = &lib.banks.get(bank)?.mcd;
                Some((mcd, mcd.message_by_event(*event)?))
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

    fn message(&mut self, node: &UidNode, e: &NodeEval, m: &UidMessage, over: Option<&MessageSource>, strip: Option<&StripState>) {
        let Some((mcd, msg)) = self.resolve_message(m, over) else { return };
        let Some(p) = paragraph(msg, m) else { return };
        let (spacing, line_spacing) = if m.animate_params {
            (e.params[0].unwrap_or(m.spacing), e.params[1].unwrap_or(m.line_spacing))
        } else {
            (m.spacing, m.line_spacing)
        };
        let style = TextStyle { spacing, line_spacing, align: m.align };
        let lib = self.lib;
        let block = layout_paragraph_icons(mcd, &self.lib.common, p, &style, &|id| lib.button_icon(id));
        self.text_block(node, e, &block, &m.effects, m.tail, strip);
    }

    fn string(&mut self, node: &UidNode, e: &NodeEval, t: &UidText, text: &str, strip: Option<&StripState>) {
        // Byte 0x20 enables channels 16–18 for strings (`0x00CCF520`).
        let spacing = if t.bytes[0] != 0 { e.params[0].unwrap_or(t.spacing) } else { t.spacing };
        let style = TextStyle { spacing, line_spacing: 0.0, align: t.align };
        let block = layout_string(&self.lib.common, t.font, text, &style);
        self.text_block(node, e, &block, &t.effects, t.tail, strip);
    }

    /// Glyph quads, as `cMsgPrimWork` draws them (`0x00CCCCD0` with
    /// `fontshader.pso`): two passes, each skipped when its mode is 3. Pass
    /// 0 sits at the node's shadow offset (`tail`, f32 pixels; `0x00D1FCF0`
    /// turns them into clip units by dividing by the back buffer size, i.e.
    /// half a pixel each), pass 1 in place. A pass's mode picks the font
    /// texture channel (`0x00FCE3C0` → the shader's `v2` selector): 0 the
    /// thin fill in alpha (white), 1 the thick outline in the colour
    /// channels (white), 2 the texture's own colours; its colour multiplies
    /// the glyph's vertex colour (the node colours) and its `kind` is the
    /// blend (0 alpha, 1 additive, 2 reverse subtract). Button icons are
    /// drawn once in their own colours. Strip nodes cut each glyph into at
    /// most 3 rows (`cMsgPrimWorkStrip`, `0x00D20740`).
    fn text_block(&mut self, node: &UidNode, e: &NodeEval, block: &TextBlock, effects: &[UidTextEffect; 2], tail: [u32; 2], strip: Option<&StripState>) {
        let colors = gradient(node.gradient, node.gradient_mix, e.color, e.color2);
        let shadow = mgrr_formats::uid::shadow_offset(tail);
        for (pass, fx) in effects.iter().enumerate() {
            if !fx.enabled {
                continue;
            }
            let blend = UiBlend::from_uid(fx.kind);
            let mode = match fx.mode {
                0 => UiTexMode::AlphaOnly,
                1 => UiTexMode::LumaAlpha,
                _ => UiTexMode::Rgba,
            };
            let (dx, dy) = if pass == 0 { (shadow[0] * 0.5, shadow[1] * 0.5) } else { (0.0, 0.0) };
            let c = colors.map(|v| [v[0] * fx.color[0], v[1] * fx.color[1], v[2] * fx.color[2], v[3] * fx.color[3]]);
            for gq in block.glyphs.iter().filter(|g| !g.icon) {
                let Some(tex) = self.lib.texture(gq.texture) else {
                    self.misses += 1;
                    continue;
                };
                let [x, y, w, h] = gq.rect;
                let q = LocalQuad { rect: [x + dx, y + dy, x + dx + w, y + dy + h], uv: gq.uv, colors: c, tex_size: self.tex_size(gq.texture) };
                self.quad(&e.world, tex, blend, mode, &q, strip, 3);
            }
        }
        for gq in block.glyphs.iter().filter(|g| g.icon) {
            let Some(tex) = self.lib.texture(gq.texture) else {
                self.misses += 1;
                continue;
            };
            let [x, y, w, h] = gq.rect;
            let q = LocalQuad { rect: [x, y, x + w, y + h], uv: gq.uv, colors, tex_size: self.tex_size(gq.texture) };
            self.quad(&e.world, tex, UiBlend::Alpha, UiTexMode::Rgba, &q, strip, 3);
        }
    }

    fn tex_size(&self, id: u32) -> [f32; 2] {
        self.lib.texture_size(id).map_or([0.0, 0.0], |[w, h]| [w as f32, h as f32])
    }
}

/// The paragraph (font variant) a message node shows: the variant at draw
/// data `+0x24` (the prologue gauge's "RAIDEN" is variant 1, font 8), else
/// byte 0x36's, else the first.
pub fn paragraph<'m>(msg: &'m McdMessage, m: &UidMessage) -> Option<&'m mgrr_formats::mcd::McdParagraph> {
    msg.paragraphs
        .iter()
        .find(|p| m.param != 0 && p.variant == m.param)
        .or_else(|| msg.paragraphs.iter().find(|p| p.variant == m.bytes[0] as u32))
        .or(msg.paragraphs.first())
}

/// Convenience: draws `inst` into `list` in node order; returns the number
/// of unresolved atlas entries / textures. (The primitive builders queue
/// into render lists by blend — `FUN_00A30800`: reverse-subtract `0x3E`,
/// texture mode 3 `0x61`, others `0x67`, additive `0x69` — but drawing the
/// lists in that order instead of node order made the prologue gauge's
/// panel khaki instead of the amber of gameplay footage, so node order
/// stays.)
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
