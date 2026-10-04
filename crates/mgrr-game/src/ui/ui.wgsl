// 2D UI quads in the game's 1280x720 layout space: the stand-in for the
// translated UI pixel shaders (render.rs), same maths as mgrr-render's
// ui.wgsl:
// fs_base  = uibaseshader.pso: texture by mode (0 RGBA, 1 white with
//            luminance as alpha, 2 white with the texture alpha) x colour;
// fs_grid  = uicustomobjshader.pso: red channel from uv_red, channels
//            weighted by their samples' alpha, alpha x the screen-pixel grid;
// fs_light = uicustomobjlightshader.pso: fs_grid without the grid.
// Colours stay in the game's gamma space: the pass draws on a non-sRGB canvas.

struct Ui {
    // NDC = pos * xform.xy + xform.zw
    xform: vec4<f32>,
    size: vec4<f32>,
};

@group(0) @binding(0) var<uniform> ui: Ui;
@group(0) @binding(1) var<uniform> ui_c: array<vec4<f32>, 256>;
@group(0) @binding(2) var mask_t: texture_2d<f32>;
@group(0) @binding(3) var mask_s: sampler;
@group(0) @binding(4) var grid_t: texture_2d<f32>;
@group(0) @binding(5) var grid_s: sampler;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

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
fn fs_base(i: VsOut) -> @location(0) vec4<f32> {
    let p = tex_param(i.mode);
    let t = textureSample(tex, samp, i.uv);
    let a = (t.r + t.g + t.b) * p.y / 3.0 + t.a * (p.x + p.z);
    let rgb = t.rgb * p.x + vec3<f32>(p.y + p.z);
    return vec4<f32>(rgb, a) * i.color;
}

fn custom(i: VsOut) -> vec4<f32> {
    let p = tex_param(i.mode);
    let t = textureSample(tex, samp, i.uv);
    let tr = textureSample(tex, samp, i.uv_red);
    let gb = t.gb * p.x + vec2<f32>(p.y + p.z);
    let red = tr.r * p.x + p.y + p.z;
    let a_main = t.a * i.color.a;
    let a_red = tr.a * i.color.a;
    let avg_a = (t.a + tr.a) * 0.5;
    let rgb = vec3<f32>(red * a_red, gb.x * a_main, gb.y * a_main);
    let a = (rgb.r + rgb.g + rgb.b) * p.y / 3.0 + avg_a * (p.x + p.z);
    return vec4<f32>(rgb, a) * i.color;
}

@fragment
fn fs_grid(i: VsOut) -> @location(0) vec4<f32> {
    var o = custom(i);
    let g = textureSample(grid_t, grid_s, vec2<f32>(i.clip.x, ui.size.y - i.clip.y) / 8.0);
    o.a = o.a * g.a;
    return o;
}

@fragment
fn fs_light(i: VsOut) -> @location(0) vec4<f32> {
    return custom(i);
}
