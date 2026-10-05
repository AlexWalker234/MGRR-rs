// Effects pass in gamma space (fx/render.rs). The pixel maths follows the
// game's effect shaders (shadereff.dat): espshaderbase (texture × colour,
// texkill below alpha 0.001), espshadermask (alpha = mask alpha),
// espshaderalmask (alpha = texture alpha × mask alpha) and the soft-particle
// variants (alpha × saturate((scene depth − particle depth) × g_Rate)).
// DEVIATION: one shader with switches instead of the translated pairs; the
// tone-curve / mono / luminance / shimmer families are drawn as the base.

struct FxFrame {
    view_proj: mat4x4<f32>,
    cam_right: vec4<f32>,
    cam_up: vec4<f32>,
    cam_pos: vec4<f32>,
    // x = near plane (reversed-Z infinite projection: view distance = near / depth),
    // y / z = target size in pixels
    depth_params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> fx: FxFrame;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var mask: texture_2d<f32>;
@group(1) @binding(2) var samp: sampler;
// Scene depth; the type is patched to the multisampled variant with MSAA.
@group(2) @binding(0) var scene_depth: DEPTH_TEXTURE_TYPE;
// The frame before the effects (the shimmer family's g_Sampler1).
@group(2) @binding(1) var scene_copy: texture_2d<f32>;

struct SpriteIn {
    @location(0) pos: vec3<f32>,
    @location(1) rot: f32,
    @location(2) size: vec2<f32>,
    @location(3) pivot: vec2<f32>,
    @location(4) color: vec4<f32>,
    @location(5) uv: vec4<f32>,
    // x soft range, y mask mode, z screen space
    @location(6) params: vec4<f32>,
    // flare source (world), w = 1 when present
    @location(7) source: vec4<f32>,
    // oriented quad (PART+4 0x100000): world right / up, w = 1
    @location(8) axis_x: vec4<f32>,
    @location(9) axis_y: vec4<f32>,
};

struct FxOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    // x soft range, y mask mode, z screen space, w = 1 when the source is occluded-tested
    @location(2) @interpolate(flat) params: vec4<f32>,
    // flare source in pixels (xy) and its depth (z)
    @location(3) @interpolate(flat) source: vec4<f32>,
    // mask coordinates (the quad's 0..1 for repeating sprites)
    @location(4) muv: vec2<f32>,
    // 1 = the texture repeats (screen-space type 13)
    @location(5) @interpolate(flat) tiled: f32,
    // x = shimmer rate (TEX+0x28)
    @location(6) @interpolate(flat) extra: vec4<f32>,
};

fn to_pixels(c: vec4<f32>) -> vec3<f32> {
    let ndc = c.xyz / c.w;
    let px = vec2<f32>((ndc.x * 0.5 + 0.5) * fx.depth_params.y, (0.5 - ndc.y * 0.5) * fx.depth_params.z);
    return vec3<f32>(px, ndc.z);
}

@vertex
fn vs_sprite(@builtin(vertex_index) vi: u32, s: SpriteIn) -> FxOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0)
    );
    let k = corners[vi];
    // k (0,0) = top-left; local x right, y up.
    let local = vec2<f32>((k.x - s.pivot.x) * s.size.x, (s.pivot.y - k.y) * s.size.y);
    let c = cos(s.rot);
    let sn = sin(s.rot);
    let r = vec2<f32>(local.x * c - local.y * sn, local.x * sn + local.y * c);
    var o: FxOut;
    if (s.params.z > 0.5) {
        // Screen space: pixels of the 1280×720 screen from its centre, y up.
        let px = s.pos.xy + r;
        o.clip = vec4<f32>(px.x / 640.0, px.y / 360.0, 1.0, 1.0);
    } else if (s.axis_x.w > 0.5) {
        let world = s.pos + s.axis_x.xyz * r.x + s.axis_y.xyz * r.y;
        o.clip = fx.view_proj * vec4<f32>(world, 1.0);
    } else {
        let world = s.pos + fx.cam_right.xyz * r.x + fx.cam_up.xyz * r.y;
        o.clip = fx.view_proj * vec4<f32>(world, 1.0);
    }
    o.uv = vec2<f32>(mix(s.uv.x, s.uv.z, k.x), mix(s.uv.y, s.uv.w, k.y));
    o.color = s.color;
    o.params = vec4<f32>(s.params.x, s.params.y, s.params.z, 0.0);
    o.muv = o.uv;
    o.tiled = 0.0;
    if (s.params.y > 5.0) {
        o.params.y = s.params.y - 10.0;
        o.muv = k;
        o.tiled = 1.0;
    }
    o.source = vec4<f32>(0.0);
    o.extra = vec4<f32>(s.params.w, 0.0, 0.0, 0.0);
    if (s.source.w > 0.5) {
        let sc = fx.view_proj * vec4<f32>(s.source.xyz, 1.0);
        if (sc.w > 1e-4) {
            o.source = vec4<f32>(to_pixels(sc), 1.0);
            o.params.w = 1.0;
        } else {
            o.params.w = 2.0;
        }
    }
    return o;
}

struct RibbonIn {
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    // y = mask mode (3 = shimmer), w = shimmer rate
    @location(3) params: vec4<f32>,
};

@vertex
fn vs_ribbon(v: RibbonIn) -> FxOut {
    var o: FxOut;
    o.clip = fx.view_proj * vec4<f32>(v.pos, 1.0);
    o.uv = v.uv;
    o.color = v.color;
    o.params = vec4<f32>(0.0, v.params.y, 0.0, 0.0);
    o.source = vec4<f32>(0.0);
    o.extra = vec4<f32>(v.params.w, 0.0, 0.0, 0.0);
    o.muv = v.uv;
    o.tiled = 0.0;
    return o;
}

fn scene_depth_at(p: vec2<f32>) -> f32 {
    let size = vec2<i32>(i32(fx.depth_params.y), i32(fx.depth_params.z));
    let q = clamp(vec2<i32>(p), vec2<i32>(0), size - vec2<i32>(1));
    return textureLoad(scene_depth, q, 0);
}

@fragment
fn fs_main(i: FxOut) -> @location(0) vec4<f32> {
    // Sample first: uniform control flow for the implicit derivatives.
    let ddx = dpdx(i.uv);
    let ddy = dpdy(i.uv);
    let tuv = select(i.uv, fract(i.uv), i.tiled > 0.5);
    let t = textureSampleGrad(tex, samp, tuv, ddx, ddy);
    let m = textureSample(mask, samp, i.muv);
    // Shimmer family (espshadershimmer*.pso): the frame behind, sampled at
    // the screen position offset by (map.xy - 0.5) * (-0.1, 0.1) * rate.
    let screen_uv = i.clip.xy / max(fx.depth_params.yz, vec2<f32>(1.0));
    let offset = (t.xy - vec2<f32>(0.5)) * vec2<f32>(-0.1, 0.1) * i.extra.x;
    let behind = textureSample(scene_copy, samp, screen_uv + offset);
    var visibility = 1.0;
    if (i.params.z < 0.5 && i.params.x < 0.0) {
        // Light glow (espshaderpointlight3d): visible where the scene's
        // surface lies within the range of the sprite's depth, no depth test.
        let d = scene_depth_at(i.clip.xy);
        if (d <= 0.0) {
            discard;
        }
        let near = fx.depth_params.x;
        let scene_z = near / d;
        let z = near / max(i.clip.z, 1e-7);
        visibility = 1.0 - clamp(abs(scene_z - z) / -i.params.x, 0.0, 1.0);
    } else if (i.params.z < 0.5) {
        // World space: the depth test (reversed-Z: larger is nearer).
        let d = scene_depth_at(i.clip.xy);
        if (i.clip.z < d) {
            discard;
        }
        if (i.params.x > 0.0 && d > 0.0) {
            let near = fx.depth_params.x;
            let scene_z = near / d;
            let z = near / max(i.clip.z, 1e-7);
            visibility = clamp((scene_z - z) / i.params.x, 0.0, 1.0);
        }
    } else if (i.params.w > 1.5) {
        // Flare source behind the camera.
        discard;
    } else if (i.params.w > 0.5) {
        // Flare: hidden while its source is occluded.
        let d = scene_depth_at(i.source.xy);
        if (i.source.z < d) {
            discard;
        }
    }
    var a = t.a;
    var src = t.rgb;
    if (i.params.y > 3.5) {
        a = m.a;
        src = behind.rgb;
    } else if (i.params.y > 2.5) {
        src = behind.rgb;
    } else if (i.params.y > 1.5) {
        a = t.a * m.a;
    } else if (i.params.y > 0.5) {
        a = m.a;
    }
    a = a * i.color.a;
    if (a < 0.001) {
        discard;
    }
    let rgb = clamp(src * i.color.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(rgb, clamp(a * visibility, 0.0, 1.0));
}
