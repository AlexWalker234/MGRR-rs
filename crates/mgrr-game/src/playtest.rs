//! Playtest report (`--playtest <file>`): watches a play session (scripted
//! or interactive) for glaring problems and writes what it saw as plain
//! `key: value` lines when the game exits (and every 5 s, so a crash still
//! leaves one). `tools/playtest.sh` runs the scenarios and reads them.
//!
//! What it looks for:
//! * **big hits**: Raiden losing more than 40 % of his life in one tick,
//!   or dying from above half life within 2 s (unintended instant kills);
//! * **stun locks**: the longest stretch Raiden spends out of control (hit
//!   reactions, grabs) and how many hits landed during it;
//! * **falls**: Raiden or an enemy far below where they started, or not
//!   finite;
//! * **stuck enemies**: an active, living enemy with the same action and
//!   position for 20 s while Raiden is within 25 m;
//! * **frame times**: the wall time of each frame and the CPU time of each
//!   60 Hz game tick (p50 / p99 / max, ticks over 16.7 ms).

use crate::enemy::brain::Brain;
use crate::enemy::Enemy;
use crate::game::{AppState, GameClock};
use crate::player::controller::{Act, Controller, MAX_HP};
use crate::player::Player;
use bevy::app::AppExit;
use bevy::prelude::*;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::Instant;

pub struct PlaytestPlugin(pub PathBuf);

impl Plugin for PlaytestPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Playtest { path: self.0.clone(), ..default() })
            .add_systems(FixedFirst, tick_start)
            .add_systems(FixedLast, (tick_end, watch).chain().run_if(in_state(AppState::InGame)))
            .add_systems(First, frame_time)
            .add_systems(Last, (main_end, write_report).chain());
    }
}

#[derive(Default)]
struct Tracked {
    name: String,
    start_y: f32,
    last_action: u32,
    last_pos: Vec3,
    same_since: f32,
    reported_stuck: bool,
    reported_fall: bool,
    alive: bool,
}

#[derive(Resource, Default)]
pub struct Playtest {
    path: PathBuf,
    tick_t0: Option<Instant>,
    tick_ms: Vec<f32>,
    frame_ms: Vec<f32>,
    /// The main world's part of each frame (`First` to `Last`; the rest of
    /// the frame is the render world and presenting).
    main_ms: Vec<f32>,
    frame_start: Option<Instant>,
    last_frame: Option<Instant>,
    last_write: f32,
    stage_secs: f32,
    // Raiden
    start_y: Option<f32>,
    last_hp: Option<i32>,
    hp_hist: Vec<(f32, i32)>,
    hits: u32,
    min_hp: i32,
    deaths: u32,
    lock_since: Option<f32>,
    lock_hits: u32,
    /// Ticks of the stretch in hit reactions (not in events / grabs).
    lock_damage_ticks: u32,
    longest_lock: (f32, u32, f32),
    last_act: String,
    acts: Vec<(String, f32)>,
    events: Vec<String>,
    enemies: Vec<(Entity, Tracked)>,
}

fn tick_start(mut pt: ResMut<Playtest>) {
    pt.tick_t0 = Some(Instant::now());
}

fn tick_end(mut pt: ResMut<Playtest>) {
    if let Some(t0) = pt.tick_t0.take() {
        let ms = t0.elapsed().as_secs_f32() * 1000.0;
        pt.tick_ms.push(ms);
    }
}

fn frame_time(mut pt: ResMut<Playtest>, state: Res<State<AppState>>) {
    let now = Instant::now();
    if let Some(prev) = pt.last_frame {
        if *state.get() == AppState::InGame {
            let ms = (now - prev).as_secs_f32() * 1000.0;
            if ms > 150.0 {
                log::info!("slow frame: {ms:.0} ms");
            }
            pt.frame_ms.push(ms);
        }
    }
    pt.last_frame = Some(now);
    pt.frame_start = Some(now);
}

fn main_end(mut pt: ResMut<Playtest>, state: Res<State<AppState>>) {
    if let (Some(t0), AppState::InGame) = (pt.frame_start, state.get()) {
        let ms = t0.elapsed().as_secs_f32() * 1000.0;
        pt.main_ms.push(ms);
    }
}

fn out_of_control(act: &Act) -> bool {
    matches!(act, Act::Damage | Act::Event)
}

#[allow(clippy::type_complexity)]
fn watch(
    mut pt: ResMut<Playtest>,
    clock: Res<GameClock>,
    player: Query<&Controller, With<Player>>,
    enemies: Query<(Entity, &Enemy, &Brain, &GlobalTransform), Without<Player>>,
) {
    let t = clock.seconds();
    pt.stage_secs = t;
    let Ok(ctl) = player.single() else { return };
    let pos = ctl.body.pos;
    if !pos.is_finite() {
        let e = format!("{t:7.2} raiden_position_not_finite {pos:?}");
        if pt.events.last() != Some(&e) {
            pt.events.push(e);
        }
    }
    let start_y = *pt.start_y.get_or_insert(pos.y);
    if pos.y < start_y - 40.0 && !pt.events.iter().any(|e| e.contains("raiden_fell")) {
        pt.events.push(format!("{t:7.2} raiden_fell y={:.1} (start {:.1}) at {:.1},{:.1}", pos.y, start_y, pos.x, pos.z));
    }

    // Life.
    let hp = ctl.hp;
    if pt.last_hp.is_none() {
        pt.min_hp = hp;
    }
    let prev = pt.last_hp.unwrap_or(hp);
    if hp < prev {
        let lost = prev - hp;
        pt.hits += 1;
        if pt.lock_since.is_some() {
            pt.lock_hits += 1;
        }
        let act = ctl.act.name();
        pt.events.push(format!("{t:7.2} hit -{lost} hp {prev}->{hp} act={act} reaction={:#x}", ctl.damage_action));
        if lost as f32 > MAX_HP as f32 * 0.4 {
            pt.events.push(format!("{t:7.2} BIG_HIT -{lost} ({:.0}% of max life)", lost as f32 * 100.0 / MAX_HP as f32));
        }
    }
    if hp <= 0 && prev > 0 {
        pt.deaths += 1;
        // Life 2 s ago.
        let before = pt.hp_hist.iter().rev().find(|(ht, _)| t - ht >= 2.0).map_or(prev, |h| h.1);
        pt.events.push(format!("{t:7.2} DEATH (life 2 s before: {before})"));
        if before > MAX_HP / 2 {
            pt.events.push(format!("{t:7.2} INSTANT_KILL from {before} hp within 2 s"));
        }
    }
    pt.min_hp = pt.min_hp.min(hp);
    pt.last_hp = Some(hp);
    pt.hp_hist.push((t, hp));
    if pt.hp_hist.len() > 600 {
        pt.hp_hist.drain(..300);
    }

    // Out of control stretches.
    if out_of_control(&ctl.act) && hp > 0 {
        if pt.lock_since.is_none() {
            pt.lock_since = Some(t);
            pt.lock_hits = 0;
            pt.lock_damage_ticks = 0;
        }
        if ctl.act == Act::Damage {
            pt.lock_damage_ticks += 1;
        }
    } else if let Some(s) = pt.lock_since.take() {
        let len = t - s;
        if len > pt.longest_lock.0 {
            pt.longest_lock = (len, pt.lock_hits, s);
        }
        let damage_secs = pt.lock_damage_ticks as f32 / GameClock::HZ;
        if damage_secs > 6.0 || pt.lock_hits >= 3 {
            let hits = pt.lock_hits;
            pt.events.push(format!("{s:7.2} STUN_LOCK {len:.1} s out of control, {hits} hits during it"));
        }
    }
    let name = ctl.act.name().to_string();
    if name != pt.last_act {
        pt.acts.push((name.clone(), t));
        if pt.acts.len() > 4000 {
            pt.acts.drain(..2000);
        }
        pt.last_act = name;
    }

    // Enemies.
    for (e, en, brain, gt) in &enemies {
        let p = gt.translation();
        let i = match pt.enemies.iter().position(|(x, _)| *x == e) {
            Some(i) => i,
            None => {
                let name = format!("em{:04x}#{}", en.info.id & 0xFFFF, en.index);
                pt.enemies.push((e, Tracked { name, start_y: p.y, last_pos: p, last_action: brain.action(), same_since: t, alive: true, ..default() }));
                pt.enemies.len() - 1
            }
        };
        let mut ev = Vec::new();
        {
            let tr = &mut pt.enemies[i].1;
            if tr.alive && !brain.alive() {
                ev.push(format!("{t:7.2} enemy_down {}", tr.name));
            }
            tr.alive = brain.alive();
            if (!p.is_finite() || (p.y < tr.start_y - 40.0 && en.active && brain.alive())) && !tr.reported_fall {
                ev.push(format!("{t:7.2} ENEMY_FELL {} y={:.1} (start {:.1})", tr.name, p.y, tr.start_y));
                tr.reported_fall = true;
            }
            let action = brain.action();
            if action != tr.last_action || p.distance(tr.last_pos) > 0.05 {
                tr.last_action = action;
                tr.last_pos = p;
                tr.same_since = t;
            } else if en.active && brain.alive() && t - tr.same_since > 20.0 && p.distance(pos) < 25.0 && !tr.reported_stuck {
                ev.push(format!("{t:7.2} ENEMY_STUCK {} action {action:#x} for {:.0} s, {:.1} m from Raiden", tr.name, t - tr.same_since, p.distance(pos)));
                tr.reported_stuck = true;
            }
        }
        pt.events.extend(ev);
    }
}

pub fn exit_after(cli: Res<crate::cli::Cli>, clock: Res<GameClock>, mut exit: MessageWriter<AppExit>) {
    if cli.exit_after.is_some_and(|s| clock.seconds() >= s) {
        exit.write(AppExit::Success);
    }
}

fn pct(v: &mut [f32], q: f32) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    v[((v.len() - 1) as f32 * q).round() as usize]
}

fn report(pt: &Playtest) -> String {
    let mut s = String::new();
    let mut tick = pt.tick_ms.clone();
    let mut frame = pt.frame_ms.clone();
    let _ = writeln!(s, "stage_seconds: {:.2}", pt.stage_secs);
    let _ = writeln!(s, "hits_taken: {}", pt.hits);
    let _ = writeln!(s, "min_hp: {}", pt.min_hp);
    let _ = writeln!(s, "end_hp: {}", pt.last_hp.unwrap_or(0));
    let _ = writeln!(s, "deaths: {}", pt.deaths);
    let _ = writeln!(s, "longest_out_of_control: {:.2} s at {:.2} ({} hits)", pt.longest_lock.0, pt.longest_lock.2, pt.longest_lock.1);
    let _ = writeln!(s, "ticks: {}", tick.len());
    let _ = writeln!(s, "tick_ms_p50: {:.2}", pct(&mut tick, 0.5));
    let _ = writeln!(s, "tick_ms_p99: {:.2}", pct(&mut tick, 0.99));
    let _ = writeln!(s, "tick_ms_max: {:.2}", tick.last().copied().unwrap_or(0.0));
    let _ = writeln!(s, "ticks_over_16ms: {}", pt.tick_ms.iter().filter(|&&m| m > 16.7).count());
    let _ = writeln!(s, "frames: {}", frame.len());
    let _ = writeln!(s, "frame_ms_p50: {:.2}", pct(&mut frame, 0.5));
    let _ = writeln!(s, "frame_ms_p99: {:.2}", pct(&mut frame, 0.99));
    let _ = writeln!(s, "frame_ms_max: {:.2}", frame.last().copied().unwrap_or(0.0));
    let mut main = pt.main_ms.clone();
    let _ = writeln!(s, "main_ms_p50: {:.2}", pct(&mut main, 0.5));
    let _ = writeln!(s, "main_ms_p99: {:.2}", pct(&mut main, 0.99));
    let _ = writeln!(s, "frames_over_33ms: {}", pt.frame_ms.iter().filter(|&&m| m > 33.4).count());
    let _ = writeln!(s, "enemies_seen: {}", pt.enemies.len());
    let _ = writeln!(s, "enemies_down: {}", pt.enemies.iter().filter(|(_, t)| !t.alive).count());
    let _ = writeln!(s, "events:");
    for e in &pt.events {
        let _ = writeln!(s, "  {e}");
    }
    let _ = writeln!(s, "acts:");
    let mut line = String::new();
    for (a, t) in pt.acts.iter() {
        let _ = write!(line, "{t:.1} {a}; ");
        if line.len() > 150 {
            let _ = writeln!(s, "  {line}");
            line.clear();
        }
    }
    if !line.is_empty() {
        let _ = writeln!(s, "  {line}");
    }
    s
}

fn write_report(mut pt: ResMut<Playtest>, mut exit: MessageReader<AppExit>, clock: Res<GameClock>) {
    let exiting = exit.read().next().is_some();
    let t = clock.total as f32 / GameClock::HZ;
    if !exiting && t - pt.last_write < 5.0 {
        return;
    }
    pt.last_write = t;
    if let Err(e) = std::fs::write(&pt.path, report(&pt)) {
        warn!("playtest report {}: {e}", pt.path.display());
    }
}
