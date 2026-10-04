// `wtr` water surfaces (R-00's sea: ra00.eff model 0100), ported from
// mgrr-render's model.wgsl `fs_water`. DEVIATION: the game uses
// effectwater*.pso with a fluid wave simulation; this sums five travelling
// sine waves for the normal, mixes a deep colour with the fog / sky colour by
// Fresnel and adds a sun glint from the key light.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> ps_c: array<vec4<f32>, 256>;

const KEY_DIR: u32 = 224u;
const KEY_COLOR: u32 = 225u;
const AMBIENT_SKY: u32 = 228u;
const FOG_COLOR: u32 = 230u;
const FOG_PARAMS: u32 = 231u;
const BG_BOTTOM: u32 = 233u;
const OPTIONS: u32 = 234u;
const SHADING: u32 = 235u;
const SHADING2: u32 = 236u;

fn wave_normal(p: vec2<f32>, t: f32) -> vec3<f32> {
    var d = vec2<f32>(0.0, 0.0);
    // direction, wavelength (m), amplitude (m), speed from deep-water dispersion
    let dirs = array<vec2<f32>, 5>(
        vec2<f32>(0.80, 0.60), vec2<f32>(-0.45, 0.89), vec2<f32>(0.99, -0.14),
        vec2<f32>(-0.70, -0.71), vec2<f32>(0.20, 0.98)
    );
    let lens = array<f32, 5>(23.0, 11.0, 6.3, 3.1, 1.7);
    let amps = array<f32, 5>(0.22, 0.12, 0.06, 0.025, 0.012);
    for (var k = 0; k < 5; k = k + 1) {
        let w = 6.2831853 / lens[k];
        let speed = sqrt(9.81 / w);
        let ph = dot(dirs[k], p) * w + t * speed * w;
        let s = amps[k] * w * cos(ph);
        d = d + dirs[k] * s;
    }
    return normalize(vec3<f32>(-d.x, 1.0, -d.y));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let world = in.world_position.xyz;
    let t = ps_c[OPTIONS].w;
    let n = wave_normal(world.xz, t);
    let v = normalize(view.world_position - world);
    let ndv = max(dot(n, v), 0.0);
    let fresnel = 0.02 + 0.98 * pow(1.0 - ndv, 5.0);
    let r = reflect(-v, n);
    let fog_c = ps_c[FOG_COLOR];
    let horizon = mix(fog_c.rgb, ps_c[BG_BOTTOM].rgb, step(fog_c.w, 0.5));
    let sky = mix(horizon, ps_c[AMBIENT_SKY].rgb * 1.6, clamp(r.y * 1.5, 0.0, 1.0));
    let key_color = ps_c[KEY_COLOR].rgb;
    let deep = vec3<f32>(0.010, 0.045, 0.060) * (ps_c[AMBIENT_SKY].rgb * 2.0 + key_color * 0.35);
    let glint = pow(max(dot(r, ps_c[KEY_DIR].xyz), 0.0), ps_c[SHADING2].y) * ps_c[SHADING].z;
    var color = mix(deep, sky, fresnel) + key_color * glint * 1.5;
    if (fog_c.w > 0.5) {
        let fog = ps_c[FOG_PARAMS];
        let d = distance(view.world_position, world);
        let f = clamp((d - fog.x) / (fog.y - fog.x), 0.0, 1.0) * fog.z;
        color = mix(color, fog_c.rgb, f);
    }
    return vec4<f32>(color, 1.0);
}
