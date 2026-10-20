//! The game's lighting / fog / filter settings of a `.gad` `<Work>` block,
//! as the shader constants need them (`docs/re/shaders.md`).
//!
//! Directional light `i` (`m_DirAng[i]` = polar angle from +Y, azimuth, in
//! degrees) points **towards** the light: `(sin az · sin el, cos el,
//! cos az · sin el)`. Original: the light manager update `0x00A40E10`
//! (degrees × 0.0174532924; an angle of exactly 0 becomes 0.01°, 180 becomes
//! 179.9°), colours are premultiplied by their alpha there too.

use anyhow::{anyhow, Result};
use glam::{Vec3, Vec4};
use mgrr_formats::bxm::{Bxm, Node};

/// Six per-category scales (`m_scale`): which kinds of objects a light,
/// ambient or specular term applies to and how strongly.
pub type ApplyScale = [f32; 6];

#[derive(Debug, Clone, PartialEq)]
pub struct DirLight {
    /// (polar angle from +Y, azimuth) in degrees.
    pub angles: [f32; 2],
    /// rgb, a = intensity (premultiplied by the engine).
    pub color: Vec4,
    pub apply_flag: u32,
    pub apply_scale: ApplyScale,
    pub spec_rate: f32,
    pub spec_apply_scale: ApplyScale,
    /// `m_DirCubeRate` (indexed by an object's cube index, `0x00FAC7D0`).
    pub cube_rate: f32,
    /// `m_CubeApplyScale`.
    pub cube_apply_scale: ApplyScale,
}

impl DirLight {
    /// World-space direction towards the light (original `0x00A40E10`).
    pub fn direction(&self) -> Vec3 {
        const DEG: f32 = 0.017_453_292;
        let el = if self.angles[0] == 0.0 {
            0.000_174_532_92
        } else if self.angles[0] == 180.0 {
            3.139_847_3
        } else {
            self.angles[0] * DEG
        };
        let az = self.angles[1] * DEG;
        Vec3::new(az.sin() * el.sin(), el.cos(), az.cos() * el.sin())
    }

    /// rgb × intensity.
    pub fn premultiplied(&self) -> Vec3 {
        self.color.truncate() * self.color.w
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ambient {
    pub color: Vec4,
    pub apply_flag: u32,
    pub apply_scale: ApplyScale,
}

impl Ambient {
    pub fn premultiplied(&self) -> Vec3 {
        self.color.truncate() * self.color.w
    }
}

/// One `m_RoomLightWork` entry (32 per Work; GAD struct offsets from the
/// exe's copy into the light pool, `0x00A380B0`): `+0x04` `m_flag` (bit 0
/// on, bit 1 off), `+0x08` `m_priority`, `+0x10` `m_pos`, `+0x20` `m_color`
/// (rgb, a = intensity), `+0x30` `m_distance[4]`, `+0x40` `m_DirAng`,
/// `+0x58` `m_group`, `+0x59` `m_applyFlag` (category mask), `+0x5A`
/// `m_lightType`, `+0x5C` `m_lightOptionFlag`, `+0x60` `m_effectiveDist`,
/// `+0x68` `m_applyScale.m_scale[6]`, `+0x80` / `+0x84` `m_anmParam`.
#[derive(Debug, Clone, PartialEq)]
pub struct RoomLight {
    pub flag: u32,
    pub priority: i32,
    pub apply_flag: u8,
    pub pos: Vec4,
    pub color: Vec4,
    pub distance: [f32; 4],
    pub dir_ang: [f32; 3],
    pub group: u8,
    pub apply_scale: ApplyScale,
    pub light_type: u8,
    pub option_flag: u32,
    pub effective_dist: f32,
    pub anm_cycle: f32,
    pub anm_range: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FogParam {
    pub color: Vec4,
    pub near: f32,
    pub far: f32,
    pub scr_color: Vec4,
    pub flag: u32,
}

/// `<Filter>`: the colour-grading pass (`filter00.pso`).
#[derive(Debug, Clone, PartialEq)]
pub struct FilterParams {
    pub flags: [u32; 4],
    /// Tone-curve control points (input, output) in 0..255.
    pub points: Vec<(f32, f32)>,
    /// Saturation offset per channel (−1 = grey, 0 = unchanged).
    pub saido: Vec4,
    /// Colour multiplier (rgb), w subtracted from the output alpha.
    pub color: Vec4,
    pub bg_color: Vec4,
    pub glare_color: Vec4,
    /// Added colour (rgb), w = vertical gradient amount.
    pub add_color: Vec4,
    pub hdr_range: f32,
    pub kido_base: f32,
    pub kido_range: f32,
    pub kido_min: f32,
    pub kido_max: f32,
    pub saido_range: f32,
    pub kido_spd: f32,
    pub glare_range: f32,
    pub glare_range_alpha_mul: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GadWork {
    pub no: u32,
    pub dir: Vec<DirLight>,
    pub ambient: Vec<Ambient>,
    pub hemisphere_sky: Vec<Vec4>,
    pub hemisphere_ground: Vec<Vec4>,
    pub back_light_rate: f32,
    pub light_map_shadow_pow: Vec3,
    /// `m_ShadowMove` (bit 0 turns light 0's polar angle, bit 7 its
    /// azimuth over time, `0x00A40E10`).
    pub shadow_move: u32,
    pub room_lights: Vec<RoomLight>,
    /// `m_ShadowDirIdx`: the light whose direction casts the shadows.
    pub shadow_dir: usize,
    /// `m_noiseParam` (light block `+0x10`, live copy `0x01B83D40`): the
    /// final pass's noise UV scale (x, y) and the per-frame drift of its
    /// offset (z, w), `0x00A20B10`.
    pub noise_param: Vec4,
    /// `m_noiseCol` (`+0x20`, `0x01B83D50`): `g_NoiseColor` (c190) of
    /// `FilterShaderGatherNoise`; w = the noise strength.
    pub noise_col: Vec4,
    pub fog: Vec<FogParam>,
    pub filter: Option<FilterParams>,
    /// `<Dof>`: the depth-of-field keyframe block (`0x00A476E0`).
    pub dof: Option<DofBlock>,
    pub shadow: Option<ShadowParam>,
}

impl GadWork {
    /// `m_DirAng[i]` of the exe's fixed 8-slot block (Work `+0x228 + i*8`);
    /// a slot the GAD does not name reads (0, 0), as in
    /// [`crate::light::LightState::from_work`].
    pub fn dir_angles(&self) -> [[f32; 2]; 8] {
        let mut a = [[0.0; 2]; 8];
        for (i, d) in self.dir.iter().take(8).enumerate() {
            a[i] = d.angles;
        }
        a
    }

    /// Original: 0x00A424B0 (the "keep the sun" copy, arg 4 set with a
    /// previous target): this Work takes `prev`'s `m_ShadowMove` (`+0xC`)
    /// and its whole `m_DirAng` block (`+0x228..+0x264`, 8 × (polar,
    /// azimuth)). The exe overwrites the Work record itself, so the change
    /// stays for later selections of this Work. A slot past this Work's
    /// `<m_DirAng>` list gets an entry with the defaults `from_work` uses
    /// (colour 0, apply scales 1, rates 0) when the copied angles are not
    /// (0, 0).
    pub fn inherit_sun(&mut self, prev: &GadWork) {
        self.shadow_move = prev.shadow_move;
        for (i, ang) in prev.dir_angles().into_iter().enumerate() {
            if let Some(d) = self.dir.get_mut(i) {
                d.angles = ang;
            } else if ang != [0.0; 2] {
                while self.dir.len() < i {
                    self.dir.push(DirLight::unset([0.0; 2]));
                }
                self.dir.push(DirLight::unset(ang));
            }
        }
    }
}

impl DirLight {
    /// A slot the GAD does not name (the values `from_work` assumes).
    fn unset(angles: [f32; 2]) -> DirLight {
        DirLight { angles, color: Vec4::ZERO, apply_flag: 0, apply_scale: [1.0; 6], spec_rate: 0.0, spec_apply_scale: [1.0; 6], cube_rate: 0.0, cube_apply_scale: [1.0; 6] }
    }
}

/// One `<DofParam>` (10 floats in the exe's block, `0x00A476E0`): `[0]`
/// FocusOffset, `[1]` EffectiveFocus, `[2]` OpenRate, `[3]` ShadingRate,
/// `[4]` EffectiveFocus2, `[5]` OpenRate2, `[6]` ShadingRate2, `[7]` not
/// read (0), `[8]` StartFrame, `[9]` EndFrame (both read for event GADs
/// only).
pub type DofSet = [f32; 10];

/// A `.gad`'s `<Dof>` block (0x84 bytes: room / Work no / "DOF" + three
/// sets). Defaults `0x00A1EBC0`: room and no −1, every set
/// (0, 0.1, 20, 100, 0, ..).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DofBlock {
    /// The Work's identity (room, no): a DOF change starts only when it
    /// differs (`0x00EB0240`).
    pub id: (i32, i32),
    pub sets: [DofSet; 3],
}

impl Default for DofBlock {
    /// Original: 0x00A1EBC0
    fn default() -> Self {
        let set = [0.0, 0.1, 20.0, 100.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        DofBlock { id: (-1, -1), sets: [set; 3] }
    }
}

impl DofBlock {
    fn parse(node: &Node, id: (i32, i32)) -> DofBlock {
        let mut b = DofBlock { id, ..Default::default() };
        const KEYS: [(&str, usize); 9] = [
            ("FocusOffset", 0),
            ("EffectiveFocus", 1),
            ("OpenRate", 2),
            ("ShadingRate", 3),
            ("EffectiveFocus2", 4),
            ("OpenRate2", 5),
            ("ShadingRate2", 6),
            ("StartFrame", 8),
            ("EndFrame", 9),
        ];
        for (set, p) in b.sets.iter_mut().zip(node.children_named("DofParam")) {
            for (k, i) in KEYS {
                if let Some(t) = p.child_text(k).and_then(|t| t.trim().parse::<f32>().ok()) {
                    set[i] = t;
                }
            }
        }
        b
    }
}

impl FilterParams {
    /// The filter manager's Work lerp `a (1 − t) + b t` (`0x00EAC200`):
    /// the tone-curve control points are bytes in the Work, so each is
    /// rounded (x87 `FISTP`, ties to even); the colours and the nine
    /// `hdr_range..glareRangeAlphaMul` floats are lerped as floats. A
    /// point-count mismatch only warns in the exe (it walks `a`'s count
    /// and reads `b`'s bytes past its count: zero here). `flags` are not
    /// part of the lerp (taken from `a`).
    /// Original: 0x00EAC200
    pub fn lerp(a: &FilterParams, b: &FilterParams, t: f32) -> FilterParams {
        let u = 1.0 - t;
        let byte = |x: f32, y: f32| (y * t + x * u).round_ties_even().clamp(0.0, 255.0);
        let points = a
            .points
            .iter()
            .enumerate()
            .map(|(i, &(x, y))| {
                let (bx, by) = b.points.get(i).copied().unwrap_or((0.0, 0.0));
                (byte(x, bx), byte(y, by))
            })
            .collect();
        let f = |x: f32, y: f32| y * t + x * u;
        let v = |x: Vec4, y: Vec4| y * t + x * u;
        FilterParams {
            flags: a.flags,
            points,
            saido: v(a.saido, b.saido),
            color: v(a.color, b.color),
            bg_color: v(a.bg_color, b.bg_color),
            glare_color: v(a.glare_color, b.glare_color),
            add_color: v(a.add_color, b.add_color),
            hdr_range: f(a.hdr_range, b.hdr_range),
            kido_base: f(a.kido_base, b.kido_base),
            kido_range: f(a.kido_range, b.kido_range),
            kido_min: f(a.kido_min, b.kido_min),
            kido_max: f(a.kido_max, b.kido_max),
            saido_range: f(a.saido_range, b.saido_range),
            kido_spd: f(a.kido_spd, b.kido_spd),
            glare_range: f(a.glare_range, b.glare_range),
            glare_range_alpha_mul: f(a.glare_range_alpha_mul, b.glare_range_alpha_mul),
        }
    }
}

/// `<Shadow>` (`cShadowParam`, property table `0x00A33930`: `+0x0C`
/// `m_resolutionMode`, `+0x10` `m_shadowCamOffset`, `+0x14` `m_splitPoint[4]`,
/// `+0x24` `m_margin[4]`, `+0x34` `m_pixelOffset[4]`, `+0x44`
/// `m_nkiShadowBase`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowParam {
    pub resolution_mode: u32,
    pub cam_offset: f32,
    pub split: [f32; 4],
    pub margin: [f32; 4],
    pub pixel_offset: [f32; 4],
    pub nki_base: f32,
}

impl ShadowParam {
    fn parse(n: &Node) -> ShadowParam {
        let one = |name: &str| prop(n, name).map(Node::floats).and_then(|v| v.first().copied()).unwrap_or(0.0);
        let four = |name: &str| {
            let v = values(n, name);
            let mut o = [0.0; 4];
            for (i, x) in v.iter().take(4).enumerate() {
                o[i] = x.first().copied().unwrap_or(0.0);
            }
            o
        };
        let mut s = ShadowParam {
            resolution_mode: one("m_resolutionMode") as u32,
            cam_offset: one("m_shadowCamOffset"),
            split: four("m_splitPoint"),
            margin: four("m_margin"),
            pixel_offset: four("m_pixelOffset"),
            nki_base: one("m_nkiShadowBase"),
        };
        // `0x00A33CF0`: a last split below the third doubles the third.
        if s.split[3] < s.split[2] {
            s.split[3] = s.split[2] + s.split[2];
            s.margin[3] = s.margin[2];
            s.pixel_offset[3] = s.pixel_offset[2];
        }
        s
    }
}

fn prop<'a>(light: &'a Node, name: &str) -> Option<&'a Node> {
    light.children.iter().find(|c| c.name == "prop" && c.attr("name") == Some(name))
}

fn values(light: &Node, name: &str) -> Vec<Vec<f32>> {
    prop(light, name).map(|p| p.children_named("value").map(Node::floats).collect()).unwrap_or_default()
}

fn v4(v: &[f32], default: Vec4) -> Vec4 {
    let mut out = default.to_array();
    for (i, x) in v.iter().take(4).enumerate() {
        out[i] = *x;
    }
    Vec4::from_array(out)
}

fn scales(light: &Node, name: &str) -> Vec<ApplyScale> {
    let Some(p) = prop(light, name) else { return Vec::new() };
    p.children_named("value")
        .map(|v| {
            let mut s = [1.0; 6];
            if let Some(m) = v.children.iter().find(|c| c.attr("name") == Some("m_scale")) {
                for (i, x) in m.children_named("value").take(6).enumerate() {
                    s[i] = x.floats().first().copied().unwrap_or(1.0);
                }
            }
            s
        })
        .collect()
}

/// One `m_RoomLightWork` `<value>`.
fn room_light(v: &Node) -> RoomLight {
    let f = |name: &str| prop(v, name).map(Node::floats).unwrap_or_default();
    let f1 = |name: &str| f(name).first().copied().unwrap_or(0.0);
    let dist = prop(v, "m_distance").map(|p| p.children_named("value").map(|x| x.floats().first().copied().unwrap_or(0.0)).collect::<Vec<_>>()).unwrap_or_default();
    let mut distance = [0.0; 4];
    for (i, d) in dist.iter().take(4).enumerate() {
        distance[i] = *d;
    }
    let mut apply_scale = [1.0; 6];
    if let Some(m) = prop(v, "m_applyScale").and_then(|a| a.children.iter().find(|c| c.attr("name") == Some("m_scale"))) {
        for (i, x) in m.children_named("value").take(6).enumerate() {
            apply_scale[i] = x.floats().first().copied().unwrap_or(1.0);
        }
    }
    let ang = f("m_DirAng");
    RoomLight {
        flag: f1("m_flag") as u32,
        priority: f1("m_priority") as i32,
        apply_flag: f1("m_applyFlag") as u8,
        pos: v4(&f("m_pos"), Vec4::ZERO),
        color: v4(&f("m_color"), Vec4::ZERO),
        distance,
        dir_ang: [ang.first().copied().unwrap_or(0.0), ang.get(1).copied().unwrap_or(0.0), ang.get(2).copied().unwrap_or(0.0)],
        group: f1("m_group") as u8,
        apply_scale,
        light_type: f1("m_lightType") as u8,
        option_flag: f1("m_lightOptionFlag") as u32,
        effective_dist: f1("m_effectiveDist"),
        anm_cycle: f1("m_anmParam.m_cycle"),
        anm_range: f1("m_anmParam.m_range"),
    }
}

fn num(node: &Node, name: &str) -> f32 {
    node.child(name).map(Node::floats).and_then(|v| v.first().copied()).unwrap_or(0.0)
}

fn floats4(node: &Node, name: &str) -> Vec4 {
    v4(&node.child(name).map(Node::floats).unwrap_or_default(), Vec4::ZERO)
}

impl GadWork {
    /// Every `<Work>` of a `.gad`.
    pub fn parse_all(data: &[u8]) -> Result<Vec<GadWork>> {
        let bxm = Bxm::parse(data)?;
        bxm.root.children_named("Work").map(GadWork::from_node).collect()
    }

    /// Work `no` (else the first).
    pub fn parse(data: &[u8], no: u32) -> Result<GadWork> {
        let all = Self::parse_all(data)?;
        let i = all.iter().position(|w| w.no == no).unwrap_or(0);
        all.into_iter().nth(i).ok_or_else(|| anyhow!("gad: no <Work>"))
    }

    fn from_node(work: &Node) -> Result<GadWork> {
        Self::from_node_in(work, -1)
    }

    /// Every `<Work>` of a room's `.gad`, the DOF blocks tagged with `room`
    /// (the reader's `param_2`).
    pub fn parse_all_in(data: &[u8], room: i32) -> Result<Vec<GadWork>> {
        let bxm = Bxm::parse(data)?;
        bxm.root.children_named("Work").map(|w| GadWork::from_node_in(w, room)).collect()
    }

    fn from_node_in(work: &Node, room: i32) -> Result<GadWork> {
        let no = work.child_text("No").and_then(|t| t.trim().parse().ok()).unwrap_or(0);
        let light = work.child("light").ok_or_else(|| anyhow!("gad: no <light>"))?;
        let int = |name: &str| -> Vec<u32> { values(light, name).iter().map(|v| v.first().copied().unwrap_or(0.0) as u32).collect() };
        let flt = |name: &str| -> Vec<f32> { values(light, name).iter().map(|v| v.first().copied().unwrap_or(0.0)).collect() };
        let angs = values(light, "m_DirAng");
        let cols = values(light, "m_DirCol");
        let dflags = int("m_DirApplyFlag");
        let dscale = scales(light, "m_DirApplyScale");
        let srate = flt("m_DirSpecRate");
        let sscale = scales(light, "m_SpecApplyScale");
        let crate_ = flt("m_DirCubeRate");
        let cscale = scales(light, "m_CubeApplyScale");
        let dir = (0..angs.len().max(cols.len()))
            .map(|i| DirLight {
                angles: angs.get(i).filter(|a| a.len() >= 2).map_or([45.0, 0.0], |a| [a[0], a[1]]),
                color: cols.get(i).map_or(Vec4::ONE, |c| v4(c, Vec4::ONE)),
                apply_flag: dflags.get(i).copied().unwrap_or(0),
                apply_scale: dscale.get(i).copied().unwrap_or([1.0; 6]),
                spec_rate: srate.get(i).copied().unwrap_or(1.0),
                spec_apply_scale: sscale.get(i).copied().unwrap_or([1.0; 6]),
                cube_rate: crate_.get(i).copied().unwrap_or(1.0),
                cube_apply_scale: cscale.get(i).copied().unwrap_or([1.0; 6]),
            })
            .collect();
        let room_lights = prop(light, "m_RoomLightWork")
            .map(|p| p.children_named("value").map(room_light).collect())
            .unwrap_or_default();
        let acols = values(light, "m_AmbCol");
        let aflags = int("m_AmbApplyFlag");
        let ascale = scales(light, "m_AmbApplyScale");
        let ambient = acols
            .iter()
            .enumerate()
            .map(|(i, c)| Ambient { color: v4(c, Vec4::ONE), apply_flag: aflags.get(i).copied().unwrap_or(0), apply_scale: ascale.get(i).copied().unwrap_or([1.0; 6]) })
            .collect();
        let hemi = |name: &str| values(light, name).iter().map(|c| v4(c, Vec4::new(0.0, 0.0, 0.0, 1.0))).collect();
        let single = |name: &str| prop(light, name).map(Node::floats).unwrap_or_default();
        let lmsp = single("m_LightMapShadowPow");
        let fog = work
            .child("Fog")
            .map(|f| {
                f.children_named("FogParam")
                    .map(|p| FogParam {
                        color: floats4(p, "fogColor"),
                        near: num(p, "fogNear"),
                        far: num(p, "fogFar"),
                        scr_color: floats4(p, "scrColor"),
                        flag: num(p, "flag") as u32,
                    })
                    .collect()
            })
            .unwrap_or_default();
        let filter = work.child("Filter").map(|fl| {
            let flags_v = fl.child("flag").map(|n| n.children_named("value").map(|v| v.text().trim().parse::<u64>().unwrap_or(0) as u32).collect::<Vec<_>>()).unwrap_or_default();
            let mut flags = [0u32; 4];
            for (i, v) in flags_v.iter().take(4).enumerate() {
                flags[i] = *v;
            }
            let n = num(fl, "pointNum") as usize;
            let pnt: Vec<f32> = fl.child("pnt").map(|p| p.children_named("value").map(|v| v.floats().first().copied().unwrap_or(0.0)).collect()).unwrap_or_default();
            let points = (0..n.min(pnt.len() / 2)).map(|i| (pnt[2 * i], pnt[2 * i + 1])).collect();
            FilterParams {
                flags,
                points,
                saido: floats4(fl, "saido"),
                color: floats4(fl, "color"),
                bg_color: floats4(fl, "bgColor"),
                glare_color: floats4(fl, "glareColor"),
                add_color: floats4(fl, "addColor"),
                hdr_range: num(fl, "hdr_range"),
                kido_base: num(fl, "kido_base"),
                kido_range: num(fl, "kido_range"),
                kido_min: num(fl, "kido_min"),
                kido_max: num(fl, "kido_max"),
                saido_range: num(fl, "saido_range"),
                kido_spd: num(fl, "kido_spd"),
                glare_range: num(fl, "glareRange"),
                glare_range_alpha_mul: num(fl, "glareRangeAlphaMul"),
            }
        });
        Ok(GadWork {
            no,
            dir,
            ambient,
            hemisphere_sky: hemi("m_HemisphereSkyCol"),
            hemisphere_ground: hemi("m_HemisphereGroundCol"),
            back_light_rate: single("m_backLightRate").first().copied().unwrap_or(0.0),
            light_map_shadow_pow: Vec3::new(lmsp.first().copied().unwrap_or(1.0), lmsp.get(1).copied().unwrap_or(1.0), lmsp.get(2).copied().unwrap_or(1.0)),
            shadow_move: single("m_ShadowMove").first().copied().unwrap_or(0.0) as u32,
            room_lights,
            shadow_dir: single("m_ShadowDirIdx").first().copied().unwrap_or(0.0) as usize,
            noise_param: v4(&single("m_noiseParam"), Vec4::ZERO),
            noise_col: v4(&single("m_noiseCol"), Vec4::ZERO),
            fog,
            dof: work.child("Dof").map(|d| DofBlock::parse(d, (room, no as i32))),
            filter,
            shadow: work.child("Shadow").map(ShadowParam::parse),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_work_lerp_rounds_points() {
        let f = |p: Vec<(f32, f32)>, k: f32| FilterParams {
            flags: [0; 4],
            points: p,
            saido: Vec4::splat(k),
            color: Vec4::ONE,
            bg_color: Vec4::ZERO,
            glare_color: Vec4::ZERO,
            add_color: Vec4::ZERO,
            hdr_range: k,
            kido_base: 0.0,
            kido_range: 0.0,
            kido_min: 0.0,
            kido_max: 0.0,
            saido_range: 0.0,
            kido_spd: 0.0,
            glare_range: 0.0,
            glare_range_alpha_mul: 0.0,
        };
        let a = f(vec![(64.0, 60.0), (191.0, 200.0)], 0.0);
        let b = f(vec![(64.0, 61.0), (192.0, 210.0)], 1.0);
        let m = FilterParams::lerp(&a, &b, 0.5);
        // 60.5 → 60, 191.5 → 192 (ties to even), 205.
        assert_eq!(m.points, vec![(64.0, 60.0), (192.0, 205.0)]);
        assert_eq!(m.hdr_range, 0.5);
        assert_eq!(m.saido, Vec4::splat(0.5));
        assert_eq!(DofBlock::default().sets[2][3], 100.0);
    }

    #[test]
    fn light_direction() {
        let l = DirLight {
            angles: [90.0, 90.0],
            color: Vec4::ONE,
            apply_flag: 0,
            apply_scale: [1.0; 6],
            spec_rate: 1.0,
            spec_apply_scale: [1.0; 6],
            cube_rate: 1.0,
            cube_apply_scale: [1.0; 6],
        };
        assert!(l.direction().distance(Vec3::X) < 1e-5);
        let up = DirLight { angles: [0.0, 0.0], ..l.clone() };
        assert!(up.direction().y > 0.9999);
    }
}
