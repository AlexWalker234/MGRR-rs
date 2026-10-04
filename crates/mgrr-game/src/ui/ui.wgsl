// 2D UI quads in the game's 1280x720 layout space (port of mgrr-render's
// ui.wgsl). Mirrors uibaseshader.pso (shader2.dat): the texture is
// reinterpreted by the texture mode (0 RGBA, 1 white with luminance as alpha,
// 2 white with the texture alpha), multiplied by the vertex colour. Colours
// stay in the game's gamma space: the pass draws on a non-sRGB canvas.

struct Ui {
    // NDC = pos * xform.xy + xform.zw
    xform: vec4<f32>,
};

@group(0) @binding(0) var<uniform> ui: Ui;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

struct VsIn {
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) mode: f32,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) mode: f32,
};

@vertex
fn vs_main(v: VsIn) -> VsOut {
    var o: VsOut;
    o.clip = vec4<f32>(v.pos * ui.xform.xy + ui.xform.zw, 0.0, 1.0);
    o.uv = v.uv;
    o.color = v.color;
    o.mode = v.mode;
    return o;
}

@fragment
fn fs_main(i: VsOut) -> @location(0) vec4<f32> {
    let t = textureSample(tex, samp, i.uv);
    var c = t;
    if (i.mode > 1.5) {
        c = vec4<f32>(1.0, 1.0, 1.0, t.a);
    } else if (i.mode > 0.5) {
        c = vec4<f32>(1.0, 1.0, 1.0, (t.r + t.g + t.b) / 3.0);
    }
    return c * i.color;
}
