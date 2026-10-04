// Approximation of MGR:R's model pixel shaders (modelshader*.pso in
// GameData/shader.dat), ported from mgrr-render's model.wgsl `fs_main`.
// DEVIATION: forward albedo + tangent-space normal map + key/fill/hemisphere
// lighting + linear fog, not the game's shaders (subsystem 10 replaces this
// per material with WGSL translated from the D3D9 bytecode).
//
// Inputs: Bevy's mesh vertex stage (forward_io::VertexOutput) and the
// material's D3D9-style registers (render/material.rs, `approx` registers).

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;

// Pixel-shader float4 constants c0..c255.
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> ps_c: array<vec4<f32>, 256>;
// s0: Color_1_sampler (albedo, WMB slot 0).
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var s0_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var s0_samp: sampler;
// s3: normalmap_sampler (WMB slot 2; s3 in `ois`).
@group(constants::MATERIAL_BIND_GROUP) @binding(8) var s3_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(9) var s3_samp: sampler;

const KEY_DIR: u32 = 224u;
const KEY_COLOR: u32 = 225u;
const FILL_DIR: u32 = 226u;
const FILL_COLOR: u32 = 227u;
const AMBIENT_SKY: u32 = 228u;
const AMBIENT_GROUND: u32 = 229u;
const FOG_COLOR: u32 = 230u;
const FOG_PARAMS: u32 = 231u;
const SHADING: u32 = 235u;
const SHADING2: u32 = 236u;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // x has normal map, y alpha reference (0 = off), z specular, w albedo alpha = spec mask
    let p = ps_c[SHADING];
    // x wrap lighting, y shininess, z unlit, w no fog
    let p2 = ps_c[SHADING2];
    let albedo = textureSample(s0_tex, s0_samp, in.uv);

    // Cutouts: with MSAA the pipeline uses alpha-to-coverage, so only nearly
    // invisible texels are discarded; without it, an alpha test.
    var a2c = false;
    @if(ALPHA_TO_COVERAGE) {
        a2c = p.y > 0.0;
    }
    if (p.y > 0.0) {
        if (a2c) {
            if (albedo.a < 0.02) {
                discard;
            }
        } else if (albedo.a < p.y) {
            discard;
        }
    }

    var n = normalize(in.world_normal);
    if (!front) {
        n = -n;
    }
    if (p.x > 0.5) {
        var t = in.world_tangent.xyz - n * dot(in.world_tangent.xyz, n);
        let tl = length(t);
        if (tl > 1e-4) {
            t = t / tl;
            var sgn = 1.0;
            if (in.world_tangent.w < 0.0) {
                sgn = -1.0;
            }
            let b = cross(n, t) * sgn;
            let m = textureSample(s3_tex, s3_samp, in.uv).xyz * 2.0 - 1.0;
            n = normalize(t * m.x + b * m.y + n * max(m.z, 0.05));
        }
    }

    if (p2.z > 0.5) {
        return vec4<f32>(albedo.rgb, 1.0);
    }

    let world = in.world_position.xyz;
    let v = normalize(view.world_position - world);
    let wrap = p2.x;
    let key_dir = ps_c[KEY_DIR].xyz;
    let fill_dir = ps_c[FILL_DIR].xyz;
    let nk = dot(n, key_dir);
    let nf = dot(n, fill_dir);
    let dk = max((nk + wrap) / (1.0 + wrap), 0.0);
    let df = max((nf + wrap) / (1.0 + wrap), 0.0);
    let hemi = mix(ps_c[AMBIENT_GROUND].rgb, ps_c[AMBIENT_SKY].rgb, n.y * 0.5 + 0.5);
    let diffuse = hemi + ps_c[KEY_COLOR].rgb * dk + ps_c[FILL_COLOR].rgb * df;

    var spec_mask = 1.0;
    if (p.w > 0.5) {
        spec_mask = albedo.a;
    }
    let h = normalize(key_dir + v);
    let shin = p2.y;
    let spec = pow(max(dot(n, h), 0.0), shin) * (shin + 8.0) / 25.0 * step(0.0, nk);
    let specular = ps_c[KEY_COLOR].rgb * spec * p.z * spec_mask;
    // Rim to separate the silhouette from the background.
    let rim = pow(1.0 - max(dot(n, v), 0.0), 4.0) * 0.12;

    var color = albedo.rgb * diffuse + specular + vec3<f32>(rim);
    let fog = ps_c[FOG_PARAMS];
    if (ps_c[FOG_COLOR].w > 0.5 && p2.w < 0.5) {
        let d = distance(view.world_position, world);
        let f = clamp((d - fog.x) / (fog.y - fog.x), 0.0, 1.0) * fog.z;
        color = mix(color, ps_c[FOG_COLOR].rgb, f);
    }
    var alpha = 1.0;
    if (a2c) {
        // Sharpened coverage: crisp but anti-aliased edges around the reference.
        alpha = clamp((albedo.a - p.y) / max(fwidth(albedo.a), 1e-3) + 0.5, 0.0, 1.0);
    } else if (p.y <= 0.0 && p.w < 0.5) {
        // Blended materials keep their texture alpha.
        alpha = albedo.a;
    }
    return vec4<f32>(color, alpha);
}
