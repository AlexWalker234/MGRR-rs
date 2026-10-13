//! An object's mesh alpha on screen (the fade-outs of debris, soldiers that
//! give up, the Gekko's death).
//!
//! The exe keeps one alpha per mesh (`+0x1C` of each 0x70-byte mesh record
//! of the object; `0x00AC8FD0` sets all of them, `0x00AC8F80` reads the
//! first, `0x00B2EDC0` also sets the linked objects' meshes). The draw copies
//! it into the pixel shader constant `prefogcolor_enhance` (c77) `.w`
//! (`0x00FB0190`), the model shaders output it as the pixel alpha and a draw
//! below 1 goes through the blended pass. Here a fading object gets its own
//! blended copy of each draw's material and the alpha is written into that
//! copy's c77 (`D3dMaterial::ps`).

use super::material::D3dMaterial;
use bevy::prelude::*;

/// The pixel-shader register of `prefogcolor_enhance` in the model shaders
/// (c77, `docs/re/shaders.md`).
pub const PREFOG_ENHANCE: usize = 77;

/// The blended material copies of an object's draws while it fades.
#[derive(Debug, Clone, Default)]
pub struct MeshFade {
    handles: Vec<Handle<D3dMaterial>>,
}

impl MeshFade {
    /// Whether the copies exist (the object has started to fade).
    pub fn active(&self) -> bool {
        !self.handles.is_empty()
    }

    /// Draws `alpha` on every draw entity of `entities`: the first time
    /// below 1 each gets its own blended copy of its material, later calls
    /// only write the alpha. At 1 nothing is touched.
    pub fn apply(
        &mut self,
        entities: impl IntoIterator<Item = Entity>,
        alpha: f32,
        draws: &mut Query<&mut MeshMaterial3d<D3dMaterial>>,
        materials: &mut Assets<D3dMaterial>,
    ) {
        if alpha >= 1.0 && !self.active() {
            return;
        }
        if !self.active() {
            for e in entities {
                let Ok(mut d) = draws.get_mut(e) else { continue };
                let Some(mut m) = materials.get(&d.0).cloned() else { continue };
                m.state.alpha = AlphaMode::Blend;
                let h = materials.add(m);
                d.0 = h.clone();
                self.handles.push(h);
            }
        }
        for h in &self.handles {
            if let Some(mut m) = materials.get_mut(h) {
                m.ps[PREFOG_ENHANCE].w = alpha;
            }
        }
    }
}
