// 2D UI quads in the game's 1280x720 layout space (ui.rs).
//
// Mirrors the game's UI pixel shaders (shader2.dat), selected per pipeline
// by the PROGRAM override:
// 0 uibaseshader.pso: the texture reinterpreted by the texture mode (0 RGBA,
//   1 white with luminance as alpha, 2 white with the texture alpha), times
//   the vertex colour;
// 1 uicustomobjshader.pso (cUIEx0501 strips): the red channel sampled at
//   uv_red (g_RedOffset), each channel weighted by its sample's alpha, the
//   alpha times the 8x8 grid texture tiled per screen pixel (g_GridScale =
//   target size / 8: the HUD's scanlines);
// 2 uicustomobjlightshader.pso: 1 without the grid.
// Colours stay in the game's gamma space: the pass renders into a non-sRGB
// view of the target. The screen-space mask (s14) is white.

override PROGRAM: u32 = 0u;

struct Ui {
    // NDC = pos * xform.xy + xform.zw
    xform: vec4<f32>,
    // Target size in pixels (x, y).
    size: vec4<f32>,
};

@group(0) @binding(0) var<uniform> ui: Ui;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;
@group(2) @binding(0) var grid_t: texture_2d<f32>;
@group(2) @binding(1) var grid_s: sampler;

struct VsIn {
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) mode: f32,
    @location(4) uv_red: vec2<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) mode: f32,
    @location(3) uv_red: vec2<f32>,
};

@vertex
fn vs_main(v: VsIn) -> VsOut {
    var o: VsOut;
    o.clip = vec4<f32>(v.pos * ui.xform.xy + ui.xform.zw, 0.0, 1.0);
    o.uv = v.uv;
    o.color = v.color;
    o.mode = v.mode;
    o.uv_red = v.uv_red;
    return o;
}

// g_param of the texture mode: (RGBA weight, luminance weight, white weight).
fn tex_param(mode: f32) -> vec3<f32> {
    if (mode > 1.5) {
        return vec3<f32>(0.0, 0.0, 1.0);
    }
    if (mode > 0.5) {
        return vec3<f32>(0.0, 1.0, 0.0);
    }
    return vec3<f32>(1.0, 0.0, 0.0);
}

@fragment
fn fs_main(i: VsOut) -> @location(0) vec4<f32> {
    let p = tex_param(i.mode);
    let t = textureSample(tex, samp, i.uv);
    let tr = textureSample(tex, samp, i.uv_red);
    let g = textureSample(grid_t, grid_s, vec2<f32>(i.clip.x, ui.size.y - i.clip.y) / 8.0);
    if (PROGRAM == 0u) {
        let a = (t.r + t.g + t.b) * p.y / 3.0 + t.a * (p.x + p.z);
        let rgb = t.rgb * p.x + vec3<f32>(p.y + p.z);
        return vec4<f32>(rgb, a) * i.color;
    }
    let gb = t.gb * p.x + vec2<f32>(p.y + p.z);
    let red = tr.r * p.x + p.y + p.z;
    let a_main = t.a * i.color.a;
    let a_red = tr.a * i.color.a;
    let avg_a = (t.a + tr.a) * 0.5;
    let rgb = vec3<f32>(red * a_red, gb.x * a_main, gb.y * a_main);
    let a = (rgb.r + rgb.g + rgb.b) * p.y / 3.0 + avg_a * (p.x + p.z);
    var o = vec4<f32>(rgb, a) * i.color;
    if (PROGRAM == 1u) {
        o.a = o.a * g.a;
    }
    return o;
}
