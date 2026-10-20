//! Debris objects (`BehaviorDebrisBase` and its Object / Bullet / Explode /
//! Slider subclasses): the per-object decisions of the debris pieces that the
//! cut produces. Pure helpers over plain values; the object fields they read
//! (`+0x880` in world, `+0x884` age, `+0x88C` timer on, `+0x89C` life set,
//! `+0x924` life, ...) live in the piece components. Havok body and slot
//! bookkeeping (destructors, the critical sections, the signal slots) is
//! replaced by Rapier / `Vec` / Rust ownership and has no code here.

/// Original: 0x005D8EE0 (fill N 12-byte entries with the debris class id).
pub const DEBRIS_ENTRY_ID: u32 = 0x4200B;

/// Original: 0x005D8EE0 (the entry fill).
pub fn fill_entry_ids(n: usize) -> Vec<u32> {
    vec![DEBRIS_ENTRY_ID; n]
}

/// Original: 0x005D97E0 (copy from the cut source): model scale by the source
/// object id.
pub fn scale_for_source_id(id: u32) -> f32 {
    match id {
        0x20140 | 0x20160 => 1.1,
        0x20150 => 1.2,
        0x20170 => 1.3,
        _ => 1.0,
    }
}

/// Original: 0x005D97E0 (copy from the cut source): sources whose mesh parts
/// do not get flag bit 0 set.
pub fn part_flag_exempt(id: u32) -> bool {
    matches!(id, 0x2022F | 0x30370 | 0x20112 | 0x20220)
}

/// Original: 0x005D83B0 (post update): the waiting-on-motion object becomes
/// dynamic when the last motion frame has been reached (`last <= current`;
/// false on NaN; the frame query returns -1.0 when absent, passed as
/// `current_frame`).
pub fn motion_finished(last_frame: f32, current_frame: f32) -> bool {
    last_frame <= current_frame
}

/// Debris life state (`+0x88C`, `+0x894`, `+0x89C`, `+0x924`, `+0x928`,
/// `+0x938`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LifeState {
    pub timer_on: u32,
    pub flag_894: u32,
    pub life_set: u32,
    pub life: f32,
    pub explode_pending: u32,
    pub unscaled_clock: u32,
}

impl LifeState {
    /// Original: 0x005D8530 (set life, clock variant; `clock` also sets
    /// `+0x938`) and 0x005D84F0 (without it).
    pub fn set_life(&mut self, life: f32, clock: bool) {
        if self.timer_on == 0 {
            self.timer_on = 1;
        }
        if self.flag_894 == 0 {
            self.flag_894 = 1;
        }
        self.life_set = 1;
        self.life = life;
        self.explode_pending = 0;
        if clock {
            self.unscaled_clock = 1;
        }
    }
}

/// Original: 0x005D85A0 (body mass, 0 without a body).
pub fn mass_or_zero(mass: Option<f32>) -> f32 {
    mass.unwrap_or(0.0)
}

/// Original: 0x005D8650 (near-fade factor from the query `0xA13390`):
/// `1 - min(1, 0.2 * q)`.
pub fn near_factor(q: f32) -> f32 {
    1.0 - (0.2 * q).min(1.0)
}

/// Original: 0x005D8680 (0 when the flag test on `+0x83C` holds, else 1).
pub fn flag_factor(flag: bool) -> f32 {
    if flag {
        0.0
    } else {
        1.0
    }
}

/// Original: 0x005D9B40 (centre of the mesh parts): the sum of the parts'
/// world translation rows (x, y, z, w), starting from (0, 0, 0, 1), divided
/// by the part count. No parts gives (0, 0, 0, 1).
pub fn mean_part_translation(rows: &[[f32; 4]]) -> [f32; 4] {
    let mut acc = [0.0, 0.0, 0.0, 1.0];
    if rows.is_empty() {
        return acc;
    }
    for r in rows {
        for i in 0..4 {
            acc[i] += r[i];
        }
    }
    let n = rows.len() as f32;
    [acc[0] / n, acc[1] / n, acc[2] / n, acc[3] / n]
}

/// Original: 0x005D9D00 (is the player farther than 5 m from the debris
/// centre). The exe leaves the result unset when the player is absent; it is
/// taken as 0 here.
pub fn player_far(player: Option<[f32; 3]>, centre: [f32; 3]) -> bool {
    match player {
        None => false,
        Some(p) => {
            let d = [p[0] - centre[0], p[1] - centre[1], p[2] - centre[2]];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() > 5.0
        }
    }
}

/// Inputs of the removal score.
#[derive(Clone, Copy, Debug)]
pub struct ScoreIn {
    pub kept: bool,
    pub type_93db90: bool,
    pub explode_pending: bool,
    pub life_set: bool,
    pub in_world: bool,
    pub far: bool,
    pub near_factor: f32,
    pub flag_factor: f32,
}

/// Original: 0x005DC340 (removal score): the sum of the three terms when the
/// object is eligible, else -1.
pub fn removal_score(i: &ScoreIn) -> f32 {
    if !i.kept && !i.type_93db90 && !i.explode_pending && !i.life_set && i.in_world {
        (if i.far { 1.0 } else { 0.0 }) + i.near_factor + i.flag_factor
    } else {
        -1.0
    }
}

/// Original: 0x005DC340 (re-score timer): `(r + 1) * 5` for `r` in [0, 1].
pub fn rescore_interval(r: f32) -> f32 {
    (r + 1.0) * 5.0
}

/// Original: 0x005DE320 (update): the life limit in seconds. `fallback` is
/// the value of `0x5D9DB0` for ids outside the two id tests; a set life
/// (`+0x89C`) overrides with `life` (`+0x924`).
pub fn life_limit(
    id: u32,
    flag_920: bool,
    id_9f9400: bool,
    id_9f93b0: bool,
    fallback: f32,
    life_set: bool,
    life: f32,
) -> f32 {
    let base = if flag_920 {
        6.0
    } else if id_9f9400 {
        3.0
    } else if id_9f93b0 {
        match id {
            0x20030 | 0x20180 | 0x20190 => 180.0,
            0x2022F => 10.0,
            _ => 3.0,
        }
    } else {
        fallback
    };
    if life_set {
        life
    } else {
        base
    }
}

/// Original: 0x005DE320 (update): the fade alpha over the last two seconds of
/// the life (1 before, falling by 0.5 per second).
pub fn fade_alpha(age: f32, limit: f32) -> f32 {
    if age > limit - 2.0 {
        (1.0 - (age - (limit - 2.0)) * 0.5).min(1.0)
    } else {
        1.0
    }
}

/// Original: 0x005DE320 (update): with a body, the collision layers go off
/// once the fade is at or below 0.8.
pub fn fade_drops_collision(fade: f32) -> bool {
    fade <= 0.8
}

/// Original: 0x005DE320 (update, explode branch): the limit after which the
/// debris is deleted.
pub fn explode_limit(explode_at: f32) -> f32 {
    explode_at + 7.0
}

/// Original: 0x005DE320 (update): explode when the age reaches the explode
/// time and no explosion was started yet.
pub fn should_explode(age: f32, explode_at: f32, started: bool) -> bool {
    age >= explode_at && !started
}

/// Original: 0x005DE320 (update): per-frame step of the "_DEB0" mesh fade
/// (`+0x8E0`): the new value and whether the parts' flag bit 0 is cleared.
pub fn deb0_fade_step(alpha: f32) -> (f32, bool) {
    let a = alpha - 0.011111111;
    if a <= 0.0 {
        (0.0, true)
    } else {
        (a, false)
    }
}

/// Original: 0x005D9950 (add to world): free heap under which the body is
/// not added.
pub const MIN_FREE_HEAP: u32 = 0x10_0000;

/// Result of the add-to-world decision.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AddToWorld {
    /// Nothing pending.
    Nothing,
    /// Low memory: `+0x944` set, life as given, body freed.
    DropBody { life: f32 },
    /// Body added; `+0x880` set.
    Add,
}

/// Original: 0x005D9950 (add to world). `world_rate` is the world time rate.
pub fn add_to_world(has_body: bool, pending: bool, free_heap: u32, world_rate: f32) -> AddToWorld {
    if !(has_body && pending) {
        return AddToWorld::Nothing;
    }
    if free_heap < MIN_FREE_HEAP {
        AddToWorld::DropBody {
            life: if world_rate < 1.0 { 0.4 } else { 1.0 },
        }
    } else {
        AddToWorld::Add
    }
}

/// Draw parameters copied to the model work.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DrawParams {
    pub alpha_90: f32,
    pub alpha_94: f32,
    pub colours: [f32; 12],
}

/// Original: 0x005D9A30 / 0x005DBE60 (copy draw params): alpha `+0x90` from
/// `+0x8E4`, `+0x94` from `+0x8E0`, the colour block copied over.
pub fn copy_draw_params(alpha_8e4: f32, alpha_8e0: f32, colours: [f32; 12]) -> DrawParams {
    DrawParams {
        alpha_90: alpha_8e4,
        alpha_94: alpha_8e0,
        colours,
    }
}

/// Original: 0x005E1730 (startup): the mesh colour set when the start
/// succeeds.
pub const STARTUP_COLOUR: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

/// One launch impulse of 0x005DBB60.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Impulse {
    Linear([f32; 3]),
    Point { impulse: [f32; 3], at: [f32; 3] },
}

fn scale(v: [f32; 3], s: f32) -> [f32; 3] {
    [v[0] * s, v[1] * s, v[2] * s]
}

/// Original: 0x005DBB60 (launch): the four impulses. `n` is the mean cut
/// normal (0x5D95E0), `row0` the x row of the matrix `DAT_01D61860` (the
/// TransformNormal of (1,0,0)), `pos` the object position, `target` the point
/// `DAT_01BEA380`, `eps` the squared-length epsilon.
pub fn launch_impulses(
    n: [f32; 3],
    mass: f32,
    row0: [f32; 3],
    pos: [f32; 3],
    target: [f32; 3],
    eps: f32,
) -> [Impulse; 4] {
    let d = [target[0] - pos[0], target[1] - pos[1], target[2] - pos[2]];
    let l2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    let dir = if l2 > eps {
        scale(d, 1.0 / l2.sqrt())
    } else {
        [0.0, 1.0, 0.0]
    };
    [
        Impulse::Linear(scale(n, mass * -0.3)),
        Impulse::Linear(scale(row0, mass * -4.0)),
        Impulse::Linear(scale(dir, mass * 2.0)),
        Impulse::Point {
            impulse: scale(n, mass * -0.2),
            at: target,
        },
    ]
}

/// Original: 0x005DBB60 (launch): the life 5.0 / age 1.0 follow-up is skipped
/// for id 0x3C001.
pub fn launch_sets_life(id: u32) -> bool {
    id != 0x3C001
}

/// What `0x005D83B0` asks of the debris object this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PostUpdate {
    /// The body gets motion type 4 (`0x0091C6C0(4)`).
    pub body_motion_4: bool,
    /// The model follows the body (`0x0091EA00`).
    pub follow_body: bool,
}

/// The `+0x888` motion wait of a debris object and its life clock `+0x88C`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MotionWait {
    /// `+0x888`: riding its motion.
    pub waiting: bool,
    /// `+0x88C`: the life clock runs.
    pub clock: bool,
}

impl MotionWait {
    /// Original: 0x005D83B0 (`BehaviorDebrisBase` +0x50 post-update; also
    /// `0x005D8ED0`). Runs only with a model (`0x00A92F90`) while waiting:
    /// the motion step (vfunc +0x64, `0x00A93170`), then the frame test
    /// ([`motion_finished`]; each frame query is −1 without a motion); at
    /// the end the body (if any) gets motion 4, the wait ends and the life
    /// clock starts. Still inside the wait branch: with a body in the world
    /// (`+0x880`) the model follows it.
    pub fn post_update(&mut self, has_model: bool, last_frame: f32, current_frame: f32, has_body: bool, in_world: bool) -> PostUpdate {
        let mut out = PostUpdate::default();
        if !has_model || !self.waiting {
            return out;
        }
        if motion_finished(last_frame, current_frame) {
            out.body_motion_4 = has_body;
            self.waiting = false;
            self.clock = true;
        }
        out.follow_body = has_body && in_world;
        out
    }
}

/// Inputs of `0x005DC340` besides the three score terms.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rescore {
    /// `+0x954` (copied to the object's generic `+0x524`; its reader was
    /// not identified: `+0x524` is a field of every object, set at
    /// `0x00A005F0`).
    pub score: f32,
    /// `+0x958`: frames to the next score.
    pub timer: f32,
}

impl Rescore {
    /// Original: 0x005DC340 (with the `+0x958` countdown of `0x005DDA00`):
    /// counts the timer down by 1 a frame while it is positive and scores
    /// when it goes below 0 ([`removal_score`], then [`rescore_interval`]
    /// with `r` = `0x00DDE300(0, 1)`). Returns whether it scored.
    pub fn tick(&mut self, input: &ScoreIn, r: f32) -> bool {
        if self.timer > 0.0 {
            self.timer -= 1.0;
            if self.timer < 0.0 {
                self.score = removal_score(input);
                self.timer = rescore_interval(r);
                return true;
            }
        }
        false
    }
}

/// Mesh name part whose debris meshes get flag bit 0 (`DAT_0163D9A8`,
/// `0x005D97E0`).
pub const EFFECT_MESH_TAG: &str = "_EFD";

/// Original: 0x005D97E0 (the mesh flag): the debris meshes whose name
/// contains [`EFFECT_MESH_TAG`] get flag bit 0, unless the source id is
/// exempt ([`part_flag_exempt`]; 0x20220 is tested on the scale object).
pub fn effect_mesh_flagged(source_id: u32, scale_object_id: Option<u32>, mesh_name: &str) -> bool {
    !matches!(source_id, 0x2022F | 0x30370 | 0x20112) && scale_object_id != Some(0x20220) && mesh_name.contains(EFFECT_MESH_TAG)
}

/// The `BehaviorDebrisBullet` start state (`0x005E1730`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BulletStart {
    /// `+0x364` bit 1 cleared.
    pub flag2_cleared: bool,
    /// `+0x970`: the launch (`0x005DBB60`) is pending.
    pub launch_pending: bool,
    /// The cut control is created (`0x009FD240`).
    pub cut_control: bool,
    /// Every mesh colour (`+0x10..+0x1C`) set to [`STARTUP_COLOUR`].
    pub colour: Option<[f32; 4]>,
}

/// Original: 0x005E1730 (`BehaviorDebrisBullet` +0x40 startup): after the
/// base startup `0x005DF3A0` succeeds. Returns `None` (0) when it fails.
pub fn bullet_startup(base_ok: bool) -> Option<BulletStart> {
    base_ok.then_some(BulletStart { flag2_cleared: true, launch_pending: true, cut_control: true, colour: Some(STARTUP_COLOUR) })
}

/// Original: 0x005DBB10 (`BehaviorDebrisBullet` +0x1BC): the copy from the
/// cut source (`0x005D97E0`), then, with a body, the body takes the model
/// matrix (`0x0091C760` on `0x009F8B60()`). Returns whether the body moves.
pub fn bullet_copy_moves_body(has_body: bool) -> bool {
    has_body
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales() {
        assert_eq!(scale_for_source_id(0x20150), 1.2);
        assert_eq!(scale_for_source_id(0x20170), 1.3);
        assert_eq!(scale_for_source_id(1), 1.0);
        assert!(part_flag_exempt(0x20220));
    }

    #[test]
    fn set_life_variants() {
        let mut s = LifeState::default();
        s.set_life(5.0, false);
        assert_eq!((s.timer_on, s.flag_894, s.life_set, s.unscaled_clock), (1, 1, 1, 0));
        s.set_life(2.0, true);
        assert_eq!((s.life, s.unscaled_clock), (2.0, 1));
    }

    #[test]
    fn fade_and_limits() {
        assert_eq!(fade_alpha(1.0, 5.0), 1.0);
        assert!((fade_alpha(4.0, 5.0) - 0.5).abs() < 1e-6);
        assert!(fade_drops_collision(0.5));
        assert_eq!(life_limit(0x20030, false, false, true, 9.0, false, 0.0), 180.0);
        assert_eq!(life_limit(1, false, false, false, 9.0, true, 4.0), 4.0);
        assert!(motion_finished(10.0, 10.0));
        assert!(!motion_finished(f32::NAN, 1.0));
    }

    #[test]
    fn mean_and_score() {
        let m = mean_part_translation(&[[2.0, 0.0, 0.0, 0.0], [4.0, 2.0, 0.0, 0.0]]);
        assert_eq!(m, [3.0, 1.0, 0.0, 0.5]);
        assert_eq!(mean_part_translation(&[]), [0.0, 0.0, 0.0, 1.0]);
        let i = ScoreIn {
            kept: false,
            type_93db90: false,
            explode_pending: false,
            life_set: false,
            in_world: true,
            far: true,
            near_factor: near_factor(2.0),
            flag_factor: flag_factor(false),
        };
        assert!((removal_score(&i) - 2.6).abs() < 1e-6);
        assert_eq!(removal_score(&ScoreIn { kept: true, ..i }), -1.0);
    }

    #[test]
    fn launch_and_world() {
        let imp = launch_impulses([0.0, 0.0, 1.0], 2.0, [1.0, 0.0, 0.0], [0.0; 3], [0.0; 3], 1e-6);
        assert_eq!(imp[2], Impulse::Linear([0.0, 4.0, 0.0]));
        assert_eq!(imp[0], Impulse::Linear([0.0, 0.0, -0.6]));
        assert_eq!(add_to_world(true, true, 100, 0.5), AddToWorld::DropBody { life: 0.4 });
        assert_eq!(add_to_world(true, true, MIN_FREE_HEAP, 1.0), AddToWorld::Add);
        assert_eq!(deb0_fade_step(0.005), (0.0, true));
    }

    #[test]
    fn motion_wait_and_rescore() {
        let mut w = MotionWait { waiting: true, clock: false };
        assert_eq!(w.post_update(true, 30.0, 10.0, true, true), PostUpdate { body_motion_4: false, follow_body: true });
        assert_eq!(w.post_update(true, 30.0, 30.0, true, false), PostUpdate { body_motion_4: true, follow_body: false });
        assert!(!w.waiting && w.clock);
        assert_eq!(w.post_update(true, 30.0, 31.0, true, true), PostUpdate::default());
        let mut r = Rescore { score: 0.0, timer: 0.5 };
        let inp = ScoreIn { kept: false, type_93db90: false, explode_pending: false, life_set: false, in_world: true, far: true, near_factor: 0.5, flag_factor: 1.0 };
        assert!(r.tick(&inp, 0.0));
        assert_eq!((r.score, r.timer), (2.5, 5.0));
        assert!(!Rescore { score: 0.0, timer: 0.0 }.tick(&inp, 0.0));
        assert!(effect_mesh_flagged(0x20010, None, "a_EFD003"));
        assert!(!effect_mesh_flagged(0x2022F, None, "a_EFD003"));
        assert!(!effect_mesh_flagged(0x20010, Some(0x20220), "_EFD"));
        assert_eq!(bullet_startup(false), None);
        assert!(bullet_startup(true).is_some_and(|b| b.launch_pending && b.colour == Some(STARTUP_COLOUR)));
    }
}
