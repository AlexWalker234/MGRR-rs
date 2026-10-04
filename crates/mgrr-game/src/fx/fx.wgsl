// Particle / trail pass (port of mgrr-render's fx.wgsl). DEVIATION: the
// original effect shaders (espshader*.pso in GameData/shadereff.dat: soft
// particles, tone curves, masks, distortion) are approximated by one
// textured, tinted shader with additive or alpha blending and a soft depth
// fade against the scene.

struct FxFrame {
    view_proj: mat4x4<f32>,
    cam_right: vec4<f32>,
    cam_up: vec4<f32>,
    cam_pos: vec4<f32>,
    // rgb fog colour, w = fog enabled
    fog_color: vec4<f32>,
    // x start, y end, z max amount
    fog_params: vec4<f32>,
    // x = near plane (reversed-Z infinite projection: view distance = near / depth)
    depth_params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> fx: FxFrame;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var mask: texture_2d<f32>;
@group(1) @binding(2) var samp: sampler;
// Scene depth; the type is patched to the multisampled variant with MSAA.
@group(2) @binding(0) var scene_depth: DEPTH_TEXTURE_TYPE;

struct SpriteIn {
    @location(0) pos: vec3<f32>,
    @location(1) rot: f32,
    @location(2) size: vec2<f32>,
    @location(3) pivot: vec2<f32>,
    @location(4) color: vec4<f32>,
};

struct FxOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) world: vec3<f32>,
    // metres over which the particle fades in front of geometry (0 = off)
    @location(3) soft: f32,
};

@vertex
fn vs_sprite(@builtin(vertex_index) vi: u32, s: SpriteIn) -> FxOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0)
    );
    let uv = corners[vi];
    // uv (0,0) = top-left; local x right, y up.
    let local = vec2<f32>((uv.x - s.pivot.x) * s.size.x, (s.pivot.y - uv.y) * s.size.y);
    let c = cos(s.rot);
    let sn = sin(s.rot);
    let r = vec2<f32>(local.x * c - local.y * sn, local.x * sn + local.y * c);
    let world = s.pos + fx.cam_right.xyz * r.x + fx.cam_up.xyz * r.y;
    var o: FxOut;
    o.clip = fx.view_proj * vec4<f32>(world, 1.0);
    o.uv = uv;
    o.color = s.color;
    o.world = world;
    o.soft = clamp(min(s.size.x, s.size.y) * 0.35, 0.05, 1.5);
    return o;
}

struct RibbonIn {
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
};

@vertex
fn vs_ribbon(v: RibbonIn) -> FxOut {
    var o: FxOut;
    o.clip = fx.view_proj * vec4<f32>(v.pos, 1.0);
    o.uv = v.uv;
    o.color = v.color;
    o.world = v.pos;
    o.soft = 0.0;
    return o;
}

fn soft_fade(i: FxOut) -> f32 {
    if (i.soft <= 0.0) {
        return 1.0;
    }
    let d = textureLoad(scene_depth, vec2<i32>(i.clip.xy), 0);
    if (d <= 0.0) {
        return 1.0;
    }
    let near = fx.depth_params.x;
    let scene_z = near / d;
    let z = near / max(i.clip.z, 1e-7);
    return clamp((scene_z - z) / i.soft, 0.0, 1.0);
}

fn fog_amount(world: vec3<f32>) -> f32 {
    if (fx.fog_color.w < 0.5) {
        return 0.0;
    }
    let d = distance(fx.cam_pos.xyz, world);
    return clamp((d - fx.fog_params.x) / (fx.fog_params.y - fx.fog_params.x), 0.0, 1.0) * fx.fog_params.z;
}

fn shade(i: FxOut) -> vec4<f32> {
    let t = textureSample(tex, samp, i.uv);
    let m = textureSample(mask, samp, i.uv);
    let rgb = t.rgb * i.color.rgb;
    let a = clamp(t.a * m.a * i.color.a, 0.0, 1.0) * soft_fade(i);
    return vec4<f32>(rgb, a);
}

// Additive: blend One + One; colour pre-multiplied by alpha, faded by fog.
@fragment
fn fs_add(i: FxOut) -> @location(0) vec4<f32> {
    let c = shade(i);
    let f = fog_amount(i.world);
    return vec4<f32>(c.rgb * c.a * (1.0 - f), 0.0);
}

// Alpha: blend SrcAlpha / OneMinusSrcAlpha, fogged like the scene.
@fragment
fn fs_alpha(i: FxOut) -> @location(0) vec4<f32> {
    let c = shade(i);
    let f = fog_amount(i.world);
    return vec4<f32>(mix(min(c.rgb, vec3<f32>(4.0)), fx.fog_color.rgb, f), c.a);
}
