//! Uploading a loaded `Stage` to `mgrr-render` and listing its instances.

use crate::Stage;
use anyhow::Result;
use glam::Mat4;
use mgrr_render::{GpuModel, Instance, Renderer, TextureLibrary};

pub struct GpuStage {
    pub models: Vec<GpuModel>,
    /// (model index, world transform) per placed instance.
    pub instances: Vec<(usize, Mat4)>,
    /// Distinct GPU textures created.
    pub textures: usize,
    /// Material texture slots 0 (albedo) that resolved / total.
    pub albedo_resolved: (usize, usize),
}

impl GpuStage {
    pub fn upload(r: &Renderer, stage: &Stage) -> Result<GpuStage> {
        let sets = stage.textures.iter().map(|b| b.texture_set()).collect::<Result<Vec<_>>>()?;
        let mut lib = TextureLibrary::new();
        let mut models = Vec::with_capacity(stage.models.len());
        let mut albedo = (0, 0);
        for m in &stage.models {
            // The model's own banks first, then every other bank of the stage:
            // objects borrow textures from sibling objects (bm00bb's palm
            // textures live in bm00ba.wta), rooms from other rooms.
            let banks: Vec<_> = m
                .texture_banks
                .iter()
                .copied()
                .chain((0..sets.len()).filter(|i| !m.texture_banks.contains(i)))
                .filter_map(|i| sets.get(i))
                .collect();
            let gm = GpuModel::upload_shared(r, &m.wmb, &banks, &mut lib);
            for mat in &m.wmb.materials {
                for t in mat.textures.iter().filter(|t| t.slot == 0) {
                    albedo.1 += 1;
                    let id = m.wmb.textures.get(t.texture as usize).map(|t| t.id);
                    if id.is_some_and(|id| banks.iter().any(|s| s.get(id).is_some())) {
                        albedo.0 += 1;
                    } else {
                        log::info!("{}: material {} albedo {:08x?} not found", m.name, mat.shader_name, id);
                    }
                }
            }
            models.push(gm);
        }
        let instances = stage.instances.iter().map(|i| (i.model, i.transform)).collect();
        Ok(GpuStage { models, instances, textures: lib.uploaded(), albedo_resolved: albedo })
    }

    /// Render instances (frustum-culled).
    pub fn render_instances(&self) -> Vec<Instance<'_>> {
        self.instances
            .iter()
            .map(|&(m, t)| Instance { model: &self.models[m], transform: t, cull: true })
            .collect()
    }

    pub fn triangle_count(&self) -> usize {
        self.instances.iter().map(|&(m, _)| self.models[m].stats.triangles).sum()
    }
}
