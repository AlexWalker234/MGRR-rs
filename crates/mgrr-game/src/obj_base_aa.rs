//! Object base (`cObj` / `Behavior`) members in 0x00AA0000..0x00ABFFFF
//! (`Blade engine: Object base`): the per-state object list, the state-reset
//! trio, the `lib::StaticArray` member allocators, the motion-by-id wrappers
//! over the AnimationMap, the fade-out tick, small descriptor/constant getters,
//! the `Behavior` destructor tail and an allocator-backed buffer.
//!
//! Only the fields these members touch are modelled, named by exe offset.
//! Exe calls that are not ported come in as closures or the [`AaHost`] trait.
#![allow(dead_code)]

// ---------------------------------------------------------------------------
// Descriptor getters and constants
// ---------------------------------------------------------------------------

/// Addresses of the static descriptors returned by the small getters.
pub mod descriptor {
    /// Original: 0x00AA3680
    pub const AA3680: u32 = 0x01BE_9C20;
    /// Original: 0x00AA6170
    pub const AA6170: u32 = 0x01BE_9CA8;
    /// Original: 0x00AA68C0
    pub const AA68C0: u32 = 0x01BE_9DBC;
    /// Original: 0x00AAC060
    pub const AAC060: u32 = 0x01B3_4C30;
    /// Original: 0x00AAE1A0
    pub const AAE1A0: u32 = 0x01BE_9CC0;
    /// Original: 0x00AAE620
    pub const AAE620: u32 = 0x01B3_4F80;
    /// Original: 0x00AAEFD0
    pub const AAEFD0: u32 = 0x01BE_9D54;
    /// Original: 0x00AAF310
    pub const AAF310: u32 = 0x01BE_9DD0;
    /// Original: 0x00AAFF90
    pub const AAFF90: u32 = 0x01B3_4B04;
    /// Original: 0x00AB6BE0
    pub const AB6BE0: u32 = 0x01BE_9CD8;
}

/// `0x00AABB70` / `0x00AABBA0`: a pair of distances that grow when either
/// `0x00B34D30` or `0x00B34D50` reports true.
/// Original: 0x00AABB70
pub fn distance_aabb70(b34d30: bool, b34d50: bool) -> f32 {
    if b34d30 || b34d50 {
        4.8
    } else {
        4.0
    }
}

/// Original: 0x00AABBA0
pub fn distance_aabba0(b34d30: bool, b34d50: bool) -> f32 {
    if b34d30 || b34d50 {
        4.92
    } else {
        4.1
    }
}

/// Original: 0x00AAE1B0
pub fn const_aae1b0() -> f32 {
    5.0
}

/// Original: 0x00AAE630
pub fn const_aae630() -> f32 {
    5.0
}

/// `mov eax,1; ret` virtual overrides.
/// Original: 0x00AAC1C0
pub fn true_aac1c0() -> u32 {
    1
}
/// Original: 0x00AAE1C0
pub fn true_aae1c0() -> u32 {
    1
}
/// Original: 0x00AAE1D0
pub fn true_aae1d0() -> u32 {
    1
}
/// Original: 0x00AAE640
pub fn true_aae640() -> u32 {
    1
}
/// Original: 0x00AAE650
pub fn true_aae650() -> u32 {
    1
}

/// Reads the f32 at +0xF20.
/// Original: 0x00AAC1D0
pub fn get_f20(value_f20: f32) -> f32 {
    value_f20
}

/// The three-word record pointed to by +0x370.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rec370 {
    pub w4: u32,
    pub w8: u32,
}

/// Original: 0x00AABBE0
pub fn rec370_arm(rec: Option<&mut Rec370>) {
    if let Some(r) = rec {
        r.w4 = 0;
        r.w8 = 1;
    }
}

/// Clears the record only while +0x4E4 is zero.
/// Original: 0x00AABC90
pub fn rec370_clear(word_4e4: u32, rec: Option<&mut Rec370>) {
    if word_4e4 == 0 {
        if let Some(r) = rec {
            r.w4 = 0;
            r.w8 = 0;
        }
    }
}

/// Original: 0x00AABC10
pub fn call_b39f00(b39f00: &mut dyn FnMut(u32, u32, u32, u32)) {
    b39f00(0xA0001, 0, 0, 0);
}

/// Both call slot 2 of the embedded object at +0x12F0 with `(10.0, 0, 0)`.
/// Original: 0x00AABC30
pub fn embedded_12f0_slot2(slot2: &mut dyn FnMut(f32, u32, u32)) {
    slot2(10.0, 0, 0);
}

/// Original: 0x00AABC60
pub fn embedded_12f0_slot2_b(slot2: &mut dyn FnMut(f32, u32, u32)) {
    slot2(10.0, 0, 0);
}

// ---------------------------------------------------------------------------
// Per-state object list (manager: buckets at +0x48, node pool at +0x18)
// ---------------------------------------------------------------------------

/// Number of state buckets (`+0x604` is clamped to 0..=0x11).
pub const OBJ_LIST_BUCKETS: usize = 18;

/// One 0x14-byte pool node: object, prev, next and a second next link.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ListNode {
    pub obj: u32,
    pub prev: Option<usize>,
    pub next: Option<usize>,
    pub next_c: Option<usize>,
}

/// What the list stores on each object: its state (+0x604), the manager
/// (+0x60C, here a flag) and its node index (+0x610, -1 when outside the pool).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ListedObj {
    pub id: u32,
    pub state_604: i32,
    pub in_manager_60c: bool,
    pub node_610: i32,
}

/// The object list manager.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObjList {
    /// +0x18 node pool (+0x1C its count).
    pub pool: Vec<ListNode>,
    /// +0x48 + i*8 heads, +0x4C + i*8 tails.
    pub head: [Option<usize>; OBJ_LIST_BUCKETS],
    pub tail: [Option<usize>; OBJ_LIST_BUCKETS],
}

/// Clamps a state to a bucket, logging `DAT_01665754` when out of range.
fn bucket_of(state: i32, log: &mut dyn FnMut(u32)) -> usize {
    if !(0..=0x11).contains(&state) {
        log(0x0166_5754);
    }
    state.clamp(0, 0x11) as usize
}

impl ObjList {
    /// Appends `obj` to the bucket of its state. `alloc_node` is `0x00A90DD0`
    /// (free pool slot or `None`); `log` is `0x00DD5650` with a message
    /// address. The critical section at +0x28 (taken when +0x40 is set) is
    /// covered by `&mut self`.
    /// Original: 0x00AA0F30
    pub fn add(
        &mut self,
        obj: Option<&mut ListedObj>,
        alloc_node: &mut dyn FnMut(&mut Vec<ListNode>) -> Option<usize>,
        log: &mut dyn FnMut(u32),
    ) -> bool {
        let Some(obj) = obj else { return false };
        let b = bucket_of(obj.state_604, log);
        let node = if self.pool.is_empty() { None } else { alloc_node(&mut self.pool) };
        let Some(n) = node else {
            log(0x0166_572C);
            return false;
        };
        if self.head[b].is_none() {
            self.head[b] = Some(n);
        }
        match self.tail[b] {
            None => self.pool[n].prev = None,
            Some(t) => {
                self.pool[t].next = Some(n);
                self.pool[t].next_c = Some(n);
                self.pool[n].prev = Some(t);
            }
        }
        self.tail[b] = Some(n);
        self.pool[n].next = None;
        self.pool[n].next_c = None;
        self.pool[n].obj = obj.id;
        obj.in_manager_60c = true;
        obj.node_610 = if n < self.pool.len() { n as i32 } else { -1 };
        true
    }

    /// Unlinks `obj` from its state's bucket and returns the node to the pool
    /// through `free_node` (`0x00A9C200`). Nothing happens when the stored node
    /// index is out of range or names another object.
    /// Original: 0x00AA1040
    pub fn remove(
        &mut self,
        obj: Option<&ListedObj>,
        free_node: &mut dyn FnMut(usize),
        log: &mut dyn FnMut(u32),
    ) {
        let Some(obj) = obj else { return };
        let b = bucket_of(obj.state_604, log);
        let idx = obj.node_610;
        if idx < 0 || idx as usize >= self.pool.len() {
            return;
        }
        let n = idx as usize;
        if self.pool[n].obj != obj.id {
            return;
        }
        let ListNode { prev, next, .. } = self.pool[n];
        match prev {
            None => {
                self.head[b] = next;
                if let Some(nx) = next {
                    self.pool[nx].prev = None;
                }
            }
            Some(p) => {
                self.pool[p].next = next;
                self.pool[p].next_c = next;
            }
        }
        match next {
            None => {
                self.tail[b] = prev;
                if let Some(p) = prev {
                    self.pool[p].next = None;
                    self.pool[p].next_c = None;
                }
            }
            Some(nx) => self.pool[nx].prev = prev,
        }
        self.pool[n] = ListNode::default();
        free_node(n);
    }

    /// Objects of one bucket in list order.
    pub fn bucket(&self, b: usize) -> Vec<u32> {
        let mut out = Vec::new();
        let mut cur = self.head[b];
        while let Some(n) = cur {
            out.push(self.pool[n].obj);
            cur = self.pool[n].next;
        }
        out
    }
}

/// Thunk to [`ObjList::add`].
/// Original: 0x00AA1290
pub fn obj_list_add_thunk(
    list: &mut ObjList,
    obj: Option<&mut ListedObj>,
    alloc_node: &mut dyn FnMut(&mut Vec<ListNode>) -> Option<usize>,
    log: &mut dyn FnMut(u32),
) -> bool {
    list.add(obj, alloc_node, log)
}

/// Removes the object, then calls its vtable+0x44 and its deleting
/// destructor (slot 0, flag 1).
/// Original: 0x00AA12A0
pub fn obj_list_remove_and_delete(
    list: &mut ObjList,
    obj: &ListedObj,
    free_node: &mut dyn FnMut(usize),
    log: &mut dyn FnMut(u32),
    vt_44: &mut dyn FnMut(),
    delete: &mut dyn FnMut(u32),
) {
    list.remove(Some(obj), free_node, log);
    vt_44();
    delete(1);
}

// ---------------------------------------------------------------------------
// The object (`cObj`) fields used below and the unported engine calls
// ---------------------------------------------------------------------------

/// Unported engine calls made by the state-reset trio and its neighbours.
pub trait AaHost {
    /// `0x00A7C970(0)`.
    fn a7c970(&mut self, arg: u32);
    /// `0x00A8F590(this, prev_state)`.
    fn on_state_changed(&mut self, prev: i32);
    /// `0x009F8B10`.
    fn f9f8b10(&mut self);
    /// `0x00A993C0`.
    fn a993c0(&mut self);
    /// `0x00A99280`.
    fn a99280(&mut self);
    /// `0x00A12210(0xF00)` is non-null: the 0xA2 flag goes to that object.
    fn has_a12210_owner(&mut self) -> bool;
    /// Clears bit 4 of the u16 at +0xA2 of the `0x00A12210` owner.
    fn clear_owner_a2_bit4(&mut self);
    /// The camera-like object at +0x7B0 (slot +100, +0x3C, +0xA4, +0xB0,
    /// +0x7C, +0x58), or `None` when +0x7B0 is null.
    fn obj_7b0(&mut self) -> Option<&mut dyn Obj7b0>;
}

/// The vtable slots of the +0x7B0 object used by the reset trio.
pub trait Obj7b0 {
    fn slot_64(&mut self, v: [f32; 3]);
    fn slot_3c(&mut self, arg: u32);
    fn slot_a4(&mut self, v: f32);
    fn slot_b0(&mut self, v: f32);
    fn slot_7c(&mut self, v: f32);
    fn slot_58(&mut self, v: f32);
}

/// The `cObj` fields used by this module.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObjAa {
    /// +0xA2 u16 flags.
    pub flags_a2: u16,
    /// +0x4A0 mode word (100 picks the vtable+100 path in `0x00AA9D00`).
    pub mode_4a0: i32,
    /// +0x4C0 flags.
    pub flags_4c0: u32,
    /// +0x604 / +0x608 current and previous state.
    pub state_604: i32,
    pub prev_608: i32,
    /// +0x65C, +0x660, +0x664.
    pub word_65c: u32,
    pub word_660: u32,
    pub word_664: u32,
    /// +0x730 / +0x734 words used as counters by `0x00AA9D00`.
    pub word_730: i32,
    pub word_734: i32,
    /// +0x7CC / +0x7D0 (`0x00D82990` is called on +0x7D0 when both are set).
    pub word_7cc: u32,
    pub word_7d0: u32,
    /// +0x8A4 fade state, +0x8A8 faded resource, +0x8B0 fade value.
    pub fade_state_8a4: u8,
    pub fade_res_8a8: u32,
    pub fade_8b0: f32,
    /// +0x8C0..+0x8CC copied vector, +0x8D0..+0x8D8 zeroed.
    pub vec_8c0: [u32; 4],
    pub vec_8d0: [u32; 3],
    /// +0x8E0.
    pub word_8e0: u32,
    /// +0x9F0.
    pub value_9f0: f32,
}

/// Camera-object angles pushed through slot +100 by the reset trio.
const CAM_ANGLES: [f32; 3] = [2.792_526_7, 3.490_658_5, 2.443_461];

impl ObjAa {
    /// Syncs +0x608 to +0x604 and reports the previous state.
    fn sync_state(&mut self, host: &mut dyn AaHost) {
        let prev = self.prev_608;
        if self.state_604 != prev {
            self.prev_608 = self.state_604;
            host.on_state_changed(prev);
        }
    }

    fn clear_a2_bit4(&mut self, host: &mut dyn AaHost) {
        if host.has_a12210_owner() {
            host.clear_owner_a2_bit4();
        } else {
            self.flags_a2 &= 0xFFFB;
        }
    }

    fn setup_7b0(host: &mut dyn AaHost, arg_3c: Option<u32>) {
        if let Some(cam) = host.obj_7b0() {
            cam.slot_64(CAM_ANGLES);
            if let Some(a) = arg_3c {
                cam.slot_3c(a);
            }
            cam.slot_a4(1.0);
            cam.slot_b0(0.6);
            cam.slot_7c(120.0);
            cam.slot_58(200.0);
        }
    }

    /// Plain reset.
    /// Original: 0x00AA16F0
    pub fn reset_plain(&mut self, host: &mut dyn AaHost) {
        host.a7c970(0);
        self.word_65c = 0;
        self.sync_state(host);
        host.f9f8b10();
        host.a993c0();
        self.clear_a2_bit4(host);
    }

    /// Reset that arms +0x660 and configures the +0x7B0 object with `arg`.
    /// Original: 0x00AA1760
    pub fn reset_with_7b0(&mut self, host: &mut dyn AaHost, arg: u32) {
        host.a7c970(0);
        self.word_65c = 0;
        self.word_660 = 1;
        Self::setup_7b0(host, Some(arg));
        self.sync_state(host);
        self.word_8e0 = 3;
        host.a993c0();
        self.clear_a2_bit4(host);
        host.a99280();
        self.value_9f0 = 180.0;
    }

    /// Reset that arms +0x660/+0x664 and stores a vector at +0x8C0. The exe
    /// also writes an uninitialised stack word to +0x8DC; it is left alone.
    /// Original: 0x00AA18A0
    pub fn reset_with_vec(&mut self, host: &mut dyn AaHost, v: [u32; 4]) {
        host.a7c970(0);
        self.word_65c = 0;
        self.word_660 = 1;
        self.word_664 = 1;
        Self::setup_7b0(host, None);
        self.vec_8c0 = v;
        self.vec_8d0 = [0; 3];
        self.sync_state(host);
        self.word_8e0 = 3;
        host.a993c0();
        self.clear_a2_bit4(host);
        host.a99280();
    }

    /// Sets bit 3 of +0x4C0 when `0x00C1E240` returns 0, clears it otherwise,
    /// then runs the damage blink (`0x00A98280`).
    /// Original: 0x00AA16C0
    pub fn update_flag8_and_blink(&mut self, c1e240: u32, blink: &mut dyn FnMut(&mut Self)) {
        if c1e240 == 0 {
            self.flags_4c0 |= 8;
        } else {
            self.flags_4c0 &= !8;
        }
        blink(self);
    }

    /// Per-frame tail: vtable+0x218, counter step, `0x00D82990` on +0x7D0,
    /// then the fade tick or vtable+100 when +0x4A0 is 100.
    /// Original: 0x00AA9D00
    pub fn tick_aa9d00(
        &mut self,
        vt_218: &mut dyn FnMut(&mut Self),
        d82990: &mut dyn FnMut(u32),
        fade_tick: &mut dyn FnMut(&mut Self),
        vt_64: &mut dyn FnMut(&mut Self),
    ) {
        vt_218(self);
        if self.word_734 < 1 && self.word_730 > 0 {
            self.word_730 -= 1;
        }
        if self.word_7cc != 0 && self.word_7d0 != 0 {
            d82990(self.word_7d0);
        }
        if self.mode_4a0 != 100 {
            fade_tick(self);
        } else {
            vt_64(self);
        }
    }

    /// Fade-out tick on +0x8A4: 1 goes to 2; 2 writes +0x8B0 into word 7 of
    /// each 0x70-byte part (`set_part_alpha`, count +0x324) and lowers it by
    /// 1/30 per frame, stepping the state once it drops below 0; 3 releases
    /// +0x8A8 through vtable+0x28 of `0x00910DA0` and runs `0x009FDDE0`.
    /// Every active tick sets bit 4 of +0xA2 and rebuilds the matrix at +0x10.
    /// `lock`/`unlock` are `0x004066F0` and the TLS counter release.
    /// Original: 0x00AA52C0
    #[allow(clippy::too_many_arguments)]
    pub fn fade_tick(
        &mut self,
        lock: &mut dyn FnMut(),
        unlock: &mut dyn FnMut(),
        set_part_alpha: &mut dyn FnMut(f32),
        release_res: &mut dyn FnMut(u32),
        f9fdde0: &mut dyn FnMut(),
        rebuild_matrix: &mut dyn FnMut(&mut Self),
    ) {
        if self.fade_res_8a8 == 0 && self.fade_state_8a4 == 0 {
            return;
        }
        lock();
        let mut fade = false;
        match self.fade_state_8a4 {
            1 => {
                self.fade_state_8a4 = 2;
                fade = true;
            }
            2 => fade = true,
            3 => {
                release_res(self.fade_res_8a8);
                self.fade_res_8a8 = 0;
                self.fade_state_8a4 = 0;
                f9fdde0();
            }
            _ => {}
        }
        if fade {
            set_part_alpha(self.fade_8b0);
            self.fade_8b0 -= 0.033_333_335;
            if self.fade_8b0 < 0.0 {
                self.fade_state_8a4 = self.fade_state_8a4.wrapping_add(1);
                self.fade_8b0 = 0.0;
            }
        }
        self.flags_a2 |= 4;
        rebuild_matrix(self);
        unlock();
    }
}

/// Draws when +0x4C0 bit 0 and +0x8A0 are set: while +0x8A8 is zero the
/// +0x7B4 (`0x0091E980`) and +0x7B0 (`0x008F7700`) parts are submitted, then
/// `0x00A17AA0` runs if either exists. `0x00A9D3E0` runs first.
/// Original: 0x00AA1660
pub fn draw_aa1660(
    flags_4c0: u32,
    word_8a0: u32,
    fade_res_8a8: u32,
    has_7b4: bool,
    has_7b0: bool,
    a9d3e0: &mut dyn FnMut(),
    submit_7b4: &mut dyn FnMut(),
    submit_7b0: &mut dyn FnMut(),
    a17aa0: &mut dyn FnMut(),
) {
    a9d3e0();
    if flags_4c0 & 1 != 0 && word_8a0 != 0 {
        if fade_res_8a8 == 0 {
            if has_7b4 {
                submit_7b4();
            }
            if has_7b0 {
                submit_7b0();
            }
        }
        if has_7b4 || has_7b0 {
            a17aa0();
        }
    }
}

// ---------------------------------------------------------------------------
// StaticArray member allocators
// ---------------------------------------------------------------------------

/// A `lib::StaticArray<T, N>`: data pointer = inline storage, count, capacity.
#[derive(Clone, Debug, PartialEq)]
pub struct StaticArray<T> {
    pub items: Vec<T>,
    pub capacity: usize,
}

impl<T> StaticArray<T> {
    pub fn new(capacity: usize) -> Self {
        Self { items: Vec::with_capacity(capacity), capacity }
    }
}

/// Members allocated by the `Behavior` initialisers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BehaviorArrays {
    /// +0x798 the 0x590-byte object built by `0x00932E50`.
    pub obj_798: Option<u32>,
    /// +0x79C the 0xC0-byte array-new block (one element, `0x00EAA060`).
    pub block_79c: Option<u32>,
    /// +0x7A0 `StaticArray<EffectIntegrationContainer, 32>`.
    pub effects_7a0: Option<StaticArray<u32>>,
    /// +0x7A4 `StaticArray<Collision*, 250>`.
    pub coll_7a4: Option<StaticArray<u32>>,
    /// +0x7A8 `StaticArray<Collision*, 64>`.
    pub coll_7a8: Option<StaticArray<u32>>,
    /// +0x7C4 holder whose word is `StaticArray<Constraints, 32>`.
    pub constraints_7c4: Option<Option<StaticArray<u32>>>,
}

impl BehaviorArrays {
    /// Runs `0x00A933E0` then allocates the 250-slot collision array.
    /// Original: 0x00AA3920
    pub fn init_collision_250(&mut self, a933e0: &mut dyn FnMut()) {
        a933e0();
        self.coll_7a4 = Some(StaticArray::new(250));
    }

    /// Runs `0x00A934C0` then allocates the 64-slot collision array.
    /// Original: 0x00AA39C0
    pub fn init_collision_64(&mut self, a934c0: &mut dyn FnMut()) {
        a934c0();
        self.coll_7a8 = Some(StaticArray::new(64));
    }

    /// Both collision arrays in one call.
    /// Original: 0x00AA9080
    pub fn init_collision_both(&mut self, a933e0: &mut dyn FnMut(), a934c0: &mut dyn FnMut()) {
        self.init_collision_250(a933e0);
        self.init_collision_64(a934c0);
    }

    /// Allocates the constraint holder and its array. `alloc_ok(size)` stands
    /// for `0x00DD3500` succeeding. Logs and returns false on failure.
    /// Original: 0x00AA3EB0
    pub fn init_constraint(&mut self, alloc_ok: &mut dyn FnMut(usize) -> bool, log: &mut dyn FnMut(&str)) -> bool {
        if !alloc_ok(4) {
            self.constraints_7c4 = None;
            log("Behavior::initializeConstraint failed.");
            return false;
        }
        if !alloc_ok(0xA10) {
            self.constraints_7c4 = None;
            return false;
        }
        self.constraints_7c4 = Some(Some(StaticArray::new(32)));
        true
    }

    /// `want = [block_79c, effects_7a0, obj_798]`; each wanted member is
    /// allocated in the order 0x7A0, 0x79C, 0x798 and the first failure
    /// returns false. `alloc(size)` returns the new object or `None`.
    /// Original: 0x00AA4980
    pub fn init_optional(&mut self, want: [bool; 3], alloc: &mut dyn FnMut(usize) -> Option<u32>) -> bool {
        if want[1] {
            if alloc(0x390).is_none() {
                self.effects_7a0 = None;
                return false;
            }
            self.effects_7a0 = Some(StaticArray::new(32));
        }
        if want[0] {
            self.block_79c = alloc(0xC0);
            if self.block_79c.is_none() {
                return false;
            }
        }
        if want[2] {
            self.obj_798 = alloc(0x590);
            if self.obj_798.is_none() {
                return false;
            }
        }
        true
    }
}

// ---------------------------------------------------------------------------
// Motion by id (AnimationMap at +0x75C, slot list at +0x774)
// ---------------------------------------------------------------------------

/// One 0x30-byte animation slot: word 0 is the motion handle, word 1 the id.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AnimSlot {
    pub handle: i32,
    pub id: u32,
    pub rest: [u32; 10],
}

/// The AnimationMap queries on a motion id (`0x008D7xxx`).
pub trait MotionInfo {
    /// `0x008D7D70`: the motion resource.
    fn resource(&self, id: u32) -> u32;
    /// `0x008D7FD0`, `0x008D8010`, `0x008D7DB0`, `0x008D8050`.
    fn flag_fd0(&self, id: u32) -> bool;
    fn flag_010(&self, id: u32) -> bool;
    fn flag_db0(&self, id: u32) -> bool;
    fn flag_050(&self, id: u32) -> bool;
    /// `0x008D7E50` and `0x008D7DF0`.
    fn value_e50(&self, id: u32) -> f32;
    fn value_df0(&self, id: u32) -> f32;
}

/// Play-flags built from the four motion flags: 0x10000, 0x20000, 0x40, and
/// 0x8000000 unless the third flag is set.
pub fn motion_play_flags(info: &dyn MotionInfo, id: u32) -> u32 {
    let mut f = 0;
    if info.flag_fd0(id) {
        f |= 0x10000;
    }
    if info.flag_010(id) {
        f |= 0x20000;
    }
    if !info.flag_db0(id) {
        f |= 0x800_0000;
    }
    if info.flag_050(id) {
        f |= 0x40;
    }
    f
}

/// Arguments handed to `0x00A9E290` / `0x00A9F2F0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayArgs {
    pub resource: u32,
    pub start: u32,
    pub a: f32,
    pub rate: f32,
    pub flags: u32,
    pub b: f32,
    pub weight: f32,
}

/// Tags the slot whose handle equals `handle` with `id`.
fn tag_slot(slots: &mut [AnimSlot], handle: i32, id: u32) {
    if let Some(s) = slots.iter_mut().find(|s| s.handle == handle) {
        s.id = id;
    }
}

const NO_MAP: &str = "not found AnimationMap.";

/// Motion state shared by the play wrappers.
pub struct MotionCtx<'a> {
    /// +0x75C non-null.
    pub has_map: bool,
    pub info: &'a dyn MotionInfo,
    /// +0x774 slot list.
    pub slots: &'a mut Vec<AnimSlot>,
}

impl MotionCtx<'_> {
    fn finish(&mut self, handle: i32, id: u32) -> i32 {
        tag_slot(self.slots, handle, id);
        handle
    }

    /// Plays `id` through `0x00A9E290` with its own two values.
    /// Original: 0x00AA3F60
    pub fn play(&mut self, id: u32, log: &mut dyn FnMut(&str), a9e290: &mut dyn FnMut(PlayArgs) -> i32) -> i32 {
        if !self.has_map {
            log(NO_MAP);
            return -1;
        }
        let args = PlayArgs {
            resource: self.info.resource(id),
            start: 0,
            a: self.info.value_df0(id),
            rate: 1.0,
            flags: motion_play_flags(self.info, id),
            b: self.info.value_e50(id),
            weight: 1.0,
        };
        let h = a9e290(args);
        self.finish(h, id)
    }

    /// Plays `id` through `0x00A9F2F0` with caller-given arguments.
    /// Original: 0x00AA4120
    pub fn play_raw(
        &mut self,
        id: u32,
        args: (u32, f32, f32, u32, f32, f32),
        log: &mut dyn FnMut(&str),
        a9f2f0: &mut dyn FnMut(PlayArgs) -> i32,
    ) -> i32 {
        if !self.has_map {
            log(NO_MAP);
            return -1;
        }
        let (start, a, rate, flags, b, weight) = args;
        let h = a9f2f0(PlayArgs { resource: self.info.resource(id), start, a, rate, flags, b, weight });
        self.finish(h, id)
    }

    /// Plays `id` through `0x00A9F2F0` with `a` given and `b` from `0x008D7E50`.
    /// Original: 0x00AA41C0
    pub fn play_with_a(
        &mut self,
        id: u32,
        a: f32,
        log: &mut dyn FnMut(&str),
        a9f2f0: &mut dyn FnMut(PlayArgs) -> i32,
    ) -> i32 {
        if !self.has_map {
            log(NO_MAP);
            return -1;
        }
        let args = PlayArgs {
            resource: self.info.resource(id),
            start: 0,
            a,
            rate: 1.0,
            flags: motion_play_flags(self.info, id),
            b: self.info.value_e50(id),
            weight: 1.0,
        };
        let h = a9f2f0(args);
        self.finish(h, id)
    }

    /// Plays `id` through `0x00A9F2F0` with `a` from `0x008D7DF0` and `b` given.
    /// Original: 0x00AA42D0
    pub fn play_with_b(
        &mut self,
        id: u32,
        b: f32,
        log: &mut dyn FnMut(&str),
        a9f2f0: &mut dyn FnMut(PlayArgs) -> i32,
    ) -> i32 {
        if !self.has_map {
            log(NO_MAP);
            return -1;
        }
        let args = PlayArgs {
            resource: self.info.resource(id),
            start: 0,
            a: self.info.value_df0(id),
            rate: 1.0,
            flags: motion_play_flags(self.info, id),
            b,
            weight: 1.0,
        };
        let h = a9f2f0(args);
        self.finish(h, id)
    }

    /// [`Self::play_with_b`] with `b` from `0x008D7E50`.
    /// Original: 0x00AA9280
    pub fn play_default(&mut self, id: u32, log: &mut dyn FnMut(&str), a9f2f0: &mut dyn FnMut(PlayArgs) -> i32) -> i32 {
        if !self.has_map {
            log(NO_MAP);
            return -1;
        }
        let b = self.info.value_e50(id);
        self.play_with_b(id, b, log, a9f2f0)
    }
}

/// `0x00A9F2F0` with 0x8000000 forced into the flags.
/// Original: 0x00AA4940
pub fn play_no_db0(mut args: PlayArgs, a9f2f0: &mut dyn FnMut(PlayArgs) -> i32) -> i32 {
    args.flags |= 0x800_0000;
    a9f2f0(args)
}

/// Plays a motion on another object's owner (`0x00A7C8A0`). `play` is
/// `0x00A9E440` (or `0x00A9E6A0` for [`play_on_owner_b`]) on the resource;
/// `tag_slot_id(handle, id)` writes `id` into the slot `0x00A945C0` finds.
/// Original: 0x00AA4520
pub fn play_on_owner(
    id: u32,
    target: u32,
    owner_has_map: Option<bool>,
    info: &dyn MotionInfo,
    log: &mut dyn FnMut(u32, &str),
    play: &mut dyn FnMut(u32) -> u32,
    tag_slot_id: &mut dyn FnMut(u32, u32),
) -> u32 {
    if target == 0 {
        log(0x0166_53C4, "");
        return u32::MAX;
    }
    let Some(has_map) = owner_has_map else {
        log(0x0166_5370, "");
        return u32::MAX;
    };
    if !has_map {
        log(0, NO_MAP);
        return u32::MAX;
    }
    let h = play(info.resource(id));
    tag_slot_id(h, id);
    h
}

/// Same as [`play_on_owner`] through `0x00A9E6A0`.
/// Original: 0x00AA45F0
pub fn play_on_owner_b(
    id: u32,
    target: u32,
    owner_has_map: Option<bool>,
    info: &dyn MotionInfo,
    log: &mut dyn FnMut(u32, &str),
    play: &mut dyn FnMut(u32) -> u32,
    tag_slot_id: &mut dyn FnMut(u32, u32),
) -> u32 {
    play_on_owner(id, target, owner_has_map, info, log, play, tag_slot_id)
}

/// Rebuilds the +0x774 slot list (`StaticArray<AnimationSlot, 16>`) and the
/// AnimationMap at +0x75C when the object has a model and `0x00A7C890` holds.
/// `release_map` is slot 2 and `create_map` slot 1 of `0x008D7570`.
/// Original: 0x00AA91C0
pub fn rebuild_anim_slots(
    slots: &mut Option<Vec<AnimSlot>>,
    map_75c: &mut u32,
    has_model: bool,
    a7c890: bool,
    e26e50: &mut dyn FnMut(u32),
    release_map: &mut dyn FnMut(),
    create_map: &mut dyn FnMut() -> u32,
) {
    *slots = None;
    if has_model && a7c890 {
        e26e50(1);
        *slots = Some(Vec::with_capacity(16));
        if *map_75c != 0 {
            release_map();
        }
        *map_75c = create_map();
    }
}

// ---------------------------------------------------------------------------
// Small array helpers
// ---------------------------------------------------------------------------

/// Erases element `pos` from a list of 0x30-byte records; returns `pos`, or
/// `len` when `pos` is out of range.
/// Original: 0x00AA2A50
pub fn erase_at<T: Copy>(list: &mut Vec<T>, pos: usize) -> usize {
    if pos < list.len() {
        list.remove(pos);
        pos
    } else {
        list.len()
    }
}

/// Copies a 13-word record except word 7 when `dst` exists.
/// Original: 0x00AA3170
pub fn copy_record13(dst: Option<&mut [u32; 13]>, src: &[u32; 13]) {
    if let Some(d) = dst {
        for i in (0..13).filter(|&i| i != 7) {
            d[i] = src[i];
        }
    }
}

/// Copies words 0..=0xC and 0x10..=0x17, then assigns the two handles at
/// words 0x18/0x19 through `assign` (`0x00A7C960`; `0x00A7C940` for the
/// second variant). Words 0xD..=0xF are left as they are.
/// Original: 0x00AA5A70
pub fn assign_record26(dst: &mut [u32; 26], src: &[u32; 26], assign: &mut dyn FnMut(&mut u32, u32)) {
    dst[..=0xC].copy_from_slice(&src[..=0xC]);
    dst[0x10..=0x17].copy_from_slice(&src[0x10..=0x17]);
    let (a, b) = (src[0x18], src[0x19]);
    assign(&mut dst[0x18], a);
    assign(&mut dst[0x19], b);
}

/// Original: 0x00AA5B30
pub fn assign_record26_b(dst: &mut [u32; 26], src: &[u32; 26], assign: &mut dyn FnMut(&mut u32, u32)) {
    assign_record26(dst, src, assign);
}

/// A pool of 16-byte nodes with a free list (+0x10) and a used list whose
/// head (+0x14) starts at the sentinel (+0x18); +0xC is the used count.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NodePool {
    /// Per node: (prev, next) links of the free list.
    pub links: Vec<(Option<usize>, Option<usize>)>,
    pub free_head: Option<usize>,
    /// `None` = the sentinel.
    pub used_head: Option<usize>,
    pub used: u32,
}

impl NodePool {
    /// Chains every node into the free list and empties the used list.
    /// Original: 0x00AA8F60
    pub fn reset(&mut self) {
        let n = self.links.len();
        for i in 0..n {
            let prev = i.checked_sub(1);
            let next = if i + 1 < n { Some(i + 1) } else { None };
            self.links[i] = (prev, next);
        }
        self.free_head = if n > 0 { Some(0) } else { None };
        self.used_head = None;
        self.used = 0;
    }
}

/// True when `entity` is among the (at most 32) entities `query` (`0x00A93220`)
/// collects.
/// Original: 0x00AA9120
pub fn query_contains(entity: u32, query: &mut dyn FnMut(&mut Vec<u32>)) -> bool {
    let mut found = Vec::with_capacity(32);
    query(&mut found);
    found.truncate(32);
    found.contains(&entity)
}

/// `0x00A98940(obj, a, +4, b)` when `obj` is set and +0x20 is positive.
/// Original: 0x00AA4D20
pub fn call_a98940(
    count_20: i32,
    word_4: u32,
    obj: u32,
    a: u32,
    b: u32,
    a98940: &mut dyn FnMut(u32, u32, u32, u32) -> u32,
) -> u32 {
    if obj != 0 && count_20 > 0 {
        a98940(obj, a, word_4, b)
    } else {
        0
    }
}

/// `0x00A963E0(0x004039A0(arg, this, 0))`.
/// Original: 0x00AA92C0
pub fn call_a963e0(this: u32, arg: u32, f4039a0: &mut dyn FnMut(u32, u32, u32) -> u32, a963e0: &mut dyn FnMut(u32)) {
    let v = f4039a0(arg, this, 0);
    a963e0(v);
}

// ---------------------------------------------------------------------------
// Behavior destructor tail
// ---------------------------------------------------------------------------

/// The buffer at words 0x19F..=0x1A2 (+0x67C data, +0x680, +0x684 count,
/// +0x688 owns-flag).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BehaviorBuf {
    pub data: u32,
    pub w680: u32,
    pub count: u32,
    pub owned: u32,
}

/// `Behavior` destructor body: `0x00A87DC0`, buffer release (`0x00DD48D0`
/// when owned), then `0x009F88E0`.
/// Original: 0x00AA3690
pub fn behavior_dtor(
    buf: &mut BehaviorBuf,
    a87dc0: &mut dyn FnMut(),
    free: &mut dyn FnMut(u32),
    f9f88e0: &mut dyn FnMut(),
) {
    a87dc0();
    if buf.data != 0 {
        buf.count = 0;
        if buf.owned != 0 {
            free(buf.data);
            buf.owned = 0;
        }
        buf.data = 0;
        buf.w680 = 0;
    }
    f9f88e0();
}

/// Physics calls of the object-base physics switch and post-update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhysCall {
    /// `0x008E6C60(on)`: the physics proxy `+0x764`.
    Proxy,
    /// Rigid-body collision `+0x7B0` vfunc `+0xDC(on)`.
    Collision,
    /// `0x0091ACF0(on)`: the rigid body `+0x7B4`.
    Body,
    /// `0x00D829E0(+0x7D0)`.
    D829e0,
    /// `+0x768` call (Ghidra's `switchD_0080dbae::default`, an empty stub).
    Stub768,
    /// `0x00A96F60`: the local matrix update.
    LocalMatrix,
    /// `0x0091EA00`: key the body from the object.
    BodyKey,
    /// `0x008F3CB0`: `RigidBodyCollision::applyTransformFromObject`.
    CollisionApply,
    /// `0x008F5990`: the collision follow (when `+0x8A8` is set).
    CollisionFollow,
}

/// Physics on / off (vfunc +0xC8): the proxy when `+0x764`, then the
/// collision `+0x7B0` and the body `+0x7B4` — the exe runs that pair twice.
///
/// Original: 0x00A8F690
pub fn physics_switch(proxy_764: bool, collision_7b0: bool, body_7b4: bool) -> Vec<PhysCall> {
    let mut v = Vec::new();
    if proxy_764 {
        v.push(PhysCall::Proxy);
    }
    for _ in 0..2 {
        if collision_7b0 {
            v.push(PhysCall::Collision);
        }
        if body_7b4 {
            v.push(PhysCall::Body);
        }
    }
    v
}

/// Words the physics post-update reads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PhysPost {
    pub w7cc: u32,
    pub w7d0: u32,
    pub w768: u32,
    pub w76c: u32,
    pub w770: u32,
    pub flags_4c0: u32,
    pub w8a4: u32,
    pub w8a8: u32,
    pub collision_7b0: bool,
    pub body_7b4: bool,
}

/// Physics post-update: `0x00D829E0(+0x7D0)` when `+0x7CC` and `+0x7D0`;
/// the `+0x768` stub when `+0x76C` or `+0x770`; the local matrix
/// (`0x00A96F60`); then with `+0x4C0` bit 0 and `+0x8A4`: `+0x8A8` 0 keys
/// the body and applies the collision from the object, else the
/// collision follows (`0x008F5990`).
///
/// Original: 0x00AA15C0
pub fn physics_post_update(w: &PhysPost) -> Vec<PhysCall> {
    let mut v = Vec::new();
    if w.w7cc != 0 && w.w7d0 != 0 {
        v.push(PhysCall::D829e0);
    }
    if (w.w76c != 0 || w.w770 != 0) && w.w768 != 0 {
        v.push(PhysCall::Stub768);
    }
    v.push(PhysCall::LocalMatrix);
    if w.flags_4c0 & 1 != 0 && w.w8a4 != 0 {
        if w.w8a8 == 0 {
            if w.body_7b4 {
                v.push(PhysCall::BodyKey);
            }
            if w.collision_7b0 {
                v.push(PhysCall::CollisionApply);
            }
        } else if w.collision_7b0 {
            v.push(PhysCall::CollisionFollow);
        }
    }
    v
}

/// Scalar-deleting wrapper: runs `dtor`, then frees the object
/// (`0x00DD4920`) when bit 0 of `flags` is set. The `Behavior` scalar
/// destructors 0x00AA9010, 0x00AB7970, 0x00AB7BA0, 0x00AB7C80, 0x00AB7D10 and
/// 0x00ABABD0 wrap [`behavior_dtor`]; 0x00AB66E0 wraps 0x00AA78A0,
/// 0x00AB7CF0 wraps 0x00AA7180, 0x00AB6990 wraps 0x00AAC070, 0x00AB74E0 wraps
/// 0x00AAE1E0 and 0x00AB7570 wraps 0x00AAE660.
/// Original: 0x00AA9010
pub fn scalar_deleting(flags: u8, dtor: &mut dyn FnMut(), free_self: &mut dyn FnMut()) {
    dtor();
    if flags & 1 != 0 {
        free_self();
    }
}

/// Destructor with one `0x00EAA9B0` member ahead of the `Behavior` tail
/// (0x00AA78A0 is the same body).
/// Original: 0x00AA7180
pub fn behavior_dtor_one_member(
    buf: &mut BehaviorBuf,
    member: &mut dyn FnMut(),
    a87dc0: &mut dyn FnMut(),
    free: &mut dyn FnMut(u32),
    f9f88e0: &mut dyn FnMut(),
) {
    member();
    behavior_dtor(buf, a87dc0, free, f9f88e0);
}

// ---------------------------------------------------------------------------
// Allocator-backed buffer (0x00ABC750..0x00ABCA20)
// ---------------------------------------------------------------------------

/// The allocator interface (+0x10): slot 1 allocates, slot 2 frees.
pub trait BufAllocator {
    fn alloc(&mut self, bytes: u32) -> u32;
    fn free(&mut self, ptr: u32);
}

/// Buffer: +4 data, +8 count, +0xC capacity, +0x10 allocator, +0x14 its
/// shared reference (dropped through `release_ref`).
#[derive(Default)]
pub struct AllocBuf<A> {
    pub data: u32,
    pub count: u32,
    pub capacity: u32,
    pub allocator: Option<A>,
}

impl<A: BufAllocator> AllocBuf<A> {
    /// Frees the data through the allocator and drops the allocator.
    /// Original: 0x00ABC750
    pub fn clear(&mut self) {
        if self.data != 0 {
            let p = self.data;
            self.count = 0;
            self.data = 0;
            self.capacity = 0;
            if let Some(a) = self.allocator.as_mut() {
                a.free(p);
            }
            self.allocator = None;
        }
    }

    /// Same body for the 4-byte element variant.
    /// Original: 0x00ABC7C0
    pub fn clear_b(&mut self) {
        self.clear();
    }

    fn reserve_with(&mut self, n: u32, elem: u32, mask: u32, resolve: Option<A>) -> bool {
        self.clear();
        let Some(mut a) = resolve else { return false };
        let p = a.alloc(n.wrapping_mul(elem));
        if p == 0 {
            return false;
        }
        self.allocator = Some(a);
        if self.data != 0 {
            self.count = 0;
        }
        self.capacity = n & mask;
        self.data = p;
        true
    }

    /// Clears, resolves the allocator (`0x004020E0`) and allocates `n`
    /// 64-byte elements.
    /// Original: 0x00ABC930
    pub fn reserve64(&mut self, n: u32, resolve: Option<A>) -> bool {
        self.reserve_with(n, 64, 0x3FF_FFFF, resolve)
    }

    /// Same for 4-byte elements.
    /// Original: 0x00ABCA20
    pub fn reserve4(&mut self, n: u32, resolve: Option<A>) -> bool {
        self.reserve_with(n, 4, 0x3FFF_FFFF, resolve)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn physics_switch_and_post() {
        use PhysCall::*;
        assert_eq!(physics_switch(true, true, true), [Proxy, Collision, Body, Collision, Body]);
        assert_eq!(physics_switch(false, false, true), [Body, Body]);
        let mut w = PhysPost { flags_4c0: 1, w8a4: 1, collision_7b0: true, body_7b4: true, ..Default::default() };
        assert_eq!(physics_post_update(&w), [LocalMatrix, BodyKey, CollisionApply]);
        w.w8a8 = 1;
        w.w76c = 1;
        w.w768 = 1;
        assert_eq!(physics_post_update(&w), [Stub768, LocalMatrix, CollisionFollow]);
        w.flags_4c0 = 0;
        assert_eq!(physics_post_update(&w), [Stub768, LocalMatrix]);
    }

    use super::*;

    fn first_free(pool: &mut Vec<ListNode>) -> Option<usize> {
        // Test stand-in for 0x00A90DD0: first slot with no object.
        pool.iter().position(|n| n.obj == 0)
    }

    #[test]
    fn obj_list_add_remove_keeps_links() {
        let mut l = ObjList { pool: vec![ListNode::default(); 4], ..Default::default() };
        let mut objs: Vec<ListedObj> =
            (1..=3).map(|id| ListedObj { id, state_604: 2, ..Default::default() }).collect();
        let mut log = |_| {};
        for o in objs.iter_mut() {
            assert!(l.add(Some(o), &mut first_free, &mut log));
        }
        assert_eq!(l.bucket(2), vec![1, 2, 3]);
        l.remove(Some(&objs[1]), &mut |_| {}, &mut log);
        assert_eq!(l.bucket(2), vec![1, 3]);
        l.remove(Some(&objs[2]), &mut |_| {}, &mut log);
        assert_eq!(l.tail[2], Some(0));
        l.remove(Some(&objs[0]), &mut |_| {}, &mut log);
        assert_eq!(l.head[2], None);
    }

    #[test]
    fn obj_list_clamps_state_and_logs() {
        let mut l = ObjList { pool: vec![ListNode::default(); 1], ..Default::default() };
        let mut o = ListedObj { id: 9, state_604: 40, ..Default::default() };
        let mut logged = Vec::new();
        assert!(l.add(Some(&mut o), &mut first_free, &mut |m| logged.push(m)));
        assert_eq!(logged, vec![0x0166_5754]);
        assert_eq!(l.bucket(0x11), vec![9]);
        let mut o2 = ListedObj { id: 10, ..Default::default() };
        assert!(!l.add(Some(&mut o2), &mut first_free, &mut |m| logged.push(m)));
        assert_eq!(*logged.last().unwrap(), 0x0166_572C);
    }

    struct Info;
    impl MotionInfo for Info {
        fn resource(&self, id: u32) -> u32 {
            id + 100
        }
        fn flag_fd0(&self, _: u32) -> bool {
            true
        }
        fn flag_010(&self, _: u32) -> bool {
            false
        }
        fn flag_db0(&self, id: u32) -> bool {
            id == 1
        }
        fn flag_050(&self, _: u32) -> bool {
            true
        }
        fn value_e50(&self, _: u32) -> f32 {
            0.25
        }
        fn value_df0(&self, _: u32) -> f32 {
            3.0
        }
    }

    #[test]
    fn play_flags_and_slot_tag() {
        assert_eq!(motion_play_flags(&Info, 0), 0x10000 | 0x800_0000 | 0x40);
        assert_eq!(motion_play_flags(&Info, 1), 0x10000 | 0x40);
        let mut slots = vec![AnimSlot { handle: 7, ..Default::default() }];
        let mut ctx = MotionCtx { has_map: true, info: &Info, slots: &mut slots };
        let mut seen = None;
        let h = ctx.play_default(5, &mut |_| {}, &mut |a| {
            seen = Some(a);
            7
        });
        assert_eq!(h, 7);
        let a = seen.unwrap();
        assert_eq!((a.resource, a.a, a.b), (105, 3.0, 0.25));
        assert_eq!(slots[0].id, 5);
        let mut ctx = MotionCtx { has_map: false, info: &Info, slots: &mut slots };
        assert_eq!(ctx.play(5, &mut |_| {}, &mut |_| 0), -1);
    }

    #[test]
    fn fade_tick_steps_states() {
        let mut o = ObjAa { fade_state_8a4: 1, fade_8b0: 0.05, ..Default::default() };
        let mut n = || {};
        let mut m = || {};
        let mut alphas = Vec::new();
        o.fade_tick(&mut n, &mut m, &mut |a| alphas.push(a), &mut |_| {}, &mut || {}, &mut |_| {});
        assert_eq!(o.fade_state_8a4, 2);
        o.fade_tick(&mut || {}, &mut || {}, &mut |a| alphas.push(a), &mut |_| {}, &mut || {}, &mut |_| {});
        assert_eq!(o.fade_state_8a4, 3);
        assert_eq!(o.fade_8b0, 0.0);
        o.fade_res_8a8 = 4;
        let mut released = 0;
        o.fade_tick(&mut || {}, &mut || {}, &mut |_| {}, &mut |r| released = r, &mut || {}, &mut |_| {});
        assert_eq!((released, o.fade_state_8a4, o.fade_res_8a8), (4, 0, 0));
        assert_eq!(o.flags_a2 & 4, 4);
    }

    #[test]
    fn helpers() {
        let mut v = vec![1, 2, 3];
        assert_eq!(erase_at(&mut v, 1), 1);
        assert_eq!(v, vec![1, 3]);
        assert_eq!(erase_at(&mut v, 5), 2);
        let mut d = [0u32; 13];
        let s = [9u32; 13];
        copy_record13(Some(&mut d), &s);
        assert_eq!(d[7], 0);
        assert_eq!(d[6], 9);
        let mut p = NodePool { links: vec![(None, None); 3], used: 5, ..Default::default() };
        p.reset();
        assert_eq!(p.links, vec![(None, Some(1)), (Some(0), Some(2)), (Some(1), None)]);
        assert_eq!(p.used, 0);
        assert_eq!(distance_aabb70(false, true), 4.8);
        assert_eq!(distance_aabba0(false, false), 4.1);
        assert!(query_contains(4, &mut |v| v.extend([1, 4])));
    }

    #[test]
    fn behavior_dtor_frees_owned_buffer() {
        let mut b = BehaviorBuf { data: 0x100, w680: 1, count: 3, owned: 1 };
        let mut freed = 0;
        behavior_dtor(&mut b, &mut || {}, &mut |p| freed = p, &mut || {});
        assert_eq!(freed, 0x100);
        assert_eq!(b, BehaviorBuf::default());
    }
}
