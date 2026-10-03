//! MGR:R model format `WMB4`.
//!
//! Layout re-derived from the public 010 Editor templates in Kerilk's
//! `bayonetta_tools` ("MGRR wmb.bt") and checked field by field against the
//! retail `pl0100.wmb` and every other WMB in the install. Full field tables
//! and open questions: `docs/formats/wmb4.md`.
//!
//! Overview:
//! * one header-wide vertex format (bit flags) shared by every vertex group;
//! * vertex groups = one vertex buffer (+ optional "extra" buffer) + one u16
//!   index buffer (triangle lists);
//! * batches = ranges inside a vertex group;
//! * four batch-data groups map batches to (mesh, material, bone set);
//! * meshes = named sets of batch-data entries per group;
//! * bones carry a global id, translated to a local index through a
//!   three-level table (`bone_by_id`);
//! * bone sets are skinning palettes: vertex bone indices index a bone set,
//!   whose entries are local bone indices.

use crate::error::{check_magic, slice, Error, Result};
use byteorder::{ByteOrder, LittleEndian as LE};

/// Vertex format flags (header field 0x08).
pub mod vf {
    pub const POSITION: u32 = 0x1;
    pub const UV: u32 = 0x2;
    pub const NORMAL: u32 = 0x4;
    pub const BONE_INDICES: u32 = 0x10;
    pub const BONE_WEIGHTS: u32 = 0x20;
    pub const TANGENT: u32 = 0x100;
    pub const UV2: u32 = 0x200;
    pub const COLOR: u32 = 0x10000;
    pub const KNOWN: u32 = POSITION | UV | NORMAL | BONE_INDICES | BONE_WEIGHTS | TANGENT | UV2 | COLOR;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attr {
    /// 3 x f32
    Position,
    /// 2 x f16
    Uv,
    /// 2 x f16
    Uv2,
    /// u32 packed 11:11:10 signed normal
    Normal,
    /// 4 x u8, (v - 127) / 127, w = bitangent sign
    Tangent,
    /// 4 x u8 indices into the batch's bone set
    BoneIndices,
    /// 4 x u8 normalised weights
    BoneWeights,
    /// 4 x u8 RGBA
    Color,
}

impl Attr {
    pub fn size(self) -> usize {
        if self == Attr::Position {
            12
        } else {
            4
        }
    }
}

/// Where each attribute lives. Derived from the format flags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VertexLayout {
    pub main: Vec<Attr>,
    /// Attributes in the secondary ("ex data") buffer; empty when there is none.
    pub extra: Vec<Attr>,
}

impl VertexLayout {
    /// Layout rule, confirmed by buffer strides over every WMB in the install
    /// (formats seen: 0x7, 0x107, 0x137, 0x337, 0x10107, 0x10137, 0x10307, 0x10337):
    /// * main buffer: position, UV, normal, tangent (if 0x100), then bone
    ///   indices + weights for skinned formats (0x30);
    /// * unskinned: colour (0x10000) and UV2 (0x200) follow in the main buffer;
    /// * skinned: colour/UV2 live in the extra buffer, and that buffer always
    ///   starts with a colour, even for 0x337 which lacks the colour bit
    ///   (stride 8 = colour + UV2).
    ///
    /// Format 0x7 only appears in models with no vertices.
    pub fn from_flags(flags: u32) -> Result<Self> {
        let need = vf::POSITION | vf::UV | vf::NORMAL;
        if flags & !vf::KNOWN != 0 || flags & need != need {
            return Err(Error::Invalid(format!("WMB4: unsupported vertex format {flags:#x}")));
        }
        let mut main = vec![Attr::Position, Attr::Uv, Attr::Normal];
        if flags & vf::TANGENT != 0 {
            main.push(Attr::Tangent);
        }
        let has_color = flags & vf::COLOR != 0;
        let has_uv2 = flags & vf::UV2 != 0;
        let skinned = flags & (vf::BONE_INDICES | vf::BONE_WEIGHTS) != 0;
        if skinned {
            main.push(Attr::BoneIndices);
            main.push(Attr::BoneWeights);
            let mut extra = Vec::new();
            if has_color || has_uv2 {
                extra.push(Attr::Color);
            }
            if has_uv2 {
                extra.push(Attr::Uv2);
            }
            Ok(VertexLayout { main, extra })
        } else {
            if has_color {
                main.push(Attr::Color);
            }
            if has_uv2 {
                main.push(Attr::Uv2);
            }
            Ok(VertexLayout { main, extra: Vec::new() })
        }
    }

    pub fn main_stride(&self) -> usize {
        self.main.iter().map(|a| a.size()).sum()
    }

    pub fn extra_stride(&self) -> usize {
        self.extra.iter().map(|a| a.size()).sum()
    }
}

/// Fully decoded vertex. Absent attributes keep their defaults.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// xyz tangent, w = bitangent sign.
    pub tangent: [f32; 4],
    pub uv: [f32; 2],
    pub uv2: [f32; 2],
    pub color: [u8; 4],
    /// Indices into the batch's bone set (not bone indices directly).
    pub bone_indices: [u8; 4],
    pub bone_weights: [f32; 4],
}

#[derive(Debug, Clone)]
pub struct VertexGroup {
    pub vertices: Vec<Vertex>,
    /// Triangle lists, stored as u16. Each index is relative to the owning
    /// batch's `vertex_start` (add it to address `vertices`).
    pub indices: Vec<u32>,
    /// Two u32 at +0x08 in the vertex-group header; always 0 so far.
    pub unknown: [u32; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Batch {
    pub vertex_group: u32,
    pub vertex_start: u32,
    pub index_start: u32,
    pub vertex_count: u32,
    pub index_count: u32,
}

/// One entry of a batch-data group: ties a batch to its mesh, material and
/// skinning palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatchData {
    pub batch: u32,
    pub mesh: u32,
    pub material: u16,
    /// Index into `Wmb::bone_sets`, `0xFFFF` = unskinned.
    pub bone_set: u16,
    pub unknown: u32,
}

#[derive(Debug, Clone)]
pub struct Bone {
    /// Global bone id (e.g. 0x500); resolve with `Wmb::bone_by_id`.
    pub id: i16,
    /// Second id-like field; meaning unknown (often equals the local index).
    pub unknown_index: i16,
    /// Local index of the parent, -1 for roots.
    pub parent: i16,
    pub unknown: i16,
    /// Offset from the parent in bind pose.
    pub local_position: [f32; 3],
    /// Model-space bind position.
    pub world_position: [f32; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaterialTexture {
    /// Shader sampler slot (0 = albedo, 2 = normal map, ...; see docs).
    pub slot: u32,
    /// Index into `Wmb::textures`.
    pub texture: u32,
}

#[derive(Debug, Clone)]
pub struct Material {
    pub shader_name: String,
    pub textures: Vec<MaterialTexture>,
    /// Shader constants (float4-aligned in practice).
    pub parameters: Vec<f32>,
    pub unknown_a: u32,
    pub unknown_b: u16,
    pub unknown_c: u16,
}

/// Texture reference from the WMB's texture table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureRef {
    /// Unknown flags; 0x63 marks textures not stored in the object's own WTA
    /// (shared/global textures).
    pub flags: u32,
    /// Texture id hash, matches `WtaEntry::id`.
    pub id: u32,
}

#[derive(Debug, Clone)]
pub struct Mesh {
    pub name: String,
    /// Bounding box: centre xyz, then half-extents xyz.
    pub bounds: [f32; 6],
    /// Per batch-data group: indices into `Wmb::batch_data[group]`.
    pub batch_lists: [Vec<u16>; 4],
    /// Material indices used by this mesh.
    pub materials: Vec<u16>,
}

#[derive(Debug, Clone)]
pub struct Wmb {
    pub vertex_format: u32,
    pub layout: VertexLayout,
    pub unknown_04: u32,
    pub unknown_0c: u16,
    pub unknown_0e: i16,
    /// Model bounding box: centre xyz, then half-extents xyz (verified against
    /// the vertex positions of pl0100).
    pub bounds: [f32; 6],
    pub vertex_groups: Vec<VertexGroup>,
    pub batches: Vec<Batch>,
    /// Four batch-data groups (meaning of each group: see docs).
    pub batch_data: [Vec<BatchData>; 4],
    pub bones: Vec<Bone>,
    /// Raw three-level id -> local-index table.
    pub bone_translate: Vec<i16>,
    /// Skinning palettes: local bone indices.
    pub bone_sets: Vec<Vec<u8>>,
    pub materials: Vec<Material>,
    pub textures: Vec<TextureRef>,
    pub meshes: Vec<Mesh>,
}

struct R<'a>(&'a [u8]);

impl<'a> R<'a> {
    fn u32(&self, o: usize) -> Result<u32> {
        Ok(LE::read_u32(slice(self.0, o, 4)?))
    }
    fn i32(&self, o: usize) -> Result<i32> {
        Ok(LE::read_i32(slice(self.0, o, 4)?))
    }
    fn u16(&self, o: usize) -> Result<u16> {
        Ok(LE::read_u16(slice(self.0, o, 2)?))
    }
    fn i16(&self, o: usize) -> Result<i16> {
        Ok(LE::read_i16(slice(self.0, o, 2)?))
    }
    fn f32(&self, o: usize) -> Result<f32> {
        Ok(LE::read_f32(slice(self.0, o, 4)?))
    }
    fn vec3(&self, o: usize) -> Result<[f32; 3]> {
        Ok([self.f32(o)?, self.f32(o + 4)?, self.f32(o + 8)?])
    }
    fn cstr(&self, o: usize) -> Result<String> {
        let s = self.0.get(o..).ok_or(Error::Eof(o))?;
        let end = s.iter().position(|&b| b == 0).ok_or(Error::Eof(o))?;
        Ok(String::from_utf8_lossy(&s[..end]).into_owned())
    }
    fn u16s(&self, o: usize, n: usize) -> Result<Vec<u16>> {
        Ok(slice(self.0, o, n * 2)?.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect())
    }
    /// Guard against absurd counts before allocating.
    fn count(&self, n: u32, elem: usize) -> Result<usize> {
        let n = n as usize;
        if n.saturating_mul(elem) > self.0.len() {
            return Err(Error::Invalid(format!("WMB4: count {n} x {elem} exceeds file size")));
        }
        Ok(n)
    }
}

/// IEEE 754 binary16 -> f32.
pub fn f16_to_f32(h: u16) -> f32 {
    let sign = ((h >> 15) as u32) << 31;
    let exp = ((h >> 10) & 0x1F) as u32;
    let man = (h & 0x3FF) as u32;
    let bits = match (exp, man) {
        (0, 0) => sign,
        (0, m) => {
            // subnormal: renormalise
            let mut e = 127 - 15 + 1;
            let mut m = m;
            while m & 0x400 == 0 {
                m <<= 1;
                e -= 1;
            }
            sign | (e << 23) | ((m & 0x3FF) << 13)
        }
        (0x1F, m) => sign | 0x7F80_0000 | (m << 13),
        (e, m) => sign | ((e + 127 - 15) << 23) | (m << 13),
    };
    f32::from_bits(bits)
}

/// Packed normal: x 11 bits, y 11 bits, z 10 bits, two's complement.
pub fn unpack_normal(v: u32) -> [f32; 3] {
    let sx = |val: u32, bits: u32| -> f32 {
        let shift = 32 - bits;
        let s = ((val << shift) as i32) >> shift;
        s as f32 / ((1u32 << (bits - 1)) - 1) as f32
    };
    [sx(v & 0x7FF, 11), sx((v >> 11) & 0x7FF, 11), sx(v >> 22, 10)]
}

fn unpack_snorm8(b: u8) -> f32 {
    (b as f32 - 127.0) / 127.0
}

fn read_attr(v: &mut Vertex, a: Attr, b: &[u8]) {
    match a {
        Attr::Position => {
            v.position = [LE::read_f32(b), LE::read_f32(&b[4..]), LE::read_f32(&b[8..])];
        }
        Attr::Uv => v.uv = [f16_to_f32(LE::read_u16(b)), f16_to_f32(LE::read_u16(&b[2..]))],
        Attr::Uv2 => v.uv2 = [f16_to_f32(LE::read_u16(b)), f16_to_f32(LE::read_u16(&b[2..]))],
        Attr::Normal => v.normal = unpack_normal(LE::read_u32(b)),
        Attr::Tangent => v.tangent = [b[0], b[1], b[2], b[3]].map(unpack_snorm8),
        Attr::BoneIndices => v.bone_indices = [b[0], b[1], b[2], b[3]],
        Attr::BoneWeights => v.bone_weights = [b[0], b[1], b[2], b[3]].map(|x| x as f32 / 255.0),
        Attr::Color => v.color = [b[0], b[1], b[2], b[3]],
    }
}

fn read_stream(data: &[u8], off: usize, n: usize, attrs: &[Attr], out: &mut [Vertex]) -> Result<()> {
    let stride: usize = attrs.iter().map(|a| a.size()).sum();
    let buf = slice(data, off, n * stride)?;
    for (v, raw) in out.iter_mut().zip(buf.chunks_exact(stride)) {
        let mut p = 0;
        for &a in attrs {
            read_attr(v, a, &raw[p..]);
            p += a.size();
        }
    }
    Ok(())
}

impl Wmb {
    pub fn parse(data: &[u8]) -> Result<Self> {
        check_magic(data, b"WMB4", "WMB4")?;
        let r = R(data);
        let vertex_format = r.u32(0x08)?;
        let layout = VertexLayout::from_flags(vertex_format)?;
        let mut bounds = [0f32; 6];
        for (i, b) in bounds.iter_mut().enumerate() {
            *b = r.f32(0x10 + i * 4)?;
        }
        let h = |i: usize| r.u32(0x28 + i * 4);
        let (o_vg, n_vg) = (h(0)?, h(1)?);
        let (o_batch, n_batch) = (h(2)?, h(3)?);
        let o_bdesc = h(4)?;
        let (o_bones, n_bones) = (h(5)?, h(6)?);
        let (o_btt, sz_btt) = (h(7)?, h(8)?);
        let (o_bsets, n_bsets) = (h(9)?, h(10)?);
        let (o_mats, n_mats) = (h(11)?, h(12)?);
        let (o_tex, n_tex) = (h(13)?, h(14)?);
        let (o_mesh, n_mesh) = (h(15)?, h(16)?);

        // Vertex groups: 7 x u32 each.
        let mut vertex_groups = Vec::new();
        if o_vg != 0 {
            for i in 0..r.count(n_vg, 0x1C)? {
                let b = o_vg as usize + i * 0x1C;
                let o_v = r.u32(b)? as usize;
                let o_ex = r.u32(b + 4)? as usize;
                let unknown = [r.u32(b + 8)?, r.u32(b + 12)?];
                let nv = r.count(r.u32(b + 16)?, 4)?;
                let o_i = r.u32(b + 20)? as usize;
                let ni = r.count(r.u32(b + 24)?, 2)?;
                let mut vertices = vec![Vertex::default(); nv];
                read_stream(data, o_v, nv, &layout.main, &mut vertices)?;
                if !layout.extra.is_empty() && nv > 0 {
                    if o_ex == 0 {
                        return Err(Error::Invalid("WMB4: format needs an extra vertex buffer".into()));
                    }
                    read_stream(data, o_ex, nv, &layout.extra, &mut vertices)?;
                }
                let indices = slice(data, o_i, ni * 2)?.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c) as u32).collect();
                vertex_groups.push(VertexGroup { vertices, indices, unknown });
            }
        }

        let mut batches = Vec::new();
        if o_batch != 0 {
            for i in 0..r.count(n_batch, 0x14)? {
                let b = o_batch as usize + i * 0x14;
                let vs = r.i32(b + 4)?;
                let is = r.i32(b + 8)?;
                if vs < 0 || is < 0 {
                    return Err(Error::Invalid(format!("WMB4: batch {i} has negative start")));
                }
                batches.push(Batch {
                    vertex_group: r.u32(b)?,
                    vertex_start: vs as u32,
                    index_start: is as u32,
                    vertex_count: r.u32(b + 12)?,
                    index_count: r.u32(b + 16)?,
                });
            }
        }

        let mut batch_data: [Vec<BatchData>; 4] = Default::default();
        if o_bdesc != 0 {
            for (g, list) in batch_data.iter_mut().enumerate() {
                let o = r.u32(o_bdesc as usize + g * 8)? as usize;
                let n = r.count(r.u32(o_bdesc as usize + g * 8 + 4)?, 0x10)?;
                if o == 0 {
                    continue;
                }
                for i in 0..n {
                    let b = o + i * 0x10;
                    list.push(BatchData {
                        batch: r.u32(b)?,
                        mesh: r.u32(b + 4)?,
                        material: r.u16(b + 8)?,
                        bone_set: r.u16(b + 10)?,
                        unknown: r.u32(b + 12)?,
                    });
                }
            }
        }

        let mut bones = Vec::new();
        if o_bones != 0 {
            for i in 0..r.count(n_bones, 0x20)? {
                let b = o_bones as usize + i * 0x20;
                bones.push(Bone {
                    id: r.i16(b)?,
                    unknown_index: r.i16(b + 2)?,
                    parent: r.i16(b + 4)?,
                    unknown: r.i16(b + 6)?,
                    local_position: r.vec3(b + 8)?,
                    world_position: r.vec3(b + 20)?,
                });
            }
        }

        let bone_translate = if o_btt != 0 {
            slice(data, o_btt as usize, (sz_btt as usize) & !1)?.as_chunks::<2>().0.iter().map(|c| i16::from_le_bytes(*c)).collect()
        } else {
            Vec::new()
        };

        let mut bone_sets = Vec::new();
        if o_bsets != 0 {
            for i in 0..r.count(n_bsets, 8)? {
                let b = o_bsets as usize + i * 8;
                let o = r.u32(b)? as usize;
                let n = r.u32(b + 4)? as usize;
                bone_sets.push(slice(data, o, n)?.to_vec());
            }
        }

        let mut materials = Vec::new();
        if o_mats != 0 {
            for i in 0..r.count(n_mats, 0x18)? {
                let b = o_mats as usize + i * 0x18;
                let o_name = r.u32(b)? as usize;
                let o_t = r.u32(b + 4)? as usize;
                let unknown_a = r.u32(b + 8)?;
                let o_p = r.u32(b + 12)? as usize;
                let unknown_b = r.u16(b + 16)?;
                let n_t = r.u16(b + 18)? as usize;
                let unknown_c = r.u16(b + 20)?;
                let n_p = r.u16(b + 22)? as usize;
                let textures = (0..n_t)
                    .map(|k| Ok(MaterialTexture { slot: r.u32(o_t + k * 8)?, texture: r.u32(o_t + k * 8 + 4)? }))
                    .collect::<Result<_>>()?;
                let parameters = if o_p != 0 {
                    slice(data, o_p, n_p * 4)?.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect()
                } else {
                    Vec::new()
                };
                materials.push(Material {
                    shader_name: r.cstr(o_name)?,
                    textures,
                    parameters,
                    unknown_a,
                    unknown_b,
                    unknown_c,
                });
            }
        }

        let mut textures = Vec::new();
        if o_tex != 0 {
            for i in 0..r.count(n_tex, 8)? {
                let b = o_tex as usize + i * 8;
                textures.push(TextureRef { flags: r.u32(b)?, id: r.u32(b + 4)? });
            }
        }

        let mut meshes = Vec::new();
        if o_mesh != 0 {
            for i in 0..r.count(n_mesh, 0x44)? {
                let b = o_mesh as usize + i * 0x44;
                let mut mb = [0f32; 6];
                for (k, v) in mb.iter_mut().enumerate() {
                    *v = r.f32(b + 4 + k * 4)?;
                }
                let mut batch_lists: [Vec<u16>; 4] = Default::default();
                for (g, l) in batch_lists.iter_mut().enumerate() {
                    let o = r.u32(b + 0x1C + g * 8)? as usize;
                    let n = r.u32(b + 0x20 + g * 8)? as usize;
                    if o != 0 {
                        *l = r.u16s(o, n)?;
                    }
                }
                let o_m = r.u32(b + 0x3C)? as usize;
                let n_m = r.u32(b + 0x40)? as usize;
                meshes.push(Mesh {
                    name: r.cstr(r.u32(b)? as usize)?,
                    bounds: mb,
                    batch_lists,
                    materials: if o_m != 0 { r.u16s(o_m, n_m)? } else { Vec::new() },
                });
            }
        }

        Ok(Wmb {
            vertex_format,
            layout,
            unknown_04: r.u32(0x04)?,
            unknown_0c: r.u16(0x0C)?,
            unknown_0e: r.i16(0x0E)?,
            bounds,
            vertex_groups,
            batches,
            batch_data,
            bones,
            bone_translate,
            bone_sets,
            materials,
            textures,
            meshes,
        })
    }

    /// Resolves a global bone id to a local bone index through the
    /// three-level translate table (4 bits per level: id >> 8, (id >> 4) & 0xF,
    /// id & 0xF; each non-negative entry is the offset of the next level).
    pub fn bone_by_id(&self, id: i16) -> Option<usize> {
        let t = &self.bone_translate;
        let id = id as u16 as usize;
        if id >> 12 != 0 {
            return None;
        }
        let l1 = *t.get(id >> 8)?;
        if l1 < 0 {
            return None;
        }
        let l2 = *t.get(l1 as usize + ((id >> 4) & 0xF))?;
        if l2 < 0 {
            return None;
        }
        let l3 = *t.get(l2 as usize + (id & 0xF))?;
        (l3 >= 0 && (l3 as usize) < self.bones.len()).then_some(l3 as usize)
    }

    /// Total vertex count over all vertex groups.
    pub fn vertex_count(&self) -> usize {
        self.vertex_groups.iter().map(|g| g.vertices.len()).sum()
    }

    /// Raw indices of a batch (relative to `b.vertex_start`).
    pub fn batch_indices(&self, b: &Batch) -> Option<&[u32]> {
        let g = self.vertex_groups.get(b.vertex_group as usize)?;
        g.indices.get(b.index_start as usize..(b.index_start as usize + b.index_count as usize))
    }

    /// Vertices of a batch; `batch_indices` index into this slice.
    pub fn batch_vertices(&self, b: &Batch) -> Option<&[Vertex]> {
        let g = self.vertex_groups.get(b.vertex_group as usize)?;
        g.vertices.get(b.vertex_start as usize..(b.vertex_start as usize + b.vertex_count as usize))
    }

    /// Checks cross-references (counts, ranges); returns a list of problems.
    pub fn validate(&self) -> Vec<String> {
        let mut p = Vec::new();
        for (i, b) in self.batches.iter().enumerate() {
            if self.vertex_groups.get(b.vertex_group as usize).is_none() {
                p.push(format!("batch {i}: bad vertex group {}", b.vertex_group));
                continue;
            }
            if b.index_count % 3 != 0 {
                p.push(format!("batch {i}: index count {} not a triangle list", b.index_count));
            }
            if self.batch_vertices(b).is_none() {
                p.push(format!("batch {i}: vertex range out of bounds"));
            }
            match self.batch_indices(b) {
                None => p.push(format!("batch {i}: index range out of bounds")),
                Some(ix) => {
                    if let Some(&m) = ix.iter().max() {
                        if m >= b.vertex_count {
                            p.push(format!("batch {i}: index {m} >= batch vertex count {}", b.vertex_count));
                        }
                    }
                }
            }
        }
        for (gi, grp) in self.batch_data.iter().enumerate() {
            for (i, d) in grp.iter().enumerate() {
                if d.batch as usize >= self.batches.len() {
                    p.push(format!("batch data {gi}/{i}: bad batch {}", d.batch));
                }
                if d.mesh as usize >= self.meshes.len() {
                    p.push(format!("batch data {gi}/{i}: bad mesh {}", d.mesh));
                }
                if d.material as usize >= self.materials.len() {
                    p.push(format!("batch data {gi}/{i}: bad material {}", d.material));
                }
                if d.bone_set != 0xFFFF && d.bone_set as usize >= self.bone_sets.len() {
                    p.push(format!("batch data {gi}/{i}: bad bone set {}", d.bone_set));
                }
            }
        }
        for (i, b) in self.bones.iter().enumerate() {
            if b.parent >= 0 && b.parent as usize >= self.bones.len() {
                p.push(format!("bone {i}: bad parent {}", b.parent));
            }
        }
        for (i, s) in self.bone_sets.iter().enumerate() {
            // 0xFF entries are unused palette slots (seen in em0701/em0801).
            if let Some(&m) = s.iter().filter(|&&x| x != 0xFF).max() {
                if m as usize >= self.bones.len() {
                    p.push(format!("bone set {i}: bone {m} >= {}", self.bones.len()));
                }
            }
        }
        for (i, m) in self.materials.iter().enumerate() {
            for t in &m.textures {
                if t.texture as usize >= self.textures.len() {
                    p.push(format!("material {i}: bad texture index {}", t.texture));
                }
            }
        }
        for (i, m) in self.meshes.iter().enumerate() {
            for (g, l) in m.batch_lists.iter().enumerate() {
                for &e in l {
                    match self.batch_data[g].get(e as usize) {
                        None => p.push(format!("mesh {i}: bad batch-data ref {g}/{e}")),
                        Some(d) if d.mesh as usize != i => {
                            p.push(format!("mesh {i}: batch data {g}/{e} points to mesh {}", d.mesh))
                        }
                        _ => {}
                    }
                }
            }
            for &mi in &m.materials {
                if mi as usize >= self.materials.len() {
                    p.push(format!("mesh {i}: bad material {mi}"));
                }
            }
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_floats() {
        assert_eq!(f16_to_f32(0x3C00), 1.0);
        assert_eq!(f16_to_f32(0xC000), -2.0);
        assert_eq!(f16_to_f32(0x0000), 0.0);
        assert!((f16_to_f32(0x33BA) - 0.2408).abs() < 1e-3);
        assert_eq!(f16_to_f32(0x0001), 2f32.powi(-24));
    }

    #[test]
    fn packed_normals() {
        // +x max
        let n = unpack_normal(0x3FF);
        assert!((n[0] - 1.0).abs() < 1e-6 && n[1] == 0.0 && n[2] == 0.0);
        // -z max: 10-bit 0x201 = -511
        let n = unpack_normal(0x201 << 22);
        assert!((n[2] + 1.0).abs() < 1e-6);
    }

    #[test]
    fn layouts() {
        let l = VertexLayout::from_flags(0x10337).unwrap();
        assert_eq!(l.main_stride(), 32);
        assert_eq!(l.extra_stride(), 8);
        let l = VertexLayout::from_flags(0x10307).unwrap();
        assert_eq!(l.main_stride(), 32);
        assert!(l.extra.is_empty());
        let l = VertexLayout::from_flags(0x337).unwrap();
        assert_eq!((l.main_stride(), l.extra_stride()), (32, 8));
        let l = VertexLayout::from_flags(0x10107).unwrap();
        assert_eq!((l.main_stride(), l.extra_stride()), (28, 0));
        assert!(VertexLayout::from_flags(0x8).is_err());
    }
}
