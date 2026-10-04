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
    pub fog: Vec<FogParam>,
    pub filter: Option<FilterParams>,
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
        let dir = (0..angs.len().max(cols.len()))
            .map(|i| DirLight {
                angles: angs.get(i).filter(|a| a.len() >= 2).map_or([45.0, 0.0], |a| [a[0], a[1]]),
                color: cols.get(i).map_or(Vec4::ONE, |c| v4(c, Vec4::ONE)),
                apply_flag: dflags.get(i).copied().unwrap_or(0),
                apply_scale: dscale.get(i).copied().unwrap_or([1.0; 6]),
                spec_rate: srate.get(i).copied().unwrap_or(1.0),
                spec_apply_scale: sscale.get(i).copied().unwrap_or([1.0; 6]),
            })
            .collect();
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
            fog,
            filter,
        })
    }
}

/// The 256-entry tone curve of a filter: monotone cubic through (0, 0), the
/// control points and (255, 255), clamped to 0..255. DEVIATION: the
/// original's curve construction is not traced yet (`docs/shaders.md`).
pub fn tone_curve(points: &[(f32, f32)]) -> [u8; 256] {
    let mut p: Vec<(f32, f32)> = vec![(0.0, 0.0)];
    for &(x, y) in points {
        if x > p.last().unwrap().0 && x < 255.0 {
            p.push((x, y));
        }
    }
    p.push((255.0, 255.0));
    let n = p.len();
    // Fritsch–Carlson tangents.
    let d: Vec<f32> = (0..n - 1).map(|i| (p[i + 1].1 - p[i].1) / (p[i + 1].0 - p[i].0)).collect();
    let mut m = vec![0.0f32; n];
    m[0] = d[0];
    m[n - 1] = d[n - 2];
    for i in 1..n - 1 {
        m[i] = if d[i - 1] * d[i] <= 0.0 { 0.0 } else { (d[i - 1] + d[i]) * 0.5 };
    }
    for i in 0..n - 1 {
        if d[i] == 0.0 {
            m[i] = 0.0;
            m[i + 1] = 0.0;
            continue;
        }
        let a = m[i] / d[i];
        let b = m[i + 1] / d[i];
        let s = a * a + b * b;
        if s > 9.0 {
            let t = 3.0 / s.sqrt();
            m[i] = t * a * d[i];
            m[i + 1] = t * b * d[i];
        }
    }
    let mut out = [0u8; 256];
    for (x, o) in out.iter_mut().enumerate() {
        let xf = x as f32;
        let i = (0..n - 1).find(|&i| xf <= p[i + 1].0).unwrap_or(n - 2);
        let h = p[i + 1].0 - p[i].0;
        let t = (xf - p[i].0) / h;
        let (t2, t3) = (t * t, t * t * t);
        let y = (2.0 * t3 - 3.0 * t2 + 1.0) * p[i].1 + (t3 - 2.0 * t2 + t) * h * m[i] + (-2.0 * t3 + 3.0 * t2) * p[i + 1].1 + (t3 - t2) * h * m[i + 1];
        *o = y.round().clamp(0.0, 255.0) as u8;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_direction() {
        let l = DirLight { angles: [90.0, 90.0], color: Vec4::ONE, apply_flag: 0, apply_scale: [1.0; 6], spec_rate: 1.0, spec_apply_scale: [1.0; 6] };
        assert!(l.direction().distance(Vec3::X) < 1e-5);
        let up = DirLight { angles: [0.0, 0.0], ..l.clone() };
        assert!(up.direction().y > 0.9999);
    }

    #[test]
    fn curve_is_monotone_and_hits_points() {
        let c = tone_curve(&[(33.0, 21.0), (110.0, 132.0), (215.0, 255.0)]);
        assert_eq!(c[0], 0);
        assert_eq!(c[33], 21);
        assert_eq!(c[110], 132);
        assert_eq!(c[215], 255);
        assert_eq!(c[255], 255);
        assert!(c.windows(2).all(|w| w[0] <= w[1]));
        let id = tone_curve(&[]);
        assert!(id.iter().enumerate().all(|(i, &v)| v as usize == i));
    }
}
