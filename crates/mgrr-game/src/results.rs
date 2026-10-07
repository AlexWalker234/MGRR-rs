//! Battle results (`docs/ui.md` "Combat results"): the game work manager's
//! battle record (`GameWorkManagerImplement`, `DAT_01BEA184`), started and
//! ended by the triggers' `ResultRecStart` / `ResultRecEnd`, scored against
//! the common room's `battleresult.bxm` (`0x00C2B5F0`), and the results
//! display (`ResultSetDisp` → `DAT_01DC1308`, run by `0x00D334C0`).

use bevy::prelude::*;
use mgrr_formats::bxm::Bxm;

use crate::game::GameSet;

/// One record's rank borders and bonuses (`Rank_S` .. `Rank_D`).
#[derive(Debug, Clone, Copy, Default)]
pub struct RankTable {
    pub border: [Option<i32>; 5],
    pub bonus: [i32; 5],
}

/// A `battleresult.bxm` `<Info>`: the record's label and its scoring.
#[derive(Debug, Clone, Default)]
pub struct ResultInfo {
    pub label: String,
    pub index: i32,
    pub pos: (f32, f32),
    pub time: Option<RankTable>,
    pub bp: Option<RankTable>,
    pub seize: Option<RankTable>,
    pub hit: Option<RankTable>,
    pub killed: Option<RankTable>,
    pub hunting: Option<RankTable>,
    pub rank: Option<RankTable>,
    pub no_damage: Option<i32>,
    pub no_parts: Option<i32>,
    pub no_killed: Option<i32>,
    pub no_alert: Option<i32>,
}

/// Reads `battleresult.bxm` (`0x00C2B5F0` / `0x00CD7CB0`: `Label`, `Index`,
/// `POS_X` / `POS_Y`, the `ID_*` rank tables, the `ID_NO*` bonuses).
pub fn parse_table(bytes: &[u8]) -> Vec<ResultInfo> {
    let Ok(bxm) = Bxm::parse(bytes) else { return Vec::new() };
    let int = |n: Option<&mgrr_formats::bxm::Node>| n.and_then(|n| n.text().trim().parse::<i32>().ok());
    let ranks = |n: &mgrr_formats::bxm::Node, id: &str| {
        let t = n.child(id)?;
        let mut r = RankTable::default();
        for (i, k) in ["Rank_S", "Rank_A", "Rank_B", "Rank_C", "Rank_D"].iter().enumerate() {
            if let Some(c) = t.child(k) {
                if let (Some(b), Some(v)) = (int(c.child("Border")), int(c.child("Bonus"))) {
                    r.border[i] = Some(b);
                    r.bonus[i] = v;
                }
            }
        }
        Some(r)
    };
    let bonus = |n: &mgrr_formats::bxm::Node, id: &str| int(n.child(id).and_then(|c| c.child("Bonus")));
    bxm.root
        .children_named("Info")
        .map(|n| ResultInfo {
            label: n.child_text("Label").unwrap_or("").to_string(),
            index: int(n.child("Index")).unwrap_or(0),
            pos: (
                n.child_text("POS_X").and_then(|t| t.trim().parse().ok()).unwrap_or(0.0),
                n.child_text("POS_Y").and_then(|t| t.trim().parse().ok()).unwrap_or(0.0),
            ),
            time: ranks(n, "ID_TIME"),
            bp: ranks(n, "ID_BP"),
            seize: ranks(n, "ID_SEIZE"),
            hit: ranks(n, "ID_HIT"),
            killed: ranks(n, "ID_KILLED"),
            hunting: ranks(n, "ID_HUNTING"),
            rank: ranks(n, "ID_RANK"),
            no_damage: bonus(n, "ID_NODAMAGE"),
            no_parts: bonus(n, "ID_NOPARTS"),
            no_killed: bonus(n, "ID_NOKILLED"),
            no_alert: bonus(n, "ID_NOALERT"),
        })
        .collect()
}

/// The battle record (`DAT_01B76200`, 12 words): accumulated by
/// `0x00C1B430` every frame while recording.
#[derive(Debug, Clone, Default)]
pub struct Record {
    /// `crc32` of the label (`0x00E03EA0`).
    pub label: String,
    /// Seconds (`+0x04`).
    pub time: f32,
    /// BP gained (`+0x08`), seized (`+0x0C`), best combo (`+0x10`), killed
    /// (`+0x14`); not fed by the port yet (R-00's records score none of them).
    pub bp: i32,
    pub seize: i32,
    pub hit: i32,
    pub killed: i32,
    /// Raiden was damaged (`+0x18`).
    pub damaged: bool,
    /// `+0x1C` / `+0x20` (the no-kill bonus' inputs).
    pub kill_flag: bool,
    pub kill_count: i32,
}

/// The result of `0x00C2B5F0`: the total bonus and the rank 0 (S) .. 4 (D).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Score {
    pub total: i32,
    pub rank: usize,
    pub time_bonus: i32,
    pub no_damage_bonus: i32,
}

/// `0x00C2B5F0`: each category's first rank whose border the record meets
/// (time: below `Border / 60` seconds; the others: at least `Border`) adds
/// its bonus; no damage, no alert and no kills add theirs; the total picks
/// the first `ID_RANK` border it reaches (D when none).
pub fn score(info: &ResultInfo, r: &Record, hunting: i32, no_alert: bool) -> Score {
    let mut total = 0;
    let mut time_bonus = 0;
    if let Some(t) = info.time {
        if let Some(i) = (0..5).find(|&i| t.border[i].is_some_and(|b| r.time < b as f32 * (1.0 / 60.0))) {
            time_bonus = t.bonus[i];
            total = time_bonus;
        }
    }
    let at_least = |t: Option<RankTable>, v: i32| t.and_then(|t| (0..5).find(|&i| t.border[i].is_some_and(|b| b <= v)).map(|i| t.bonus[i])).unwrap_or(0);
    total += at_least(info.bp, r.bp);
    total += at_least(info.seize, r.seize);
    total += at_least(info.hit, r.hit);
    total += at_least(info.killed, r.killed);
    total += at_least(info.hunting, hunting);
    let mut no_damage_bonus = 0;
    if !r.damaged {
        if let Some(b) = info.no_damage {
            no_damage_bonus = b;
            total += b;
        }
    }
    if no_alert {
        total += info.no_alert.unwrap_or(0);
    }
    if !r.kill_flag && r.kill_count > 0 {
        total += info.no_killed.unwrap_or(0);
    }
    let total = total.min(9_999_999);
    let rank = info.rank.and_then(|t| (0..5).find(|&i| t.border[i].is_some_and(|b| b <= total))).unwrap_or(4);
    Score { total, rank, time_bonus, no_damage_bonus }
}

/// What the triggers ask of the results.
#[derive(Debug, Clone)]
pub enum ResultRequest {
    Start(String),
    End,
    /// `ResultSetDisp` (`0x00C97190`): (delay seconds, kind).
    Display(f32, u32),
}

/// The game work manager's battle results.
#[derive(Resource, Default)]
pub struct BattleResults {
    pub table: Vec<ResultInfo>,
    /// Recording (`DAT_01B77DE0`) and the record being kept.
    pub recording: bool,
    /// `+0xC0`: the first recorded frame is skipped.
    started: bool,
    pub record: Record,
    /// The last finished record and its score (`+0xD0`).
    pub last: Option<(Record, Score)>,
    pub requests: Vec<ResultRequest>,
    /// `DAT_01DC1308`: the results display is up; `DAT_01DC130C` its frames.
    pub showing: bool,
    pub show_frames: i32,
    last_life: Option<f32>,
}

/// The display's length (`0x00D334C0`: `DAT_01DC130C = 0x168`).
pub const DISPLAY_FRAMES: i32 = 360;

impl BattleResults {
    pub fn info(&self, label: &str) -> Option<&ResultInfo> {
        let h = mgrr_formats::mcd::crc32(label.to_ascii_lowercase().as_bytes());
        self.table.iter().find(|i| i.label.eq_ignore_ascii_case(label) || mgrr_formats::mcd::crc32(i.label.to_ascii_lowercase().as_bytes()) == h)
    }
}

/// Loads the common room's `battleresult.bxm`.
pub fn load(world: &mut World, vfs: &crate::game::GameVfs, desc: &mgrr_stage::StageDesc) {
    let mut r = BattleResults::default();
    if let Some(room) = &desc.common_room {
        if let Ok(bytes) = vfs.read(&format!("{}/{room}.dat", desc.stage_dir)) {
            if let Ok(dat) = mgrr_formats::dat::Dat::parse(&bytes) {
                if let Some(b) = dat.get("battleresult.bxm") {
                    r.table = parse_table(b);
                }
            }
        }
    }
    world.insert_resource(r);
}

/// Fixed step: the requests, the record (`0x00C1B430`) and the display's
/// clock (`0x00D334C0`).
fn tick(mut res: ResMut<BattleResults>, status: Res<crate::player::PlayerStatus>, input: Res<crate::input::PlayerInput>) {
    let pad = &input.pad;
    let res = &mut *res;
    // `+0x28`: Raiden took damage this frame.
    let damaged = res.last_life.is_some_and(|l| status.life < l - 1e-6);
    res.last_life = Some(status.life);
    for q in std::mem::take(&mut res.requests) {
        match q {
            ResultRequest::Start(label) => {
                // `0x00C2C6E0`: a new label (or a forced restart) clears the
                // record; the same label keeps counting.
                if !res.recording || res.record.label != label {
                    res.record = Record { label, ..Default::default() };
                }
                res.recording = true;
            }
            ResultRequest::End => {
                // `0x00C2C7D0`: the record is scored and kept.
                res.recording = false;
                res.started = false;
                let rec = std::mem::take(&mut res.record);
                let s = res.info(&rec.label).map(|i| score(i, &rec, 0, false));
                if let Some(s) = s {
                    info!("battle result {}: {:.2} s, damaged {}, total {} → rank {}", rec.label, rec.time, rec.damaged, s.total, ["S", "A", "B", "C", "D"][s.rank]);
                    res.last = Some((rec, s));
                } else {
                    info!("battle result {}: no battleresult.bxm entry", rec.label);
                }
            }
            ResultRequest::Display(delay, _kind) => {
                // DEVIATION: the delayed display (task `0x00C92D70`) starts
                // at once.
                let _ = delay;
                res.showing = true;
                res.show_frames = DISPLAY_FRAMES;
            }
        }
    }
    if res.recording {
        if res.started {
            res.record.time += 1.0 / 60.0;
            if damaged {
                res.record.damaged = true;
            }
        }
        res.started = true;
    }
    if res.showing {
        // A confirm press (`0x00CAC640(0x20)`) once the panel is in ends it.
        // DEVIATION: the panel's "in" test (`+0x3C4`) is taken as one second.
        if pad.pressed(crate::input::pad::B) && res.show_frames < DISPLAY_FRAMES - 60 {
            res.show_frames = 0;
        }
        res.show_frames -= 1;
        if res.show_frames < 1 {
            res.show_frames = 0;
            res.showing = false;
        }
    }
}

pub struct ResultsPlugin;

impl Plugin for ResultsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BattleResults>().add_systems(FixedUpdate, tick.in_set(GameSet::Ui).run_if(resource_exists::<crate::player::PlayerStatus>));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ray01() -> ResultInfo {
        let t = |b: [i32; 5], v: [i32; 5]| RankTable { border: b.map(Some), bonus: v };
        ResultInfo {
            label: "PA15_RAY01".into(),
            time: Some(t([10800, 12600, 18000, 21600, 28800], [1000, 800, 500, 200, 100])),
            rank: Some(t([1000, 800, 500, 200, 0], [0; 5])),
            no_damage: Some(1000),
            ..Default::default()
        }
    }

    #[test]
    fn ray01_ranks() {
        let i = ray01();
        // Under 3 minutes without damage: 1000 + 1000 → S.
        let r = Record { time: 170.0, ..Default::default() };
        assert_eq!(score(&i, &r, 0, false), Score { total: 2000, rank: 0, time_bonus: 1000, no_damage_bonus: 1000 });
        // 4 minutes, damaged: B's 500 → B.
        let r = Record { time: 240.0, damaged: true, ..Default::default() };
        assert_eq!(score(&i, &r, 0, false).rank, 2);
        // Over 8 minutes, damaged: nothing → D.
        let r = Record { time: 500.0, damaged: true, ..Default::default() };
        assert_eq!(score(&i, &r, 0, false), Score { total: 0, rank: 4, time_bonus: 0, no_damage_bonus: 0 });
    }
}
