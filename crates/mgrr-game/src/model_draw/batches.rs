//! Model draw batches, material flag passes, the bone palette block and the
//! per-frame render inputs (`0x00A0AF60`..`0x00A0E470`, functions.md a0 pass).
//!
//! The model object is modelled by [`ModelBatches`]: only the fields these
//! functions read or write. Pointers into the exe heap become indices; calls
//! into replaced subsystems (D3D9 occlusion queries `0x00F9F540` /
//! `0x00F9A1D0` / `0x00F9A310`, render queue `0x00A212C0`, D3D9 textures,
//! resource release `0x00A06520`, bone-set lookup `0x00DD3580`, error report
//! `0x00DD5650`) are passed in as closures / traits.

#![allow(dead_code)]

/// `+0x364` model flag: occlusion queries were issued last frame.
pub const MF_QUERIES: u32 = 0x100;
/// `+0x364` model flag: the model casts a shadow (second batch pass on LOD 3).
pub const MF_SHADOW: u32 = 0x1;
/// `+0x364` model flag: ignore the per-model colour table row.
pub const MF_NO_COLOR_ROW: u32 = 0x800_0000;

/// One 0x10-byte mesh record of a LOD list (`wmb + 0x6C`, (ptr, count) per LOD).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MeshRecord {
    /// +0x00.
    pub w0: u32,
    /// +0x04 mesh group index (x0x70 into model `+0x320`).
    pub group: i32,
    /// +0x08 material index (x0x560 into model `+0x328`).
    pub material: u16,
    /// +0x0A.
    pub wa: u16,
    /// +0x0C.
    pub bc: u8,
    /// +0x0D enabled byte.
    pub enabled: u8,
}

/// The fields of a 0x70-byte mesh group these functions read.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GroupView {
    /// +0x10..+0x2C two source colours (RGBA, RGBA).
    pub color: [f32; 8],
    /// +0x38 flags (bit 0: coloured, bit 1: second pass, bit 2: drawn,
    /// bit 3: alt colour table, bit 4: keep second pass when opaque).
    pub flags: u32,
    /// +0x40..+0x5C the colours after alpha / table-row scaling.
    pub color_out: [f32; 8],
    /// +0x64.
    pub w64: i32,
    /// +0x68 first colour packed by `0x00A09090`.
    pub w68: i32,
    /// +0x6C second colour packed by `0x00A09090`.
    pub w6c: i32,
}

/// The fields of the material's shader record (`*(material + 0x470)`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ShaderView {
    pub w10: u32,
    pub w38: u32,
    pub w50: u32,
    pub w60: u32,
}

/// The fields of the material's setting record (`*(material + 0x490)`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SettingView {
    /// byte +0x1E.
    pub b1e: u8,
    /// +0x20.
    pub w20: u32,
}

/// The fields of a 0x560-byte material / batch these functions touch.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MaterialView {
    /// +0x460 (read as `*(material + 0xF0 + 0x370)` by the flush).
    pub w460: u32,
    /// +0x470 shader record.
    pub shader: ShaderView,
    /// +0x47C.
    pub w47c: u32,
    /// +0x490 setting record (null = `None`).
    pub setting: Option<SettingView>,
    /// +0x50C.
    pub w50c: u32,
    /// +0x510.
    pub w510: u32,
    /// +0x514.
    pub w514: i32,
    /// +0x51C flag word.
    pub flags: u32,
}

/// One 0x44-byte draw record of the table at model `+0x474`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DrawRecord {
    /// +0x00 material index (u16 widened).
    pub material: u32,
    /// +0x04 pass: 1 = main queue, 2 = second queue.
    pub pass: i32,
    /// +0x08 lit flag.
    pub lit: i32,
    /// +0x0C..+0x44 body filled by `0x00A0AD80`.
    pub body: [u32; 14],
}

impl DrawRecord {
    /// +0x34 occlusion query id (-1 = none).
    pub fn query_id(&self) -> i32 {
        self.body[(0x34 - 0xC) / 4] as i32
    }
}

/// The 0x34-byte batch builder `0x00A0AF60` keeps on its stack.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BatchBuilder {
    /// [0] group + 0x40 (as the group index).
    pub group: usize,
    /// [1] material + 0xF0 / [2] material + 0x470 (as the material index).
    pub material: usize,
    /// [3] group +0x64.
    pub w64: i32,
    /// [4] group +0x68.
    pub w68: i32,
    /// [5] group +0x6C.
    pub w6c: i32,
    /// +0x18 record material id.
    pub mat_id: u16,
    /// +0x1A record +0xA.
    pub wa: u16,
    /// [7] record byte +0xC.
    pub bc: u32,
    /// [8] record +0.
    pub w0: u32,
    /// [9] meshes merged into this batch.
    pub count: i32,
    /// [10] pass (0 none, 1 main, 2 second).
    pub pass: i32,
    /// [11] lit flag.
    pub lit: i32,
    /// [12] material +0x514 or -1.
    pub w514: i32,
}

/// D3D9 occlusion queries used by the record body fill (`0x00A0AD80`).
// DEVIATION: D3D9 query objects (0x00F9F540 create / 0x00F9A1D0 release) sit
// behind this trait; the wgpu backend supplies its own query ids.
pub trait QueryBackend {
    /// `FUN_00F9F540`: create a query, returning its id.
    fn create(&mut self) -> i32;
    /// `FUN_00F9A1D0(id)`: release a query.
    fn release(&mut self, id: i32);
}

/// Engine state and callees for one batch build (`0x00A0AF60`).
pub struct BuildEnv<'a> {
    /// `DAT_01DD9ED4`, read through [`e6b900`].
    pub dat_01dd9ed4: u32,
    pub dat_01b83d3c: u32,
    pub dat_01bea084: u32,
    /// Query create / release for [`record_body`].
    pub queries: &'a mut dyn QueryBackend,
    /// `FUN_00DD5650(&DAT_0165C710)`: table-full report.
    pub dd5650: &'a mut dyn FnMut(),
}

/// Original: 0x00E6B900 (returns 3 when `DAT_01DD9ED4` is set, else 1).
pub fn e6b900(dat_01dd9ed4: u32) -> i32 {
    if dat_01dd9ed4 != 0 {
        3
    } else {
        1
    }
}

/// The model fields the batch / palette functions use.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModelBatches {
    /// +0x198 LOD index.
    pub lod: i32,
    /// `*(wmb + 0x6C)`: per-LOD mesh record lists.
    pub lods: Vec<Vec<MeshRecord>>,
    /// +0x320 mesh groups (count +0x324).
    pub groups: Vec<GroupView>,
    /// +0x328 materials (count +0x32C).
    pub materials: Vec<MaterialView>,
    /// +0x338 colour table row.
    pub color_row: i32,
    /// +0x364 flags.
    pub flags: u32,
    /// Handle of the model's `+0x250` block (record body word 0).
    pub h250: u32,
    /// +0x450.
    pub w450: i32,
    /// +0x454 (upper bound for the record byte +0xC).
    pub w454: i32,
    /// +0x45C alpha.
    pub alpha: f32,
    /// byte +0x470.
    pub b470: u8,
    /// byte +0x472.
    pub b472: u8,
    /// +0x474 record table. The exe keeps the table between frames (only the
    /// count is reset), so slots, and the query ids in them, persist; the
    /// table must hold at least `capacity` slots, new slots with query -1.
    pub records: Vec<DrawRecord>,
    /// +0x478 records in use this frame.
    pub count: usize,
    /// +0x47C record capacity.
    pub capacity: i32,
    /// +0x484.
    pub w484: u32,
    /// +0x488.
    pub w488: u32,
}

/// Original: 0x00A0ACC0 (batch builder start). Ported here because
/// `0x00A0AF60` is its only caller; its own row lives in another area.
fn builder_start(
    b: &mut BatchBuilder,
    rec: &MeshRecord,
    mat_idx: usize,
    mat: &MaterialView,
    group_idx: usize,
    group: &GroupView,
    pass_on: bool,
    lit: i32,
) {
    b.group = group_idx;
    b.material = mat_idx;
    b.w68 = group.w68;
    b.w6c = group.w6c;
    b.w64 = group.w64;
    b.mat_id = rec.material;
    b.wa = rec.wa;
    b.bc = rec.bc as u32;
    b.w0 = rec.w0;
    b.count = 1;
    b.lit = lit;
    b.w514 = -1;
    if !pass_on {
        b.pass = 0;
        return;
    }
    b.pass = if mat.flags & 4 == 0 && group.flags & 2 == 0 { 1 } else { 2 };
    if b.pass == 2 || mat.flags & 0x40_0000 != 0 {
        b.w514 = mat.w514;
    }
}

impl ModelBatches {
    /// The records written this frame (`+0x474`, count `+0x478`).
    pub fn live(&self) -> &[DrawRecord] {
        &self.records[..self.count]
    }
}

/// Original: 0x00A0AD80 (fill a draw record body from the builder). With
/// `query` set the record keeps / creates an occlusion query and the model
/// gets [`MF_QUERIES`]; without it any query is released.
pub fn record_body(m: &mut ModelBatches, body: &mut [u32; 14], b: &BatchBuilder, query: bool, q: &mut dyn QueryBackend) {
    body[13] = m.flags & 0x800;
    body[0] = m.h250;
    body[1] = b.group as u32;
    body[2] = b.material as u32;
    body[3] = b.material as u32;
    body[4] = b.w64 as u32;
    body[5] = b.w514 as u32;
    let bc = b.bc as i32;
    body[9] = if bc < 0 || m.w454 < bc { u32::MAX } else { (bc - 1) as u32 };
    body[8] = (body[8] & 0xFFFF_0000) | b.wa as u32;
    body[6] = b.w0;
    body[7] = b.count as u32;
    body[11] = m.w450 as u32;
    body[12] = m.w454 as u32;
    if !query {
        if body[10] as i32 != -1 {
            q.release(body[10] as i32);
            body[10] = u32::MAX;
        }
        return;
    }
    if body[10] as i32 == -1 {
        body[10] = q.create() as u32;
    }
    m.flags |= MF_QUERIES;
}

/// Original: 0x00A0AE50 (batch builder flush). Ported here for the same
/// reason as [`builder_start`].
fn builder_flush(m: &mut ModelBatches, b: &mut BatchBuilder, emit: bool, env: &mut BuildEnv) {
    if b.count <= 0 {
        return;
    }
    if (m.count as i32) < m.capacity {
        let i = m.count;
        let mut rec = m.records[i];
        rec.material = b.mat_id as u32;
        rec.pass = b.pass;
        rec.lit = b.lit;
        let mut flag = false;
        if emit {
            flag = b.pass == 1;
            // builder[1] (material + 0xF0) is never null for a live material.
            if env.dat_01bea084 & 0x8_0000 != 0
                && m.materials.get(b.material).is_some_and(|mt| mt.w460 == 0)
            {
                flag = false;
            }
        }
        record_body(m, &mut rec.body, b, flag, env.queries);
        m.records[i] = rec;
        m.count += 1;
        b.count = 0;
        return;
    }
    (env.dd5650)();
    b.count = 0;
}

/// Original: 0x00A0AF60 (build draw batches for one LOD list). Consecutive
/// enabled meshes with the same material / group key merge into one record.
pub fn build_batches(m: &mut ModelBatches, lod: i32, pass_on: bool, lit_req: i32, emit: bool, env: &mut BuildEnv) {
    let list = m.lods.get(lod as usize).cloned().unwrap_or_default();
    let mut b = BatchBuilder::default();
    for rec in &list {
        let gi = rec.group as usize;
        let mi = rec.material as usize;
        let group = m.groups[gi];
        let mat = m.materials[mi];
        if rec.enabled == 0 || group.flags & 4 == 0 {
            builder_flush(m, &mut b, emit, env);
            continue;
        }
        let mut lit = lit_req;
        if mat.w47c == 0
            || mat.flags & 0x80_0000 == 0
            || (mat.shader.w10 != 0 && e6b900(env.dat_01dd9ed4) == 3 && env.dat_01b83d3c & 0x40 == 0)
        {
            lit = 0;
        }
        if !pass_on && lit == 0 {
            builder_flush(m, &mut b, emit, env);
            continue;
        }
        let same = b.count >= 1
            && b.mat_id == rec.material
            && b.wa == rec.wa
            && b.bc == rec.bc as u32
            && b.w68 == group.w68
            && b.w6c == group.w6c
            && b.w64 == group.w64;
        if same {
            b.count += 1;
        } else {
            builder_flush(m, &mut b, emit, env);
            builder_start(&mut b, rec, mi, &mat, gi, &group, pass_on, lit);
        }
    }
    builder_flush(m, &mut b, emit, env);
}

/// Original: 0x00A0B2D0 (read back last frame's occlusion queries).
/// `f9a310(&mut result, id)` is the D3D9 query read (`FUN_00F9A310`).
pub fn read_queries(m: &mut ModelBatches, mut p2: u32, mut f9a310: impl FnMut(&mut u32, i32) -> bool) {
    m.w484 = 1;
    m.w488 = 1;
    if m.flags & MF_QUERIES == 0 || p2 == 0 {
        return;
    }
    m.w484 = 0;
    m.w488 = 0;
    for r in &m.records[..m.count] {
        let id = r.query_id();
        if r.pass != 1 || id == -1 {
            continue;
        }
        if !f9a310(&mut p2, id) {
            p2 = 50;
            m.w484 = 1;
        } else if p2 != 0 {
            m.w484 = 1;
        }
        if p2 > 20 {
            m.w488 = 1;
        }
    }
}

/// Original: 0x00A0B370 (rebuild the frame's draw records).
pub fn frame_batches(
    m: &mut ModelBatches,
    p2: u32,
    dat_01be1f48: u32,
    f9a310: impl FnMut(&mut u32, i32) -> bool,
    env: &mut BuildEnv,
) {
    read_queries(m, p2, f9a310);
    m.flags &= !MF_QUERIES;
    let shadow = m.flags & MF_SHADOW != 0 && dat_01be1f48 == 0;
    m.count = 0;
    let pass_on = m.b470 == 0;
    let lit = (!(m.b472 >> 7) & 1) as i32;
    let lod = m.lod;
    if shadow {
        build_batches(m, lod, pass_on, 0, p2 != 0, env);
        build_batches(m, 3, false, lit, false, env);
        return;
    }
    build_batches(m, lod, pass_on, lit, p2 != 0, env);
}

/// Original: 0x00A0B420 (submit the records: pass 1 to `q1`, pass 2 to `q2`).
/// `a212c0(queue, p4, p5, record, 1)` is the render-queue insert.
pub fn submit_batches<Q: Copy, A: Copy, B: Copy>(
    m: &ModelBatches,
    q1: Q,
    q2: Q,
    p4: A,
    p5: B,
    mut a212c0: impl FnMut(Q, A, B, &DrawRecord, i32),
) {
    for r in m.live() {
        let q = match r.pass {
            1 => q1,
            2 => q2,
            _ => continue,
        };
        a212c0(q, p4, p5, r, 1);
    }
}

/// Original: 0x00A0B990 (set +0x50C on every material).
pub fn set_all_50c(m: &mut ModelBatches, v: u32) {
    for mt in &mut m.materials {
        mt.w50c = v;
    }
}

/// Original: 0x00A0B9D0 (set +0x510 on every material).
pub fn set_all_510(m: &mut ModelBatches, v: u32) {
    for mt in &mut m.materials {
        mt.w510 = v;
    }
}

/// Original: 0x00A0BA60 (toggle the lit flag 0x800000 on materials whose
/// setting has byte +0x1E bit 3).
pub fn set_lit_flag(m: &mut ModelBatches, on: bool) {
    for mt in &mut m.materials {
        if mt.setting.is_some_and(|s| s.b1e & 8 != 0) {
            if on {
                mt.flags |= 0x80_0000;
            } else {
                mt.flags &= !0x80_0000;
            }
        }
    }
}

/// Original: 0x00A0BC90 (any material shader with +0x50 set).
pub fn any_shader_50(m: &ModelBatches) -> bool {
    m.materials.iter().any(|mt| mt.shader.w50 != 0)
}

/// Original: 0x00A0BCE0 (any material shader with +0x38 set).
pub fn any_shader_38(m: &ModelBatches) -> bool {
    m.materials.iter().any(|mt| mt.shader.w38 != 0)
}

/// Original: 0x00A0BD30 (any material shader with +0x60 set).
pub fn any_shader_60(m: &ModelBatches) -> bool {
    m.materials.iter().any(|mt| mt.shader.w60 != 0)
}

/// Original: 0x00A0BF60 (set flag 0x40 (`which == 0`) or 0x80 on each
/// material whose setting +0x20 is non-zero, when `on`; clear it otherwise).
pub fn set_setting_flag(m: &mut ModelBatches, which: bool, on: bool) {
    for mt in &mut m.materials {
        // The exe dereferences +0x490 without a null check here.
        let b = on && mt.setting.is_some_and(|s| s.w20 != 0);
        let bit = if which { 0x80 } else { 0x40 };
        if b {
            mt.flags |= bit;
        } else {
            mt.flags &= !bit;
        }
    }
}

/// `x87 FISTP` (round half to even) of `v * 255`, kept as the low 32 bits.
fn color_byte(v: f32) -> u32 {
    ((v as f64 * 255.0).round_ties_even() as i64) as u32
}

/// `(((c1 | c0 << 8) << 8 | c2) << 8) | c3`; the bytes are not masked.
fn pack_color(c: &[f32]) -> u32 {
    (((color_byte(c[1]) | color_byte(c[0]) << 8) << 8 | color_byte(c[2])) << 8) | color_byte(c[3])
}

/// Original: 0x00A09090 (group colour set-up). `row` is the colour table
/// row (12 floats; +0x20..+0x2C scale the first colour), `alpha` scales the
/// second colour's alpha. Sets / clears the second-pass bit from the alphas.
pub fn group_color(g: &mut GroupView, row: Option<&[f32; 12]>, alpha: f32) {
    if g.flags & 1 == 0 {
        g.flags &= !6;
        return;
    }
    g.color_out = g.color;
    g.color_out[7] *= alpha;
    if let Some(r) = row {
        for k in 0..4 {
            g.color_out[k] *= r[8 + k];
        }
    }
    g.w68 = pack_color(&g.color_out[0..4]) as i32;
    g.w6c = pack_color(&g.color_out[4..8]) as i32;
    let (a1, a2) = (g.color_out[3], g.color_out[7]);
    if 0.01 < a1 && 0.01 < a2 {
        if 1.0 <= a1 && 1.0 <= a2 {
            if g.flags & 0x10 == 0 {
                g.flags = (g.flags & !2) | 4;
            } else {
                g.flags |= 2 | 4;
            }
        } else {
            g.flags |= 2 | 4;
        }
    } else {
        g.flags &= !6;
    }
}

/// Original: 0x00A0BFF0 (per-group colour set-up). `table` is the 0x30-byte
/// row colour table (`None` = null): groups with bit 3 use row 14 (+0x2A0),
/// the others the model's row (`+0x338`) unless [`MF_NO_COLOR_ROW`].
pub fn group_colors(m: &mut ModelBatches, table: Option<&[[f32; 12]]>) {
    let alpha = m.alpha;
    let (mut t1, mut t2) = (None, None);
    if let Some(t) = table {
        // The exe indexes the table without a bounds check.
        t1 = t.get(m.color_row as usize);
        t2 = t.get(0x2A0 / 0x30);
    }
    if m.flags & MF_NO_COLOR_ROW != 0 {
        t1 = None;
    }
    for g in &mut m.groups {
        let row = if g.flags & 8 != 0 { t2 } else { t1 };
        group_color(g, row, alpha);
    }
}

/// One palette texture object (0x4C bytes at entry `+0x10 + slot * 0x4C`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PaletteTex {
    /// +0x08 D3D9 texture handle (0 = not created).
    pub handle: u32,
}

/// One 0xA8-byte palette entry (block `+0x84`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PaletteEntry {
    /// +0x00 / +0x04 double-buffered bone matrices (n x 0x30).
    pub bufs: [Option<Vec<[u32; 12]>>; 2],
    /// +0x08 bone index list (null = `None`).
    pub bones: Option<Vec<u8>>,
    /// byte +0x0C bone count.
    pub n: u8,
    /// +0x10 / +0x5C palette textures.
    pub tex: [PaletteTex; 2],
}

/// The bone palette block of a model.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PaletteBlock {
    /// +0x80 bone matrices (0x30 each).
    pub mats: Vec<[u32; 12]>,
    /// +0x84 entries (null = `None`; count u16 +0x88 = len).
    pub entries: Option<Vec<PaletteEntry>>,
    /// u16 +0x8A matrix count.
    pub mat_count: u16,
    /// byte +0x8E current slot.
    pub cur: u8,
    /// byte +0x8F age.
    pub age: u8,
    /// +0x90 textures created this frame.
    pub created: u32,
}

impl PaletteBlock {
    fn count(&self) -> u16 {
        self.entries.as_ref().map_or(0, |e| e.len() as u16)
    }

    /// The slot drawn from: the previous one once the block is older than 1.
    fn draw_slot(&self) -> usize {
        if self.age > 1 {
            (self.cur.wrapping_sub(1) & 1) as usize
        } else {
            self.cur as usize
        }
    }
}

/// Original: 0x00A0C110 (allocate the two matrix buffers of one entry).
/// `dd3580(size)` is the heap allocation; false = out of memory.
pub fn palette_entry_init(p: &mut PaletteBlock, set: i16, bones: Vec<u8>, n: u8, mut dd3580: impl FnMut(u32) -> bool) -> bool {
    if set < 0 || set as i32 >= p.count() as i32 {
        return false;
    }
    let e = &mut p.entries.as_mut().unwrap()[set as usize];
    for i in 0..2 {
        if !dd3580(n as u32 * 0x30) {
            e.bufs[i] = None;
            return false;
        }
        e.bufs[i] = Some(vec![[0; 12]; n as usize]);
    }
    e.bones = Some(bones);
    e.n = n;
    true
}

/// Original: 0x00A0C1A0 (gather each entry's bone matrices into its current slot).
pub fn palette_gather(p: &mut PaletteBlock) {
    let cur = p.cur as usize;
    let mats = &p.mats;
    let Some(entries) = p.entries.as_mut() else { return };
    for e in entries {
        let (Some(bones), Some(buf)) = (e.bones.as_ref(), e.bufs.get_mut(cur).and_then(|b| b.as_mut())) else {
            continue;
        };
        for j in 0..e.n as usize {
            // Out-of-range indices read past the array in the exe; skipped here.
            if let (Some(&bi), Some(dst)) = (bones.get(j), buf.get_mut(j)) {
                if let Some(src) = mats.get(bi as usize) {
                    *dst = *src;
                }
            }
        }
    }
}

/// The 0x10-byte palette reference `0x00A0C240` writes.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PaletteRef {
    /// Entry whose buffers / bone list are referenced (`None` = all null).
    pub entry: Option<u16>,
    /// [0] buffer slot of this frame.
    pub cur_slot: u8,
    /// [1] buffer slot of the previous frame.
    pub prev_slot: u8,
    /// u16 +0xC matrix count.
    pub mat_count: u16,
    /// byte +0xE bone count.
    pub n: u8,
}

/// Original: 0x00A0C240 (palette reference for one entry).
pub fn palette_ref(p: &PaletteBlock, idx: u16) -> Option<PaletteRef> {
    if p.count() == 0 {
        return Some(PaletteRef::default());
    }
    if idx >= p.count() {
        return None;
    }
    let e = &p.entries.as_ref().unwrap()[idx as usize];
    Some(PaletteRef {
        entry: Some(idx),
        cur_slot: p.cur,
        prev_slot: p.draw_slot() as u8,
        mat_count: p.mat_count,
        n: e.n,
    })
}

/// Original: 0x00A0C2E0 (palette texture of one entry: `(entry, slot)`).
pub fn palette_texture(p: &PaletteBlock, idx: u16) -> Option<(u16, usize)> {
    let entries = p.entries.as_ref()?;
    if entries.is_empty() || idx as usize >= entries.len() {
        return None;
    }
    let slot = p.draw_slot();
    if entries[idx as usize].tex[slot].handle != 0 && p.created == 0 {
        return Some((idx, slot));
    }
    None
}

/// The D3D9 texture calls of the palette upload (render backend).
pub trait PaletteTexBackend {
    /// `FUN_00FA4DE0(tex, 0x40, 4, 4, 0)`: create the texture.
    fn create(&mut self, tex: &mut PaletteTex, w: u32, h: u32, fmt: u32, flags: u32);
    /// `FUN_00FA26B0`: release the texture.
    fn release(&mut self, tex: &mut PaletteTex);
    /// `FUN_00F974A0`: lock; returns the bits and the row pitch.
    fn lock(&mut self, tex: &PaletteTex) -> Option<(&mut [u8], usize)>;
    /// `FUN_00F97510`: unlock.
    fn unlock(&mut self, tex: &PaletteTex);
}

/// Shared body of `0x00A0C350` / `0x00A0C560`: create or release the palette
/// textures, then write the bone matrices of `slot` as 4 rows of float4
/// texels per bone (row r = column r of the 3x4 matrix, w = 0).
fn palette_upload(p: &mut PaletteBlock, slot: usize, dat_01bea084: u32, be: &mut dyn PaletteTexBackend) {
    let tex_on = dat_01bea084 >> 30 & 1 != 0;
    let Some(entries) = p.entries.as_mut() else { return };
    p.created = 0;
    for e in entries.iter_mut() {
        for t in &mut e.tex {
            if tex_on && t.handle == 0 {
                be.create(t, 0x40, 4, 4, 0);
                p.created = 1;
            }
        }
        if !tex_on {
            be.release(&mut e.tex[0]);
            be.release(&mut e.tex[1]);
        }
    }
    if !tex_on {
        return;
    }
    for e in entries.iter() {
        let tex = &e.tex[slot];
        let src = e.bufs[slot].as_deref();
        let locked = match be.lock(tex) {
            Some((bits, pitch)) if !bits.is_empty() => {
                for j in 0..e.n as usize {
                    // The exe reads the buffer unchecked; a null buffer would fault.
                    let Some(m) = src.and_then(|s| s.get(j)) else { break };
                    for r in 0..4 {
                        let texel = [m[r], m[r + 4], m[r + 8], 0];
                        let at = r * pitch + j * 0x10;
                        for (k, v) in texel.iter().enumerate() {
                            if let Some(d) = bits.get_mut(at + k * 4..at + k * 4 + 4) {
                                d.copy_from_slice(&v.to_le_bytes());
                            }
                        }
                    }
                }
                true
            }
            _ => false,
        };
        if locked {
            be.unlock(tex);
        }
    }
}

/// Original: 0x00A0C350 (upload the current slot's palette textures).
pub fn palette_upload_cur(p: &mut PaletteBlock, dat_01bea084: u32, be: &mut dyn PaletteTexBackend) {
    let slot = p.cur as usize;
    palette_upload(p, slot, dat_01bea084, be);
}

/// Original: 0x00A0C560 (upload the previous slot's palette textures).
pub fn palette_upload_prev(p: &mut PaletteBlock, dat_01bea084: u32, be: &mut dyn PaletteTexBackend) {
    let slot = (p.cur.wrapping_sub(1) & 1) as usize;
    palette_upload(p, slot, dat_01bea084, be);
}

/// Original: 0x00A0C7B0 (release a model's resource reference `+0xF8`).
/// `a06520` is `FUN_00A06520` with `this` = the reference.
pub fn release_resource_ref(model_f8: Option<u32>, a06520: impl FnOnce(u32)) {
    if let Some(r) = model_f8.filter(|&r| r != 0) {
        a06520(r);
    }
}

/// `&DAT_0189F930`.
pub const LIGHT_TABLE_ADDR: u32 = 0x0189_F930;
/// `&DAT_01F8E6E0`.
pub const TABLE_01F8E6E0_ADDR: u32 = 0x01F8_E6E0;

/// The 7-word render frame inputs `0x00A0DA20` fills (addresses).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FrameInputs {
    /// [0] current camera `DAT_01BEB8C0`.
    pub cam: u32,
    /// [1] second camera `DAT_01BE8E54`.
    pub cam2: u32,
    /// [2] second camera + 0x130 (0 when none).
    pub cam2_plane: u32,
    /// [3] camera + 0x2D0.
    pub cam_plane: u32,
    /// [4] `&DAT_0189F930`.
    pub lights: u32,
    /// [5] `DAT_01B83CE4`.
    pub w5: u32,
    /// [6] `&DAT_01F8E6E0`.
    pub table6: u32,
}

/// Original: 0x00A0DA20 (render frame inputs).
pub fn frame_inputs(cam: u32, cam2: u32, dat_01b83ce4: u32) -> FrameInputs {
    FrameInputs {
        cam,
        cam2,
        cam2_plane: if cam2 != 0 { cam2.wrapping_add(0x130) } else { 0 },
        cam_plane: cam.wrapping_add(0x2D0),
        lights: LIGHT_TABLE_ADDR,
        w5: dat_01b83ce4,
        table6: TABLE_01F8E6E0_ADDR,
    }
}

/// Original: 0x00A289A0 (any of the graphics object's `+0x35F0` /
/// `+0x35F4` / `+0x35F8` words or `DAT_01B84368` set).
pub fn a289a0(w35f0: u32, w35f4: u32, w35f8: u32, dat_01b84368: u32) -> bool {
    !(w35f4 == 0 && w35f0 == 0 && w35f8 == 0 && dat_01b84368 == 0)
}

/// Original: 0x00A0DE70 (frame flag word `DAT_01B7B39C`). `a289a0` is the
/// result of `FUN_00A289A0`.
pub fn frame_flags(a289a0: bool, dat_01be5550: u32, dat_01bea084: u32, dat_01bea060: u32) -> u32 {
    let mut f = 0u32;
    if a289a0 {
        f |= 0x8000_0000;
    }
    if dat_01be5550 != 0 {
        f |= 0x4000_0000;
    }
    if (dat_01bea084 as i32) < 0 {
        f |= 0x2000_0000;
    }
    if dat_01bea084 & 0x800_0000 != 0 || dat_01bea060 & 0x4A00_0400 != 0 {
        f |= 0x1000_0000;
    }
    f
}

/// One resolved WMB bone set (8 bytes at `+0x30`): absolute offset + count.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BoneSetRef {
    /// Offset into the WMB of the bone index list.
    pub offset: u32,
    /// Bone count (byte +4).
    pub count: u8,
}

/// Original: 0x00A0E470 (resolve the WMB bone set table, header `+0x4C`
/// offset / `+0x50` count). Returns `None` on allocation failure (exe: 0);
/// `Some(vec![])` when the WMB has no bone sets (exe leaves `+0x34` alone).
/// `dd3580(size)` is the heap allocation (size saturates to 0xFFFFFFFF).
pub fn resolve_bone_sets(wmb: &[u8], mut dd3580: impl FnMut(u32) -> bool) -> Option<Vec<BoneSetRef>> {
    let rd = |o: usize| wmb.get(o..o + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let n = rd(0x50) as i32;
    if n <= 0 {
        return Some(Vec::new());
    }
    let size = (n as u32).checked_mul(8).unwrap_or(u32::MAX);
    if !dd3580(size) {
        return None;
    }
    let base = rd(0x4C) as usize;
    let out = (0..n as usize)
        .map(|i| BoneSetRef {
            offset: rd(base + i * 8),
            count: wmb.get(base + i * 8 + 4).copied().unwrap_or(0),
        })
        .collect();
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mat() -> MaterialView {
        MaterialView { w47c: 1, flags: 0x80_0000, w460: 1, ..Default::default() }
    }

    fn model(recs: Vec<MeshRecord>) -> ModelBatches {
        ModelBatches {
            lods: vec![recs],
            groups: vec![GroupView { flags: 4, ..Default::default() }, GroupView { flags: 4 | 2, w64: 7, ..Default::default() }],
            materials: vec![mat(), MaterialView { w514: 9, ..mat() }],
            records: vec![empty_slot(); 16],
            capacity: 16,
            ..Default::default()
        }
    }

    fn empty_slot() -> DrawRecord {
        let mut r = DrawRecord::default();
        r.body[10] = u32::MAX;
        r
    }

    #[derive(Default)]
    struct Queries {
        next: i32,
        released: Vec<i32>,
    }

    impl QueryBackend for Queries {
        fn create(&mut self) -> i32 {
            self.next += 1;
            self.next
        }
        fn release(&mut self, id: i32) {
            self.released.push(id);
        }
    }

    fn run_q(m: &mut ModelBatches, lod: i32, pass_on: bool, lit: i32, q: &mut Queries) {
        let mut full = || {};
        let mut env = BuildEnv { dat_01dd9ed4: 0, dat_01b83d3c: 0, dat_01bea084: 0, queries: q, dd5650: &mut full };
        build_batches(m, lod, pass_on, lit, true, &mut env);
    }

    /// Per-record query flag, read back as "has a query id".
    fn run(m: &mut ModelBatches, lod: i32, pass_on: bool, lit: i32) -> Vec<bool> {
        run_q(m, lod, pass_on, lit, &mut Queries::default());
        m.live().iter().map(|r| r.query_id() != -1).collect()
    }

    #[test]
    fn batches_merge_equal_keys() {
        let r = MeshRecord { enabled: 1, ..Default::default() };
        let r2 = MeshRecord { enabled: 1, group: 1, material: 1, ..Default::default() };
        let mut m = model(vec![r, r, r2, MeshRecord { enabled: 0, ..r }, r]);
        let f = run(&mut m, 0, true, 1);
        assert_eq!(m.count, 3);
        assert_eq!((m.records[0].pass, m.records[0].lit), (1, 1));
        // group bit 1 -> second pass, which also takes material +0x514
        assert_eq!(m.records[1].pass, 2);
        assert_eq!(m.records[1].material, 1);
        assert_eq!(f, vec![true, false, true]);
    }

    #[test]
    fn unlit_without_pass_is_skipped() {
        let r = MeshRecord { enabled: 1, ..Default::default() };
        let mut m = model(vec![r]);
        m.materials[0].flags = 0;
        run(&mut m, 0, false, 1);
        assert_eq!(m.count, 0);
    }

    #[test]
    fn full_table_reports() {
        let r = MeshRecord { enabled: 1, ..Default::default() };
        let mut m = model(vec![r]);
        m.capacity = 0;
        let mut hits = 0;
        let mut q = Queries::default();
        let mut full = || hits += 1;
        let mut env = BuildEnv { dat_01dd9ed4: 0, dat_01b83d3c: 0, dat_01bea084: 0, queries: &mut q, dd5650: &mut full };
        build_batches(&mut m, 0, true, 0, false, &mut env);
        drop(env);
        assert_eq!(hits, 1);
    }

    #[test]
    fn queries_read_back() {
        let mut m = ModelBatches { flags: MF_QUERIES, ..Default::default() };
        let mut r = DrawRecord { pass: 1, ..Default::default() };
        r.body[10] = 5;
        m.records.push(r);
        m.count = 1;
        read_queries(&mut m, 1, |v, _| {
            *v = 30;
            true
        });
        assert_eq!((m.w484, m.w488), (1, 1));
        read_queries(&mut m, 1, |v, _| {
            *v = 0;
            true
        });
        assert_eq!((m.w484, m.w488), (0, 0));
        read_queries(&mut m, 1, |_, _| false);
        assert_eq!((m.w484, m.w488), (1, 1));
    }

    #[test]
    fn submit_routes_by_pass() {
        let mut m = ModelBatches::default();
        for p in [1, 2, 0] {
            m.records.push(DrawRecord { pass: p, ..Default::default() });
        }
        m.records.push(DrawRecord { pass: 1, ..Default::default() });
        m.count = 3;
        let mut qs = Vec::new();
        submit_batches(&m, 10u32, 20u32, 0u32, 0u32, |q, _, _, _, one| qs.push((q, one)));
        assert_eq!(qs, vec![(10, 1), (20, 1)]);
    }

    #[test]
    fn material_flag_passes() {
        let mut m = model(vec![]);
        m.materials[0].setting = Some(SettingView { b1e: 8, w20: 1 });
        set_lit_flag(&mut m, false);
        assert_eq!(m.materials[0].flags & 0x80_0000, 0);
        assert_ne!(m.materials[1].flags & 0x80_0000, 0);
        set_setting_flag(&mut m, true, true);
        assert_eq!(m.materials[0].flags & 0x80, 0x80);
        assert_eq!(m.materials[1].flags & 0x80, 0);
        m.materials[1].shader.w60 = 1;
        assert!(any_shader_60(&m) && !any_shader_50(&m));
    }

    #[test]
    fn group_colour_tables() {
        let mut m = model(vec![]);
        m.color_row = 2;
        m.alpha = 0.5;
        let c = [1.0, 1.0, 1.0, 1.0, 0.5, 0.25, 1.0, 1.0];
        m.groups = vec![
            GroupView { flags: 1 | 2, color: c, ..Default::default() },
            GroupView { flags: 1 | 8, color: c, ..Default::default() },
            GroupView { flags: 2 | 4, color: c, ..Default::default() },
        ];
        let mut table = vec![[1.0f32; 12]; 15];
        table[2][8] = 0.5;
        table[14][9] = 0.0;
        group_colors(&mut m, Some(&table));
        // row 2 halves component 0 (127.5 rounds to even 0x80); second alpha 0.5
        assert_eq!(m.groups[0].w68 as u32, 0x80FF_FFFF);
        assert_eq!(m.groups[0].w6c as u32, 0x8040_FF80);
        assert_eq!(m.groups[0].flags, 1 | 2 | 4);
        // row 14 zeroes component 1
        assert_eq!(m.groups[1].w68 as u32, 0xFF00_FFFF);
        // not coloured: bits 1, 2 cleared, colours untouched
        assert_eq!((m.groups[2].flags, m.groups[2].w68), (0, 0));
    }

    #[test]
    fn group_colour_opaque_and_clear() {
        let mut g = GroupView { flags: 1 | 2, color: [1.0; 8], ..Default::default() };
        group_color(&mut g, None, 1.0);
        assert_eq!(g.flags, 1 | 4);
        g.flags |= 0x10;
        group_color(&mut g, None, 1.0);
        assert_eq!(g.flags, 0x10 | 1 | 2 | 4);
        group_color(&mut g, None, 0.0);
        assert_eq!(g.flags, 0x10 | 1);
        // unmasked OR: a value above 1 spills into the next byte
        let mut h = GroupView { flags: 1, color: [0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 1.0], ..Default::default() };
        group_color(&mut h, None, 1.0);
        assert_eq!(h.w68, 0x1FE);
    }

    #[test]
    fn record_body_and_query_reuse() {
        let r = MeshRecord { enabled: 1, wa: 3, bc: 2, w0: 11, ..Default::default() };
        let mut m = model(vec![r, r]);
        m.w450 = 4;
        m.w454 = 5;
        m.flags = 0x800;
        let mut q = Queries::default();
        run_q(&mut m, 0, true, 1, &mut q);
        let b = m.live()[0].body;
        assert_eq!((b[7], b[8], b[9], b[6]), (2, 3, 1, 11));
        assert_eq!((b[11], b[12], b[13], b[10]), (4, 5, 0x800, 1));
        assert_ne!(m.flags & MF_QUERIES, 0);
        // second frame: the slot keeps its query id instead of creating one
        m.count = 0;
        run_q(&mut m, 0, true, 1, &mut q);
        assert_eq!((q.next, m.live()[0].query_id()), (1, 1));
        // without a query the id is released
        m.count = 0;
        m.materials[0].flags |= 4;
        m.groups[0].flags |= 2;
        run_q(&mut m, 0, true, 1, &mut q);
        assert_eq!((q.released.clone(), m.live()[0].query_id()), (vec![1], -1));
        // record byte above +0x454 -> -1
        m.lods[0][0].bc = 6;
        m.lods[0][1].bc = 6;
        m.count = 0;
        run_q(&mut m, 0, true, 1, &mut q);
        assert_eq!(m.live()[0].body[9], u32::MAX);
    }

    #[test]
    fn small_getters() {
        assert_eq!((e6b900(0), e6b900(7)), (1, 3));
        assert!(!a289a0(0, 0, 0, 0));
        assert!(a289a0(0, 0, 0, 1) && a289a0(0, 1, 0, 0));
    }

    fn palette() -> PaletteBlock {
        let mut mats = vec![[0u32; 12]; 3];
        for (i, m) in mats.iter_mut().enumerate() {
            for (k, v) in m.iter_mut().enumerate() {
                *v = (i * 100 + k) as u32;
            }
        }
        PaletteBlock { mats, entries: Some(vec![PaletteEntry::default()]), mat_count: 3, ..Default::default() }
    }

    #[test]
    fn palette_init_gather_ref() {
        let mut p = palette();
        assert!(!palette_entry_init(&mut p, 1, vec![], 0, |_| true));
        assert!(palette_entry_init(&mut p, 0, vec![2, 0], 2, |_| true));
        palette_gather(&mut p);
        let e = &p.entries.as_ref().unwrap()[0];
        assert_eq!(e.bufs[0].as_ref().unwrap()[0][1], 201);
        assert_eq!(e.bufs[0].as_ref().unwrap()[1][1], 1);
        p.cur = 1;
        p.age = 2;
        let r = palette_ref(&p, 0).unwrap();
        assert_eq!((r.cur_slot, r.prev_slot, r.mat_count, r.n), (1, 0, 3, 2));
        assert!(palette_ref(&p, 1).is_none());
    }

    struct Tex {
        bits: Vec<u8>,
        made: u32,
    }

    impl PaletteTexBackend for Tex {
        fn create(&mut self, t: &mut PaletteTex, _: u32, _: u32, _: u32, _: u32) {
            self.made += 1;
            t.handle = self.made;
        }
        fn release(&mut self, t: &mut PaletteTex) {
            t.handle = 0;
        }
        fn lock(&mut self, _: &PaletteTex) -> Option<(&mut [u8], usize)> {
            Some((&mut self.bits, 0x400))
        }
        fn unlock(&mut self, _: &PaletteTex) {}
    }

    #[test]
    fn palette_texels_transpose() {
        let mut p = palette();
        palette_entry_init(&mut p, 0, vec![1], 1, |_| true);
        palette_gather(&mut p);
        let mut be = Tex { bits: vec![0; 0x1000], made: 0 };
        palette_upload_cur(&mut p, 1 << 30, &mut be);
        assert_eq!((be.made, p.created), (2, 1));
        assert!(palette_texture(&p, 0).is_none());
        let rd = |o: usize| u32::from_le_bytes(be.bits[o..o + 4].try_into().unwrap());
        // row 1 = (m[1], m[5], m[9], 0) of bone 1
        assert_eq!([rd(0x400), rd(0x404), rd(0x408), rd(0x40C)], [101, 105, 109, 0]);
        palette_upload_cur(&mut p, 0, &mut be);
        assert_eq!(p.entries.as_ref().unwrap()[0].tex[0].handle, 0);
    }

    #[test]
    fn frame_words() {
        let f = frame_inputs(0x1000, 0, 7);
        assert_eq!((f.cam_plane, f.cam2_plane, f.lights), (0x12D0, 0, LIGHT_TABLE_ADDR));
        assert_eq!(frame_flags(true, 0, 0x8000_0000, 0x400), 0xB000_0000);
    }

    #[test]
    fn bone_sets_resolve() {
        let mut w = vec![0u8; 0x70];
        w[0x4C..0x50].copy_from_slice(&0x60u32.to_le_bytes());
        w[0x50..0x54].copy_from_slice(&2u32.to_le_bytes());
        w[0x60..0x64].copy_from_slice(&0x100u32.to_le_bytes());
        w[0x64] = 5;
        w[0x68] = 0x20;
        w[0x6C] = 3;
        let s = resolve_bone_sets(&w, |sz| sz == 16).unwrap();
        assert_eq!(s, vec![BoneSetRef { offset: 0x100, count: 5 }, BoneSetRef { offset: 0x20, count: 3 }]);
        assert!(resolve_bone_sets(&w, |_| false).is_none());
    }
}
