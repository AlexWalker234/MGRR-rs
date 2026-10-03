//! Simulation output → `mgrr_render::fx` draw lists.

use crate::sim::{Blend, Sprite, TexKey};
use crate::trail::Ribbon;
use crate::EffectLibrary;
use mgrr_render::fx::{FxBatch, FxBlend, FxDrawList, FxKind, FxPass, GpuRibbonVertex, GpuSprite};
use mgrr_render::{Renderer, ViewParams};

fn decode_key(k: u64) -> TexKey {
    TexKey { pack: (k >> 32) as u16, file: (k >> 16) as u16, frame: k as u16 }
}

fn fx_blend(b: Blend) -> FxBlend {
    match b {
        Blend::Additive => FxBlend::Additive,
        Blend::Alpha => FxBlend::Alpha,
    }
}

/// Builds `list` from this frame's sprites and ribbons: alpha-blended
/// sprites sorted back to front, then additive sprites grouped by texture,
/// then ribbons. Textures are uploaded through `pass` on first use.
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
    let mut order: Vec<usize> = (0..sprites.len()).collect();
    // Alpha first (far to near), then additive grouped by texture.
    order.sort_by(|&a, &b| {
        let (sa, sb) = (&sprites[a], &sprites[b]);
        match (sa.blend, sb.blend) {
            (Blend::Alpha, Blend::Alpha) => depth(sb).total_cmp(&depth(sa)),
            (Blend::Alpha, Blend::Additive) => std::cmp::Ordering::Less,
            (Blend::Additive, Blend::Alpha) => std::cmp::Ordering::Greater,
            (Blend::Additive, Blend::Additive) => sa.texture.as_u64().cmp(&sb.texture.as_u64()),
        }
    });
    for i in order {
        let s = &sprites[i];
        let Some(group) = pass.texture_group(r, s.texture.as_u64(), s.mask.map(TexKey::as_u64), &mut load) else {
            continue;
        };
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
    for rb in ribbons {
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
