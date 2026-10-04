//! Stages in Bevy: `mgrr-stage` resolves the phase and loads the rooms
//! (SCR map pieces, LY2 objects, texture banks, GAD lighting + fog); every
//! model becomes Bevy meshes + `D3dMaterial`s and every placement an entity.
//! The sea and other `wtr` water surfaces come from the stage's effect packs
//! (`sta/ra00.dat` → `ra00.eff` model 0100), drawn at the identity transform
//! like the viewer (DEVIATION: the game places them through its effect
//! system). See `docs/stages.md`.

use crate::game::{AppState, GameClock, GameVfs};
use crate::render::material::D3dMaterial;
use crate::render::model::{upload_model, GameModel, ModelUpload};
use crate::render::texture::TextureCache;
use crate::render::{spawn_model_draws, SceneBackground};
use anyhow::Result;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use mgrr_formats::dat::Dat;
use mgrr_formats::wmb::Wmb;
use mgrr_formats::wta::TextureSet;
use mgrr_fx::EffectLibrary;
use mgrr_render::{Lighting, ViewParams};
use mgrr_stage::{PlayerStart, Stage, StageDesc};

/// Marks everything that belongs to the loaded stage (despawned on exit).
#[derive(Component)]
pub struct StageEntity;

/// The loaded stage.
#[derive(Resource)]
pub struct StageInfo {
    pub desc: StageDesc,
    pub start: PlayerStart,
    pub lighting: Lighting,
    /// Water materials (their wave time is the stage time).
    pub water: Vec<Handle<D3dMaterial>>,
    pub models: usize,
    pub instances: usize,
    pub triangles: usize,
    pub albedo_resolved: (usize, usize),
}

impl StageInfo {
    /// Player-relative frame → world (+Z = the player's facing).
    pub fn to_world(&self, local: Vec3) -> Vec3 {
        self.start.position + Quat::from_rotation_y(self.start.yaw_degrees.to_radians()) * local
    }

    pub fn start_transform(&self) -> Mat4 {
        self.start.transform()
    }
}

/// Everything model uploads write into.
#[derive(SystemParam)]
pub struct Uploads<'w> {
    pub meshes: ResMut<'w, Assets<Mesh>>,
    pub materials: ResMut<'w, Assets<D3dMaterial>>,
    pub images: ResMut<'w, Assets<Image>>,
    pub textures: ResMut<'w, TextureCache>,
}

impl Uploads<'_> {
    pub fn upload<'a>(&'a mut self, lighting: &'a Lighting) -> ModelUpload<'a> {
        ModelUpload {
            meshes: &mut self.meshes,
            materials: &mut self.materials,
            images: &mut self.images,
            textures: &mut self.textures,
            lighting,
        }
    }
}

/// Stage lighting as the renderer uses it (viewer: `StageLighting::to_render`).
pub fn stage_lighting(stage: &Stage) -> Lighting {
    match &stage.lighting {
        Some(l) => {
            info!(
                "lighting (gad Work 0): key angles {:?} colour {:.2} ambient {:.2} fog {:.2} {:.0}..{:.0} m",
                l.key_angles, l.key_color, l.ambient, l.fog_color, l.fog_near, l.fog_far
            );
            l.to_render()
        }
        None => {
            info!("no .gad lighting found; using the viewer rig");
            Lighting::camera_rig(&ViewParams::new(Vec3::new(0.0, 5.0, 10.0), Vec3::ZERO, 1.0, 1.0, 0.1))
        }
    }
}

/// Loads stage `id` and spawns its map pieces and objects.
pub fn spawn_stage(commands: &mut Commands, up: &mut Uploads, vfs: &GameVfs, id: &str) -> Result<StageInfo> {
    let t0 = std::time::Instant::now();
    let desc = mgrr_stage::resolve(vfs, id)?;
    info!("stage {id}: folder {} common {:?} rooms {:?} sub-phase {:?} player {:?}", desc.stage_dir, desc.common_room, desc.rooms, desc.subphase, desc.player);
    let stage = Stage::load(vfs, desc)?;
    let s = &stage.stats;
    info!("loaded {} rooms: {} map pieces, {} object instances ({} models)", s.rooms, s.map_pieces, s.object_instances, stage.models.len());
    let lighting = stage_lighting(&stage);
    let start = stage.desc.player.unwrap_or_else(|| {
        let (lo, hi) = stage.bounds().unwrap_or((Vec3::ZERO, Vec3::ZERO));
        PlayerStart { position: (lo + hi) * 0.5, yaw_degrees: 0.0 }
    });

    // Models, textures looked up in their own banks first, then in every
    // other bank of the stage (as mgrr_stage::gpu::GpuStage::upload).
    let sets = stage.textures.iter().map(|b| b.texture_set()).collect::<Result<Vec<_>>>()?;
    let mut models: Vec<GameModel> = Vec::with_capacity(stage.models.len());
    let mut albedo = (0, 0);
    {
        let mut ctx = up.upload(&lighting);
        for m in &stage.models {
            let banks: Vec<&TextureSet> = m
                .texture_banks
                .iter()
                .copied()
                .chain((0..sets.len()).filter(|i| !m.texture_banks.contains(i)))
                .filter_map(|i| sets.get(i))
                .collect();
            let gm = upload_model(&mut ctx, &m.name, &m.wmb, &banks, false);
            albedo.0 += gm.albedo_resolved.0;
            albedo.1 += gm.albedo_resolved.1;
            models.push(gm);
        }
    }
    let mut triangles = 0;
    for inst in &stage.instances {
        let model = &models[inst.model];
        triangles += model.triangles();
        let e = commands
            .spawn((Transform::from_matrix(inst.transform), Visibility::Visible, StageEntity, DespawnOnExit(AppState::InGame), Name::new(model.name.clone())))
            .id();
        spawn_model_draws(commands, e, model, None, false);
    }

    info!(
        "stage uploaded: {} models, {} instances, {} triangles, {} textures; albedo slots resolved {}/{} ({:.1} s)",
        models.len(),
        stage.instances.len(),
        triangles,
        up.textures.uploaded(),
        albedo.0,
        albedo.1,
        t0.elapsed().as_secs_f32()
    );
    Ok(StageInfo {
        desc: stage.desc.clone(),
        start,
        lighting,
        water: Vec::new(),
        models: models.len(),
        instances: stage.instances.len(),
        triangles,
        albedo_resolved: albedo,
    })
}

/// Water surfaces (`wtr` materials) of the loaded effect packs (all but
/// core), at the identity transform; returns their materials.
pub fn spawn_water(commands: &mut Commands, up: &mut Uploads, effects: &EffectLibrary, lighting: &Lighting) -> Vec<Handle<D3dMaterial>> {
    let mut water = Vec::new();
    for pack in effects.packs.iter().skip(1) {
        for m in &pack.models {
            let Ok(dat) = Dat::parse(&m.dat) else { continue };
            let Some(wmb) = dat.find_ext("wmb").and_then(|e| dat.bytes(e)).and_then(|b| Wmb::parse(b).ok()) else { continue };
            if !wmb.materials.iter().any(|mat| mat.shader_name.to_ascii_lowercase().starts_with("wtr")) {
                continue;
            }
            let dtt = Dat::parse(&m.dtt).ok();
            let tex = dat
                .find_ext("wta")
                .and_then(|e| {
                    let wtp = dtt.as_ref().and_then(|d| d.find_ext("wtp")).and_then(|w| dtt.as_ref()?.bytes(w)).unwrap_or(&[]);
                    TextureSet::from_wta_wtp(dat.bytes(e)?, wtp).ok()
                })
                .unwrap_or_default();
            let name = format!("{}:{:04x}", pack.name, m.id);
            let gm = upload_model(&mut up.upload(lighting), &name, &wmb, &[&tex], false);
            info!("water model {name}: {} triangles", gm.triangles());
            water.extend(gm.materials.iter().cloned());
            let e = commands.spawn((Transform::IDENTITY, Visibility::Visible, StageEntity, DespawnOnExit(AppState::InGame), Name::new(name))).id();
            spawn_model_draws(commands, e, &gm, None, false);
        }
    }
    water
}

pub struct StagePlugin;

impl Plugin for StagePlugin {
    fn build(&self, app: &mut App) {
        // Before the asset events so the material change reaches this frame.
        app.add_systems(PostUpdate, (water_time.before(bevy::asset::AssetEventSystems), background).run_if(in_state(AppState::InGame)))
            .add_systems(OnExit(AppState::InGame), unload_stage)
            .add_systems(OnEnter(AppState::Title), clear_background);
    }
}

/// The water shader animates with the stage time of the frame (viewer:
/// `RenderOptions::time`).
fn water_time(stage: Option<Res<StageInfo>>, clock: Res<GameClock>, mut materials: ResMut<Assets<D3dMaterial>>) {
    let Some(stage) = stage else { return };
    let t = clock.shown_seconds();
    for h in &stage.water {
        if let Some(m) = materials.get(h) {
            if m.ps[crate::render::material::approx::OPTIONS].w == t {
                continue;
            }
        }
        if let Some(mut m) = materials.get_mut(h) {
            m.set_time(t);
        }
    }
}

fn background(stage: Option<Res<StageInfo>>, mut bg: ResMut<SceneBackground>) {
    let Some(stage) = stage else { return };
    let want = SceneBackground { enabled: true, top: stage.lighting.bg_top, bottom: stage.lighting.bg_bottom };
    if *bg != want {
        *bg = want;
    }
}

fn clear_background(mut bg: ResMut<SceneBackground>) {
    *bg = SceneBackground::default();
}

fn unload_stage(mut commands: Commands, mut textures: ResMut<TextureCache>) {
    commands.remove_resource::<StageInfo>();
    textures.clear();
}
