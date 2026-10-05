//! Simulation output → `mgrr_render::fx` draw lists.

use crate::sim::{Blend, Sprite, TexKey};
use crate::trail::Ribbon;
use crate::EffectLibrary;
use mgrr_render::fx::{FxBatch, FxBlend, FxDrawList, FxKind, FxPass, GpuRibbonVertex, GpuSprite};
use mgrr_render::{Renderer, ViewParams};

fn decode_key(k: u64) -> TexKey {
    TexKey { pack: (k >> 32) as u16, file: (k >> 16) as u16, frame: k as u16 }
}

/// DEVIATION (viewer only): the standalone renderer has two blend states;
/// the game's effect pass (`mgrr-game` `fx/render.rs`) has the full table.
fn fx_blend(b: Blend) -> FxBlend {
    if b.is_additive() {
        FxBlend::Additive
    } else {
        FxBlend::Alpha
    }
}

/// Builds `list` from this frame's sprites and ribbons: alpha-blended
/// sprites sorted back to front, then additive sprites grouped by texture,
/// then ribbons. Textures are uploaded through `pass` on first use.
/// Screen-space sprites are skipped (the viewer has no 2D effect layer).
pub fn build_draw_list(
    lib: &EffectLibrary,
    r: &Renderer,
    pass: &mut FxPass,
    view: &ViewParams,
    sprites: &[Sprite],
    ribbons: &[Ribbon],
    list: &mut FxDrawList,
) {
    list.clear();
    let mut load = |key: u64| -> Option<Vec<u8>> {
        let k = decode_key(key);
        let pack = lib.packs.get(k.pack as usize)?;
        let (_, file) = pack.textures.iter().find(|(id, _)| *id == k.file as u32)?;
        file.frame(k.frame as usize).map(<[u8]>::to_vec)
    };
    let fwd = view.forward();
    let depth = |s: &Sprite| (s.position - view.eye).dot(fwd);
    // DEVIATION (viewer only): no refraction pass; shimmer sprites / strips
    // are left out (the game draws them, `mgrr-game` `fx.wgsl`).
    let mut order: Vec<usize> =
        (0..sprites.len()).filter(|&i| sprites[i].space == crate::Space::World && !sprites[i].mask_mode.is_shimmer()).collect();
    // Alpha first (far to near), then additive grouped by texture.
    order.sort_by(|&a, &b| {
        let (sa, sb) = (&sprites[a], &sprites[b]);
        match (sa.blend.is_additive(), sb.blend.is_additive()) {
            (false, false) => depth(sb).total_cmp(&depth(sa)),
            (false, true) => std::cmp::Ordering::Less,
            (true, false) => std::cmp::Ordering::Greater,
            (true, true) => sa.texture.as_u64().cmp(&sb.texture.as_u64()),
        }
    });
    for i in order {
        let s = &sprites[i];
        let Some(group) = pass.texture_group(r, s.texture.as_u64(), s.mask.map(TexKey::as_u64), &mut load) else {
            continue;
        };
        if let Some((ax, ay)) = s.axes {
            // Quads with world axes (the game's quad build) as two triangles.
            let corner = |u: f32, v: f32| {
                let p = s.position + ax * ((u - s.pivot.x) * s.size.x) + ay * ((s.pivot.y - v) * s.size.y);
                let uv = [s.uv[0] + (s.uv[2] - s.uv[0]) * u, s.uv[1] + (s.uv[3] - s.uv[1]) * v];
                GpuRibbonVertex { position: p.to_array(), uv, color: s.color.to_array() }
            };
            let start = list.ribbon_vertices.len() as u32;
            let (a, b, c, d) = (corner(0.0, 0.0), corner(1.0, 0.0), corner(0.0, 1.0), corner(1.0, 1.0));
            list.ribbon_vertices.extend([a, b, c, b, d, c]);
            let end = list.ribbon_vertices.len() as u32;
            list.batches.push(FxBatch { kind: FxKind::Ribbon, blend: fx_blend(s.blend), group, range: start..end });
            continue;
        }
        let idx = list.sprites.len() as u32;
        list.sprites.push(GpuSprite {
            position: s.position.to_array(),
            rotation: s.rotation,
            size: s.size.to_array(),
            pivot: s.pivot.to_array(),
            color: s.color.to_array(),
        });
        let blend = fx_blend(s.blend);
        match list.batches.last_mut() {
            Some(b) if b.kind == FxKind::Sprites && b.group == group && b.blend == blend && b.range.end == idx => {
                b.range.end += 1
            }
            _ => list.batches.push(FxBatch { kind: FxKind::Sprites, blend, group, range: idx..idx + 1 }),
        }
    }
    for rb in ribbons.iter().filter(|rb| rb.shimmer.is_none()) {
        let Some(group) = pass.texture_group(r, rb.texture.as_u64(), None, &mut load) else { continue };
        let start = list.ribbon_vertices.len() as u32;
        list.ribbon_vertices.extend(rb.vertices.iter().map(|v| GpuRibbonVertex {
            position: v.position.to_array(),
            uv: v.uv.to_array(),
            color: v.color.to_array(),
        }));
        let end = list.ribbon_vertices.len() as u32;
        if end > start {
            list.batches.push(FxBatch { kind: FxKind::Ribbon, blend: fx_blend(rb.blend), group, range: start..end });
        }
    }
}
