//! Text layout with the game's own fonts: MCD glyph tables (per message
//! file, plus MessCommon for codes 0x4000+) placed glyph by glyph.
//!
//! A glyph's quad is its glyph-table size (`width` x `height` texels, the
//! font cell including padding); the pen advances by width + the glyph's
//! kerning + the node's letter spacing (negative in most layouts: -8 for the
//! title's "PRESS ANY KEY", -11 for the HUD's digits). Lines stack at their
//! MCD line height; alignment per the node's `align` (0 left/top, 1 centre,
//! 2 right/bottom).

use mgrr_formats::mcd::{Mcd, McdChar, McdGlyph, McdParagraph, COMMON_BASE};

/// One glyph quad in the text block's space (pixels, y down).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlyphQuad {
    pub rect: [f32; 4],
    pub uv: [f32; 4],
    /// WTB texture id.
    pub texture: u32,
    /// A button icon (`0x8003`): drawn in its own colours, not as a font
    /// glyph.
    pub icon: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TextBlock {
    pub glyphs: Vec<GlyphQuad>,
    /// Bounding size of the laid-out text.
    pub size: [f32; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TextStyle {
    pub spacing: f32,
    /// Added between lines (message `+0x1C`).
    pub line_spacing: f32,
    pub align: [u32; 2],
}

/// 0 left/top, 1 centre, 2 right/bottom; 3 (subtitles, core0006) centres
/// each line.
fn align_offset(align: u32, size: f32) -> f32 {
    match align {
        1 | 3 => -size * 0.5,
        2 => -size,
        _ => 0.0,
    }
}

/// One laid-out line: (glyph, pen x) pairs, width, height.
type Line = (Vec<(McdGlyph, f32, bool)>, f32, f32);

/// Aligns lines into a block.
fn finish(lines: Vec<Line>, style: &TextStyle) -> TextBlock {
    let gaps = lines.len().saturating_sub(1) as f32 * style.line_spacing;
    let total_h: f32 = lines.iter().map(|l| l.2).sum::<f32>() + gaps;
    let width = lines.iter().map(|l| l.1).fold(0.0, f32::max);
    let mut block = TextBlock { glyphs: Vec::new(), size: [width, total_h] };
    let mut y = align_offset(style.align[1], total_h);
    for (glyphs, w, h) in lines {
        let x0 = align_offset(style.align[0], w);
        for (g, x, icon) in glyphs {
            block.glyphs.push(GlyphQuad { rect: [x0 + x, y + (h - g.height), g.width, g.height], uv: g.uv, texture: g.texture, icon });
        }
        y += h + style.line_spacing;
    }
    block
}

/// Lays out an MCD paragraph; `local` is the message's own file (glyph
/// codes below 0x4000), `common` MessCommon.
pub fn layout_paragraph(local: &Mcd, common: &Mcd, p: &McdParagraph, style: &TextStyle) -> TextBlock {
    layout_paragraph_icons(local, common, p, style, &|_| None)
}

/// `layout_paragraph` with the button icons of `0x8003 n` (`0x00D11C90`
/// case 3 → `0x00CF8890`): `icon(n)` gives the icon as a glyph (its atlas
/// quad) and the extra advance after it.
pub fn layout_paragraph_icons(local: &Mcd, common: &Mcd, p: &McdParagraph, style: &TextStyle, icon: &dyn Fn(u16) -> Option<(McdGlyph, f32)>) -> TextBlock {
    let font_h = local.font(p.font).or_else(|| common.font(p.font)).map_or(0.0, |f| f.height);
    let mut lines = Vec::new();
    for line in &p.lines {
        let mut x = 0.0f32;
        let mut glyphs = Vec::new();
        for c in &line.chars {
            match *c {
                McdChar::Glyph { code, kerning } => {
                    let g = if code >= COMMON_BASE { common.glyphs.get((code - COMMON_BASE) as usize) } else { local.glyphs.get(code as usize) };
                    if let Some(g) = g {
                        glyphs.push((*g, x, false));
                        x += g.width + kerning as f32 + style.spacing;
                    }
                }
                // 0x8001's argument is a font id: the space is that font's
                // width (`0x00D11C90` → `0x00CB1B60`).
                McdChar::Space { font } => {
                    let w = local.font(font as u32).or_else(|| common.font(font as u32)).map_or(font as f32, |f| f.width);
                    x += w + style.spacing;
                }
                McdChar::Control { code: 0x8003, arg } => {
                    if let Some((g, advance)) = icon(arg) {
                        glyphs.push((g, x, true));
                        x += g.width + advance + style.spacing;
                    }
                }
                McdChar::Control { .. } => {}
            }
        }
        // The pen ends one spacing past the last glyph.
        let w = if glyphs.is_empty() { x.max(0.0) } else { (x - style.spacing).max(0.0) };
        let h = if line.height > 0 { line.height as f32 } else { font_h };
        lines.push((glyphs, w, h));
    }
    finish(lines, style)
}

/// Lays out a plain string with MessCommon font `font` (`cUIDrawString`).
pub fn layout_string(common: &Mcd, font: u32, text: &str, style: &TextStyle) -> TextBlock {
    let metrics = common.font(font);
    let (fw, fh) = metrics.map_or((16.0, 24.0), |f| (f.width, f.height));
    let find = |ch: char| {
        let code = ch as u32;
        common
            .symbols
            .iter()
            .find(|s| s.font as u32 == font && s.ch as u32 == code)
            .or_else(|| common.symbols.iter().find(|s| s.font as u32 == font && s.ch as u32 == ch.to_ascii_uppercase() as u32))
            .and_then(|s| common.glyphs.get(s.glyph as usize))
    };
    let mut lines = Vec::new();
    for line in text.split('\n') {
        let mut x = 0.0f32;
        let mut glyphs = Vec::new();
        for ch in line.chars() {
            match find(ch) {
                Some(g) if ch != ' ' => {
                    glyphs.push((*g, x, false));
                    x += g.width + style.spacing;
                }
                _ => x += fw * 0.5 + style.spacing,
            }
        }
        let w = if glyphs.is_empty() { x.max(0.0) } else { (x - style.spacing).max(0.0) };
        lines.push((glyphs, w, fh));
    }
    finish(lines, style)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mgrr_formats::mcd::{McdFont, McdLine, McdSymbol};

    fn glyph(w: f32) -> McdGlyph {
        McdGlyph { texture: 1, uv: [0.0, 0.0, 0.1, 0.1], width: w, height: 39.0, above: 0.0, below: 0.0, horizontal: 0.0 }
    }

    #[test]
    fn centred_paragraph_and_string() {
        let common = Mcd {
            glyphs: vec![glyph(20.0), glyph(30.0)],
            fonts: vec![McdFont { id: 8, width: 18.0, height: 39.0, below: 0.0, horizontal: 0.0 }],
            symbols: vec![McdSymbol { font: 8, ch: b'A' as u16, glyph: 0 }, McdSymbol { font: 8, ch: b'B' as u16, glyph: 1 }],
            ..Default::default()
        };
        let p = McdParagraph {
            variant: 0,
            char_count: 3,
            font: 8,
            lines: vec![McdLine {
                chars: vec![
                    McdChar::Glyph { code: COMMON_BASE, kerning: -2 },
                    McdChar::Space { font: 8 },
                    McdChar::Glyph { code: COMMON_BASE + 1, kerning: 0 },
                ],
                length: 3,
                height: 39,
                unknown: 0,
            }],
        };
        let style = TextStyle { spacing: -8.0, line_spacing: 0.0, align: [1, 1] };
        let b = layout_paragraph(&Mcd::default(), &common, &p, &style);
        // 20 - 2 - 8 = 10; space = font 8's width 18 - 8 → 20; + 30 = 50 wide.
        assert_eq!(b.size, [50.0, 39.0]);
        assert_eq!(b.glyphs[0].rect, [-25.0, -19.5, 20.0, 39.0]);
        assert_eq!(b.glyphs[1].rect[0], -5.0);
        let s = layout_string(&common, 8, "ab", &TextStyle { spacing: 0.0, line_spacing: 0.0, align: [2, 0] });
        assert_eq!(s.size[0], 50.0);
        assert_eq!(s.glyphs[0].rect[0], -50.0);
    }
}
