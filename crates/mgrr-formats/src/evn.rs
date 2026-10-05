//! In-engine events (`.evn`): a DAT of binary XML (`XML\0` BXM) describing a
//! scripted scene — its cuts, objects and per-kind sequences of timed
//! commands (`docs/cutscenes.md`, `docs/formats/evn.md`).
//!
//! ```text
//! event/ev%04x.evn          scene events (movies keep CutList / BgmSeq / VibSeq here)
//! pha/<phase>.dat <phase>.evn   a DAT of phase events ev%04x.evn (RoomEvent / phase event ids)
//!   CutList.bxm     <lib MotionRate PlayRate DataRate><Cut CutNo FrameNum/>…
//!   CameraList.bxm  <lib><Camera SubNo/>…
//!   ObjList.bxm     <lib><obj ObjId SubNo AttachType HasParent CreateType ReleaseType CreateArgs …/>…
//!   StateData.bxm   <lib … EndCameraInterFrame/>
//!   ev%04x_<Kind>Seq.seq   <SeqRoot HeaderFlag HeaderFps SeqNum><Seq LaunchId LaunchSubNo LaunchCutNo
//!                   LaunchFrame … kind-specific attributes/>…
//!   ev%04x_00.gad   a graphic setting for the event (lights / filter)
//!   <phase>ev%04x.eff   the event's effect pack
//! ```
//! Kinds: Camera, Move, Effect, Se, Control, Graphic, Bgm, ModelControl, Vib.
//! Every `LaunchFrame` counts 60 Hz frames from the start of `LaunchCutNo`.

use crate::bxm::{Bxm, Node};
use crate::dat::Dat;
use crate::error::{Error, Result};

/// One command of a sequence: the launch header plus the kind's attributes.
#[derive(Debug, Clone, PartialEq)]
pub struct Seq {
    /// Object the command acts on (`0x10010` pl0010, `0x2020A` em020a,
    /// `0x7F0000` the event / camera itself).
    pub id: u32,
    pub sub_no: i32,
    pub cut: u32,
    /// 60 Hz frame inside the cut.
    pub frame: u32,
    pub flag: u32,
    pub skip_act: u32,
    pub pass_act: u32,
    pub length: u32,
    /// Every attribute as text (kind-specific ones read with `i` / `f` / `v3`).
    pub attrs: Vec<(String, String)>,
}

impl Seq {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
    pub fn i(&self, name: &str) -> i64 {
        self.get(name).and_then(|v| v.trim().parse::<f64>().ok()).map_or(0, |v| v as i64)
    }
    pub fn f(&self, name: &str) -> f32 {
        self.get(name).and_then(|v| v.trim().parse().ok()).unwrap_or(0.0)
    }
    pub fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }
    /// Space-separated floats (`Pos="309.958 10.4062 115.642"`).
    pub fn floats(&self, name: &str) -> Vec<f32> {
        self.get(name).map(|v| v.split_whitespace().filter_map(|x| x.parse().ok()).collect()).unwrap_or_default()
    }
    pub fn v3(&self, name: &str) -> Option<[f32; 3]> {
        let f = self.floats(name);
        (f.len() >= 3).then(|| [f[0], f[1], f[2]])
    }
}

/// An object the event creates / uses (`ObjList.bxm`).
#[derive(Debug, Clone, PartialEq)]
pub struct EventObject {
    /// `pl0010`, `em020a`, `ba0053`, …
    pub name: String,
    pub sub_no: i32,
    pub create_type: i32,
    pub release_type: i32,
    pub create_args: Vec<i64>,
    pub attach_type: i32,
    pub has_parent: bool,
}

/// One event.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Event {
    /// Frames per cut (`CutList.bxm`).
    pub cuts: Vec<u32>,
    /// `PlayRate` (60 in-engine, 30 for the movies' lists).
    pub play_rate: u32,
    pub objects: Vec<EventObject>,
    /// `StateData.bxm` `EndCameraInterFrame`: frames the game camera blends
    /// back in after the event.
    pub end_camera_frames: u32,
    /// Sequences by kind (`Camera`, `Move`, …), each in file order.
    pub seqs: Vec<(String, Vec<Seq>)>,
    /// Other members (`.gad`, `.eff`): name and bytes.
    pub extra: Vec<(String, Vec<u8>)>,
}

/// Object id → name: the engine's `prefix << 16 | number` (`pl` 1, `em` 2,
/// `wp` 3, `et` 4, `ef` 5, `it` 6, `bg` 7, `ba` 0xF, …; the number is hex).
pub fn object_name(id: u32) -> String {
    let prefix = match id >> 16 {
        0x1 => "pl",
        0x2 => "em",
        0x3 => "wp",
        0x4 => "et",
        0x5 => "ef",
        0x6 => "it",
        0x7 => "bg",
        0x8 => "bh",
        0x9 => "bm",
        0xA => "sa",
        0xB => "sb",
        0xC => "sc",
        0xD => "sd",
        0xE => "bf",
        0xF => "ba",
        _ => "??",
    };
    format!("{prefix}{:04x}", id & 0xFFFF)
}

/// Name → object id (inverse of `object_name`).
pub fn object_id(name: &str) -> Option<u32> {
    let (p, n) = name.split_at(name.len().min(2));
    let prefix = match p {
        "pl" => 0x1,
        "em" => 0x2,
        "wp" => 0x3,
        "et" => 0x4,
        "ef" => 0x5,
        "it" => 0x6,
        "bg" => 0x7,
        "bh" => 0x8,
        "bm" => 0x9,
        "ba" => 0xF,
        _ => return None,
    };
    Some(prefix << 16 | u32::from_str_radix(n, 16).ok()?)
}

/// The event's system id (camera / control / effect / sound commands).
pub const SYSTEM_ID: u32 = 0x7F_0000;

fn attrs(n: &Node) -> Vec<(String, String)> {
    n.attributes.clone()
}

impl Event {
    /// Parses an event DAT (`ev%04x.evn`).
    pub fn parse(bytes: &[u8]) -> Result<Event> {
        let dat = Dat::parse(bytes)?;
        let mut ev = Event { play_rate: 60, ..Default::default() };
        for e in &dat.entries {
            let name = &e.name;
            let b = dat.bytes(e).unwrap_or(&[]);
            let lower = name.to_ascii_lowercase();
            if !(lower.ends_with(".bxm") || lower.ends_with(".seq")) {
                ev.extra.push((name.clone(), b.to_vec()));
                continue;
            }
            let x = Bxm::parse(b)?;
            let root = &x.root;
            if lower == "cutlist.bxm" {
                ev.play_rate = root.attr("PlayRate").and_then(|v| v.parse().ok()).unwrap_or(60);
                ev.cuts = root.children_named("Cut").map(|c| c.attr("FrameNum").and_then(|v| v.parse().ok()).unwrap_or(0)).collect();
            } else if lower == "objlist.bxm" {
                for o in root.children_named("obj") {
                    let num = |k: &str| o.attr(k).and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(0);
                    ev.objects.push(EventObject {
                        name: o.attr("ObjId").unwrap_or("").to_string(),
                        sub_no: num("SubNo") as i32,
                        create_type: num("CreateType") as i32,
                        release_type: num("ReleaseType") as i32,
                        create_args: o.attr("CreateArgs").map(|v| v.split_whitespace().filter_map(|x| x.parse().ok()).collect()).unwrap_or_default(),
                        attach_type: num("AttachType") as i32,
                        has_parent: num("HasParent") != 0,
                    });
                }
            } else if lower == "statedata.bxm" {
                ev.end_camera_frames = root.attr("EndCameraInterFrame").and_then(|v| v.parse().ok()).unwrap_or(0);
            } else if lower.ends_with("seq.seq") {
                // `ev%04x_CameraSeq.seq` → "Camera".
                let kind = name.rsplit_once('_').map_or(name.as_str(), |(_, k)| k).trim_end_matches(".seq").trim_end_matches("Seq").to_string();
                let mut list = Vec::new();
                for s in root.children_named("Seq") {
                    let a = attrs(s);
                    let get = |k: &str| a.iter().find(|(n, _)| n == k).and_then(|(_, v)| v.trim().parse::<f64>().ok()).unwrap_or(0.0);
                    list.push(Seq {
                        id: get("LaunchId") as u32,
                        sub_no: get("LaunchSubNo") as i32,
                        cut: get("LaunchCutNo") as u32,
                        frame: get("LaunchFrame") as u32,
                        flag: get("LaunchFlag") as u32,
                        skip_act: get("LaunchSkipAct") as u32,
                        pass_act: get("LaunchPassAct") as u32,
                        length: get("LaunchLength") as u32,
                        attrs: a,
                    });
                }
                ev.seqs.push((kind, list));
            }
        }
        if ev.cuts.is_empty() {
            return Err(Error::Invalid("evn: no CutList.bxm".into()));
        }
        Ok(ev)
    }

    /// The sequences of one kind (`"Camera"`, `"Move"`, …).
    pub fn seq(&self, kind: &str) -> &[Seq] {
        self.seqs.iter().find(|(k, _)| k == kind).map_or(&[], |(_, v)| v.as_slice())
    }

    /// Frame (from the event start) where cut `cut` begins.
    pub fn cut_start(&self, cut: u32) -> u32 {
        self.cuts.iter().take(cut as usize).sum()
    }

    /// Total length in frames.
    pub fn frames(&self) -> u32 {
        self.cuts.iter().sum()
    }

    /// A command's absolute frame.
    pub fn at(&self, s: &Seq) -> u32 {
        self.cut_start(s.cut) + s.frame
    }
}

/// The phase-event DAT of a phase (`pha/<phase>.dat` member `<phase>.evn`):
/// `ev%04x.evn` members by id.
pub fn phase_events(phase_evn: &[u8]) -> Result<Vec<(u32, Vec<u8>)>> {
    let dat = Dat::parse(phase_evn)?;
    let mut out = Vec::new();
    for e in &dat.entries {
        let Some(id) = e.name.strip_prefix("ev").and_then(|n| n.strip_suffix(".evn")).and_then(|n| u32::from_str_radix(n, 16).ok()) else { continue };
        out.push((id, dat.bytes(e).unwrap_or(&[]).to_vec()));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn object_ids_round_trip() {
        assert_eq!(object_name(0x10010), "pl0010");
        assert_eq!(object_name(0x2020A), "em020a");
        assert_eq!(object_name(0xF0053), "ba0053");
        assert_eq!(object_id("pl0106"), Some(0x10106));
        assert_eq!(object_id("em020a"), Some(0x2020A));
    }
}
