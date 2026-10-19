//! Shader constant tables and per-view matrix sets of the render core
//! (`0x00FAB380`..`0x00FBA300`).
//!
//! The original keeps a view-set block (`+0xE00`..`+0xF68`) with pointers
//! into a matrix bank, transposed copies for the shader registers and four
//! vec4s (eye, target, ...).  Here the bank is a slice of matrices and the
//! "pointers" are indices into it.
//!
//! DEVIATION: the D3D9 constant uploads of 0x00FBA300 (VS c0 0x100 bytes,
//! VS c36 0x40 bytes, PS c0 0x100 bytes) are not issued; the wgpu renderer builds its own
//! view uniforms.  `upload_globals` returns what the exe would upload.

pub type Mat4 = [[f32; 4]; 4];
pub type Vec4 = [f32; 4];

pub fn transpose(m: &Mat4) -> Mat4 {
    let mut t = [[0.0; 4]; 4];
    for (r, row) in m.iter().enumerate() {
        for (c, v) in row.iter().enumerate() {
            t[c][r] = *v;
        }
    }
    t
}

/// One entry of the shader-parameter name table at 0x01F21BF8 (stride
/// 0xC0; the first word is the register/handle, the name follows at +4).
#[derive(Debug, Clone, Default)]
pub struct ParamEntry {
    pub handle: u32,
    pub name: String,
}

/// Number of entries searched by 0x00FAB3F0.
pub const PARAM_TABLE_LEN: usize = 1500;

/// Original: 0x00FAB380 (first word of parameter entry `n`).
pub fn param_handle(table: &[ParamEntry], n: usize) -> u32 {
    table[n].handle
}

/// Original: 0x00FAB3F0 (find a parameter by name, case-insensitive, over
/// the first 1500 entries).  When nothing matches the result is 1 if the
/// 9th character of the name is `B`/`b`, else 0.
pub fn param_index(table: &[ParamEntry], name: &str) -> u32 {
    for (i, e) in table.iter().take(PARAM_TABLE_LEN).enumerate() {
        if e.name.eq_ignore_ascii_case(name) {
            return i as u32;
        }
    }
    match name.as_bytes().get(8) {
        Some(b'B') | Some(b'b') => 1,
        _ => 0,
    }
}

/// The light record read by 0x00FAC700 (indices into three runtime
/// tables and their scales).
#[derive(Debug, Clone, Copy, Default)]
pub struct LightRecord {
    /// light[0]: index into the colour table (0x01B85B30, vec3 entries).
    pub colour: u32,
    /// +8: colour scale.
    pub colour_scale: f32,
    /// light[2]: index into the 0x01B84168 table.
    pub table_b: u32,
    /// light[3]: index into the 0x01B84188 table.
    pub table_a: u32,
    /// +0x10: scale of the 0x01B84168 value.
    pub scale_b: f32,
    /// +0x14: scale of the 0x01B84188 value.
    pub scale_a: f32,
}

/// The light constant block written by 0x00FAC700 (floats 0..0x2C).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightConstants {
    /// out[0..3]: colour × scale.
    pub colour: [f32; 3],
    /// out[3]: 0x01B84188 value × scale.
    pub a: f32,
    /// out[0xB]: 0x01B84168 value × scale.
    pub b: f32,
    /// out[0x24..0x28] = (1, 0, 0, 0).
    pub tail: Vec4,
}

/// Original: 0x00FAC700 (fill a light constant block).  The three tables
/// are zero in the static image and filled at run time, so they are
/// passed in.
pub fn light_constants(
    light: &LightRecord,
    colours: &[[f32; 3]],
    table_a: &[f32],
    table_b: &[f32],
) -> LightConstants {
    let c = colours[light.colour as usize];
    let s = light.colour_scale;
    LightConstants {
        colour: [c[0] * s, c[1] * s, c[2] * s],
        a: table_a[light.table_a as usize] * light.scale_a,
        b: table_b[light.table_b as usize] * light.scale_b,
        tail: [1.0, 0.0, 0.0, 0.0],
    }
}

/// Original: 0x00FAD610 (call `vtable[0](1)` on every live object of a
/// list, then 0x00DD7270).  The callback stands in for the virtual call.
pub fn release_all<T>(objects: &mut [Option<T>], mut release: impl FnMut(&mut T)) {
    for o in objects.iter_mut().flatten() {
        release(o);
    }
}

/// Matrix-bank slot stride between the seven matrix kinds (0x00FBA040).
pub const MATRIX_KIND_STRIDE: usize = 7;
/// First vec4 slot of the four view vectors (0xC4).
pub const VEC_BASE: usize = 0xC4;

/// The view-set block at `+0xE00`.
#[derive(Debug, Clone, Default)]
pub struct ViewSet {
    /// +0xF60: selected view.
    pub view: usize,
    /// +0xE00/E04/E08/ED0/ED4/ED8/EDC: bank indices of the seven matrices.
    pub matrices: [usize; 7],
    /// +0xE10/E50/E90: transposes of the first three.
    pub transposed: [Mat4; 3],
    /// +0xEE0/EF0/F00/F10.
    pub vectors: [Vec4; 4],
    /// +0xF20: normalised EF0 − EE0 (w kept from the subtraction).
    pub direction: Vec4,
}

/// Original: 0x00FBA040 (select view `n`): point the seven matrices at
/// bank slots `n + 7k`, copy the four vectors from slots `0xC4 + 7k + n`,
/// cache the transposes and rebuild the view direction.  Returns false
/// when the direction had zero length and fell back to +Y (the exe logs a
/// warning there).
pub fn select_view(set: &mut ViewSet, n: usize, bank: &[Mat4], vec_bank: &[Vec4]) -> bool {
    set.view = n;
    for k in 0..7 {
        set.matrices[k] = n + k * MATRIX_KIND_STRIDE;
    }
    for k in 0..4 {
        set.vectors[k] = vec_bank[VEC_BASE + k * MATRIX_KIND_STRIDE + n];
    }
    for k in 0..3 {
        set.transposed[k] = transpose(&bank[set.matrices[k]]);
    }
    let (e, t) = (set.vectors[0], set.vectors[1]);
    let mut d = [t[0] - e[0], t[1] - e[1], t[2] - e[2], t[3] - e[3]];
    if d[0] == 0.0 && d[1] == 0.0 && d[2] == 0.0 {
        // The exe returns without touching +0xF20.
        return true;
    }
    let len2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    let ok = len2 > 0.0;
    if ok {
        let inv = 1.0 / len2.sqrt();
        d[0] *= inv;
        d[1] *= inv;
        d[2] *= inv;
    } else {
        d[0] = 0.0;
        d[1] = 1.0;
        d[2] = 0.0;
    }
    set.direction = d;
    ok
}

/// Original: 0x00FBA2F0 (select view 0).
pub fn select_default_view(set: &mut ViewSet, bank: &[Mat4], vec_bank: &[Vec4]) -> bool {
    select_view(set, 0, bank, vec_bank)
}

/// The transposed globals 0x00FBA300 writes before the uploads.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewGlobals {
    /// 0x01F8D1C0 = T(E00).
    pub g1c0: Mat4,
    /// 0x01F8D180 = T(E04).
    pub g180: Mat4,
    /// 0x01F8D200 = T(E08).
    pub g200: Mat4,
    /// 0x01F8D240 = T(ED0).
    pub g240: Mat4,
    /// 0x01F8D140 = T(EDC).
    pub g140: Mat4,
}

/// Original: 0x00FBA300 (build the transposed view globals; the uploads
/// that follow are D3D9-only, see the module note).
pub fn upload_globals(set: &ViewSet, bank: &[Mat4]) -> ViewGlobals {
    let m = |k: usize| transpose(&bank[set.matrices[k]]);
    ViewGlobals { g1c0: m(0), g180: m(1), g200: m(2), g240: m(3), g140: m(6) }
}

/// Original: 0x00FAB500 (returns the field at +0xF68).
pub fn field_f68(block_f68: u32) -> u32 {
    block_f68
}

/// Original: 0x00FB2080 (returns `DAT_01F6C7A4`, the current
/// view-projection matrix pointer).  Here: the matrix itself.
pub fn current_view_proj(cur: &Mat4) -> &Mat4 {
    cur
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn param_index_fallback() {
        let t = vec![
            ParamEntry { handle: 5, name: "g_Foo".into() },
            ParamEntry { handle: 9, name: "g_World".into() },
        ];
        assert_eq!(param_index(&t, "G_WORLD"), 1);
        assert_eq!(param_handle(&t, 1), 9);
        assert_eq!(param_index(&t, "g_ScalexB"), 1);
        assert_eq!(param_index(&t, "g_ScalexA"), 0);
        assert_eq!(param_index(&t, "short"), 0);
    }

    #[test]
    fn view_direction() {
        let bank = vec![[[0.0; 4]; 4]; 64];
        let mut vecs = vec![[0.0; 4]; 0x100];
        vecs[VEC_BASE + 1] = [1.0, 2.0, 3.0, 1.0];
        vecs[VEC_BASE + 7 + 1] = [1.0, 2.0, 7.0, 1.0];
        let mut s = ViewSet::default();
        assert!(select_view(&mut s, 1, &bank, &vecs));
        assert_eq!(s.matrices, [1, 8, 15, 22, 29, 36, 43]);
        assert_eq!(s.direction, [0.0, 0.0, 1.0, 0.0]);
    }

    #[test]
    fn light_math() {
        let l = LightRecord {
            colour: 1,
            colour_scale: 2.0,
            table_a: 0,
            table_b: 1,
            scale_a: 3.0,
            scale_b: 0.5,
        };
        let c = light_constants(&l, &[[0.0; 3], [0.5, 0.25, 1.0]], &[2.0], &[0.0, 4.0]);
        assert_eq!(c.colour, [1.0, 0.5, 2.0]);
        assert_eq!(c.a, 6.0);
        assert_eq!(c.b, 2.0);
        assert_eq!(c.tail, [1.0, 0.0, 0.0, 0.0]);
    }
}
