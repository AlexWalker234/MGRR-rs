//! `cObj` (the model object base of every behaviour) helpers: destructor,
//! model creation and the file pick of the "load model" slot, the yaw to a
//! point, the factory init / shutdown (`0x009F88E0..0x00A008C0`).

/// Original: 0x009FAB30 (`cObj` class-info record, `DAT_01B7B380`).
pub const COBJ_CLASS: u32 = 0x01B7_B380;

/// The engine calls of the `cObj` destructor.
pub trait CObjTeardown {
    /// `+0x514` (a live child that should have been released).
    fn live_514(&self) -> bool;
    /// The `DAT_0165BED8` warning.
    fn warn_live(&mut self);
    /// `0x00E04180` on the `cXmlBinary` member `+0x4F4`.
    fn xml_free(&mut self);
    /// `0x00A19540` (the model base).
    fn model_free(&mut self);
    fn free(&mut self);
}

/// Original: 0x009F88E0 (`cObj` destructor), 0x009FD1E0 (its deleting form,
/// frees when bit 0 of `flags`): warns when `+0x514` is still set, frees the
/// `cXmlBinary` member, then the model base.
pub fn cobj_dtor(o: &mut dyn CObjTeardown, flags: Option<u8>) {
    if o.live_514() {
        o.warn_live();
    }
    o.xml_free();
    o.model_free();
    if flags.is_some_and(|f| f & 1 != 0) {
        o.free();
    }
}

/// Original: 0x009F8930 (thunk of `0x00DE3540`, the pair store).
pub fn pair_store(store: impl FnOnce()) {
    store();
}

/// Original: 0x009F8A60 (draw set-up: `0x00A19180(self, +0x518)`).
pub fn draw_setup(w518: u32, setup: impl FnOnce(u32)) {
    setup(w518);
}

/// A D3DX row-major matrix as `cObj` keeps it at `+0xF0` (rows 0..2 the
/// rotation, row 3 the translation).
pub type Rows = [[f32; 4]; 4];

fn transform_normal(v: [f32; 3], m: &Rows) -> [f32; 3] {
    let mut o = [0.0; 3];
    for (i, oi) in o.iter_mut().enumerate() {
        *oi = v[0] * m[0][i] + v[1] * m[1][i] + v[2] * m[2][i];
    }
    o
}

/// Original: 0x009F8C60 (yaw from the object to a point): both the point
/// and the object's `+0x50` go through the matrix `+0xF0` (rotation then
/// the row-3 translation); the result is `atan2(dx, dz)` of the two.
pub fn yaw_to_point(m: &Rows, pos_50: [f32; 3], point: [f32; 3]) -> f32 {
    let a = transform_normal(point, m);
    let b = transform_normal(pos_50, m);
    let t = m[3];
    let dx = (a[0] + t[0]) - (b[0] + t[0]);
    let dz = (a[2] + t[2]) - (t[2] + b[2]);
    dx.atan2(dz)
}

/// Original: 0x009F9C10 (object factory init: `0x00E9CD30`, the slot word
/// −1; returns 1).
pub fn factory_init(slot: &mut i32, init: impl FnOnce()) -> u32 {
    init();
    *slot = -1;
    1
}

/// Original: 0x009F9C30 (object factory shutdown: the slot word −1, then
/// `0x00E9E750`).
pub fn factory_shutdown(slot: &mut i32, shutdown: impl FnOnce()) {
    *slot = -1;
    shutdown();
}

/// Flag 2 of `+0x4C0`: the dummy model is used.
pub const FLAG_DUMMY_MODEL: u32 = 2;
/// The object id without a model.
pub const NO_MODEL_ID: u32 = 0x70_0000;

/// The files the "load model" slot hands to the model build.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ModelFiles {
    pub wmb: u32,
    /// `.wtb`, else `.wtp` (second argument of `0x009FD350`).
    pub tex_b: u32,
    /// `.wta` when there is no `.wtb` (third argument).
    pub tex_a: u32,
    pub param: u32,
    pub cut_info: u32,
    /// The dummy `.wmb` was used (flag 2 of `+0x4C0`).
    pub dummy_wmb: bool,
}

/// The file pick of 0x00A00730 / 0x00A0076F: the object's `.wmb` /
/// `.wtb` / `.wta` / `.wtp` (`0x00DE44B0` by extension), `_param.bxm`
/// (`0x00DE4550`), `CutInfo.bxm` (`0x00DE4500`). Without a `.wtb` the
/// `.wta` + `.wtp` pair is used when both exist, else `dummy.wtb`, else
/// `dummy.wta` + `dummy.wtp`. Without a `.wmb` the existing `+0x49C`, else
/// `dummy.wmb`.
pub fn pick_model_files(by_ext: impl Fn(&str) -> u32, by_name: impl Fn(&str) -> u32, existing_49c: u32) -> ModelFiles {
    let wmb = by_ext(".wmb");
    let wtb = by_ext(".wtb");
    let wta = by_ext(".wta");
    let wtp = by_ext(".wtp");
    let param = by_name("_param.bxm");
    let cut_info = by_name("CutInfo.bxm");
    let (tex_b, tex_a) = if wtb != 0 {
        (wtb, 0)
    } else if wta != 0 && wtp != 0 {
        (wtp, wta)
    } else {
        let d = by_name("dummy.wtb");
        if d != 0 {
            (0, d)
        } else {
            (by_name("dummy.wtp"), by_name("dummy.wta"))
        }
    };
    let (wmb, dummy_wmb) = if wmb != 0 {
        (wmb, false)
    } else if existing_49c != 0 {
        (existing_49c, false)
    } else {
        (by_name("dummy.wmb"), true)
    };
    ModelFiles { wmb, tex_b, tex_a, param, cut_info, dummy_wmb }
}

/// Engine calls of the model creation.
pub trait CObjModel {
    fn id(&self) -> u32;
    /// `0x0092F750(id)` → `+0x4CC`, then vfunc +0x3C with its first word.
    fn bind_record(&mut self);
    fn flags_4c0(&mut self) -> &mut u32;
    /// `0x00A09C00(+0x494)`
    fn reset_494(&mut self);
    /// `0x00A19920(wmb, CutInfo)`: the model, 0 on failure.
    fn build_model(&mut self, wmb: u32, cut_info: u32) -> u32;
    /// `0x009FD350(model, tex_b, tex_a, param)`
    fn create_materials(&mut self, model: u32, tex_b: u32, tex_a: u32, param: u32) -> bool;
}

/// Original: 0x00A00730 (`cObj` +8 "load model"; 0x00A0076F is its second
/// entry after the record bind): id 0x700000 has no model; flag 2 is set
/// while the dummy `.wmb` is in use and cleared once the model builds.
pub fn load_model(o: &mut dyn CObjModel, files: impl FnOnce(&dyn CObjModel) -> ModelFiles) -> bool {
    o.bind_record();
    if o.id() == NO_MODEL_ID {
        return true;
    }
    let f = files(o);
    if f.dummy_wmb {
        *o.flags_4c0() |= FLAG_DUMMY_MODEL;
    }
    o.reset_494();
    let m = o.build_model(f.wmb, f.cut_info);
    if m == 0 {
        return false;
    }
    *o.flags_4c0() &= !FLAG_DUMMY_MODEL;
    o.create_materials(m, f.tex_b, f.tex_a, f.param)
}

/// Original: 0x009FD5E0 (model create from a resource): build
/// (`0x00A19920(res, p6)`), clear flag 2, the materials (`0x009FD350`).
pub fn model_from_resource(o: &mut dyn CObjModel, res: u32, tex_b: u32, tex_a: u32, param: u32, cut_info: u32) -> bool {
    let m = o.build_model(res, cut_info);
    if m == 0 {
        return false;
    }
    *o.flags_4c0() &= !FLAG_DUMMY_MODEL;
    o.create_materials(m, tex_b, tex_a, param)
}

/// Whether flag 0x400000 of `+0x364` is tested by id (`0x00A008C0`): always
/// when `+0x370` is set; else for class 0x20000 except 0x91 / 0x221 and
/// class 0x30000 except 0x90.
pub fn id_flag_test_applies(id: u32, w370: u32) -> bool {
    if w370 != 0 {
        return true;
    }
    match id & 0xF_0000 {
        0x2_0000 => !matches!(id & 0xFFFF, 0x91 | 0x221),
        0x3_0000 => id & 0xFFFF != 0x90,
        _ => false,
    }
}

/// Engine calls of 0x00A008C0 beyond the model ones.
pub trait CObjCreate: CObjModel {
    /// Vfunc +8 (the "load model" slot).
    fn load_model_slot(&mut self) -> bool;
    /// `0x009FD630(p6)`
    fn attach_6(&mut self, p6: u32);
    /// `0x009F8B80`, `0x009FD700` (only for the real model).
    fn model_setup(&mut self);
    fn w370(&self) -> u32;
    fn flags_364(&mut self) -> &mut u32;
    /// The seven id tables `0x00C13980..0x00C13AB0`.
    fn in_id_tables(&self, id: u32) -> bool;
    fn w51c(&mut self) -> &mut i32;
    /// `0x00A4AF90(1)`
    fn alloc_51c(&mut self) -> i32;
}

/// Original: 0x00A008C0 (`cObj` model create): from the "load model" slot
/// when `res` is 0, else the record bind and the materials on `res`. With
/// `p6` it attaches it (`0x009FD630`) and skips the set-up; otherwise the
/// set-up for a real model and flag 0x400000 of `+0x364` for ids in none of
/// the tables (when the test applies, see `id_flag_test_applies`). `+0x51C`
/// is allocated when −1. Returns false when a step fails.
pub fn create_model(o: &mut dyn CObjCreate, res: u32, tex_b: u32, tex_a: u32, param: u32, p6: u32) -> bool {
    if res == 0 {
        if !o.load_model_slot() {
            return false;
        }
    } else {
        o.bind_record();
        if !o.create_materials(res, tex_b, tex_a, param) {
            return false;
        }
        if p6 != 0 {
            o.attach_6(p6);
        }
    }
    if p6 == 0 {
        if *o.flags_4c0() & FLAG_DUMMY_MODEL == 0 {
            o.model_setup();
        }
        let id = o.id();
        let set = id_flag_test_applies(id, o.w370()) && !o.in_id_tables(id);
        if set {
            *o.flags_364() |= 0x40_0000;
        } else {
            *o.flags_364() &= !0x40_0000;
        }
    }
    if *o.w51c() == -1 {
        let v = o.alloc_51c();
        *o.w51c() = v;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaw_identity() {
        let m: Rows = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [5.0, 0.0, 5.0, 1.0]];
        let y = yaw_to_point(&m, [0.0; 3], [1.0, 0.0, 0.0]);
        assert!((y - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
    }

    #[test]
    fn file_pick() {
        let f = pick_model_files(|e| if e == ".wta" { 3 } else { 0 }, |n| if n == "dummy.wtb" { 0 } else { 9 }, 0);
        assert_eq!((f.tex_b, f.tex_a, f.wmb, f.dummy_wmb), (9, 9, 9, true));
        let f = pick_model_files(|e| if e == ".wta" || e == ".wtp" { 4 } else { 0 }, |_| 7, 5);
        assert_eq!((f.tex_b, f.tex_a, f.wmb, f.dummy_wmb), (4, 4, 5, false));
    }

    #[test]
    fn id_test() {
        assert!(id_flag_test_applies(0x20010, 0));
        assert!(!id_flag_test_applies(0x20091, 0));
        assert!(!id_flag_test_applies(0x30090, 0));
        assert!(!id_flag_test_applies(0x10010, 0));
        assert!(id_flag_test_applies(0x10010, 1));
    }
}
