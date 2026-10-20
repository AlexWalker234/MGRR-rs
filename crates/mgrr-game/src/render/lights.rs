//! The engine's light manager on Bevy (`mgrr_stage::light`, `docs/re/lights.md`).
//!
//! Every game frame (`GameSet::Camera`, as `0x00A4B080` runs the light
//! manager in the graphics step) the manager picks the Work of the area the
//! player stands in and steps the Work blend; at render time its values, the
//! fog table and every lit object's ranked point lights go into one storage
//! buffer ([`LIGHTS_BUFFER`], binding 38 of every `D3dMaterial`). The
//! translated shaders read their light / fog registers from it when the
//! material's mode register says so (`render::d3d::reserved::LIGHT_MODE`),
//! indexing the object's slots by the draw's `MeshTag`.

use super::model::ModelLight;
use bevy::asset::{uuid_handle, RenderAssetUsages};
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use bevy::render::storage::ShaderBuffer;
use mgrr_stage::gad::GadWork;
use mgrr_stage::light::{self, LightFrame, LightManager, LightObject as SelObject, PoolLight, OBJECT_LIGHT_SLOTS, SLOTS};

/// The light manager's buffer shared by every `D3dMaterial`.
pub const LIGHTS_BUFFER: Handle<ShaderBuffer> = uuid_handle!("5f6c2a1e-6b1d-4f0e-9a51-0d6c1c5e8a40");

/// `vec4` offsets in the buffer (mirrored in [`wgsl_prelude`]).
pub mod layout {
    pub const AMB: u32 = 0;
    pub const DIR: u32 = 8;
    pub const DIR_COL: u32 = 16;
    /// spec rates (2 vec4), cube rates (2 vec4).
    pub const RATE: u32 = 24;
    /// 4 tables (ambient, light, spec, cube) × 8 slots × 2 vec4 (6 scales).
    pub const SCALE: u32 = 28;
    /// xyz `m_LightMapShadowPow`, w `hdr_range`.
    pub const MISC: u32 = 92;
    /// 16 × (colour × hdr_range, (1 / (far − near), far, near, 0)).
    pub const FOG: u32 = 93;
    pub const LIGHTS: u32 = 125;
    pub const MAX_LIGHTS: u32 = 128;
    pub const OBJECTS: u32 = LIGHTS + 2 * MAX_LIGHTS;
    pub const MAX_OBJECTS: u32 = 2048;
    /// Shadow passes (`render::shadow`): (1 / far, the casters' depth limit,
    /// `nkiBase`, 0), `g_CameraParam` (near, far − near, 1 / P00, 1 / P11),
    /// `g_TargetUvParam` (half a mask texel).
    pub const SHADOW: u32 = OBJECTS + OBJECT_SLOTS * MAX_OBJECTS;
    pub const LEN: u32 = SHADOW + 3;
    pub const OBJECT_SLOTS: u32 = super::OBJECT_LIGHT_SLOTS as u32;
}

/// WGSL of the buffer and the register functions the overrides call.
pub fn wgsl_prelude() -> String {
    use layout::*;
    format!(
        "
@group(constants::MATERIAL_BIND_GROUP) @binding(38) var<storage, read> mgrr_lb: array<vec4<f32>>;

fn mgrr_scale(t: u32, slot: u32, col: u32) -> f32 {{
    let v = mgrr_lb[{SCALE}u + t * 16u + slot * 2u + col / 4u];
    return v[col % 4u];
}}
fn mgrr_rate(base: u32, i: u32) -> f32 {{
    let v = mgrr_lb[base + i / 4u];
    return v[i % 4u];
}}
// light_Color (`0x00FAC7D0` / `0x00FAF2F0`).
fn mgrr_light_color(d: vec4<f32>, m: vec4<f32>) -> vec4<f32> {{
    let di = u32(d.y);
    let si = u32(d.z);
    let col = u32(m.x);
    return vec4<f32>(mgrr_lb[{DIR_COL}u + di].xyz * mgrr_scale(1u, di, col), mgrr_rate({RATE}u, si) * mgrr_scale(2u, si, col));
}}
// lightpos: view-space direction towards the light, w = 1.
fn mgrr_light_pos(d: vec4<f32>) -> vec4<f32> {{
    let w = mgrr_lb[{DIR}u + u32(d.y)].xyz;
    return vec4<f32>((view.view_from_world * vec4<f32>(w, 0.0)).xyz, 1.0);
}}
// ambient_rate_rate (`0x00FAF0B0`); the light-map variant takes
// m_LightMapShadowPow.
fn mgrr_ambient(d: vec4<f32>, m: vec4<f32>) -> vec4<f32> {{
    let ai = u32(d.x);
    let ci = u32(d.w);
    let col = u32(m.x);
    var rgb = mgrr_lb[{AMB}u + ai].xyz * mgrr_scale(0u, ai, col);
    if (m.y > 0.5) {{
        rgb = mgrr_lb[{MISC}u].xyz;
    }}
    return vec4<f32>(rgb, mgrr_rate({RATE}u + 2u, ci) * mgrr_scale(3u, ci, col));
}}
fn mgrr_ambient_rate(c40: vec4<f32>, m: vec4<f32>) -> vec4<f32> {{
    if (m.y > 0.5) {{
        return vec4<f32>(vec3<f32>(1.0) - mgrr_lb[{MISC}u].xyz, c40.w);
    }}
    return c40;
}}
// The fog table (`0x00EB50C0`, `0x00FAF990`).
fn mgrr_fog_color(m: vec4<f32>) -> vec4<f32> {{
    return mgrr_lb[{FOG}u + u32(m.z) * 2u];
}}
fn mgrr_fog_param(m: vec4<f32>) -> vec4<f32> {{
    let f = mgrr_lb[{FOG}u + u32(m.z) * 2u + 1u];
    return vec4<f32>(f.x, f.y, 0.0, 0.0);
}}
// One of the object's ranked point lights (`0x00A2DEE0`, `0x00FAC7D0`,
// `0x00FAF2F0`; `ev` lights `0x00FC9CE0`).
fn mgrr_point(slot: u32, want_pos: bool, ev: bool, m: vec4<f32>) -> vec4<f32> {{
    let s = mgrr_lb[{OBJECTS}u + min(mgrr_tag, {MAX_OBJECTS}u - 1u) * {OBJECT_SLOTS}u + slot];
    if (s.x < 0.0) {{
        if (want_pos) {{
            return vec4<f32>(0.0);
        }}
        return vec4<f32>(0.0, 0.0, 0.0, 3.402823e38);
    }}
    let li = u32(s.x);
    let p = mgrr_lb[{LIGHTS}u + li * 2u];
    let c = mgrr_lb[{LIGHTS}u + li * 2u + 1u];
    if (want_pos) {{
        return vec4<f32>((view.view_from_world * vec4<f32>(p.xyz, 1.0)).xyz, p.w);
    }}
    let col = u32(m.x);
    var k = s.y;
    if (col == 4u) {{
        k = s.z;
    }} else if (col == 5u) {{
        k = s.w;
    }}
    var w: f32;
    if (ev) {{
        w = 1.0 / p.w - c.w;
    }} else {{
        let span = p.w - c.w * 0.99900001;
        w = select(3.402823e38, 1.0 / span, span != 0.0);
    }}
    return vec4<f32>(c.xyz * k, w);
}}
"
    )
}

/// A lit object (the parent of a model's draws): what `0x00A2DEE0` reads.
#[derive(Component, Debug, Clone, Copy)]
pub struct LightObject {
    pub light: ModelLight,
    /// `+0x44C`: light group (−1 = any).
    pub group: i8,
}

/// The object's slot index in the buffer (its draws' `MeshTag`).
#[derive(Component, Debug, Clone, Copy)]
pub struct LightIndex(pub u32);

/// The stage's light manager.
#[derive(Resource)]
pub struct StageLights {
    pub manager: LightManager,
    /// Fog / filter Work blend (`0x00EB0240`, `0x00EB5C50`): from, to,
    /// frames done, frames total. DEVIATION (inferred shape): linear.
    pub fog_from: Option<usize>,
    pub fog_to: Option<usize>,
    pub fog_t: f32,
    pub fog_frames: f32,
    pub frame: LightFrame,
    next_index: u32,
}

impl StageLights {
    pub fn new(manager: LightManager) -> StageLights {
        StageLights { manager, fog_from: None, fog_to: None, fog_t: 0.0, fog_frames: 0.0, frame: LightFrame::default(), next_index: 1 }
    }

    /// The filter manager's `hdr_range` (`0x018D5DF0`) of this frame.
    pub fn hdr_range(&self) -> f32 {
        self.fog_works().map_or(1.0, |(a, b, t)| {
            let fa = a.filter.as_ref().map_or(1.0, |f| f.hdr_range);
            let fb = b.filter.as_ref().map_or(fa, |f| f.hdr_range);
            fa + (fb - fa) * t
        })
    }

    /// The blended fog / filter Work pair and weight of the target.
    pub fn fog_works(&self) -> Option<(&GadWork, &GadWork, f32)> {
        let to = &self.manager.works.get(self.fog_to?)?.work;
        let from = self.fog_from.and_then(|f| self.manager.works.get(f)).map_or(to, |w| &w.work);
        let k = if self.fog_frames > 0.0 { (self.fog_t / self.fog_frames).clamp(0.0, 1.0) } else { 1.0 };
        Some((from, to, k))
    }
}

pub struct LightsPlugin;

impl Plugin for LightsPlugin {
    fn build(&self, app: &mut App) {
        let mut buffers = app.world_mut().resource_mut::<Assets<ShaderBuffer>>();
        let mut buf = ShaderBuffer::new(empty_buffer(), RenderAssetUsages::default());
        buf.label = "mgrr lights".into();
        buffers.insert(LIGHTS_BUFFER.id(), buf).expect("lights buffer");
        app.init_resource::<super::dof::DofState>();
        app.add_systems(
            FixedUpdate,
            (step_lights, step_noise)
                .chain()
                .in_set(crate::game::GameSet::Camera)
                .run_if(resource_exists::<StageLights>)
                .run_if(crate::game::sim_open),
        )
        .add_systems(
            PostUpdate,
            (tag_objects, write_buffer, drive_filter, super::exposure::drive_exposure)
                .chain()
                .after(bevy::transform::TransformSystems::Propagate)
                .before(bevy::asset::AssetEventSystems)
                .run_if(resource_exists::<StageLights>),
        );
    }
}

fn empty_buffer() -> Vec<[f32; 4]> {
    let mut v = vec![[0.0f32; 4]; layout::LEN as usize];
    for o in 0..layout::MAX_OBJECTS {
        for s in 0..layout::OBJECT_SLOTS {
            v[(layout::OBJECTS + o * layout::OBJECT_SLOTS + s) as usize] = [-1.0, 0.0, 0.0, 0.0];
        }
    }
    v
}

/// One game frame of the light manager: area → Work, Work blend, room
/// light flicker, this frame's effect lights.
fn step_lights(
    mut lights: ResMut<StageLights>,
    player: Query<&GlobalTransform, With<crate::player::Player>>,
    time: Option<Res<crate::blade::TimeScale>>,
    effects: Option<Res<crate::fx::Effects>>,
    mut dof: ResMut<super::dof::DofState>,
) {
    let pos = player.iter().next().map(|t| t.translation());
    let rate = time.map_or(1.0, |t| t.world);
    let l = &mut *lights;
    let before = l.manager.target;
    l.manager.update(pos, rate);
    if l.manager.target != before {
        l.fog_from = before.or(l.manager.target);
        l.fog_to = l.manager.target;
        l.fog_t = 0.0;
        l.fog_frames = if before.is_none() { 0.0 } else { l.manager.blend_frames };
    } else if l.fog_t < l.fog_frames {
        l.fog_t += 1.0;
    }
    // Effect lights (`esp08` → `0x00EC9740` → `0x00A382A0`, flags 1 | 4,
    // one frame). DEVIATION: the effect side hands over position, colour and
    // radius only: apply flag 0x1F (the pool default), group 0, priority 0,
    // scales 1. The colour is scaled by hdr_range (`0x00F00AD0`).
    // The area Work's DOF block, every frame (`0x00A45590` → `0x00EB0240`,
    // the same blend frames as the lights). The step / keyframe choice
    // (`0x00EB0210`) runs only in the event graphic mode.
    if let Some(w) = l.manager.target.and_then(|t| l.manager.works.get(t)) {
        dof.area(w.work.dof.as_ref(), l.manager.blend_frames);
    }
    if let Some(fx) = effects {
        let hdr = l.hdr_range();
        for e in &fx.lights {
            l.manager.add_effect_light(PoolLight::effect(e.position, [e.radius, 0.0], e.color * hdr, 0, 0x1F, 0, [1.0; 6]));
        }
    }
}

/// The final pass's noise registers, once a game frame (`0x00A20B10`).
/// The light block `0x01B83D30` is a whole copy of one Work (`0x00A36590`
/// from `0x00A45590`: the target once the blend value reaches 1, *inferred*
/// direction). `t` (`DAT_01F6C938`, `filter::noise_time`) is the noise
/// clock, which adds the value of the channel-3 speed handle `0x01BE9454`
/// once a frame (`0x00A4B610`). *inferred*: channel 3 (the time group of
/// ordinary objects, e.g. `BehaviorAppBase`) runs at the world rate. The
/// port has no event mode 3 (movies), so `t` is always the clock.
fn step_noise(lights: Res<StageLights>, time: Option<Res<crate::blade::TimeScale>>, mut filter: ResMut<super::filter::FilterFrame>) {
    let Some((from, to, t)) = lights.fog_works() else { return };
    let w = if t >= 1.0 { to } else { from };
    let f = &mut *filter;
    f.noise_t = super::filter::accumulate_noise_time(f.noise_t, time.map_or(1.0, |t| t.world));
    let t = super::filter::noise_time(false, None, f.noise_t);
    // `DAT_018D1F70`: `render::glare` draws exactly while a stage filter is
    // set. Nothing here sets the freeze bit of `DAT_01BEA080` (flags 0).
    let glare = f.params.is_some();
    f.noise[0] = super::filter::final_pass_noise(glare, 0, t, w.noise_param, f.noise[0]);
    f.noise[1] = w.noise_col;
}

/// The filter manager follows the light areas (`0x00A45590` →
/// `0x00EB5C50`): the screen filter of the blended Work pair, and the
/// camera-pitch factor of `g_AddColor` (`0x00EB50C0`). In-engine events
/// drive the filter themselves (`crate::cutscene`).
fn drive_filter(
    lights: Res<StageLights>,
    camera: Query<&GlobalTransform, With<crate::camera::GameCamera>>,
    cutscenes: Option<Res<crate::cutscene::Cutscenes>>,
    mut filter: ResMut<super::filter::FilterFrame>,
) {
    let pitch = camera.iter().next().map_or(1.0, |t| {
        let d = t.forward().as_vec3();
        if d.y < 0.0 { 1.0 - d.y * d.y } else { 1.0 }
    });
    if filter.pitch != pitch {
        filter.pitch = pitch;
    }
    if cutscenes.is_some_and(|c| c.playing.is_some()) || filter.params.is_none() {
        return;
    }
    let Some((from, to, t)) = lights.fog_works() else { return };
    let (Some(a), Some(b)) = (from.filter.as_ref(), to.filter.as_ref()) else { return };
    // The Work itself is lerped (`0x00EAC200`: control points rounded to
    // bytes), then the curve and registers are built from it (`0x00EB50C0`).
    // The tone curve and the exposure term are rebuilt from the Work every
    // frame (`render::exposure::drive_exposure`).
    let work = mgrr_stage::gad::FilterParams::lerp(a, b, t);
    if filter.params.as_ref().and_then(|p| p.work.as_ref()) != Some(&work) {
        let keep = filter.params.as_ref().map(|p| (p.lut, p.saido_term));
        let mut want = super::filter::FilterGpu::from_gad(&work);
        if let Some((lut, term)) = keep {
            (want.lut, want.saido_term) = (lut, term);
        }
        filter.params = Some(want);
    }
}

type NewLightObjects<'w, 's> = Query<'w, 's, (Entity, Option<&'static Children>), (With<LightObject>, Without<LightIndex>)>;

/// Gives every new lit object its buffer index and tags its draws.
fn tag_objects(mut commands: Commands, mut lights: ResMut<StageLights>, new: NewLightObjects) {
    for (e, children) in &new {
        let i = lights.next_index;
        if i >= layout::MAX_OBJECTS {
            continue;
        }
        lights.next_index += 1;
        commands.entity(e).insert(LightIndex(i));
        if let Some(children) = children {
            for c in children.iter() {
                commands.entity(c).insert(MeshTag::new(i));
            }
        }
    }
}

/// The frame's derived values (`0x00A40E10`), the fog table and every
/// object's ranked lights into the buffer.
fn write_buffer(
    mut lights: ResMut<StageLights>,
    camera: Query<&GlobalTransform, With<crate::camera::GameCamera>>,
    objects: Query<(&LightObject, &LightIndex, &GlobalTransform)>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    shadow: Option<Res<super::shadow::ShadowView>>,
) {
    let eye = camera.iter().next().map_or(Vec3::ZERO, |t| t.translation());
    let frame = lights.manager.frame(eye);
    let mut v = empty_buffer();
    let put = |v: &mut Vec<[f32; 4]>, i: u32, x: Vec4| v[i as usize] = x.to_array();
    use layout::*;
    for i in 0..SLOTS as u32 {
        let k = i as usize;
        put(&mut v, AMB + i, frame.amb[k]);
        put(&mut v, DIR + i, frame.dir[k].extend(0.0));
        put(&mut v, DIR_COL + i, frame.dir_col[k]);
        let s = &frame.state;
        for (t, table) in [&s.amb_scale, &s.dir_scale, &s.spec_scale, &s.cube_scale].into_iter().enumerate() {
            let sc = table[k];
            put(&mut v, SCALE + t as u32 * 16 + i * 2, Vec4::new(sc[0], sc[1], sc[2], sc[3]));
            put(&mut v, SCALE + t as u32 * 16 + i * 2 + 1, Vec4::new(sc[4], sc[5], 0.0, 0.0));
        }
        v[(RATE + i / 4) as usize][k % 4] = s.spec_rate[k];
        v[(RATE + 2 + i / 4) as usize][k % 4] = s.cube_rate[k];
    }
    // Fog table and hdr_range (`0x00EB50C0`): entries 0..13 from the Work's
    // FogParams (colour × hdr_range), 14 / 15 without fog (near = far =
    // 1e6).
    let mut hdr = 1.0;
    if let Some((from, to, t)) = lights.fog_works() {
        let lerp = |a: f32, b: f32| a + (b - a) * t;
        let fa = from.filter.as_ref().map_or(1.0, |f| f.hdr_range);
        let fb = to.filter.as_ref().map_or(fa, |f| f.hdr_range);
        hdr = lerp(fa, fb);
        for k in 0..16u32 {
            let (col, near, far) = if k < 14 {
                let get = |w: &GadWork| w.fog.get(k as usize).map_or((Vec4::ZERO, 1.0e6, 1.0e6), |f| (f.color, f.near, f.far));
                let (ca, na, xa) = get(from);
                let (cb, nb, xb) = get(to);
                let (n, x) = super::fog_range(lerp(na, nb), lerp(xa, xb));
                (ca.lerp(cb, t), n, x)
            } else {
                (Vec4::ONE, 1.0e6, 1.0e6)
            };
            let span = far - near;
            let inv = if span != 0.0 { 1.0 / span } else { f32::MAX };
            put(&mut v, FOG + k * 2, (col.truncate() * hdr).extend(col.w));
            put(&mut v, FOG + k * 2 + 1, Vec4::new(inv, far, near, 0.0));
        }
    }
    put(&mut v, MISC, frame.state.light_map_shadow_pow.extend(hdr));
    for (i, l) in frame.active.iter().take(MAX_LIGHTS as usize).enumerate() {
        put(&mut v, LIGHTS + i as u32 * 2, l.pos.extend(l.distance[0]));
        put(&mut v, LIGHTS + i as u32 * 2 + 1, l.color.truncate().extend(l.distance[1]));
    }
    for (obj, idx, gt) in &objects {
        let (scale, _, _) = gt.to_scale_rotation_translation();
        let sel = SelObject {
            category: obj.light.category as u8,
            group: obj.group,
            center: gt.transform_point(obj.light.center),
            radius: obj.light.radius * scale.abs().max_element(),
        };
        let slots = light::select_lights(&frame, &sel);
        for (k, s) in slots.iter().enumerate() {
            let x = match s.light {
                Some(li) if li < MAX_LIGHTS as usize => Vec4::new(li as f32, s.scale[0], s.scale[1], s.scale[2]),
                _ => Vec4::new(-1.0, 0.0, 0.0, 0.0),
            };
            put(&mut v, OBJECTS + idx.0 * OBJECT_SLOTS + k as u32, x);
        }
    }
    if let Some(s) = shadow {
        for (k, x) in s.registers().into_iter().enumerate() {
            put(&mut v, SHADOW + k as u32, x);
        }
    }
    lights.frame = frame;
    if let Some(mut b) = buffers.get_mut(&LIGHTS_BUFFER) {
        *b = {
            let mut nb = ShaderBuffer::new(v, RenderAssetUsages::default());
            nb.label = "mgrr lights".into();
            nb
        };
    }
}
