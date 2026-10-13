//! The radio face (`CodecModelObj`, `docs/radio.md`): the speaker's head
//! model rendered into the `hud0016` window's `ext 500` node.
//!
//! * Models: the codec model table `0x0188DC30` (character → object id):
//!   1 Boris `ui0201`, 2 Kevin `ui0202`, 3 Courtney `ui0203`, 4 Doktor
//!   `ui0204`, 5 Wolf `ui0205`, 12 Sunny `ui0206`; the others use `ui0201`.
//! * Motions: `<model>_<motion>.mot` with the codec manager's face motion
//!   (`0x0101` talking, `0x0100` idle, rows 2–4 for the other expressions,
//!   `0x00984810`), looped.
//! * Camera and light: `core.dat` `RadioModelParam.bxm` per character
//!   (`CameraPos` 1 m in front of the face at 1.68 m, `TargetPos`,
//!   `DirLightVec` / `DirLightColor`, `AmbLightColor`), read by `0x00CDAC10`.
//!
//! DEVIATION: the exe draws the head with `uicustomobjmodelradioshader`
//! into the UI; we render it with its own translated material shaders in a
//! second camera (render layer 1) into a 256² texture the window shows. The
//! vertical field of view (24°) is *inferred* (not traced); the point light
//! and the random blink / glance motions (`0x00D2B2D0` timers) are not done.

use super::Radio;
use crate::anim::Animator;
use crate::game::{AppState, GameSet, GameVfs};
use crate::player::motion::{MotionLib, MotionPlayer, Track};
use crate::render::d3d::Category;
use crate::render::model::{inverse_bindposes, upload_model};
use crate::stage::{StageInfo, Uploads};
use crate::ui::UiState;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::RenderTarget;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use bevy::render::render_resource::{TextureFormat, TextureUsages};
use mgrr_anim::Skeleton;
use mgrr_formats::bxm::Bxm;
use mgrr_formats::dat::Dat;
use mgrr_render::ui::UiTexture;
use mgrr_stage::gad::{Ambient, DirLight, FogParam, GadWork};
use mgrr_vfs::object::ObjectFiles;
use std::collections::HashMap;

/// The face's render layer (the stage is on layer 0).
pub const LAYER: usize = 1;
/// Face texture size (the node is 160² in 1280x720; 256 covers 1080p).
pub const SIZE: u32 = 256;
/// Vertical field of view of the face camera (*inferred*).
pub const FOV_Y_DEGREES: f32 = 24.0;

/// Codec model object and `RadioModelParam` name of a radio character
/// (`0x0188DC30`).
pub fn model_of(character: u32) -> (&'static str, &'static str) {
    match character {
        0 => ("ui0201", "Raiden"),
        1 => ("ui0201", "Borris"),
        2 => ("ui0202", "Kevin"),
        3 => ("ui0203", "Courtney"),
        4 => ("ui0204", "Doktor"),
        5 => ("ui0205", "Wolf"),
        12 => ("ui0206", "Sunny"),
        _ => ("ui0201", "Borris"),
    }
}

/// One `RadioModelParam` entry.
#[derive(Debug, Clone, Copy)]
pub struct RadioParam {
    pub camera: Vec3,
    pub target: Vec3,
    pub light_dir: Vec3,
    pub light_color: Vec3,
    pub ambient: Vec3,
}

impl Default for RadioParam {
    fn default() -> Self {
        RadioParam { camera: Vec3::new(0.0, 1.68, 1.0), target: Vec3::new(0.0, 1.68, 0.0), light_dir: Vec3::new(0.33, 0.26, 0.91), light_color: Vec3::new(3.0, 3.7, 4.0), ambient: Vec3::ZERO }
    }
}

/// `RadioModelParam.bxm` of `core.dat` by name.
pub fn radio_params(vfs: &mgrr_vfs::Vfs) -> HashMap<String, RadioParam> {
    let mut out = HashMap::new();
    let Ok(bytes) = vfs.read("core.dat") else { return out };
    let Some(b) = Dat::parse(&bytes).ok().and_then(|d| d.get("RadioModelParam.bxm").map(<[u8]>::to_vec)) else { return out };
    let Ok(bxm) = Bxm::parse(&b) else { return out };
    let Some(list) = bxm.root.find("ParamList") else { return out };
    for p in list.children_named("ParamInfo") {
        let v = |k: &str| -> Option<Vec3> {
            let f: Vec<f32> = p.attr(k)?.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            (f.len() >= 3).then(|| Vec3::new(f[0], f[1], f[2]))
        };
        let d = RadioParam::default();
        if let Some(name) = p.attr("Name") {
            out.insert(
                name.to_string(),
                RadioParam {
                    camera: v("CameraPos").unwrap_or(d.camera),
                    target: v("TargetPos").unwrap_or(d.target),
                    light_dir: v("DirLightVec").unwrap_or(d.light_dir),
                    light_color: v("DirLightColor").unwrap_or(d.light_color),
                    ambient: v("AmbLightColor").unwrap_or(d.ambient),
                },
            );
        }
    }
    out
}

/// The face's lighting as a GAD work for the material constants.
fn face_gad(p: &RadioParam) -> GadWork {
    let d = p.light_dir.normalize_or(Vec3::Z);
    let el = d.y.clamp(-1.0, 1.0).acos().to_degrees();
    let az = d.x.atan2(d.z).to_degrees();
    GadWork {
        no: 0,
        dir: vec![DirLight {
            angles: [el, az],
            color: p.light_color.extend(1.0),
            apply_flag: 0xFF,
            apply_scale: [1.0; 6],
            spec_rate: 1.0,
            spec_apply_scale: [1.0; 6],
            cube_rate: 1.0,
            cube_apply_scale: [1.0; 6],
        }],
        ambient: vec![Ambient { color: p.ambient.extend(1.0), apply_flag: 0xFF, apply_scale: [1.0; 6] }],
        hemisphere_sky: Vec::new(),
        hemisphere_ground: Vec::new(),
        back_light_rate: 0.0,
        light_map_shadow_pow: Vec3::ONE,
        shadow_move: 0,
        room_lights: Vec::new(),
        shadow_dir: 0,
        noise_param: Vec4::ZERO,
        noise_col: Vec4::ZERO,
        shadow: None,
        dof: None,
        fog: vec![FogParam { color: Vec4::ZERO, near: 1.0e6, far: 1.0e6 + 1.0, scr_color: Vec4::ZERO, flag: 0 }],
        filter: None,
    }
}

/// A loaded face model.
struct FaceModel {
    character: u32,
    name: String,
    root: Entity,
    lib: MotionLib,
    player: MotionPlayer,
    motion: u32,
    param: RadioParam,
}

#[derive(Resource)]
pub struct Faces {
    pub image: Handle<Image>,
    pub texture: UiTexture,
    camera: Entity,
    models: Vec<FaceModel>,
    shown: Option<usize>,
}

pub struct FacePlugin;

impl Plugin for FacePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), spawn_faces)
            .add_systems(FixedUpdate, animate_faces.in_set(GameSet::Motion).run_if(in_state(AppState::InGame)).run_if(resource_exists::<Faces>))
            .add_systems(OnExit(AppState::InGame), |mut commands: Commands| commands.remove_resource::<Faces>());
    }
}

/// Loads the faces the phase's radio windows use (characters of the
/// sequences' window steps) and the face camera.
#[allow(clippy::too_many_arguments)]
fn spawn_faces(
    mut commands: Commands,
    radio: Option<Res<Radio>>,
    stage: Option<Res<StageInfo>>,
    vfs: Res<GameVfs>,
    mut up: Uploads,
    mut inv: ResMut<Assets<SkinnedMeshInverseBindposes>>,
    ui: Option<ResMut<UiState>>,
) {
    let (Some(radio), Some(stage), Some(mut ui)) = (radio, stage, ui) else { return };
    if ui.radio.is_none() {
        return;
    }
    let mut chars: Vec<u32> = radio
        .codec
        .rad
        .iter()
        .flat_map(|r| r.records.iter())
        .flat_map(|r| r.entries.iter())
        .filter_map(|e| match e.command {
            mgrr_formats::rad::Command::Window { open: true, character, .. } => Some(character),
            _ => None,
        })
        .collect();
    chars.sort_unstable();
    chars.dedup();
    if chars.is_empty() {
        return;
    }
    let params = radio_params(&vfs);
    let mut img = Image::new_target_texture(SIZE, SIZE, TextureFormat::Rgba8Unorm, None);
    img.texture_descriptor.usage |= TextureUsages::TEXTURE_BINDING;
    let image = up.images.add(img);
    let texture = {
        let ui = &mut *ui;
        ui.images.images.push(image.clone());
        UiTexture(ui.images.images.len() as u32 - 1)
    };
    let shared = up.shared_bytes();
    let shared_set = shared.as_deref().and_then(|b| mgrr_formats::wta::TextureSet::from_wtb(b).ok());
    let mut models = Vec::new();
    for c in chars {
        let (obj, pname) = model_of(c);
        let path = format!("ui/{obj}.dat");
        let files = match ObjectFiles::load(&vfs, &path) {
            Ok(f) => f,
            Err(e) => {
                warn!("radio face {path}: {e:#}");
                continue;
            }
        };
        let Ok((wmb, tex)) = files.model() else { continue };
        let param = params.get(pname).copied().unwrap_or_default();
        let scene = crate::render::d3d::SceneConstants::new(Some(face_gad(&param)));
        let mut sets = vec![&tex];
        sets.extend(shared_set.iter());
        let model = upload_model(&mut up.upload(&stage.lighting, Some(&scene), Category::Player), obj, &wmb, &sets, true);
        let lib = match MotionLib::load(files.dat.to_vec(), obj, Skeleton::from_wmb(&wmb)) {
            Ok(l) => l,
            Err(e) => {
                warn!("radio face motions {path}: {e:#}");
                continue;
            }
        };
        let root = commands
            .spawn((Transform::IDENTITY, Visibility::Hidden, RenderLayers::layer(LAYER), DespawnOnExit(AppState::InGame), Name::new(format!("radio face {obj}"))))
            .id();
        let joints: Vec<Entity> = (0..=wmb.bones.len()).map(|_| commands.spawn((GlobalTransform::default(), DespawnOnExit(AppState::InGame))).id()).collect();
        let mut animator = Animator::controlled(Skeleton::from_wmb(&wmb));
        animator.joints = joints.clone();
        let skin = SkinnedMesh { inverse_bindposes: inv.add(SkinnedMeshInverseBindposes::from(inverse_bindposes(&wmb))), joints };
        crate::render::spawn_model_draws_on(&mut commands, root, &model, Some(&skin), RenderLayers::layer(LAYER));
        commands.entity(root).insert(animator);
        info!("radio face {c} ({pname}): {path}, {} draws", model.draws.len());
        models.push(FaceModel { character: c, name: obj.to_string(), root, lib, player: MotionPlayer::default(), motion: 0, param });
    }
    let first = models.first().map(|m| m.param).unwrap_or_default();
    let camera = commands
        .spawn((
            Camera3d::default(),
            Camera { order: -1, is_active: false, clear_color: ClearColorConfig::Custom(Color::NONE), ..default() },
            RenderTarget::Image(image.clone().into()),
            Projection::Perspective(PerspectiveProjection { fov: FOV_Y_DEGREES.to_radians(), aspect_ratio: 1.0, near: 0.05, far: 100.0, ..default() }),
            Msaa::Sample4,
            Tonemapping::None,
            DebandDither::Disabled,
            RenderLayers::layer(LAYER),
            Transform::from_translation(first.camera).looking_at(first.target, Vec3::Y),
            DespawnOnExit(AppState::InGame),
            Name::new("radio face camera"),
        ))
        .id();
    if let Some(w) = ui.radio.as_mut() {
        w.set_face(Some(texture));
    }
    commands.insert_resource(Faces { image, texture, camera, models, shown: None });
}

/// The speaking character's head: shown with the window, its motion (talk /
/// idle) looped at 60 Hz; the camera renders only while it shows.
fn animate_faces(
    mut faces: ResMut<Faces>,
    radio: Res<Radio>,
    ui: Res<UiState>,
    mut roots: Query<(&mut Visibility, &mut Animator)>,
    mut cams: Query<(&mut Camera, &mut Transform)>,
) {
    let faces = &mut *faces;
    let visible = ui.radio.as_ref().is_some_and(|w| w.face_visible());
    let want = radio.face_character.filter(|_| visible).and_then(|c| faces.models.iter().position(|m| m.character == c));
    if want != faces.shown {
        for (i, m) in faces.models.iter().enumerate() {
            if let Ok((mut v, _)) = roots.get_mut(m.root) {
                *v = if Some(i) == want { Visibility::Inherited } else { Visibility::Hidden };
            }
        }
        if let Ok((mut cam, mut t)) = cams.get_mut(faces.camera) {
            cam.is_active = want.is_some();
            if let Some(m) = want.map(|i| &faces.models[i]) {
                *t = Transform::from_translation(m.param.camera).looking_at(m.param.target, Vec3::Y);
            }
        }
        faces.shown = want;
    }
    let Some(i) = want else { return };
    let m = &mut faces.models[i];
    if m.motion != radio.face_motion || m.player.cur.is_none() {
        m.motion = radio.face_motion;
        let name = format!("{}_{:04x}", m.name, m.motion);
        let fallback = format!("{}_0100", m.name);
        let motion = m.lib.motion(&name).or_else(|| m.lib.motion(&fallback));
        if let Some(motion) = motion {
            let seq = m.lib.seq(&name);
            m.player.play(Track { name, motion, seq, frame: 0.0, looping: true, loops: 0, root_scale: Vec3::ONE, mirror: false }, 6.0);
        }
    }
    let mut sounds = Vec::new();
    m.player.step(1.0, &mut sounds);
    if let Ok((_, mut a)) = roots.get_mut(m.root) {
        let a = &mut *a;
        m.player.pose(&a.skeleton, &mut a.pose);
        a.set_pose();
    }
}
