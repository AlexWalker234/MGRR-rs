// Effects depth copy: the scene's depth (sample 0) into a single-sample
// depth target the effect draws test against, and the view distance into a
// colour target the game's soft-particle shaders read (`g_Sampler1` of
// espshadersoftpt3d & co. with g_CameraParam = (0, 1)).

struct FxFrame {
    view_proj: mat4x4<f32>,
    cam_right: vec4<f32>,
    cam_up: vec4<f32>,
    cam_pos: vec4<f32>,
    depth_params: vec4<f32>,
};

@group(0) @binding(0) var scene_depth: DEPTH_TEXTURE_TYPE;
@group(0) @binding(1) var<uniform> fx: FxFrame;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

struct DepthOut {
    @location(0) distance: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> DepthOut {
    let d = textureLoad(scene_depth, vec2<i32>(pos.xy), 0);
    var o: DepthOut;
    o.depth = d;
    // Reversed-Z infinite projection: view distance = near / depth.
    var dist = 60000.0;
    if (d > 0.0) {
        dist = min(fx.depth_params.x / d, 60000.0);
    }
    o.distance = vec4<f32>(dist, 0.0, 0.0, 1.0);
    return o;
}
