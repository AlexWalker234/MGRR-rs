//! Raiden's parkour high jumps in the exe's form: `AnywayHighJumpStatePl0010` /
//! `HighOverJumpStatePl0010` enter (`0x00BA8CD0` / `0x00BAB090`), update (`0x00BC9690`
//! / `0x00BCA620`, one body) and execute (`0x00BDCC40` / `0x00BDEB40`). The controller
//! runs them live through `controller/high_jump_wire.rs`.
//!
//! Engine calls go through [`BodyEngine`] plus [`HighJumpEngine`], in the exe's order.

use super::raiden_body_states::BodyEngine;

/// `0x0163B728`: the high-over jump reads the analyzer's stop records only past 0.1 s.
pub const OVER_RECORDS_AFTER: f32 = 0.1;
/// The air time past which the jump may land: 1/3 s (anyway), 1 s (high over).
pub const ANYWAY_LAND_AFTER: f32 = 0.333_333_34;
pub const OVER_LAND_AFTER: f32 = 1.0;
/// `0x00BC9690`: the ground record's depth for the landing request (0.36 m).
pub const LAND_DEPTH: f32 = 0.36;
/// Units: take-off `0xB3`, `0xB4`, air `0xB5`.
pub const UNIT_TAKE_OFF: u32 = 0xB3;
pub const UNIT_TAKE_OFF_B: u32 = 0xB4;
pub const UNIT_AIR: u32 = 0xB5;
/// `0x00B81620` (the state's init, `DAT_0163BAD8`): the speed scale `+0x58`.
pub const INIT_SCALE: f32 = 0.8;
/// The air unit's frame of the wall request (`0x00A95270(0xB5, 8)`).
pub const WALL_FRAME: u32 = 8;

/// The engine calls only the high jumps make.
pub trait HighJumpEngine {
    /// `0x00AA3F60(id)`: play a unit; its handle.
    fn play_unit(&mut self, _id: u32) -> i32 {
        -1
    }
    /// `0x00D83250(&angle, &speed, dist, height, |g|)`: the launch.
    fn launch(&mut self, _dist: f32, _height: f32, _g: f32) -> (f32, f32) {
        (0.0, 0.0)
    }
    /// `0x00BB90C0`: the end test after the air unit.
    fn bb90c0(&mut self) -> bool {
        false
    }
    /// `0x008E0C00(+0x560)`.
    fn proxy_8e0c00(&mut self) {}
    /// `0x00BD3620(.., 100)`: the wall request.
    fn wall_request(&mut self) {}
    /// `0x008E0CE0`: the proxy's velocity y.
    fn proxy_vel_y(&mut self) -> f32 {
        0.0
    }
    /// `0x00BB91F0`: let go (collision back, fall or land).
    fn let_go(&mut self) {}
    /// `vtable +0x70` with the step turned by Raiden's matrix (`0x00DDC1D0(+0x90, 5)`,
    /// `D3DXVec3TransformNormal`); `step` is (0, up, forward).
    fn move_local(&mut self, _step: [f32; 3]) {}
}

/// The state's words.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HighJumpWork {
    /// `+0x20`: enter already ran.
    pub f20: u32,
    /// `+0x24`: the pending request (negative: none).
    pub f24: i32,
    /// `+0x30` / `+0x34`: launch angle and speed.
    pub angle: f32,
    pub speed: f32,
    /// `+0x38` / `+0x3C`: the flight's last forward / up offsets.
    pub x: f32,
    pub y: f32,
    /// `+0x40`: may land.
    pub may_land: bool,
    /// `+0x44`: Raiden's `+0x44` at the start (the height).
    pub start_y: f32,
    /// `+0x48`: the air time.
    pub t: f32,
    /// `+0x4C`: the gravity's drop.
    pub drop: f32,
    /// `+0x50`: letting go (high over).
    pub let_go: bool,
    /// `+0x54`: an analyzer stop record seen.
    pub stop_seen: bool,
    /// `+0x58`: the speed scale (0.8 from the init `0x00B81620`; 0.5 near a wall).
    pub scale: f32,
    /// `+0x5C` / `+0x60`: the proxy's `+0x1C0` / `+0x1CC` (high over).
    pub f5c: f32,
    pub f60: f32,
}

impl HighJumpWork {
    /// The state's init (`0x00B81620`): no request pending, the speed scale 0.8.
    pub fn init() -> Self {
        Self { f24: -1, scale: INIT_SCALE, ..Default::default() }
    }
}

/// The `Pl0000` / analyzer words the high jumps read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HighJumpIn {
    /// `+0x44` (Raiden's height).
    pub pos_y: f32,
    /// The proxy's `+0xFC`, gravity `+0xF4`, `+0x1C0` / `+0x1CC`.
    pub proxy_fc: f32,
    pub gravity: f32,
    pub proxy_1c0: f32,
    pub proxy_1cc: f32,
    /// The analyzer (context `+0xC0` `+4`): wall `+0x548` distance, the anyway
    /// jump's wall `+0x490` / height `+0x46C`, the high record's distance `+0x3F8`
    /// and height `+0x3FC`.
    pub wall_548: f32,
    pub rec_490: bool,
    pub rec_46c: f32,
    pub rec_3f8: f32,
    pub rec_3fc: f32,
    /// The `+0x4268` analyzer's `+0x94` / `+0x24` (the stop records) set.
    pub stop_94: bool,
    pub stop_24: bool,
    /// `+0x41E0` / `+0x41E4`: the ground record and its depth.
    pub f41e0: bool,
    pub f41e4: f32,
    /// `+0xD28` and the walk limit `+0x40D4 +0x14C`.
    pub stick2: f32,
    pub walk_limit: f32,
    /// `+0x40D4` `+0x170` / `+0x174` (degrees) / `+0xF8`: the air turn and the speed
    /// rate of high obstacles.
    pub k170: f32,
    pub k174: f32,
    pub kf8: f32,
}

/// The turn parameters `+0x4180` / `+0x417C` / `+0x4184` and their saved copies.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Turn {
    pub rate: f32,
    pub max: f32,
    pub threshold: f32,
    pub saved: [f32; 3],
}

/// Original: 0x00BA8CD0 (`anyway`) and 0x00BAB090 (high over): enter -- `0xB3`, the
/// proxy's `+0x104` = 1 (clearing `+0xD0 +4` when it changes), `+0x4170` = 1 (over),
/// the turn saved, the proxy's `+0x1C0` / `+0x1CC` kept and its fields cleared (over);
/// the launch over 3 m (anyway; the height the `+0x490` wall's or 3) or the record's
/// distance and height (at most 3), plus the proxy's `+0xFC`, under |g|; the scale 0.5
/// with the wall nearer than 1 m; the offsets 0, `+0x44` the height.
pub fn enter(
    w: &mut HighJumpWork,
    anyway: bool,
    i: &HighJumpIn,
    turn: &mut Turn,
    proxy_104: &mut u32,
    f4170: &mut u32,
    e: &mut (impl BodyEngine + HighJumpEngine),
) {
    if w.f20 != 0 {
        return;
    }
    e.play_unit(UNIT_TAKE_OFF);
    *proxy_104 = 1;
    if !anyway {
        *f4170 = 1;
    }
    turn.saved = [turn.rate, turn.max, turn.threshold];
    let (dist, h) = if anyway {
        (3.0, if i.rec_490 { i.rec_46c } else { 3.0 })
    } else {
        w.f5c = i.proxy_1c0;
        w.f60 = i.proxy_1cc;
        e.proxy_clear();
        (i.rec_3f8, i.rec_3fc.min(3.0))
    };
    if i.wall_548 < 1.0 {
        w.scale = 0.5;
    }
    let (a, s) = e.launch(dist, h + i.proxy_fc, i.gravity.abs());
    w.angle = a;
    w.speed = s;
    w.x = 0.0;
    w.y = 0.0;
    w.start_y = i.pos_y;
    w.drop = 0.0;
}

/// Original: 0x00BC9690 / 0x00BCA620 (update, one body) -- the take-off ended: the
/// air unit with flag 0x80; may land (`+0x40`): context `+0x30` = 1 and, with the ground
/// record within 0.36 m or the proxy on the ground, Landing 0x13 (100); the air unit
/// ended with no request pending and `0x00BB90C0`: `0x008E0C00`.
pub fn update(w: &HighJumpWork, i: &HighJumpIn, ctx30: &mut u32, e: &mut (impl BodyEngine + HighJumpEngine)) {
    if e.unit_finished(UNIT_TAKE_OFF) || e.unit_finished(UNIT_TAKE_OFF_B) {
        let h = e.play_unit(UNIT_AIR);
        e.stop(h, 0x80);
    }
    if w.may_land {
        *ctx30 = 1;
        if (i.f41e0 && i.f41e4 <= LAND_DEPTH) || e.proxy_ground() {
            e.request(0x13, 100);
        }
    }
    if e.unit_finished(UNIT_AIR) && w.f24 < 0 && e.bb90c0() {
        e.proxy_8e0c00();
    }
}

/// Original: 0x00BDCC40 (`anyway`) and 0x00BDEB40 (high over): execute -- in the air
/// unit the air turn (`+0x170`, `+0x174` degrees, 0) and the stick yaw, the air time
/// counting; the stop records set `+0x54` (high over: past 0.1 s); frame 8 of the air
/// unit the wall request. High over: in the take-off or up to 1 s, `+0x50` = the stick
/// under the walk limit or a stop seen; letting go with the proxy falling → context
/// `+0xC` = 1 and `0x00BB91F0`. No request pending in the air unit: the flight
/// (cos a, sin a) · speed · t · rate (`+0xF8` × scale), the drop += g · dt² · rate²,
/// may land past 1/3 s (anyway) / 1 s, the step moved in Raiden's frame. Then the
/// foot effects.
pub fn execute(
    w: &mut HighJumpWork,
    anyway: bool,
    i: &HighJumpIn,
    turn: &mut Turn,
    ctx0c: &mut u32,
    dt: f32,
    e: &mut (impl BodyEngine + HighJumpEngine),
) {
    e.proxy_clear();
    if e.layer_playing(UNIT_AIR) {
        turn.max = i.k174.to_radians();
        turn.rate = i.k170;
        turn.threshold = 0.0;
        e.stick_yaw();
    }
    let rate = i.kf8 * w.scale;
    if e.layer_playing(UNIT_AIR) {
        w.t += dt;
    }
    note_stop_records(&mut w.stop_seen, anyway, w.t, i.stop_94, i.stop_24);
    if e.layer_playing(UNIT_AIR) && e.frame_passed(UNIT_AIR, WALL_FRAME) {
        e.wall_request();
    }
    if !anyway {
        let take_off = e.layer_playing(UNIT_TAKE_OFF);
        over_hold(&mut w.let_go, take_off, w.t, i.stick2 <= i.walk_limit * i.walk_limit, w.stop_seen);
        if w.let_go && e.proxy_vel_y() < 0.0 {
            *ctx0c = 1;
            e.let_go();
        }
    }
    if w.f24 < 0 && e.layer_playing(UNIT_AIR) {
        let k = w.speed * w.t * rate;
        let x = w.angle.cos() * k;
        let y = w.angle.sin() * k;
        if w.t > if anyway { ANYWAY_LAND_AFTER } else { OVER_LAND_AFTER } {
            w.may_land = true;
        }
        w.drop += i.gravity * dt * dt * rate * rate;
        let step = [0.0, (y - w.y) + w.drop, x - w.x];
        w.x = x;
        w.y = y;
        e.move_local(step);
    }
    e.foot_fx(0x00BD_3730, 0xD, 0xC);
    e.foot_fx(0x00BD_37F0, 0xD, 0);
    e.foot_fx(0x00BD_3910, 0xB, 10);
    e.foot_fx(0x00BD_39D0, 10, 0);
}

/// `0x00BDCC40` / `0x00BDEB40`: the analyzer's stop records (`+0x4268` → `+0x94`
/// record 1's and `+0x24` record 0's `+0x24`, the short / long cliff in range) set
/// `+0x54`; the high-over jump reads them only past 0.1 s of air time.
pub fn note_stop_records(stop_seen: &mut bool, anyway: bool, t: f32, stop_94: bool, stop_24: bool) {
    if (anyway || OVER_RECORDS_AFTER < t) && (stop_94 || stop_24) {
        *stop_seen = true;
    }
}

/// `0x00BDEB40`: in the take-off unit or up to 1 s, `+0x50` = the stick under the
/// walk limit (`released`) or a stop record seen.
pub fn over_hold(let_go: &mut bool, take_off: bool, t: f32, released: bool, stop_seen: bool) {
    if take_off || t <= OVER_LAND_AFTER {
        *let_go = released || stop_seen;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct E {
        log: Vec<String>,
        playing: Vec<u32>,
        finished: Vec<u32>,
        frame8: bool,
        ground: bool,
        vel_y: f32,
        steps: Vec<[f32; 3]>,
    }
    impl BodyEngine for E {
        fn request(&mut self, id: u32, p: u32) {
            self.log.push(format!("req{id:X}:{p}"));
        }
        fn unit_finished(&mut self, id: u32) -> bool {
            self.finished.contains(&id)
        }
        fn layer_playing(&mut self, n: u32) -> bool {
            self.playing.contains(&n)
        }
        fn frame_passed(&mut self, _n: u32, _f: u32) -> bool {
            self.frame8
        }
        fn stop(&mut self, h: i32, f: u32) {
            self.log.push(format!("stop{h}:{f:X}"));
        }
        fn proxy_ground(&mut self) -> bool {
            self.ground
        }
    }
    impl HighJumpEngine for E {
        fn play_unit(&mut self, id: u32) -> i32 {
            self.log.push(format!("play{id:X}"));
            id as i32
        }
        fn launch(&mut self, d: f32, h: f32, g: f32) -> (f32, f32) {
            self.log.push(format!("launch{d},{h},{g}"));
            (0.0, 10.0)
        }
        fn wall_request(&mut self) {
            self.log.push("wall".into());
        }
        fn proxy_vel_y(&mut self) -> f32 {
            self.vel_y
        }
        fn let_go(&mut self) {
            self.log.push("let_go".into());
        }
        fn move_local(&mut self, s: [f32; 3]) {
            self.steps.push(s);
        }
    }

    fn input() -> HighJumpIn {
        HighJumpIn {
            proxy_fc: 0.5,
            gravity: -49.0,
            wall_548: 5.0,
            rec_3f8: 2.0,
            rec_3fc: 4.0,
            rec_46c: 1.0,
            kf8: 1.5,
            walk_limit: 250.0,
            stick2: 90_000.0,
            pos_y: 7.0,
            ..Default::default()
        }
    }

    #[test]
    fn stop_records_and_hold() {
        let mut seen = false;
        note_stop_records(&mut seen, false, 0.1, true, false);
        assert!(!seen);
        note_stop_records(&mut seen, false, 0.11, false, true);
        assert!(seen);
        let mut s2 = false;
        note_stop_records(&mut s2, true, 0.0, true, false);
        assert!(s2);
        let mut lg = true;
        over_hold(&mut lg, false, 0.5, false, false);
        assert!(!lg);
        over_hold(&mut lg, false, 1.5, true, false);
        assert!(!lg);
        over_hold(&mut lg, true, 1.5, false, true);
        assert!(lg);
    }

    #[test]
    fn enter_launch() {
        let mut w = HighJumpWork { scale: 0.8, ..Default::default() };
        let (mut t, mut p, mut f) = (Turn { rate: 1.0, ..Default::default() }, 0, 0);
        let mut e = E::default();
        enter(&mut w, false, &input(), &mut t, &mut p, &mut f, &mut e);
        assert_eq!(e.log, ["playB3", "launch2,3.5,49"]);
        assert_eq!((p, f, t.saved[0], w.speed, w.start_y, w.scale), (1, 1, 1.0, 10.0, 7.0, 0.8));
        let mut w = HighJumpWork::default();
        let mut e = E::default();
        enter(&mut w, true, &HighJumpIn { rec_490: true, wall_548: 0.5, ..input() }, &mut t, &mut p, &mut f, &mut e);
        assert_eq!(e.log, ["playB3", "launch3,1.5,49"]);
        assert_eq!(w.scale, 0.5);
    }

    #[test]
    fn update_air_unit_and_landing() {
        let w = HighJumpWork { may_land: true, f24: -1, ..Default::default() };
        let mut c = 0;
        let mut e = E { finished: vec![UNIT_TAKE_OFF], ..Default::default() };
        update(&w, &HighJumpIn { f41e0: true, f41e4: 0.3, ..input() }, &mut c, &mut e);
        assert_eq!(e.log, ["playB5", "stop181:80", "req13:100"]);
        assert_eq!(c, 1);
    }

    #[test]
    fn execute_flight_and_let_go() {
        let mut w = HighJumpWork { angle: 0.0, speed: 10.0, scale: 0.8, f24: -1, ..Default::default() };
        let mut t = Turn::default();
        let mut c = 0;
        let mut e = E { playing: vec![UNIT_AIR], ..Default::default() };
        let dt = 1.0 / 60.0;
        execute(&mut w, true, &input(), &mut t, &mut c, dt, &mut e);
        let rate = 1.5 * 0.8;
        assert!((e.steps[0][2] - 10.0 * dt * rate).abs() < 1e-5);
        assert!((w.drop - -49.0 * dt * dt * rate * rate).abs() < 1e-6);
        assert!(!w.may_land);
        // High over: the stick released lets go once the proxy falls.
        let mut w = HighJumpWork { f24: -1, ..Default::default() };
        let mut e = E { vel_y: -1.0, ..Default::default() };
        execute(&mut w, false, &HighJumpIn { stick2: 0.0, ..input() }, &mut t, &mut c, dt, &mut e);
        assert!(w.let_go);
        assert_eq!((c, e.log[0].as_str()), (1, "let_go"));
    }
}
