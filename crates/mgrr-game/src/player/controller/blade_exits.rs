//! Blade Mode / Zangeki exits and helpers around the `StateMachineContextPl0010`
//! work: the ZangekiCut exit, the Zangeki cut execute, the context destructor,
//! the free-run stick yaw and `Pl0000` slot 21 (post-update).
//!
//! Same pattern as [`super::blade_resets`]: every engine call is a host
//! method, called in the exe's order; the fields the functions write
//! themselves live in plain structs.

use crate::camera_core::{transform_normal, Mat};
use bevy::prelude::Vec3;

// ---------------------------------------------------------------------------
// 0x00BB2BC0: ZangekiCut exit
// ---------------------------------------------------------------------------

/// Engine calls of the ZangekiCut exit.
pub trait CutExitHost {
    /// `0x00D82360(ctx)`: the base exit; 0 ends the exit early.
    fn base_exit(&mut self) -> bool;
    /// `0x00A92F90`: Raiden has a motion player.
    fn has_motion_player(&self) -> bool;
    /// `0x00A92F90`, `0x00E26E90`, then `0x00E35DE0(player + 0x98, slot, fade)`.
    fn stop_motion_slot(&mut self, slot: i32, fade: f32);
    /// `0x00B8BD70`: restore the hit stop.
    fn restore_hit_stop(&mut self);
    /// `0x00D8A1D0(event, listener)`: unregister.
    fn unregister_listener(&mut self, event: u32, listener: u32);
    /// The listener's vtable `[0](1)` (deleting destructor).
    fn delete_listener(&mut self, listener: u32);
}

/// The fade both motion slots stop with (`DAT_0163D194`, same as the slash exits).
pub const CUT_EXIT_FADE: f32 = 0.05;

/// The listener events at state `+0x1F4`, `+0x1F8`, `+0x1FC`, `+0x200`, in order.
pub const CUT_EXIT_EVENTS: [u32; 4] = [0x13, 0x14, 0x1D, 0x12];

/// The state fields the exit reads / clears.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CutExitState {
    /// `+0x34`, `+0x38`: the motion slots.
    pub slot_34: i32,
    pub slot_38: i32,
    /// `+0x7C`: hit stop taken.
    pub f07c: u32,
    /// `+0x1F4..+0x200`: listeners (0 = none).
    pub listeners: [u32; 4],
}

/// The context fields the exit touches.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CutExitWork {
    pub f2f8: u32,
    pub f3c8: u32,
    pub f3e4: u32,
}

/// The ZangekiCut globals `DAT_01D61850..DAT_01D6192C` the exit resets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CutGlobals {
    /// `DAT_01D61850`
    pub g1850: u32,
    /// `DAT_01D61860..DAT_01D6189C`: a 4x4 matrix.
    pub matrix: [f32; 16],
    /// `DAT_01D618A0..DAT_01D618B0`
    pub tail: [f32; 5],
    /// `DAT_01D618D4`: ZangekiCut running (read by `Et0006`).
    pub running: u32,
    /// `DAT_01D61924`
    pub g1924: u32,
    /// `DAT_01D61928`
    pub g1928: f32,
    /// `DAT_01D6192C`
    pub g192c: u32,
}

impl Default for CutGlobals {
    fn default() -> Self {
        Self {
            g1850: 0,
            matrix: [0.0; 16],
            tail: [0.0; 5],
            running: 0,
            g1924: 0,
            g1928: 0.0,
            g192c: 0,
        }
    }
}

const IDENTITY: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

/// Original: 0x00BB2BC0 (ZangekiCut exit)
///
/// After the base exit: both motion slots stopped (fade 0.05), the hit stop
/// restored when state `+0x7C` and work `+0x3C8` are set, work `+0x2F8` /
/// `+0x3E4` = 0, the four listeners unregistered and deleted, and the cut
/// globals reset (identity matrix, 10.0 at `DAT_01D61928`, the two flags 1).
/// Returns 1 to the state machine (0 when the base exit fails).
pub fn zangeki_cut_exit(
    h: &mut impl CutExitHost,
    s: &mut CutExitState,
    w: &mut CutExitWork,
    g: &mut CutGlobals,
) -> bool {
    if !h.base_exit() {
        return false;
    }
    if h.has_motion_player() {
        h.stop_motion_slot(s.slot_34, CUT_EXIT_FADE);
        h.stop_motion_slot(s.slot_38, CUT_EXIT_FADE);
    }
    if s.f07c != 0 && w.f3c8 != 0 {
        h.restore_hit_stop();
    }
    w.f2f8 = 0;
    w.f3e4 = 0;
    for (slot, ev) in s.listeners.iter_mut().zip(CUT_EXIT_EVENTS) {
        if *slot != 0 {
            h.unregister_listener(ev, *slot);
            h.delete_listener(*slot);
            *slot = 0;
        }
    }
    g.g1928 = 10.0;
    g.g1850 = 0;
    g.matrix = IDENTITY;
    g.tail = [0.0; 5];
    g.running = 0;
    g.g1924 = 1;
    g.g192c = 1;
    true
}

// ---------------------------------------------------------------------------
// 0x00BF8BD0: Zangeki cut execute
// ---------------------------------------------------------------------------

/// Engine calls of the Zangeki cut execute.
pub trait CutExecHost {
    /// `0x00A81330` non-zero (the held target's handle).
    fn handle_live(&self) -> bool;
    /// The held target's (`state + 0x30`) `+0x87C`.
    fn target_87c(&self) -> u32;
    /// `0x00BBC310(ctx)`: the per-frame update.
    fn frame_bbc310(&mut self);
    /// `0x00A92F90` then `0x00E26E90()`.
    fn motion_e26e90(&mut self) -> bool;
    /// `0x00E36AC0(0, 0)`.
    fn motion_e36ac0(&mut self);
    /// `0x00BCF3E0(ctx, ax, ay, lim_x, lim_y)`: the aim / placement.
    fn aim(&mut self, ax: u32, ay: u32, lim_x: f32, lim_y: f32);
    /// `0x00B8BB40(pitch)`.
    fn aim_pitch(&mut self, pitch: u32);
    /// The owner's work (`+0x7D0`) casts to `StateMachineContextPl0010`.
    fn owner_work_ok(&self) -> bool;
    /// `0x00BE6620(ctx, state, a, b, c)`.
    fn call_be6620(&mut self, a: u32, b: u32, c: u32);
    /// `0x00BF24F0(ctx, rate)`: the drain.
    fn drain(&mut self, rate: f32);
    /// `0x00BBB050(ctx)`: the `Et0006` placement.
    fn placement(&mut self);
    /// `0x00C5BBB0(arg)`.
    fn call_c5bbb0(&mut self, arg: u32);
    /// `0x00DA8810(arg)`.
    fn call_da8810(&mut self, arg: u32);
    /// `0x00DB3E80(a, b, &DAT_01BEA1D0)` (the game camera).
    fn call_db3e80(&mut self, a: u32, b: u32);
    /// Owner vtable `+0x84`: the velocity.
    fn velocity(&self) -> Vec3;
    /// Owner vtable `+0x88`: set the velocity.
    fn set_velocity(&mut self, v: Vec3);
    /// `0x00B7AA80`.
    fn call_b7aa80(&mut self);
    /// `0x008E5C50(arg)` on the proxy.
    fn proxy_8e5c50(&mut self, arg: u32);
    /// `0x008E0B70(arg)` on the proxy.
    fn proxy_8e0b70(&mut self, arg: u32);
    /// `0x00D82510(state, arg)`: change state.
    fn change_state(&mut self, state: u32, arg: u32);
}

/// The fields the execute reads / writes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CutExecFields {
    /// State `+0x30`: the held target (0 = none).
    pub target: u32,
    /// State `+0x32C`
    pub f32c: u32,
    /// Context `+0x2F4`
    pub ctx_2f4: u32,
    /// Context `+0x500`
    pub ctx_500: u32,
    /// The owner work's `+0x378`.
    pub work_378: u32,
    /// `DAT_01BEA9A0`
    pub g_9a0: u32,
}

/// Fall: the state the execute leaves to.
pub const CUT_EXEC_LEAVE_STATE: u32 = 0xB;

/// Original: 0x00BF8BD0 (Zangeki cut execute)
///
/// `DAT_01BEA9A0` = 1 and the frame update; while the target holds (handle
/// live, `+0x30` set, its `+0x87C` 0): the motion call, the aim
/// `(1, 1, 30, 30)`, pitch 0, work `+0x378` = 0, `0x00BE6620(100, 0, 0)`,
/// drain 1.0, the placement unless context `+0x2F4`, `0x00C5BBB0(2)`.
/// Otherwise the camera is released, context `+0x500` and `DAT_01BEA9A0` = 0,
/// only the vertical velocity is kept and the state changes to Fall (0xB,
/// 100) with `+0x32C` = 1.
pub fn zangeki_cut_execute(h: &mut impl CutExecHost, f: &mut CutExecFields) {
    let held = h.handle_live() && f.target != 0;
    f.g_9a0 = 1;
    h.frame_bbc310();
    if held && h.target_87c() == 0 {
        if h.motion_e26e90() {
            h.motion_e36ac0();
        }
        h.aim(1, 1, 30.0, 30.0);
        h.aim_pitch(0);
        if h.owner_work_ok() {
            f.work_378 = 0;
        }
        h.call_be6620(100, 0, 0);
        h.drain(1.0);
        if f.ctx_2f4 == 0 {
            h.placement();
        }
        h.call_c5bbb0(2);
        return;
    }
    h.call_da8810(0);
    h.call_db3e80(0, 1);
    f.ctx_500 = 0;
    f.g_9a0 = 0;
    let v = h.velocity();
    // DEVIATION: the exe passes a 4-float block whose w lane is never written
    // (stack garbage); the port passes x / y / z only.
    h.set_velocity(Vec3::new(0.0, v.y, 0.0));
    h.call_b7aa80();
    h.proxy_8e5c50(6);
    h.proxy_8e0b70(1);
    h.change_state(CUT_EXEC_LEAVE_STATE, 100);
    f.f32c = 1;
}

// ---------------------------------------------------------------------------
// 0x00BD3340: StateMachineContextPl0010 destructor
// ---------------------------------------------------------------------------

/// A heap list as the context keeps them: words `[ptr, cap, count, owns]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeapList {
    pub ptr: u32,
    pub cap: u32,
    pub count: u32,
    pub owns: u32,
}

/// Engine calls of the context destructor. `off` is the byte offset in the
/// context passed as `ECX`.
pub trait ContextDtorHost {
    /// Word `0x30`'s vtable `[0](1)`.
    fn delete_member_30(&mut self);
    /// `0x00DD48D0(ptr, 0)`: heap free.
    fn heap_free(&mut self, ptr: u32);
    /// `0x00A7C950` on the handle at `off`: clear.
    fn handle_clear(&mut self, off: u32);
    /// `0x00A81330` on the handle at `off`: the process is live.
    fn handle_live(&self, off: u32) -> bool;
    /// `0x00A805F0` on that process: end it.
    fn process_end(&mut self, off: u32);
    /// `0x00EAA9B0` (`cEspControler` destructor) on the member at `off`.
    fn esp_dtor(&mut self, off: u32);
}

/// The context words the destructor writes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContextDtorFields {
    /// Word `0x30` (0 = none).
    pub member_30: u32,
    /// Words `0xC9`, `0xCA`, `0xE3`, `0xE4`, `0x177`.
    pub w0c9: u32,
    pub w0ca: u32,
    pub w0e3: u32,
    pub w0e4: u32,
    pub w177: u32,
    /// Lists at words `0xD2`, `0x12B`, `0x165`, `0x16A`, `0x16F`.
    pub l0d2: HeapList,
    pub l12b: HeapList,
    pub l165: HeapList,
    pub l16a: HeapList,
    pub l16f: HeapList,
}

fn free_list(h: &mut impl ContextDtorHost, l: &mut HeapList) {
    if l.ptr != 0 {
        l.count = 0;
        if l.owns != 0 {
            h.heap_free(l.ptr);
            l.owns = 0;
        }
        l.ptr = 0;
        l.cap = 0;
    }
}

fn end_process(h: &mut impl ContextDtorHost, off: u32) {
    if h.handle_live(off) {
        h.process_end(off);
    }
}

/// Original: 0x00BD3340 (`StateMachineContextPl0010` destructor)
///
/// The vtable swaps (`StateMachineContextPl0010`, then `StateMachineContext`)
/// are the caller's type; the body: word `0x30` deleted, the lists freed, the
/// handles `+0x320`, `+0x4BC`, `+0x4C0` cleared, the processes `+0x384`,
/// `+0x388`, `+0x4BC`, `+0x4C0` ended, the two `cEspControler` members
/// (`+0x240`, `+0x190`) destroyed, in the exe's order.
pub fn context_dtor(h: &mut impl ContextDtorHost, f: &mut ContextDtorFields) {
    if f.member_30 != 0 {
        h.delete_member_30();
        f.member_30 = 0;
    }
    free_list(h, &mut f.l0d2);
    h.handle_clear(0x320);
    f.w0c9 = 0;
    f.w0ca = 0;
    f.l165.count = 0;
    f.l16a.count = 0;
    f.l16f.count = 0;
    free_list(h, &mut f.l165);
    free_list(h, &mut f.l16a);
    free_list(h, &mut f.l16f);
    end_process(h, 0x384);
    end_process(h, 0x388);
    f.w0e3 = 0;
    f.w0e4 = 0;
    end_process(h, 0x4BC);
    end_process(h, 0x4C0);
    h.handle_clear(0x4BC);
    h.handle_clear(0x4C0);
    f.w177 = 0;
    free_list(h, &mut f.l16f);
    free_list(h, &mut f.l16a);
    free_list(h, &mut f.l165);
    free_list(h, &mut f.l12b);
    free_list(h, &mut f.l0d2);
    h.esp_dtor(0x240);
    h.esp_dtor(0x190);
}

// ---------------------------------------------------------------------------
// 0x00B8AF00: free-run stick yaw
// ---------------------------------------------------------------------------

/// Engine calls of the stick yaw.
pub trait StickYawHost {
    /// `0x00DA0640` on the game camera (`DAT_01BEA1D0`): the rotation-only view.
    fn camera_rotation(&mut self) -> Mat;
    /// `0x00A8EC30(point)`: Raiden's yaw toward a world point.
    fn yaw_toward(&self, point: Vec3) -> f32;
}

/// The Raiden fields the stick yaw reads / writes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StickYawFields {
    /// `+0x40..+0x48`: position.
    pub pos: Vec3,
    /// `+0xD08`, `+0xD0C`: the stick.
    pub stick: [f32; 2],
    /// `+0x40D4 -> +0x14C`: the dead zone.
    pub dead_zone: f32,
    /// `+0xD28`: the stick length squared.
    pub f0d28: f32,
    /// `+0xD40`: the camera rotation kept.
    pub f0d40: Mat,
    /// `+0x41B4`: the yaw.
    pub f41b4: f32,
}

/// Original: 0x00B8AF00 (free-run stick yaw)
///
/// Past the dead zone (length² > dead zone²): the camera rotation is kept in
/// `+0xD40`, the stick (x, 0, y) turned by it and placed at Raiden's position,
/// `+0xD28` = the stick's length², `+0x41B4` = the yaw toward that point.
pub fn stick_yaw(h: &mut impl StickYawHost, f: &mut StickYawFields) {
    let [sx, sy] = f.stick;
    let len2 = sy * sy + sx * sx;
    if f.dead_zone * f.dead_zone < len2 {
        f.f0d40 = h.camera_rotation();
        let p = transform_normal(Vec3::new(sx, 0.0, sy), &f.f0d40) + f.pos;
        f.f0d28 = len2;
        f.f41b4 = h.yaw_toward(p);
    }
}

// ---------------------------------------------------------------------------
// 0x00BBDEC0: Pl0000 slot 21 (post-update)
// ---------------------------------------------------------------------------

/// Engine calls of the post-update.
pub trait PostUpdateHost {
    /// Raiden's vtable `+0x1D8`.
    fn vcall_1d8(&mut self) -> bool;
    /// `0x008EAF70(delta, pos, 1, 0, 0.01)` on the proxy (`+0x764`); `pos`
    /// is in / out.
    fn proxy_sweep(&mut self, delta: [f32; 4], pos: &mut [f32; 4]) -> bool;
    /// `0x008E4580(pos, 1)` on the proxy: teleport.
    fn proxy_teleport(&mut self, pos: [f32; 4]);
    /// The proxy's `+0x124` = 0.
    fn proxy_clear_124(&mut self);
    /// `0x00B84BF0`: the tunnelling guard.
    fn tunnel_guard(&mut self);
    /// The work (`+0x7D0`) casts to `StateMachineContextPl0010` and its
    /// `+0x2F4` is set.
    fn work_2f4(&self) -> bool;
    /// `0x00A8C760(id)` on Raiden.
    fn action_is(&mut self, id: u32) -> bool;
    /// Raiden's vtable `+0x32C`.
    fn vcall_32c(&mut self) -> bool;
    /// `0x00A81330` / `0x00A7C8A0` on the handle `+0x91C`: a partner exists.
    fn has_partner(&mut self) -> bool;
    /// `0x00A8C760(id)` on the partner.
    fn partner_action_is(&mut self, id: u32) -> bool;
    /// `0x00A12210(-1)` on Raiden.
    fn bone_a12210(&mut self);
    /// The partner's `+0x860..+0x86C` and `+0x850..+0x85C`.
    fn partner_set_860_850(&mut self, p860: [f32; 4], p850: [f32; 4]);
    /// `0x00A8CE90` on the partner: its local point (first output).
    fn partner_point(&mut self) -> Vec3;
    /// The partner's matrix `+0x10` and position `+0x40`.
    fn partner_frame(&self) -> (Mat, Vec3);
    /// `0x00A12310(delta)` on Raiden.
    fn call_a12310(&mut self, delta: Vec3);
    /// `0x00A9D3E0`.
    fn call_a9d3e0(&mut self);
    /// `0x00D82A20(work)`.
    fn work_d82a20(&mut self);
    /// `0x00B95B30`.
    fn call_b95b30(&mut self);
    /// `0x00F96440(id)`.
    fn call_f96440(&mut self, id: u32) -> bool;
    /// Raiden's vtable `+0x5C`.
    fn vcall_5c(&mut self);
}

/// The Raiden fields the post-update reads / writes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PostUpdateFields {
    /// `+0x40`: position.
    pub f040: [f32; 4],
    /// `+0x50`: the swept position.
    pub f050: [f32; 4],
    /// `+0x540`: last position.
    pub f540: [f32; 4],
    /// `+0x560`: position delta.
    pub f560: [f32; 4],
    /// `+0x618`: current action.
    pub f618: u32,
    /// `+0x7CC`, `+0x7D0`
    pub f7cc: u32,
    pub f7d0: u32,
    /// `+0x894`
    pub f894: f32,
    /// `+0x900`: last swept position.
    pub f900: [f32; 4],
    /// `+0x3BB8`: sweep enabled.
    pub f3bb8: u32,
    /// `+0x3E24`, `+0x3E40`
    pub f3e24: u32,
    pub f3e40: u32,
    /// `+0x3E30`, `+0x3E50`: copied to the partner.
    pub f3e30: [f32; 4],
    pub f3e50: [f32; 4],
}

fn sub4(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3]]
}

/// Original: 0x00BBDEC0 (`Pl0000` slot 21: post-update)
///
/// With `+0x3BB8` (vtable `+0x1D8` 0, action not 0x47): sweep the proxy from
/// `+0x900` to `+0x50`; on a 0 result `+0x894` = -0.3, teleport, sweep 2 m
/// down: a hit snaps `+0x54` to it (proxy `+0x124` = 0), else `+0x894` is put
/// back. Then the tunnelling guard; unless the work's `+0x2F4`: with action
/// 0x2F and vtable `+0x32C` 0 Raiden is moved toward the partner's point
/// (`0x00A12310`), else a partner in action 0x25 gets `+0x3E30` / `+0x3E50`
/// (when `+0x3E24` or `+0x3E40`; else `0x00A8C760(0x1C)`). The tail: the
/// position delta `+0x560` and last position `+0x540`, `0x00D82A20` on the
/// work, `0x00B95B30` unless vtable `+0x32C`, vtable `+0x5C` on 0x25 / 0x1A.
pub fn post_update(h: &mut impl PostUpdateHost, f: &mut PostUpdateFields) {
    if f.f3bb8 != 0 && !h.vcall_1d8() && f.f618 != 0x47 {
        let mut pos = f.f050;
        let delta = sub4(f.f050, f.f900);
        if !h.proxy_sweep(delta, &mut pos) {
            let saved = f.f894;
            f.f894 = -0.3;
            h.proxy_teleport(f.f050);
            let mut probe = f.f050;
            if !h.proxy_sweep([0.0, -2.0, 0.0, 0.0], &mut probe) {
                f.f894 = saved;
            } else {
                f.f050[1] = probe[1];
                h.proxy_clear_124();
            }
        }
    }
    h.tunnel_guard();
    if !h.work_2f4() {
        if !h.action_is(0x2F) || h.vcall_32c() {
            if h.has_partner() && h.partner_action_is(0x25) {
                if f.f3e24 == 0 && f.f3e40 == 0 {
                    h.action_is(0x1C);
                } else {
                    h.bone_a12210();
                    h.partner_set_860_850(f.f3e30, f.f3e50);
                }
            }
        } else if h.has_partner() {
            let local = h.partner_point();
            let (m, at) = h.partner_frame();
            let p = transform_normal(local, &m) + at;
            // DEVIATION: the exe also passes a w lane taken from a stale stack
            // slot; the port passes x / y / z only.
            h.call_a12310(p - Vec3::new(f.f040[0], f.f040[1], f.f040[2]));
        }
    }
    h.call_a9d3e0();
    f.f560 = sub4(f.f040, f.f540);
    f.f540 = f.f040;
    if f.f7cc != 0 && f.f7d0 != 0 {
        h.work_d82a20();
    }
    if !h.vcall_32c() {
        h.call_b95b30();
    }
    if h.call_f96440(0x25) || h.call_f96440(0x1A) {
        h.vcall_5c();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Log(Vec<String>);

    impl CutExitHost for Log {
        fn base_exit(&mut self) -> bool {
            self.0.push("base".into());
            true
        }
        fn has_motion_player(&self) -> bool {
            true
        }
        fn stop_motion_slot(&mut self, slot: i32, fade: f32) {
            self.0.push(format!("stop {slot} {fade}"));
        }
        fn restore_hit_stop(&mut self) {
            self.0.push("hitstop".into());
        }
        fn unregister_listener(&mut self, event: u32, l: u32) {
            self.0.push(format!("unreg {event:#x} {l}"));
        }
        fn delete_listener(&mut self, l: u32) {
            self.0.push(format!("del {l}"));
        }
    }

    #[test]
    fn cut_exit_resets_everything() {
        let mut h = Log::default();
        let mut s = CutExitState { slot_34: 3, slot_38: 4, f07c: 1, listeners: [7, 0, 9, 0] };
        let mut w = CutExitWork { f2f8: 1, f3c8: 1, f3e4: 1 };
        let mut g = CutGlobals { running: 1, tail: [5.0; 5], ..Default::default() };
        assert!(zangeki_cut_exit(&mut h, &mut s, &mut w, &mut g));
        assert_eq!(
            h.0,
            ["base", "stop 3 0.05", "stop 4 0.05", "hitstop", "unreg 0x13 7", "del 7", "unreg 0x1d 9", "del 9"]
        );
        assert_eq!(s.listeners, [0; 4]);
        assert_eq!((w.f2f8, w.f3e4), (0, 0));
        assert_eq!(g.matrix, IDENTITY);
        assert_eq!((g.running, g.g1924, g.g192c, g.g1928), (0, 1, 1, 10.0));
        assert_eq!(g.tail, [0.0; 5]);
    }

    struct Exec {
        log: Vec<String>,
        live: bool,
        t87c: u32,
    }

    impl CutExecHost for Exec {
        fn handle_live(&self) -> bool {
            self.live
        }
        fn target_87c(&self) -> u32 {
            self.t87c
        }
        fn frame_bbc310(&mut self) {
            self.log.push("frame".into());
        }
        fn motion_e26e90(&mut self) -> bool {
            true
        }
        fn motion_e36ac0(&mut self) {
            self.log.push("e36ac0".into());
        }
        fn aim(&mut self, ax: u32, ay: u32, lx: f32, ly: f32) {
            self.log.push(format!("aim {ax} {ay} {lx} {ly}"));
        }
        fn aim_pitch(&mut self, p: u32) {
            self.log.push(format!("pitch {p}"));
        }
        fn owner_work_ok(&self) -> bool {
            true
        }
        fn call_be6620(&mut self, a: u32, _: u32, _: u32) {
            self.log.push(format!("be6620 {a}"));
        }
        fn drain(&mut self, r: f32) {
            self.log.push(format!("drain {r}"));
        }
        fn placement(&mut self) {
            self.log.push("place".into());
        }
        fn call_c5bbb0(&mut self, a: u32) {
            self.log.push(format!("c5bbb0 {a}"));
        }
        fn call_da8810(&mut self, _: u32) {
            self.log.push("da8810".into());
        }
        fn call_db3e80(&mut self, _: u32, _: u32) {
            self.log.push("db3e80".into());
        }
        fn velocity(&self) -> Vec3 {
            Vec3::new(1.0, 2.0, 3.0)
        }
        fn set_velocity(&mut self, v: Vec3) {
            self.log.push(format!("vel {} {} {}", v.x, v.y, v.z));
        }
        fn call_b7aa80(&mut self) {
            self.log.push("b7aa80".into());
        }
        fn proxy_8e5c50(&mut self, a: u32) {
            self.log.push(format!("8e5c50 {a}"));
        }
        fn proxy_8e0b70(&mut self, a: u32) {
            self.log.push(format!("8e0b70 {a}"));
        }
        fn change_state(&mut self, s: u32, a: u32) {
            self.log.push(format!("state {s:#x} {a}"));
        }
    }

    #[test]
    fn cut_execute_holds_target() {
        let mut h = Exec { log: vec![], live: true, t87c: 0 };
        let mut f = CutExecFields { target: 5, work_378: 1, ..Default::default() };
        zangeki_cut_execute(&mut h, &mut f);
        assert_eq!(
            h.log,
            ["frame", "e36ac0", "aim 1 1 30 30", "pitch 0", "be6620 100", "drain 1", "place", "c5bbb0 2"]
        );
        assert_eq!((f.g_9a0, f.work_378, f.f32c), (1, 0, 0));
    }

    #[test]
    fn cut_execute_leaves_to_fall() {
        let mut h = Exec { log: vec![], live: true, t87c: 1 };
        let mut f = CutExecFields { target: 5, ctx_500: 9, ..Default::default() };
        zangeki_cut_execute(&mut h, &mut f);
        assert_eq!(
            h.log,
            ["frame", "da8810", "db3e80", "vel 0 2 0", "b7aa80", "8e5c50 6", "8e0b70 1", "state 0xb 100"]
        );
        assert_eq!((f.g_9a0, f.ctx_500, f.f32c), (0, 0, 1));
    }

    #[derive(Default)]
    struct Dtor(Vec<String>);

    impl ContextDtorHost for Dtor {
        fn delete_member_30(&mut self) {
            self.0.push("m30".into());
        }
        fn heap_free(&mut self, p: u32) {
            self.0.push(format!("free {p}"));
        }
        fn handle_clear(&mut self, off: u32) {
            self.0.push(format!("clear {off:#x}"));
        }
        fn handle_live(&self, off: u32) -> bool {
            off != 0x388
        }
        fn process_end(&mut self, off: u32) {
            self.0.push(format!("end {off:#x}"));
        }
        fn esp_dtor(&mut self, off: u32) {
            self.0.push(format!("esp {off:#x}"));
        }
    }

    #[test]
    fn context_dtor_order() {
        let mut h = Dtor::default();
        let owned = |p| HeapList { ptr: p, cap: 4, count: 2, owns: 1 };
        let mut f = ContextDtorFields {
            member_30: 1,
            w177: 3,
            l0d2: owned(1),
            l12b: owned(2),
            l165: HeapList { ptr: 3, cap: 4, count: 2, owns: 0 },
            l16f: owned(5),
            ..Default::default()
        };
        context_dtor(&mut h, &mut f);
        assert_eq!(
            h.0,
            [
                "m30", "free 1", "clear 0x320", "free 5", "end 0x384", "end 0x4bc", "end 0x4c0",
                "clear 0x4bc", "clear 0x4c0", "free 2", "esp 0x240", "esp 0x190"
            ]
        );
        assert_eq!(f, ContextDtorFields::default());
    }

    struct Yaw(Mat);

    impl StickYawHost for Yaw {
        fn camera_rotation(&mut self) -> Mat {
            self.0
        }
        fn yaw_toward(&self, p: Vec3) -> f32 {
            p.x.atan2(p.z)
        }
    }

    #[test]
    fn stick_yaw_dead_zone_and_turn() {
        let mut h = Yaw(IDENTITY);
        let mut f = StickYawFields { stick: [0.1, 0.0], dead_zone: 0.2, ..Default::default() };
        stick_yaw(&mut h, &mut f);
        assert_eq!((f.f41b4, f.f0d28), (0.0, 0.0));
        f.stick = [1.0, 0.0];
        f.pos = Vec3::new(0.0, 5.0, 0.0);
        stick_yaw(&mut h, &mut f);
        assert_eq!(f.f0d28, 1.0);
        assert!((f.f41b4 - core::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert_eq!(f.f0d40, IDENTITY);
    }

    #[derive(Default)]
    struct Post {
        log: Vec<String>,
        sweep: Vec<bool>,
        a2f: bool,
        partner: bool,
    }

    impl PostUpdateHost for Post {
        fn vcall_1d8(&mut self) -> bool {
            false
        }
        fn proxy_sweep(&mut self, d: [f32; 4], pos: &mut [f32; 4]) -> bool {
            self.log.push(format!("sweep {}", d[1]));
            pos[1] = 7.0;
            self.sweep.remove(0)
        }
        fn proxy_teleport(&mut self, _: [f32; 4]) {
            self.log.push("tp".into());
        }
        fn proxy_clear_124(&mut self) {
            self.log.push("124".into());
        }
        fn tunnel_guard(&mut self) {
            self.log.push("guard".into());
        }
        fn work_2f4(&self) -> bool {
            false
        }
        fn action_is(&mut self, id: u32) -> bool {
            self.log.push(format!("act {id:#x}"));
            id == 0x2F && self.a2f
        }
        fn vcall_32c(&mut self) -> bool {
            false
        }
        fn has_partner(&mut self) -> bool {
            self.partner
        }
        fn partner_action_is(&mut self, _: u32) -> bool {
            true
        }
        fn bone_a12210(&mut self) {
            self.log.push("bone".into());
        }
        fn partner_set_860_850(&mut self, a: [f32; 4], _: [f32; 4]) {
            self.log.push(format!("set {}", a[0]));
        }
        fn partner_point(&mut self) -> Vec3 {
            Vec3::new(1.0, 0.0, 0.0)
        }
        fn partner_frame(&self) -> (Mat, Vec3) {
            (IDENTITY, Vec3::new(0.0, 0.0, 2.0))
        }
        fn call_a12310(&mut self, d: Vec3) {
            self.log.push(format!("move {} {} {}", d.x, d.y, d.z));
        }
        fn call_a9d3e0(&mut self) {
            self.log.push("a9d3e0".into());
        }
        fn work_d82a20(&mut self) {
            self.log.push("d82a20".into());
        }
        fn call_b95b30(&mut self) {
            self.log.push("b95b30".into());
        }
        fn call_f96440(&mut self, id: u32) -> bool {
            id == 0x1A
        }
        fn vcall_5c(&mut self) {
            self.log.push("5c".into());
        }
    }

    #[test]
    fn post_update_blocked_sweep_snaps_down() {
        let mut h = Post { sweep: vec![false, true], partner: true, ..Default::default() };
        let mut f = PostUpdateFields {
            f3bb8: 1,
            f894: 1.5,
            f040: [1.0, 2.0, 3.0, 0.0],
            f540: [1.0, 1.0, 1.0, 0.0],
            f3e24: 1,
            f3e30: [4.0; 4],
            ..Default::default()
        };
        post_update(&mut h, &mut f);
        assert_eq!(
            h.log,
            ["sweep 0", "tp", "sweep -2", "124", "guard", "act 0x2f", "bone", "set 4", "a9d3e0", "b95b30", "5c"]
        );
        assert_eq!(f.f894, -0.3);
        assert_eq!(f.f050[1], 7.0);
        assert_eq!(f.f560, [0.0, 1.0, 2.0, 0.0]);
        assert_eq!(f.f540, f.f040);
    }

    #[test]
    fn post_update_follows_partner_point() {
        let mut h = Post { a2f: true, partner: true, ..Default::default() };
        let mut f = PostUpdateFields { f894: 1.5, f7cc: 1, f7d0: 1, ..Default::default() };
        post_update(&mut h, &mut f);
        assert_eq!(h.log, ["guard", "act 0x2f", "move 1 0 2", "a9d3e0", "d82a20", "b95b30", "5c"]);
        assert_eq!(f.f894, 1.5);
    }
}
