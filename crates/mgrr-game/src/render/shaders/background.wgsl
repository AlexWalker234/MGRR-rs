// The stage background: a vertical gradient between two linear colours
// behind everything (mgrr-render model.wgsl `bg_vs` / `bg_fs`).

struct Background {
    top: vec4<f32>,
    bottom: vec4<f32>,
};

@group(0) @binding(0) var<uniform> bg: Background;

struct BgOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) t: f32,
};

@vertex
fn vs(@builtin(vertex_index) idx: u32) -> BgOut {
    // Fullscreen triangle.
    let x = f32((idx << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(idx & 2u) * 2.0 - 1.0;
    var o: BgOut;
    o.clip = vec4<f32>(x, y, 0.0, 1.0);
    o.t = y * 0.5 + 0.5;
    return o;
}

@fragment
fn fs(i: BgOut) -> @location(0) vec4<f32> {
    return vec4<f32>(mix(bg.bottom.rgb, bg.top.rgb, i.t), 1.0);
}
