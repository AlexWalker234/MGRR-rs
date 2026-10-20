//! Raiden body states of batch 13 (`BodyStatePl0010` machine): the parts of
//! `DashStatePl0010` (init `0x00B90D00`, update `0x00BAA0F0`, enter `0x00BC9C70`),
//! `IdleStatePl0010_execute` (`0x00BCA750`), `LandingStatePl0010_execute`
//! (`0x00BDF1A0`), the free-run Run execute (`0x00BE09A0`) and `GlobalStatePl0010`
//! enter / exit (`0x00BAAAD0` / `0x00BAAF90`) the controller's state code
//! (`controller/tick.rs`, `controller/enter.rs`) does not run in the exe's form.
//!
//! Engine calls are [`BodyEngine`] methods, called in the exe's order; the words the
//! functions write are in the plain structs. State requests are `0x00D82510(id, prio)`.
#![allow(dead_code)] // the parts not wired live (`controller/body_wire.rs`) stay tested ports

/// `kLowerLimitOfWalk` squared stand-in used by the Idle's height test: the stick
/// length² past 160000 (400², `0x00BCA750`).
pub const IDLE_HEIGHT_STICK2: f32 = 160_000.0;
/// `0x0163D214`: the Run's 0x16 request delay (1/6 s).
pub const RUN_16_DELAY: f32 = 0.166_666_67;
/// `0x00BE09A0`: the turn parameters the run writes with the run button
/// (`+0x4180` rate, `+0x417C` 30°, `+0x4184` threshold).
pub const RUN_TURN_RATE: f32 = 0.3;
pub const RUN_TURN_MAX: f32 = 0.523_598_8;

/// State ids of the body machine named by these functions.
pub mod state {
    pub const DASH: u32 = 10;
    pub const FALL_E: u32 = 0xE;
    pub const IDLE: u32 = 0x11;
    /// `LowOverJumpStatePl0010` and `MiddleCatLeapStatePl0010` (the state factory
    /// `0x00B91CC0`, `raiden_state_factory::STATE_TABLE`): the height requests.
    pub const LOW_OVER_JUMP: u32 = 0x15;
    pub const MIDDLE_CAT_LEAP: u32 = 0x16;
}

/// Units whose presence in the motion map (`0x00A95CE0`) sends `0x00BC9C70` straight
/// to the gear change (in the exe's test order).
pub const DASH_ENTER_GEAR_UNITS: [u32; 27] = [
    0x68, 0x69, 0x64, 0x65, 0x66, 0x67, 0x6B, 0x6A, 0x6C, 0x6F, 0x48, 0x49, 0xA5, 0xA4, 0xA6, 0x32, 0x2E, 0xAF, 0x9A,
    0x84, 0x85, 0x82, 0x83, 0x89, 0x8A, 0x87, 0x88,
];

/// Engine calls of these states (defaults answer "nothing").
pub trait BodyEngine {
    /// `0x00D82510(id, prio)`: state request.
    fn request(&mut self, _id: u32, _prio: u32) {}
    /// `0x00A94DB0(id)`: the motion of map id `id` finished.
    fn unit_finished(&mut self, _id: u32) -> bool {
        false
    }
    /// `0x00A95CE0(id)`: map id present.
    fn unit_present(&mut self, _id: u32) -> bool {
        false
    }
    /// `0x00A9F760(n)`: the motion of unit / layer `n` plays.
    fn layer_playing(&mut self, _n: u32) -> bool {
        false
    }
    /// `0x00A9F7D0(n)`: the motion data window of `n`.
    fn layer_window(&mut self, _n: u32) -> bool {
        false
    }
    /// `0x00A95270(n, frame)`: frame passed.
    fn frame_passed(&mut self, _n: u32, _frame: u32) -> bool {
        false
    }
    /// `0x00AA9280(id)`: play a mapped motion; its handle.
    fn play(&mut self, _id: u32) -> i32 {
        -1
    }
    /// `0x00A96070(handle, flags, 1)`: stop / flag a motion.
    fn stop(&mut self, _handle: i32, _flags: u32) {}
    /// `0x00BA9E10(state, +0x4C)`: the slide / dash foot pick.
    fn foot_pick(&mut self, _f4c: i32) -> u32 {
        0
    }
    /// `0x00BA9ED0(state, unit, blend)`: the dash gear change.
    fn gear_change(&mut self, _unit: u32, _blend: f32) {}
    /// `0x00BA9990`: the sheathe veto.
    fn sheathe_veto(&mut self) -> bool {
        false
    }
    /// `0x00BA9BF0(state, 1)`: the ninja run's sheathe.
    fn sheathe(&mut self) {}
    /// The dash start: `0x00A95F70(0)`, `0x00A8C930(0, 0x004039A0(9, self, 0))`,
    /// `0x00A96030(0, +0x53E0)`, `0x00A95FB0(+0x53E0)`.
    fn dash_start_layers(&mut self) {}
    /// `0x00A9E120(3, 0x711, 0)`: the sheath to the hip.
    fn sheath_711(&mut self) {}
    /// Raiden `vtable +0x70(&(0, y, 0))`.
    fn vcall_70(&mut self, _y: f32) {}
    /// `0x008E0B70(0)`, `0x008E0BA0(0)`.
    fn proxy_clear(&mut self) {}
    /// `0x008E2740`: the proxy has ground.
    fn proxy_ground(&mut self) -> bool {
        true
    }
    /// `0x008E28A0`: the proxy's radius.
    fn proxy_radius(&mut self) -> f32 {
        0.0
    }
    /// `0x00B8AF00`: the free-run stick yaw.
    fn stick_yaw(&mut self) {}
    /// `0x00A947E0(0, 0, 0, w)`: blend parameter of layer 0.
    fn blend_param(&mut self, _w: f32) {}
    /// `0x00BB8AE0(.., 0x32)`: the parkour kind request.
    fn parkour_request(&mut self, _prio: u32) {}
    /// `0x00BB8D00(.., 0x19, 1, 1)`: dash or idle.
    fn dash_or_idle(&mut self, _prio: u32) {}
    /// `0x00BB8DD0(.., 0x4B)`: the free-run turn request.
    fn turn_request(&mut self, _prio: u32) {}
    /// Layer 0's map entry (`0x00A95CA0(0)` searched in `+0x75C`'s list): its word
    /// `+0x28` (`0x008D7F90`); `None` when the slot is not in the list.
    fn layer0_entry_28(&mut self) -> Option<bool> {
        None
    }
    /// `0x00BD3730` / `0x00BD37F0` / `0x00BD3910` / `0x00BD39D0`: the parkour foot
    /// effects (`which` = the function, `a`, `b` its arguments; `b` 0 when absent).
    fn foot_fx(&mut self, _which: u32, _a: u32, _b: u32) {}
}

// ---------------------------------------------------------------- DashStatePl0010

/// `DashStatePl0010` work (the state object's words).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DashWork {
    /// `+0x20`: enter already ran (`0x00BC9C70` skips to the base enter).
    pub f20: u32,
    /// `+0x24`: the state's pending word (`0x25` cleared by the update).
    pub f24: i32,
    /// `+0x2C`: the previous state's id (`0x00D82410`).
    pub f2c: i32,
    pub f30: u32,
    pub f34: u32,
    /// `+0x3C`: the start unit's handle.
    pub f3c: i32,
    /// `+0x44` / `+0x48` / `+0x4C`: the context's `+0x38` / `+0x3C` / `+0x40` (the
    /// execute's gear-up timer, its 1 s wait and the gear, `0x00BDD4E0`).
    pub f44: f32,
    pub f48: f32,
    pub f4c: i32,
    /// `+0x50`: the gear is up.
    pub f50: bool,
    /// `+0x54`: 60.
    pub f54: f32,
    pub f58: u32,
    pub f5c: u32,
    pub f60: u32,
    /// `+0x70..+0x8C` (the flick test's last stick and counters).
    pub f70: [f32; 8],
    /// `+0x90`: the post-slash timer (−1 off).
    pub f90: f32,
    pub f94: u32,
    pub f98: u32,
    /// `+0xA0..+0xB4`.
    pub fa0: [u32; 6],
}

/// Original: 0x00B90D00 (`DashStatePl0010` slot 8, init) -- after the base init
/// (`0x00D82210`, `base_ok`): the work cleared, `+0x3C` −1, `+0x90` −1, `+0x54` 60, the
/// context's `+0x38` / `+0x3C` / `+0x40` copied to `+0x44` / `+0x48` / `+0x4C`, and
/// `+0x50` = (`+0x4C` != 2). `None` when the base init fails.
pub fn dash_init(base_ok: bool, ctx38: f32, ctx3c: f32, ctx40: i32) -> Option<DashWork> {
    if !base_ok {
        return None;
    }
    Some(DashWork { f3c: -1, f90: -1.0, f44: ctx38, f48: ctx3c, f4c: ctx40, f54: 60.0, f50: ctx40 != 2, ..Default::default() })
}

/// Original: 0x00BAA0F0 (`DashStatePl0010` update) -- the start unit `0x36`, or `0x3D` /
/// `0x3E`, finished: the gear change to the foot pick (blend 5), `+0x50` = 1. With
/// `DAT_01BEA090` bit 22 (`f090`): the proxy object's `+0x550` (`p550`) in (0, 1] with
/// `+0x548` (`p548`) ≤ 1 → `vtable +0x70(&(0, p550, 0))`; `+0x24` 0x25 → −1. Then the
/// base update (`0x00D822A0`, the caller's).
pub fn dash_update(w: &mut DashWork, f090: u32, p550: f32, p548: f32, e: &mut impl BodyEngine) {
    if e.unit_finished(0x36) {
        let u = e.foot_pick(w.f4c);
        e.gear_change(u, 5.0);
        w.f50 = true;
    }
    if e.unit_finished(0x3D) || e.unit_finished(0x3E) {
        let u = e.foot_pick(w.f4c);
        e.gear_change(u, 5.0);
        w.f50 = true;
    }
    if f090 & 0x40_0000 != 0 {
        if p550 != 0.0 && p550 <= 1.0 && p548 <= 1.0 {
            e.vcall_70(p550);
        }
        if w.f24 == 0x25 {
            w.f24 = -1;
        }
    }
}

/// The `Pl0000` words `0x00BC9C70` writes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DashEnterPl {
    /// The proxy's `+0x104` / `+0x118` (`+0x764`).
    pub proxy_104: u32,
    pub proxy_118: u32,
    /// The saved turn parameters `+0x4188..+0x4190` from `+0x417C..+0x4184`.
    pub turn: [f32; 3],
    pub turn_saved: [f32; 3],
    /// `+0x5074`.
    pub f5074: u32,
    /// `+0xB74`: set once the ninja run's sheathe has played (`0x00BA9BF0`).
    pub b74: bool,
}

/// Original: 0x00BC9C70 (`DashStatePl0010` enter) -- with `+0x20` clear: the proxy's
/// `+0x104` cleared and `+0x118` = 1, the context's word `0x1C` cleared (`ctx1c`), the
/// turn parameters saved, the sheath to `0x711` under `DAT_01BEA090` bit 31, `+0x5074`
/// = 0. Then one of the units of [`DASH_ENTER_GEAR_UNITS`] present, or `+0x2C` 0x25:
/// the gear change to the foot pick (blend 5), `+0x50` = 1; else with the context's
/// word `0xD` (`ctx0d`) 0 the start (`+0x3C` = `0x00AA9280(0x36)` and the layers),
/// otherwise the gear change to the foot pick at blend 0. The exe's later `0xA4` /
/// `0xA5` branches (units `0x3B`/`0x40`, `0x3C`/`0x41` at blend 5) are unreachable:
/// both ids are in the list above. Then `0x00A96070(−1, 0x4000, 1)`; `+0xB74` clear
/// and no sheathe veto → the sheathe. Then the base enter (`0x00D82220`, the caller's).
pub fn dash_enter(w: &mut DashWork, pl: &mut DashEnterPl, ctx1c: &mut u32, ctx0d: u32, f090: u32, e: &mut impl BodyEngine) {
    if w.f20 != 0 {
        return;
    }
    pl.proxy_104 = 0;
    pl.proxy_118 = 1;
    *ctx1c = 0;
    pl.turn_saved = pl.turn;
    if f090 & 0x8000_0000 != 0 {
        e.sheath_711();
    }
    pl.f5074 = 0;
    let listed = DASH_ENTER_GEAR_UNITS.iter().any(|&u| e.unit_present(u));
    if listed || w.f2c == 0x25 {
        let u = e.foot_pick(w.f4c);
        e.gear_change(u, 5.0);
        w.f50 = true;
    } else if ctx0d == 0 {
        w.f3c = e.play(0x36);
        e.dash_start_layers();
    } else {
        let u = e.foot_pick(w.f4c);
        e.gear_change(u, 0.0);
    }
    e.stop(-1, 0x4000);
    if !pl.b74 && !e.sheathe_veto() {
        e.sheathe();
    }
}

// ---------------------------------------------------------------- shared inputs

/// The `Pl0000` / context words the Idle, Landing and Run executes read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BodyIn {
    /// `+0xD28`: the stick length².
    pub stick2: f32,
    /// `+0x40D4` `+0x14C`: the walk limit (squared in the tests).
    pub walk_limit: f32,
    /// `+0xCF8 & +0xE48`: the run button held.
    pub run_held: bool,
    /// `+0xB74` (set once the ninja run's sheathe has played).
    pub b74: bool,
    /// `+0x4254` / `+0x4250`: the hip layer's flag and height; `+0x764` `+0xFC` the
    /// proxy's height.
    pub f4254: bool,
    pub f4250: f32,
    pub proxy_fc: f32,
    /// The analyzer records the context reaches through `+0xC0` `+4`: `+0x384` with
    /// height `+0x388` (request 0x16), `+0x234` with height `+0x238` (request 0x15).
    pub rec_384: bool,
    pub rec_388: f32,
    pub rec_234: bool,
    pub rec_238: f32,
}

impl BodyIn {
    fn moving(&self) -> bool {
        self.walk_limit * self.walk_limit < self.stick2
    }
    /// `0x008E28A0` × 2 + the proxy's height: the reach of the height requests.
    fn reach(&self, e: &mut impl BodyEngine) -> f32 {
        let r = e.proxy_radius();
        r + r + self.proxy_fc
    }
}

// ---------------------------------------------------------------- IdleStatePl0010

/// `IdleStatePl0010` work.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IdleWork {
    /// `+0x8`: the state time (frames).
    pub time: f32,
    /// `+0x24`: the pending word (5 holds the requests back).
    pub f24: i32,
    /// `+0x30`: out of Blade Mode.
    pub f30: bool,
    /// `+0x34`: the hip layer's handle.
    pub f34: i32,
}

/// Original: 0x00BCA750 (`IdleStatePl0010` execute) -- the proxy fields cleared; with
/// none of layers 8..11 playing and `+0xB74` set, or one of their windows open with the
/// stick past the walk limit, and `+0x24` != 5: the parkour (0x32), dash-or-idle
/// (0x19) and turn (0x4B) requests and `+0x5080` = 1 (`f5080`). The hip layer: with
/// `+0x4254`, its height within the proxy's, one of layers 8..11 playing and `+0x34`
/// != −1: frame 30 passed on layer 8 or 9 → `+0x34` = `0x00AA9280(0xD)`; then
/// `0x00A96070(+0x34, 0x80, 1)`. The run button up and the stick past 400: the height
/// requests 0x16 / 0x15 (100) by the records within twice the proxy radius plus its
/// height. Out of Blade Mode with the time past 1: unit 7.
pub fn idle_execute(w: &mut IdleWork, b: &BodyIn, f5080: &mut u32, e: &mut impl BodyEngine) {
    e.proxy_clear();
    let none_playing = (8..=11).all(|n| !e.layer_playing(n));
    let quiet = none_playing && b.b74;
    let window = (8..=11).any(|n| e.layer_window(n));
    let go = if window { quiet || b.moving() } else { quiet };
    if go && w.f24 != 5 {
        e.parkour_request(0x32);
        e.dash_or_idle(0x19);
        e.turn_request(0x4B);
        *f5080 = 1;
    }
    if b.f4254 && b.f4250 <= b.proxy_fc && (8..=11).any(|n| e.layer_playing(n)) && w.f34 != -1 {
        if e.frame_passed(8, 0x1E) || e.frame_passed(9, 0x1E) {
            w.f34 = e.play(0xD);
        }
        e.stop(w.f34, 0x80);
    }
    if !b.run_held && IDLE_HEIGHT_STICK2 < b.stick2 {
        let h = b.reach(e);
        if b.rec_384 && b.rec_388 <= h {
            e.request(state::MIDDLE_CAT_LEAP, 100);
        }
        if b.rec_234 && b.rec_238 <= h {
            e.request(state::LOW_OVER_JUMP, 100);
        }
    }
    if w.f30 && w.time > 1.0 {
        e.play(7);
    }
}

// ---------------------------------------------------------------- LandingStatePl0010

/// Original: 0x00BDF1A0 (`LandingStatePl0010` execute) -- the stick yaw and the proxy
/// fields; landing unit (`+0x30`) 100: the stick under the walk limit or the run
/// button up → Idle (0x32); unit 0x66: the same Idle request, and with the stick and
/// the button the Dash (0x32). The hip layer: with `+0x4254` within the proxy's height
/// and layer 0's map entry's word `+0x28` set → `0x00A96070(0, 0x80, 1)`. The run
/// button held: the foot effects `(0xD, 0xC)`, `0xD`, `(0xB, 10)`, `10`.
pub fn landing_execute(unit: i32, b: &BodyIn, e: &mut impl BodyEngine) {
    e.stick_yaw();
    e.proxy_clear();
    let lim2 = b.walk_limit * b.walk_limit;
    if unit == 100 && (b.stick2 <= lim2 || !b.run_held) {
        e.request(state::IDLE, 0x32);
    }
    if unit == 0x66 {
        if b.stick2 <= lim2 || !b.run_held {
            e.request(state::IDLE, 0x32);
        }
        if lim2 < b.stick2 && b.run_held {
            e.request(state::DASH, 0x32);
        }
    }
    if b.f4254 && b.f4250 <= b.proxy_fc && e.layer0_entry_28() == Some(true) {
        e.stop(0, 0x80);
    }
    if b.run_held {
        e.foot_fx(0x00BD_3730, 0xD, 0xC);
        e.foot_fx(0x00BD_37F0, 0xD, 0);
        e.foot_fx(0x00BD_3910, 0xB, 10);
        e.foot_fx(0x00BD_39D0, 10, 0);
    }
}

// ---------------------------------------------------------------- free-run Run

/// The free-run Run state's work.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunWork {
    /// `+0x4`: the state's own id.
    pub id: u32,
    /// `+0x8`: the state time.
    pub time: f32,
    /// `+0x30`: the blend unit (−1 none).
    pub f30: i32,
    /// `+0x34` / `+0x38`: the height requests' timers.
    pub f34: f32,
    pub f38: f32,
}

/// The `Pl0000` words the Run execute reads / writes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunPl {
    /// `+0x41E0` the analyzer's ground record, `+0x41E4` its depth; `+0x40D4` `+0x160`
    /// the fall limit.
    pub f41e0: bool,
    pub f41e4: f32,
    pub k160: f32,
    /// The turn parameters `+0x4180` / `+0x417C` / `+0x4184`.
    pub f4180: f32,
    pub f417c: f32,
    pub f4184: f32,
}

/// Original: 0x00BE09A0 (the free-run Run execute) -- the proxy fields; no ground and
/// no ground record (or it past the fall limit) → 0xE (100); with the stick and the
/// run button the turn parameters 0.3 / 30° / 0 and the stick yaw; the blend
/// parameter min(time, 1) when `+0x30` != −1. The stick under the walk limit clears
/// both timers; past it, the 0x16 record within reach counts `+0x34` up by the
/// context's step (`ctx_dt`) and asks 0x16 (100) from 1/6 s, the 0x15 record counts
/// `+0x38` and asks 0x15 (100). Then Dash (10) with the stick and button, else Idle
/// (0x11), requested (0x19) when it is not this state; the foot effect `0xC`.
pub fn run_execute(w: &mut RunWork, pl: &mut RunPl, b: &BodyIn, ctx_dt: f32, e: &mut impl BodyEngine) {
    e.proxy_clear();
    if !e.proxy_ground() && (!pl.f41e0 || pl.k160 <= pl.f41e4) {
        e.request(state::FALL_E, 100);
    }
    if b.moving() && b.run_held {
        pl.f4180 = RUN_TURN_RATE;
        pl.f417c = RUN_TURN_MAX;
        pl.f4184 = 0.0;
        e.stick_yaw();
    }
    if w.f30 != -1 {
        e.blend_param(w.time.min(1.0));
    }
    if !b.moving() {
        w.f34 = 0.0;
        w.f38 = 0.0;
    } else {
        let h = b.reach(e);
        if b.rec_384 && b.rec_388 <= h {
            w.f34 += ctx_dt;
            if RUN_16_DELAY <= w.f34 {
                e.request(state::MIDDLE_CAT_LEAP, 100);
            }
        }
        if b.rec_234 && b.rec_238 <= h {
            w.f38 += ctx_dt;
            e.request(state::LOW_OVER_JUMP, 100);
        }
    }
    let want = if b.moving() && b.run_held { state::DASH } else { state::IDLE };
    if want != w.id {
        e.request(want, 0x19);
    }
    e.foot_fx(0x00BD_39D0, 0xC, 0);
}

// ---------------------------------------------------------------- GlobalStatePl0010

/// What `GlobalStatePl0010` enter / exit write besides the mirror pairs
/// (`controller::MIRROR_PAIRS`) and the gravity (`physics::GRAVITY`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GlobalWork {
    /// The context's `+0x40` / `+0x38` / `+0x3C` / `+0x34`.
    pub ctx40: u32,
    pub ctx38: u32,
    pub ctx3c: u32,
    pub ctx34: u32,
    /// `+0x507C`.
    pub f507c: u32,
    /// The proxy's attribute word 2 (`0x008E5270` / `0x008E5370` bit 4).
    pub attr2: u32,
    /// The proxy's gravity scale `+0xF4` (× the world's `DAT_01885D20 +0x14`).
    pub gravity: f32,
    /// The layers stopped by the exit (`0x00A94BC0(n, 0)`) and the EST stopped
    /// (`0x00A8C9B0(0, 8, 0.2, 0)`).
    pub layers_off: Vec<u32>,
    pub est_off: Option<(u32, f32)>,
}

/// Original: 0x00BAAAD0 (`GlobalStatePl0010` enter, the fields) -- context `+0x40` = 2,
/// `+0x38` / `+0x3C` = 0, `+0x507C` = 0, the pair list, gravity = world × 5, attribute
/// bit 4 on.
pub fn global_enter(g: &mut GlobalWork, world_g: f32) {
    g.ctx40 = 2;
    g.ctx38 = 0;
    g.ctx3c = 0;
    g.f507c = 0;
    g.gravity = world_g * 5.0;
    g.attr2 |= 4;
}

/// Original: 0x00BAAF90 (`GlobalStatePl0010` exit, the fields) -- EST 8 stopped (0.2),
/// layers 4 / 3 / 2 off, gravity × 0.75, attribute bit 4 off, the pair list freed,
/// context `+0x34` = 0.
pub fn global_exit(g: &mut GlobalWork) {
    g.est_off = Some((8, 0.2));
    g.layers_off = vec![4, 3, 2];
    g.gravity *= 0.75;
    g.attr2 &= !4;
    g.ctx34 = 0;
}

// ---------------------------------------------------------------- Idle stop unit

/// The stop pair `0x00BAB310` picks: `GearMax` (8 / 9 with EST `0x20` / `0x21`) or
/// `GearMin` (10 / 11), the member by the foot phase (`0x00B8AFD0` 3: the first).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopPair {
    Max,
    Min,
}

/// Original: 0x00BAB310 -- the free-run Idle's stop unit by the state it came from
/// (`+0x2C`: 10 the Dash, 0x23, 0x25 the short cliff), the gear (context `+0x40`) and
/// the landing units `0x68` / `0x69` / `0x64` present: `GearMax` from the Dash past gear
/// 2, from 0x23 or over a landing unit; else `GearMin` from the Dash or the short
/// cliff; else none (-1).
pub fn idle_stop_pair(from: i32, gear: i32, landing_present: bool) -> Option<StopPair> {
    if (from == 10 || from == 0x23 || landing_present) && (gear > 2 || from != 10) {
        Some(StopPair::Max)
    } else if from == 0x25 || from == 10 {
        Some(StopPair::Min)
    } else {
        None
    }
}

/// The landing units `0x00BAB310` asks about (`0x00A95CE0`).
pub const IDLE_STOP_LANDING_UNITS: [u32; 3] = [0x68, 0x69, 0x64];

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct E {
        log: Vec<String>,
        finished: Vec<u32>,
        present: Vec<u32>,
        playing: Vec<u32>,
        window: Vec<u32>,
        frames: Vec<u32>,
        ground: bool,
        entry: Option<bool>,
    }
    impl BodyEngine for E {
        fn request(&mut self, id: u32, prio: u32) {
            self.log.push(format!("req{id:X}:{prio}"));
        }
        fn unit_finished(&mut self, id: u32) -> bool {
            self.finished.contains(&id)
        }
        fn unit_present(&mut self, id: u32) -> bool {
            self.present.contains(&id)
        }
        fn layer_playing(&mut self, n: u32) -> bool {
            self.playing.contains(&n)
        }
        fn layer_window(&mut self, n: u32) -> bool {
            self.window.contains(&n)
        }
        fn frame_passed(&mut self, n: u32, _f: u32) -> bool {
            self.frames.contains(&n)
        }
        fn play(&mut self, id: u32) -> i32 {
            self.log.push(format!("play{id:X}"));
            id as i32 + 100
        }
        fn stop(&mut self, h: i32, f: u32) {
            self.log.push(format!("stop{h}:{f:X}"));
        }
        fn foot_pick(&mut self, f4c: i32) -> u32 {
            0x3B + f4c as u32
        }
        fn gear_change(&mut self, u: u32, b: f32) {
            self.log.push(format!("gear{u:X}:{b}"));
        }
        fn sheathe(&mut self) {
            self.log.push("sheathe".into());
        }
        fn dash_start_layers(&mut self) {
            self.log.push("layers".into());
        }
        fn vcall_70(&mut self, y: f32) {
            self.log.push(format!("v70:{y}"));
        }
        fn proxy_ground(&mut self) -> bool {
            self.ground
        }
        fn proxy_radius(&mut self) -> f32 {
            0.5
        }
        fn parkour_request(&mut self, p: u32) {
            self.log.push(format!("parkour{p:X}"));
        }
        fn dash_or_idle(&mut self, p: u32) {
            self.log.push(format!("dash_or_idle{p:X}"));
        }
        fn turn_request(&mut self, p: u32) {
            self.log.push(format!("turn{p:X}"));
        }
        fn layer0_entry_28(&mut self) -> Option<bool> {
            self.entry
        }
        fn foot_fx(&mut self, w: u32, a: u32, b: u32) {
            self.log.push(format!("fx{w:X}:{a:X},{b:X}"));
        }
    }

    #[test]
    fn dash_init_words() {
        assert_eq!(dash_init(false, 1.0, 2.0, 3), None);
        let w = dash_init(true, 1.0, 2.0, 2).unwrap();
        assert_eq!((w.f3c, w.f90, w.f54, w.f50, w.f44, w.f48, w.f4c), (-1, -1.0, 60.0, false, 1.0, 2.0, 2));
        assert!(dash_init(true, 0.0, 0.0, 3).unwrap().f50);
    }

    #[test]
    fn dash_update_gear_and_bit22() {
        let mut w = DashWork { f4c: 2, f24: 0x25, ..Default::default() };
        let mut e = E { finished: vec![0x3E], ..Default::default() };
        dash_update(&mut w, 0, 0.5, 0.5, &mut e);
        assert!(w.f50);
        assert_eq!(e.log, ["gear3D:5"]);
        assert_eq!(w.f24, 0x25);
        let mut e = E::default();
        dash_update(&mut w, 0x40_0000, 0.5, 2.0, &mut e);
        assert!(e.log.is_empty());
        assert_eq!(w.f24, -1);
        dash_update(&mut w, 0x40_0000, 1.0, 1.0, &mut e);
        assert_eq!(e.log, ["v70:1"]);
    }

    #[test]
    fn dash_enter_paths() {
        let mut pl = DashEnterPl { turn: [1.0, 2.0, 3.0], ..Default::default() };
        let mut c1c = 9;
        // The start.
        let mut w = DashWork { f4c: 3, ..Default::default() };
        let mut e = E::default();
        dash_enter(&mut w, &mut pl, &mut c1c, 0, 0, &mut e);
        assert_eq!((w.f3c, c1c, pl.turn_saved, pl.proxy_118), (154, 0, [1.0, 2.0, 3.0], 1));
        assert_eq!(e.log, ["play36", "layers", "stop-1:4000", "sheathe"]);
        // A listed unit: the gear at blend 5.
        let mut w = DashWork { f4c: 3, ..Default::default() };
        pl.b74 = true;
        let mut e = E { present: vec![0xA4], ..Default::default() };
        dash_enter(&mut w, &mut pl, &mut c1c, 0, 0, &mut e);
        assert!(w.f50);
        assert_eq!(e.log, ["gear3E:5", "stop-1:4000"]);
        // Context word 0xD set: the gear at blend 0.
        let mut w = DashWork { f4c: 2, ..Default::default() };
        let mut e = E::default();
        dash_enter(&mut w, &mut pl, &mut c1c, 1, 0, &mut e);
        assert!(!w.f50);
        assert_eq!(e.log, ["gear3D:0", "stop-1:4000"]);
        // Already entered.
        let mut w = DashWork { f20: 1, ..Default::default() };
        let mut e = E::default();
        dash_enter(&mut w, &mut pl, &mut c1c, 0, 0, &mut e);
        assert!(e.log.is_empty());
    }

    fn body() -> BodyIn {
        BodyIn { walk_limit: 250.0, b74: true, ..Default::default() }
    }

    #[test]
    fn idle_requests_gate() {
        let mut w = IdleWork::default();
        let mut f = 0;
        let mut e = E::default();
        idle_execute(&mut w, &body(), &mut f, &mut e);
        assert_eq!(e.log, ["parkour32", "dash_or_idle19", "turn4B"]);
        assert_eq!(f, 1);
        // A layer playing without a window: none.
        let mut e = E { playing: vec![9], ..Default::default() };
        f = 0;
        idle_execute(&mut w, &body(), &mut f, &mut e);
        assert_eq!(f, 0);
        // Its window open and the stick past the limit: the requests.
        let mut e = E { playing: vec![9], window: vec![9], ..Default::default() };
        idle_execute(&mut w, &BodyIn { stick2: 70_000.0, ..body() }, &mut f, &mut e);
        assert_eq!(f, 1);
        // +0x24 5 holds them.
        w.f24 = 5;
        f = 0;
        idle_execute(&mut w, &body(), &mut f, &mut E::default());
        assert_eq!(f, 0);
    }

    #[test]
    fn idle_hip_heights_and_unit7() {
        let mut w = IdleWork { f24: 5, f34: 3, f30: true, time: 2.0 };
        let b = BodyIn { f4254: true, f4250: 1.0, proxy_fc: 1.5, stick2: 200_000.0, rec_384: true, rec_388: 2.5, rec_234: true, rec_238: 2.6, ..body() };
        let mut e = E { playing: vec![8], frames: vec![8], ..Default::default() };
        idle_execute(&mut w, &b, &mut 0, &mut e);
        assert_eq!(w.f34, 113);
        assert_eq!(e.log, ["playD", "stop113:80", "req16:100", "play7"]);
    }

    #[test]
    fn landing_requests() {
        let mut e = E::default();
        landing_execute(0x66, &BodyIn { stick2: 70_000.0, run_held: true, ..body() }, &mut e);
        assert_eq!(e.log[0], "reqA:50");
        assert_eq!(e.log.len(), 5);
        let mut e = E { entry: Some(true), ..Default::default() };
        landing_execute(100, &BodyIn { f4254: true, ..body() }, &mut e);
        assert_eq!(e.log, ["req11:50", "stop0:80"]);
    }

    #[test]
    fn run_requests() {
        let mut w = RunWork { id: 0x11, f30: -1, ..Default::default() };
        let mut pl = RunPl { f41e0: true, f41e4: 0.1, k160: 1.0, ..Default::default() };
        let b = BodyIn { stick2: 70_000.0, run_held: true, rec_384: true, rec_388: 0.5, ..body() };
        let mut e = E { ground: true, ..Default::default() };
        run_execute(&mut w, &mut pl, &b, 0.1, &mut e);
        assert_eq!((pl.f4180, pl.f417c), (RUN_TURN_RATE, RUN_TURN_MAX));
        assert_eq!(e.log, ["reqA:25", "fxBD39D0:C,0"]);
        run_execute(&mut w, &mut pl, &b, 0.1, &mut e);
        assert!(e.log.contains(&"req16:100".into()));
        let mut e = E::default();
        run_execute(&mut w, &mut pl, &body(), 0.1, &mut e);
        assert_eq!(w.f34, 0.0);
        assert_eq!(e.log, ["fxBD39D0:C,0"]);
        pl.f41e0 = false;
        let mut e = E::default();
        run_execute(&mut w, &mut pl, &body(), 0.1, &mut e);
        assert_eq!(e.log[0], "reqE:100");
    }

    #[test]
    fn global_fields() {
        let mut g = GlobalWork { ctx38: 1, ..Default::default() };
        global_enter(&mut g, -9.8);
        assert_eq!((g.ctx40, g.ctx38, g.attr2), (2, 0, 4));
        global_exit(&mut g);
        assert!((g.gravity - -9.8 * 5.0 * 0.75).abs() < 1e-4);
        assert_eq!((g.attr2, g.layers_off.as_slice()), (0, &[4u32, 3, 2][..]));
    }

    #[test]
    fn idle_stop_pairs() {
        assert_eq!(idle_stop_pair(10, 3, false), Some(StopPair::Max));
        assert_eq!(idle_stop_pair(10, 2, true), Some(StopPair::Min));
        assert_eq!(idle_stop_pair(0x25, 0, false), Some(StopPair::Min));
        assert_eq!(idle_stop_pair(0x25, 0, true), Some(StopPair::Max));
        assert_eq!(idle_stop_pair(0x23, 0, false), Some(StopPair::Max));
        assert_eq!(idle_stop_pair(-1, 3, false), None);
    }
}
