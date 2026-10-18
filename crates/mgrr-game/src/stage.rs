//! Stages in Bevy: `mgrr-stage` resolves the phase and loads the rooms
//! (SCR map pieces, LY2 objects, texture banks, GAD lighting + fog); every
//! model becomes Bevy meshes + `D3dMaterial`s and every placement an entity.
//! The sea and other `wtr` water surfaces come from the stage's effect packs
//! (`sta/ra00.dat` → `ra00.eff` model 0100), drawn at the identity transform
//! like the viewer (DEVIATION: the game places them through its effect
//! system). See `docs/stages.md`.

use crate::game::{AppState, GameClock, GameVfs};
use crate::render::d3d::{Category, D3dShaders, SceneConstants};
use crate::render::material::D3dMaterial;
use crate::render::model::{upload_model, D3dUpload, GameModel, ModelUpload};
use crate::render::texture::TextureCache;
use crate::render::{spawn_model_draws, SceneBackground};
use bevy::shader::Shader;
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

/// The room a stage model instance was placed by (`room_visibility`).
#[derive(Component)]
pub struct StageRoom(pub String);

/// The loaded stage.
#[derive(Resource)]
pub struct StageInfo {
    pub desc: StageDesc,
    pub start: PlayerStart,
    pub lighting: Lighting,
    /// Shader constants of the stage (GAD Work 0) for translated shaders.
    pub scene: SceneConstants,
    /// Water materials (their wave time is the stage time).
    pub water: Vec<Handle<D3dMaterial>>,
    /// The water models' entities by (effect pack, model id): shown only
    /// while an effect draws that model (`render::fx_models`).
    pub water_models: Vec<(usize, u16, Entity)>,
    pub models: usize,
    pub instances: usize,
    pub triangles: usize,
    pub albedo_resolved: (usize, usize),
    /// Placed objects (`bm`/`ba`/`bh` id, world transform): their collision.
    pub objects: Vec<(String, Mat4)>,
    /// The room of each placed object, in the order of `objects`.
    pub object_rooms: Vec<String>,
    /// The placed objects' entities and models, in the order of `objects`
    /// (Blade Mode cuts them, `blade::cuttable`).
    pub object_instances: Vec<ObjectInstance>,
    /// Uploaded object models by id, with their WMB.
    pub object_models: std::collections::HashMap<String, ObjectModel>,
}

/// A placed object (`bm` / `ba` / `bh`).
#[derive(Debug, Clone)]
pub struct ObjectInstance {
    pub id: String,
    pub transform: Mat4,
    pub entity: Entity,
}

/// An object model as uploaded, with its WMB (for cutting).
#[derive(Clone)]
pub struct ObjectModel {
    pub model: GameModel,
    pub wmb: std::sync::Arc<Wmb>,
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
    /// The game's shaders (absent with `--standin-shaders`).
    pub d3d: Option<ResMut<'w, D3dShaders>>,
    pub shaders: ResMut<'w, Assets<Shader>>,
    pub shared: Option<Res<'w, SharedTextures>>,
}

impl Uploads<'_> {
    /// Upload context; `scene` = the stage's shader constants (translated
    /// shaders are used when they and the game's shaders are available).
    pub fn upload<'a>(&'a mut self, lighting: &'a Lighting, scene: Option<&'a SceneConstants>, category: Category) -> ModelUpload<'a> {
        // Fog index by object kind (`0x009F8B80`: pl 12, em 13, ui 14, else 0).
        let fog = match category {
            Category::Player => 12,
            Category::Enemy => 13,
            Category::Ui => 14,
            _ => 0,
        };
        let d3d = match (self.d3d.as_deref_mut(), scene) {
            (Some(shaders), Some(scene)) => Some(D3dUpload { shaders, assets: &mut self.shaders, scene, category, fog }),
            _ => None,
        };
        ModelUpload {
            meshes: &mut self.meshes,
            materials: &mut self.materials,
            images: &mut self.images,
            textures: &mut self.textures,
            lighting,
            d3d,
        }
    }

    /// `core.dtt`'s `pre_texture.wtb` (shared textures: env cubes, spec LUTs).
    pub fn shared_bytes(&self) -> Option<std::sync::Arc<Vec<u8>>> {
        self.shared.as_ref().map(|s| s.0.clone())
    }
}

/// `core.dtt`'s `pre_texture.wtb`: the textures WMB materials reference
/// without carrying them (flag 0x63 refs: env cube maps, spec-power LUTs,
/// triple masks).
#[derive(Resource, Clone)]
pub struct SharedTextures(pub std::sync::Arc<Vec<u8>>);

impl SharedTextures {
    pub fn load(vfs: &mgrr_vfs::Vfs) -> Result<SharedTextures> {
        let dtt = vfs.read("core.dtt")?;
        let dat = Dat::parse(&dtt)?;
        let wtb = dat.get("pre_texture.wtb").ok_or_else(|| anyhow::anyhow!("core.dtt has no pre_texture.wtb"))?;
        Ok(SharedTextures(std::sync::Arc::new(wtb.to_vec())))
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
    // other bank of the stage (as mgrr_stage::gpu::GpuStage::upload), then
    // the shared core textures.
    let sets = stage.textures.iter().map(|b| b.texture_set()).collect::<Result<Vec<_>>>()?;
    let scene = SceneConstants::managed(stage.gad.clone());
    let shared = up.shared_bytes();
    let shared_set = shared.as_deref().and_then(|b| TextureSet::from_wtb(b).ok());
    let mut models: Vec<GameModel> = Vec::with_capacity(stage.models.len());
    let mut albedo = (0, 0);
    {
        let mut ctx = up.upload(&lighting, Some(&scene), Category::Stage);
        for m in stage.models.iter() {
            if let Some(d) = ctx.d3d.as_mut() {
                // `0x009FD700` category by object id, the `.scr` fog index
                // (`0x00935E60`).
                d.category = Category::from_index(mgrr_stage::light::object_category(m.object_id, false));
                d.fog = m.fog;
            }
            let banks: Vec<&TextureSet> = m
                .texture_banks
                .iter()
                .copied()
                .chain((0..sets.len()).filter(|i| !m.texture_banks.contains(i)))
                .filter_map(|i| sets.get(i))
                .chain(shared_set.iter())
                .collect();
            let gm = upload_model(&mut ctx, &m.name, &m.wmb, &banks, false);
            albedo.0 += gm.albedo_resolved.0;
            albedo.1 += gm.albedo_resolved.1;
            models.push(gm);
        }
    }
    let mut triangles = 0;
    let mut object_instances = Vec::new();
    let mut object_models = std::collections::HashMap::new();
    for inst in &stage.instances {
        let model = &models[inst.model];
        triangles += model.triangles();
        let e = commands
            .spawn((Transform::from_matrix(inst.transform), Visibility::Visible, StageEntity, StageRoom(inst.room.clone()), DespawnOnExit(AppState::InGame), Name::new(model.name.clone())))
            .id();
        spawn_model_draws(commands, e, model, None);
        let sm = &stage.models[inst.model];
        if sm.kind == mgrr_stage::ModelKind::Object {
            object_instances.push(ObjectInstance { id: sm.name.clone(), transform: inst.transform, entity: e });
            object_models
                .entry(sm.name.clone())
                .or_insert_with(|| ObjectModel { model: model.clone(), wmb: std::sync::Arc::new(sm.wmb.clone()) });
        }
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
    // The light manager (`render::lights`): every Work of the rooms' GADs,
    // the graphic areas, the common room as the default Work's room.
    let common_room = stage.desc.common_room.as_deref().map_or(-1, mgrr_stage::room_id);
    info!("light manager: {} works, {} graphic areas, common room {common_room:#x}", stage.works.len(), stage.areas.len());
    commands.insert_resource(crate::render::lights::StageLights::new(mgrr_stage::light::LightManager::new(
        stage.works.clone(),
        stage.areas.clone(),
        common_room,
    )));
    let placed: Vec<_> = stage.instances.iter().filter(|i| stage.models[i.model].kind == mgrr_stage::ModelKind::Object).collect();
    let objects = placed.iter().map(|i| (stage.models[i.model].name.clone(), i.transform)).collect();
    let object_rooms = placed.iter().map(|i| i.room.clone()).collect();
    Ok(StageInfo {
        desc: stage.desc.clone(),
        start,
        lighting,
        scene,
        water: Vec::new(),
        water_models: Vec::new(),
        models: models.len(),
        instances: stage.instances.len(),
        triangles,
        albedo_resolved: albedo,
        objects,
        object_rooms,
        object_instances,
        object_models,
    })
}

/// Water surfaces (`wtr` materials) of the loaded effect packs (all but
/// core), hidden until an effect draws them (R-00's sea is `ra00`'s model
/// 0100, drawn by `011.sst` of its effect areas: no area, no sea — pa50's
/// train ran beside a white sheet); returns their materials and entities.
pub fn spawn_water(commands: &mut Commands, up: &mut Uploads, effects: &EffectLibrary, lighting: &Lighting, scene: &SceneConstants) -> (Vec<Handle<D3dMaterial>>, Vec<(usize, u16, Entity)>) {
    let mut water = Vec::new();
    let mut entities = Vec::new();
    let shared = up.shared_bytes();
    let shared_set = shared.as_deref().and_then(|b| TextureSet::from_wtb(b).ok());
    for (pack_index, pack) in effects.packs.iter().enumerate().skip(1) {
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
            let mut sets: Vec<&TextureSet> = vec![&tex];
            sets.extend(shared_set.iter());
            let gm = upload_model(&mut up.upload(lighting, Some(scene), Category::Effect), &name, &wmb, &sets, false);
            info!("water model {name}: {} triangles", gm.triangles());
            water.extend(gm.materials.iter().cloned());
            let e = commands.spawn((Transform::IDENTITY, Visibility::Hidden, StageEntity, DespawnOnExit(AppState::InGame), Name::new(name))).id();
            spawn_model_draws(commands, e, &gm, None);
            entities.push((pack_index, m.id as u16, e));
        }
    }
    (water, entities)
}

pub struct StagePlugin;

impl Plugin for StagePlugin {
    fn build(&self, app: &mut App) {
        // Before the asset events so the material change reaches this frame.
        app.add_systems(PostUpdate, (water_time.before(bevy::asset::AssetEventSystems), background, room_visibility).run_if(in_state(AppState::InGame)))
            .add_systems(OnExit(AppState::InGame), unload_stage)
            .add_systems(OnEnter(AppState::Title), clear_background);
    }
}

/// Shows the common room and the running sub-phase's rooms (its `RoomNo`
/// in `paXX_sub.bxm`) and hides the other loaded rooms, models and
/// collision, whenever the sub-phase changes: the game streams rooms per
/// sub-phase, so a phase's later rooms (pa15's `ra1d`/`ra1e` houses) are
/// not there during an earlier fight.
fn room_visibility(
    stage: Option<Res<StageInfo>>,
    radio: Option<Res<crate::radio::Radio>>,
    mut collision: Option<ResMut<crate::collision::CollisionWorld>>,
    mut rooms: Query<(&StageRoom, &mut Visibility)>,
    mut last: Local<Option<String>>,
) {
    let Some(stage) = stage else { return };
    let sub = radio.as_ref().and_then(|r| r.triggers.as_ref()).map(|t| t.subphase().to_string()).or_else(|| stage.desc.subphase.clone()).unwrap_or_default();
    let reloaded = stage.is_added() || collision.as_ref().is_some_and(|c| c.is_added());
    if !reloaded && last.as_deref() == Some(sub.as_str()) {
        return;
    }
    let shown = stage.desc.rooms_of(&sub);
    let visible = |r: &str| stage.desc.common_room.as_deref() == Some(r) || shown.iter().any(|s| s == r);
    for (room, mut vis) in &mut rooms {
        *vis = if visible(&room.0) { Visibility::Visible } else { Visibility::Hidden };
    }
    if let Some(c) = collision.as_mut() {
        c.set_shown_rooms(&stage.object_rooms, visible);
    }
    info!("rooms shown for sub-phase {sub:?}: {shown:?}");
    *last = Some(sub);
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

fn unload_stage(mut commands: Commands, mut textures: ResMut<TextureCache>, mut filter: ResMut<crate::render::filter::FilterFrame>) {
    commands.remove_resource::<StageInfo>();
    commands.remove_resource::<crate::render::lights::StageLights>();
    commands.remove_resource::<crate::collision::CollisionWorld>();
    textures.clear();
    filter.params = None;
}
