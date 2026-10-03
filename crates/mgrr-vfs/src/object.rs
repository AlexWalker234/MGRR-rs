//! Loading a model object: `xx.dat` (wmb, wta, ...) plus `xx.dtt` (wtp).

use crate::{Result, Vfs, VfsError};
use mgrr_formats::dat::Dat;
use mgrr_formats::wmb::Wmb;
use mgrr_formats::wta::TextureSet;

/// An object's .dat and its .dtt (empty when the object has none).
pub struct ObjectFiles {
    pub dat: Vec<u8>,
    pub dtt: Vec<u8>,
}

impl ObjectFiles {
    pub fn load(vfs: &Vfs, path: &str) -> Result<Self> {
        let dat = vfs.read(path)?;
        let stem = path.strip_suffix(".dat").unwrap_or(path);
        let mut dtt = Vec::new();
        let own = format!("{stem}.dtt");
        if vfs.exists(&own) {
            dtt = vfs.read(&own)?;
        } else if let Some(w) = Dat::parse(&dat)?.find_ext("wta") {
            // DLC copies may reference the base object's dtt by member name.
            let dir = stem.rsplit_once('/').map_or("", |x| x.0);
            let alt = format!("{dir}/{}.dtt", w.name.trim_end_matches(".wta"));
            if vfs.exists(&alt) {
                dtt = vfs.read(&alt)?;
            }
        }
        Ok(ObjectFiles { dat, dtt })
    }

    /// Parses the first `.wmb` member and the object's textures (WTA + WTP).
    pub fn model(&self) -> Result<(Wmb, TextureSet<'_>)> {
        let dat = Dat::parse(&self.dat)?;
        let wmb_e = dat.find_ext("wmb").ok_or_else(|| VfsError::MissingFile("<no .wmb in this .dat>".into()))?;
        let wmb = Wmb::parse(dat.bytes(wmb_e).unwrap_or(&[]))?;
        let tex = match dat.find_ext("wta") {
            None => TextureSet::default(),
            Some(e) => {
                let wtp_name = e.name.replace(".wta", ".wtp");
                let dtt = Dat::parse(&self.dtt).ok();
                let wtp = dtt.as_ref().and_then(|d| d.get(&wtp_name)).or_else(|| dat.get(&wtp_name)).unwrap_or(&[]);
                TextureSet::from_wta_wtp(dat.bytes(e).unwrap_or(&[]), wtp)?
            }
        };
        Ok((wmb, tex))
    }
}
