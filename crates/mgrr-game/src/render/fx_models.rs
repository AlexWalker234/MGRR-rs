//! Effect models on the model renderer (`Effects::models`: effect types
//! 11 / 12 and the type-32 debris, `docs/fx.md` "Effect models").
//!
//! Each step every visible `mgrr_fx::ModelOut` is drawn as the effect's
//! `ef<id>.wmb` (uploaded once per pack / model like any model) at the
//! draw's world matrix (`0x00F0F590`), batches `first..=last` only
//! (`0x009F6260`):
//!
//! * `shader = Some(name)`: every batch takes the translated `Vfx*` setting
//!   of `shadersetting.bxm` in place of its material; the material block
//!   gets the draw colour (c40, `ambient_rate`) followed by the jack's 20
//!   constants (c41..c45); the colour / normal / mask maps (kinds 1 / 5 /
//!   10) are the effect's texture frames bound by sampler name, and the
//!   colour map's UV transform is `g_All_Offset`;
//! * `shader = None` (debris): the model's own materials.
//!
//! The fx pass's stand-in triangles are switched off while this runs
//! (`mgrr_fx::sim::MODEL_STAND_IN`).
//!
//! DEVIATIONS (inferred): the colour-then-constants register order (c40 /
//! c41..) follows the jack's `+0x20` block and the shaders' CTABs
//! (`CubeParam` c42 = constants 4..7, the cube map ones); blending is alpha
//! (the `+0x50C` draw layer and `+0x51C` flags are not mapped to render
//! states); the refraction map (`RefractMap_sampler`, a scene copy) is
//! white.

use super::d3d::{fill_constants, Category, MaterialLight};
use super::material::{CullMode, D3dMaterial, RenderState};
use super::model::{upload_model, GameModel};
use crate::fx::Effects;
use crate::stage::{StageInfo, Uploads};
use bevy::prelude::*;
use mgrr_d3d9::bytecode::TextureType;
use mgrr_formats::wmb::Wmb;
use mgrr_formats::wta::TextureSet;
use mgrr_fx::{PackId, TexKey};
use std::collections::HashMap;

/// Uploaded effect models and this step's draw entities.
#[derive(Resource, Default)]
pub struct FxModels {
    models: HashMap<(PackId, u16), Option<GameModel>>,
    spawned: Vec<Entity>,
    materials: Vec<Handle<D3dMaterial>>,
    /// The models' own reflection cube maps (their WTB's cube frame).
    cubes: HashMap<(PackId, u16), Option<Handle<Image>>>,
}

/// The cube map among the frames of model `id`'s own textures.
fn own_cube(fx: &Effects, images: &mut Assets<Image>, pack: PackId, id: u16, bc: bool) -> Option<Handle<Image>> {
    let (_, f) = fx.lib.texture(pack, (mgrr_fx::MODEL_TEXTURE | id as u32) as u16)?;
    (0..f.frames).find_map(|i| {
        let dds = mgrr_formats::dds::Dds::parse(f.frame(i)?).ok().filter(|d| d.cubemap)?;
        super::texture::dds_cube_image(&dds, false, bc, super::texture::model_sampler()).map(|img| images.add(img))
    })
}

pub struct FxModelsPlugin;

impl Plugin for FxModelsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FxModels>().add_systems(PostUpdate, draw_effect_models.before(bevy::transform::TransformSystems::Propagate));
    }
}

/// Uploads `ef<id>.wmb` of `pack` with its own textures.
fn upload(fx: &Effects, up: &mut Uploads, stage: &StageInfo, pack: PackId, id: u16) -> Option<GameModel> {
    let file = fx.lib.packs.get(pack)?.models.iter().find(|m| m.id == id as u32)?;
    let dat = mgrr_formats::dat::Dat::parse(&file.dat).ok()?;
    let wmb = Wmb::parse(dat.bytes(dat.find_ext("wmb")?)?).ok()?;
    let tex = file.textures();
    let set = tex.as_ref().and_then(|t| TextureSet::from_wta_wtp(&t.wta, &t.wtp).ok());
    let shared = up.shared_bytes();
    let shared_set = shared.as_deref().and_then(|b| TextureSet::from_wtb(b).ok());
    let mut sets: Vec<&TextureSet> = set.iter().collect();
    sets.extend(shared_set.iter());
    let scene = stage.scene.clone();
    Some(upload_model(&mut up.upload(&stage.lighting, Some(&scene), Category::Effect), &format!("ef{id:04}"), &wmb, &sets, false))
}

/// Which jack texture kind a `Vfx*` sampler reads (by name).
fn kind_of(sampler: &str) -> Option<u8> {
    let s = sampler.to_ascii_lowercase();
    if s.starts_with("color_1") {
        Some(1)
    } else if s.starts_with("normalmap") {
        Some(5)
    } else if s.contains("mask") {
        Some(10)
    } else {
        None
    }
}

fn draw_effect_models(
    mut commands: Commands,
    mut state: ResMut<FxModels>,
    fx: Option<ResMut<Effects>>,
    stage: Option<Res<StageInfo>>,
    mut up: Uploads,
) {
    for e in state.spawned.drain(..) {
        commands.entity(e).despawn();
    }
    for m in state.materials.drain(..) {
        up.materials.remove(&m);
    }
    let (Some(mut fx), Some(stage)) = (fx, stage) else { return };
    // Water models (`stage::spawn_water`) draw with the stage's water
    // pipeline, at the effect's matrix, while an effect draws them.
    let mut water_shown: Vec<Option<Mat4>> = vec![None; stage.water_models.len()];
    for o in fx.models.iter().filter(|o| o.draw.visible) {
        if let Some(i) = stage.water_models.iter().position(|&(p, id, _)| p == o.pack && id == o.draw.model) {
            water_shown[i] = Some(o.draw.world);
        }
    }
    for (&(_, _, e), shown) in stage.water_models.iter().zip(&water_shown) {
        match shown {
            Some(m) => commands.entity(e).insert((Transform::from_matrix(*m), Visibility::Visible)),
            None => commands.entity(e).insert(Visibility::Hidden),
        };
    }
    // `MGRR_FX_MODEL_STANDIN=1`: the fx pass's stand-in instead (comparison).
    if up.d3d.is_none() || std::env::var_os("MGRR_FX_MODEL_STANDIN").is_some() {
        return;
    }
    mgrr_fx::sim::MODEL_STAND_IN.store(false, std::sync::atomic::Ordering::Relaxed);
    let outs = std::mem::take(&mut fx.models);

    let bc = up.textures.bc;
    for o in &outs {
        let d = &o.draw;
        if !d.visible || stage.water_models.iter().any(|&(p, id, _)| p == o.pack && id == d.model) {
            continue;
        }
        let key = (o.pack, d.model);
        if let std::collections::hash_map::Entry::Vacant(slot) = state.models.entry(key) {
            let m = upload(&fx, &mut up, &stage, o.pack, d.model);
            match &m {
                Some(g) => info!("effect model ef{:04} (pack {}): {} draws, shader {:?}", d.model, o.pack, g.draws.len(), d.shader),
                None => warn!("effect model ef{:04} (pack {}) could not be uploaded", d.model, o.pack),
            }
            slot.insert(m);
        }
        let Some(model) = state.models.get(&key).and_then(|m| m.clone()) else { continue };
        // The Vfx material of this draw.
        let vfx = match &d.shader {
            Some(name) => {
                let Some(mut shaders) = up.d3d.take() else { continue };
                let t = shaders.for_material(&mut up.shaders, name);
                let sign = shaders.sign(name);
                up.d3d = Some(shaders);
                let Some(t) = t else { continue };
                let mut mat = D3dMaterial {
                    vertex: Some(t.shader.clone()),
                    fragment: t.shader.clone(),
                    vertex_inputs: t.vertex_inputs | 1,
                    state: RenderState { cull: CullMode::None, alpha: AlphaMode::Blend },
                    ..default()
                };
                let mut params = d.color.to_array().to_vec();
                params.extend_from_slice(&d.consts);
                fill_constants(&mut mat, &t, &params, &stage.scene, MaterialLight { category: Category::Effect, fog: 0, sign });
                for c in t.vs_ctab.constants.iter() {
                    if c.name == "g_All_Offset" {
                        if let Some(cm) = d.textures.iter().find(|x| x.kind == 1) {
                            mat.vs[c.register as usize] = Vec4::from_array(cm.uv);
                        }
                    }
                }
                for s in &t.samplers {
                    if s.texture_type == TextureType::Cube {
                        let cube = state.cubes.entry(key).or_insert_with(|| own_cube(&fx, &mut up.images, o.pack, d.model, bc)).clone();
                        *mat.cube_mut(s.cube_slot.unwrap_or(0)) = Some(cube.unwrap_or_else(|| up.textures.grey_cube.clone()));
                        continue;
                    }
                    let tex = kind_of(&s.name).and_then(|k| d.textures.iter().find(|x| x.kind == k)).and_then(|x| {
                        let (p, f) = fx.lib.texture(o.effect_pack, x.file)?;
                        let frame = (x.frame as usize % f.frames.max(1)) as u16;
                        Some(TexKey { pack: p as u16, file: x.file, frame })
                    });
                    let h = tex.and_then(|k| fx.image(k, &mut up.images, bc));
                    let fallback = if s.name.to_ascii_lowercase().starts_with("normalmap") { up.textures.flat_normal.clone() } else { up.textures.white_linear.clone() };
                    *mat.sampler_mut(s.register as usize) = Some(h.unwrap_or(fallback));
                }
                let h = up.materials.add(mat);
                state.materials.push(h.clone());
                Some(h)
            }
            None => None,
        };
        let parent = commands.spawn((Transform::from_matrix(d.world), Visibility::Visible)).id();
        state.spawned.push(parent);
        for draw in model.draws.iter().filter(|x| x.batch >= d.first as usize && x.batch <= d.last as usize) {
            let mat = vfx.clone().unwrap_or_else(|| model.materials[draw.material].clone());
            commands.spawn((Mesh3d(draw.mesh.clone()), MeshMaterial3d(mat), Transform::IDENTITY, Visibility::Inherited, ChildOf(parent), bevy::camera::visibility::NoFrustumCulling));
        }
    }
    fx.models = outs;
}
