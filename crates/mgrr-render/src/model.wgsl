// First approximation of MGR:R's model shading (modelshader*.pso in
// GameData/shader.dat). DEVIATION: the original is a D3D9 deferred-ish
// pipeline (gbuffer*.pso + modelshader*.pso passes); this is a forward
// albedo + tangent-space normal map + key/fill/ambient shader.

struct Frame {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    // xyz = direction *towards* the light, w unused
    key_dir: vec4<f32>,
    key_color: vec4<f32>,
    fill_dir: vec4<f32>,
    fill_color: vec4<f32>,
    // rgb = sky ambient, a unused
    ambient_sky: vec4<f32>,
    ambient_ground: vec4<f32>,
    // x = debug mode (0 lit, 1 albedo, 2 normals), y = flip normal-map green,
    // z = alpha-to-coverage active, w = scene time (seconds, water)
    options: vec4<f32>,
    // rgb = fog colour (linear), w = fog enabled
    fog_color: vec4<f32>,
    // x = fog start, y = fog end (metres from the eye), z = max fog amount
    fog_params: vec4<f32>,
    bg_top: vec4<f32>,
    bg_bottom: vec4<f32>,
};

// Per-instance transforms (stage pieces, placed characters).
struct Object {
    world: mat4x4<f32>,
    normal: mat4x4<f32>,
};

struct Material {
    // x = has normal map, y = alpha test reference (0 = off),
    // z = specular strength, w = albedo alpha is a specular mask
    params: vec4<f32>,
    // x = skin-style wrap lighting, y = shininess, z = unlit, w = no fog
    params2: vec4<f32>,
};

@group(0) @binding(0) var<uniform> frame: Frame;
@group(1) @binding(0) var<uniform> material: Material;
@group(1) @binding(1) var albedo_tex: texture_2d<f32>;
@group(1) @binding(2) var normal_tex: texture_2d<f32>;
@group(1) @binding(3) var samp: sampler;

// Bone palette: every WMB bone set back to back, model-space skinning
// matrices (world * inverse bind). A skinned draw passes 1 + its bone set's
// offset as first_instance; 0 = unskinned.
@group(2) @binding(0) var<storage, read> palette: array<mat4x4<f32>>;
// first_instance = (object index << 16) | (palette base + 1, 0 = unskinned).
@group(3) @binding(0) var<storage, read> objects: array<Object>;

struct VsIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) uv2: vec2<f32>,
    @location(5) color: vec4<f32>,
    @location(6) bone_indices: vec4<u32>,
    @location(7) bone_weights: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) color: vec4<f32>,
};

@vertex
fn vs_main(v: VsIn, @builtin(instance_index) inst: u32) -> VsOut {
    var o: VsOut;
    // WMB4 positions are model space (metres, Y up) in the bind pose.
    var pos = v.position;
    var nrm = v.normal;
    var tan = v.tangent.xyz;
    let wsum = dot(v.bone_weights, vec4<f32>(1.0));
    let pal = inst & 0xFFFFu;
    let obj = objects[inst >> 16u];
    if (pal > 0u && wsum > 0.001) {
        let base = pal - 1u;
        let w = v.bone_weights / wsum;
        let m = palette[base + v.bone_indices.x] * w.x
              + palette[base + v.bone_indices.y] * w.y
              + palette[base + v.bone_indices.z] * w.z
              + palette[base + v.bone_indices.w] * w.w;
        pos = (m * vec4<f32>(v.position, 1.0)).xyz;
        let m3 = mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz);
        nrm = m3 * v.normal;
        tan = m3 * v.tangent.xyz;
    }
    let world = obj.world * vec4<f32>(pos, 1.0);
    let n3 = mat3x3<f32>(obj.normal[0].xyz, obj.normal[1].xyz, obj.normal[2].xyz);
    let w3 = mat3x3<f32>(obj.world[0].xyz, obj.world[1].xyz, obj.world[2].xyz);
    o.world_pos = world.xyz;
    o.clip = frame.view_proj * world;
    o.normal = n3 * nrm;
    // A mirroring transform (negative determinant) flips the bitangent.
    var tw = v.tangent.w;
    if (determinant(w3) < 0.0) {
        tw = -tw;
    }
    o.tangent = vec4<f32>(w3 * tan, tw);
    o.uv = v.uv;
    o.color = v.color;
    return o;
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    return pow(c, vec3<f32>(2.2));
}

@fragment
fn fs_main(i: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let albedo = textureSample(albedo_tex, samp, i.uv);
    // Cutouts: with MSAA the pipeline uses alpha-to-coverage (options.z = 1),
    // so only nearly invisible texels are discarded; without it, alpha test.
    let a2c = material.params.y > 0.0 && frame.options.z > 0.5;
    if (material.params.y > 0.0) {
        if (a2c) {
            if (albedo.a < 0.02) {
                discard;
            }
        } else if (albedo.a < material.params.y) {
            discard;
        }
    }

    var n = normalize(i.normal);
    if (!front) {
        n = -n;
    }
    if (material.params.x > 0.5) {
        var t = i.tangent.xyz - n * dot(i.tangent.xyz, n);
        let tl = length(t);
        if (tl > 1e-4) {
            t = t / tl;
            var sgn = 1.0;
            if (i.tangent.w < 0.0) {
                sgn = -1.0;
            }
            let b = cross(n, t) * sgn;
            var m = textureSample(normal_tex, samp, i.uv).xyz * 2.0 - 1.0;
            if (frame.options.y > 0.5) {
                m.y = -m.y;
            }
            n = normalize(t * m.x + b * m.y + n * max(m.z, 0.05));
        }
    }

    let mode = i32(frame.options.x + 0.5);
    if (mode == 1 || material.params2.z > 0.5) {
        return vec4<f32>(albedo.rgb, 1.0);
    }
    if (mode == 2) {
        return vec4<f32>(srgb_to_linear(n * 0.5 + 0.5), 1.0);
    }

    let v = normalize(frame.camera_pos.xyz - i.world_pos);
    let wrap = material.params2.x;
    let nk = dot(n, frame.key_dir.xyz);
    let nf = dot(n, frame.fill_dir.xyz);
    let dk = max((nk + wrap) / (1.0 + wrap), 0.0);
    let df = max((nf + wrap) / (1.0 + wrap), 0.0);
    let hemi = mix(frame.ambient_ground.rgb, frame.ambient_sky.rgb, n.y * 0.5 + 0.5);
    var diffuse = hemi + frame.key_color.rgb * dk + frame.fill_color.rgb * df;

    var spec_mask = 1.0;
    if (material.params.w > 0.5) {
        spec_mask = albedo.a;
    }
    let h = normalize(frame.key_dir.xyz + v);
    let shin = material.params2.y;
    let spec = pow(max(dot(n, h), 0.0), shin) * (shin + 8.0) / 25.0 * step(0.0, nk);
    let specular = frame.key_color.rgb * spec * material.params.z * spec_mask;
    // Rim to separate the silhouette from the background.
    let rim = pow(1.0 - max(dot(n, v), 0.0), 4.0) * 0.12;

    var color = albedo.rgb * diffuse + specular + vec3<f32>(rim);
    if (frame.fog_color.w > 0.5 && material.params2.w < 0.5) {
        let d = distance(frame.camera_pos.xyz, i.world_pos);
        let f = clamp((d - frame.fog_params.x) / (frame.fog_params.y - frame.fog_params.x), 0.0, 1.0)
              * frame.fog_params.z;
        color = mix(color, frame.fog_color.rgb, f);
    }
    var alpha = 1.0;
    if (a2c) {
        // Sharpened coverage: crisp but anti-aliased edges around alpha_ref.
        alpha = clamp((albedo.a - material.params.y) / max(fwidth(albedo.a), 1e-3) + 0.5, 0.0, 1.0);
    } else if (material.params.y <= 0.0 && material.params.w < 0.5) {
        // Blended materials keep their texture alpha.
        alpha = albedo.a;
    }
    return vec4<f32>(color, alpha);
}

// ---------------------------------------------------------------- water
// DEVIATION: the game's water (`wtr` materials, effectwater*.pso and a
// fluid wave simulation in shadereff.dat) is approximated with a few
// travelling sine waves for the normal, a Fresnel blend between a deep
// water colour and the sky/fog colour, and a sun glint from the key light.

fn wave_normal(p: vec2<f32>, t: f32) -> vec3<f32> {
    var d = vec2<f32>(0.0, 0.0);
    // direction, wavelength (m), amplitude (m), speed (m/s)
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
fn fs_water(i: VsOut) -> @location(0) vec4<f32> {
    let t = frame.options.w;
    let n = wave_normal(i.world_pos.xz, t);
    let v = normalize(frame.camera_pos.xyz - i.world_pos);
    let ndv = max(dot(n, v), 0.0);
    let fresnel = 0.02 + 0.98 * pow(1.0 - ndv, 5.0);
    let r = reflect(-v, n);
    let horizon = mix(frame.fog_color.rgb, frame.bg_bottom.rgb, step(frame.fog_color.w, 0.5));
    let sky = mix(horizon, frame.ambient_sky.rgb * 1.6, clamp(r.y * 1.5, 0.0, 1.0));
    let deep = vec3<f32>(0.010, 0.045, 0.060) * (frame.ambient_sky.rgb * 2.0 + frame.key_color.rgb * 0.35);
    let glint = pow(max(dot(r, frame.key_dir.xyz), 0.0), material.params2.y) * material.params.z;
    var color = mix(deep, sky, fresnel) + frame.key_color.rgb * glint * 1.5;
    if (frame.fog_color.w > 0.5) {
        let d = distance(frame.camera_pos.xyz, i.world_pos);
        let f = clamp((d - frame.fog_params.x) / (frame.fog_params.y - frame.fog_params.x), 0.0, 1.0)
              * frame.fog_params.z;
        color = mix(color, frame.fog_color.rgb, f);
    }
    return vec4<f32>(color, 1.0);
}

// ---------------------------------------------------------------- background

struct BgOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) t: f32,
};

@vertex
fn bg_vs(@builtin(vertex_index) idx: u32) -> BgOut {
    // Fullscreen triangle.
    let x = f32((idx << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(idx & 2u) * 2.0 - 1.0;
    var o: BgOut;
    o.clip = vec4<f32>(x, y, 0.0, 1.0);
    o.t = y * 0.5 + 0.5;
    return o;
}

@fragment
fn bg_fs(i: BgOut) -> @location(0) vec4<f32> {
    // Vertical gradient (linear colours from the frame uniform).
    return vec4<f32>(mix(frame.bg_bottom.rgb, frame.bg_top.rgb, i.t), 1.0);
}
