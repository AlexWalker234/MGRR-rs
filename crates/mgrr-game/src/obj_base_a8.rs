//! Object base (`cObj` / process) members below 0x00A8B000 (`Blade engine:
//! Object base`): the delete request, three `Em0010` scripted steps that sit
//! in the Object base area, the process end / create / destroy trio, the
//! work-array allocator, the radius query over the process list, the
//! `cFixedList` insert and the object-create entry.
//!
//! Only the fields these members touch are modelled, named by exe offset.
//! Unported engine calls come in through the [`ProcessHost`] /
//! [`Em0010StepHost`] traits or closures. The Behavior members at
//! 0x00A8B0F0.. are in [`crate::obj_base_a8b`].
#![allow(dead_code)]

use crate::obj_handle::LOAD_READY_230;

// ---------------------------------------------------------------------------
// Delete request and process end
// ---------------------------------------------------------------------------

/// The two object vtable calls of a delete request.
pub trait EndCalls {
    /// vfunc +0x20 (hide).
    fn hide(&mut self);
    /// vfunc +0x0C (end).
    fn end(&mut self);
}

/// The once-only hide + end on an object: bit 1 of the byte at +0x4C8 guards it.
fn end_object_once(flags_4c8: &mut u8, obj: &mut dyn EndCalls) {
    if *flags_4c8 & 2 == 0 {
        *flags_4c8 |= 2;
        obj.hide();
        obj.end();
    }
}

/// Original: 0x005D8210 (thunk of `0x009FDDE0`, object delete request).
/// With a process at +0x4F0 the process ends (`0x00A805F0`, `end_process`);
/// otherwise the object is hidden and ended once.
pub fn delete_request(
    has_process_4f0: bool,
    flags_4c8: &mut u8,
    obj: &mut dyn EndCalls,
    end_process: impl FnOnce(),
) {
    if has_process_4f0 {
        end_process();
        return;
    }
    end_object_once(flags_4c8, obj);
}

/// Process record (0x60 bytes) fields used here.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Process {
    /// +0x04 name (0x20 bytes, `strcpy_s`).
    pub name: String,
    /// +0x24 object id.
    pub id_24: u32,
    /// +0x28 flags: bit 0 done, bit 1 ending.
    pub flags_28: u32,
    /// +0x2C resource slot from `0x00A802E0`.
    pub res_2c: u32,
    /// +0x38 factory, +0x3C object, +0x40 sound object, +0x44 create arg,
    /// +0x48 behaviour (handles; 0 = none).
    pub factory_38: u32,
    pub obj_3c: u32,
    pub sound_40: u32,
    pub arg_44: u32,
    pub behavior_48: u32,
    /// +0x4C non-zero for a custom process (built by its factory).
    pub custom_4c: u32,
    /// +0x50 / +0x54 cleared at the end of the create.
    pub w50: u32,
    pub w54: u32,
    /// +0x58 resource id used for the DAT / model load.
    pub res_id_58: u32,
    /// +0x5C set once the id is registered (`0x00E00DE0`).
    pub registered_5c: u32,
}

/// Unported engine calls of the process members.
pub trait ProcessHost {
    /// Behaviour vfunc +0x0C.
    fn behavior_end(&mut self, beh: u32);
    /// The object's +0x4C8 byte (for the once-only hide + end).
    fn obj_flags_4c8(&mut self, obj: u32) -> &mut u8;
    /// Object vfunc +0x20 (hide) then +0x0C (end).
    fn obj_hide(&mut self, obj: u32);
    fn obj_end(&mut self, obj: u32);
    /// `0x00E3F600` on the sound object, then its release
    /// (`0x00E35190` + `0x00DD4920`).
    fn sound_stop(&mut self, snd: u32);
    fn sound_release(&mut self, snd: u32);

    // --- create (`0x00A80E70`) ---
    /// `0x00A802E0(process)`: the resource slot (0 = failure).
    fn a802e0(&mut self, p: &Process) -> u32;
    /// `0x00A01170(block, id, res)`: load the object's DAT / model resources.
    /// `into_process` picks the process block +0x30 (else a stack block).
    fn a01170(&mut self, into_process: bool, id: u32, res: u32) -> bool;
    /// `0x00AA4D20(process, class, src_work)`: the behaviour (0 = failure).
    fn aa4d20(&mut self, p: &Process, class: u32, src_work: u32) -> u32;
    /// `0x00DE3530`.
    fn de3530(&mut self);
    /// `0x00A00A60(id, res)` (flag bit 31 of the descriptor).
    fn a00a60(&mut self, id: u32, res: u32);
    /// `0x00A005F0(class, res, model_class, model_res, block)`.
    fn a005f0(&mut self, class: u32, res: u32, model_class: u32, model_res: u32, src_block: Option<[u32; 2]>);
    /// `0x009F8940(res_ptr)`.
    fn f9f8940(&mut self, res_ptr: u32);
    /// object +0x4F0 = process.
    fn set_obj_process(&mut self, obj: u32);
    /// `0x00A008C0(d8, d10, d9, d11, d6)` / `0x009FD5E0(d7, d10, d9, d11, 0)`:
    /// the model; false on failure.
    fn a008c0(&mut self, d: &CreateDesc) -> bool;
    fn f9fd5e0(&mut self, d: &CreateDesc) -> bool;
    /// `0x00A006C0` (undo of the resource block).
    fn a006c0(&mut self);
    /// Factory vfunc +4(id, res_ptr, bit31): a custom object (0 = failure).
    fn factory_create(&mut self, factory: u32, id: u32, res_ptr: u32, bit31: bool) -> u32;
    /// `0x009F95C0(class)`: the class has motions.
    fn f9f95c0(&mut self, class: u32) -> bool;
    /// `0x00A7C810`.
    fn a7c810(&mut self) -> bool;
    /// `0x00E3FB10(process, block)`: motion owner setup; `from_src` uses the
    /// source object's +0x494 block instead of the process +0x30.
    fn e3fb10(&mut self, p: &Process, from_src: bool) -> bool;
    /// `0x00A7CE60` (motion owner failure cleanup).
    fn a7ce60(&mut self);
    /// `0x00E26E50(1)`, `0x00E26E90()`, `0x00E272B0(class, -1)`.
    fn e26e50(&mut self, v: u32);
    fn e26e90(&mut self);
    fn e272b0(&mut self, class: u32);
    /// `0x00AA91C0`.
    fn aa91c0(&mut self);
    /// object +0x4B0 = class.
    fn set_obj_class_4b0(&mut self, obj: u32, class: u32);
    /// `thunk 0x00E00DE0(id)` / `thunk 0x00E00E40(id)`: id register / unregister.
    fn register_id(&mut self, id: u32);
    fn unregister_id(&mut self, id: u32);
    /// `0x00A8B740` on the object (attach the model's parts).
    fn attach_parts(&mut self, obj: u32);
    /// Behaviour vfunc +0x40 (init).
    fn behavior_init(&mut self, beh: u32) -> bool;
    /// Factory vfunc +8(behaviour) / +0x10(behaviour) / +0x0C(object).
    fn factory_attach(&mut self, factory: u32, beh: u32);
    fn factory_detach(&mut self, factory: u32, beh: u32);
    fn factory_destroy(&mut self, factory: u32, obj: u32);
    /// `0x009F9670(class)`.
    fn f9f9670(&mut self, class: u32) -> bool;
    /// `0x00AA1290(behaviour)` / `0x00AA12A0(behaviour)`.
    fn aa1290(&mut self, beh: u32);
    fn aa12a0(&mut self, beh: u32);
    /// `0x00E060F0`, `0x00A803A0(res)`.
    fn e060f0(&mut self);
    fn a803a0(&mut self, res: u32);
}

/// Original: 0x00A805F0 (process end, ~320 callers). Once (bit 1 of +0x28):
/// behaviour vfunc +0xC; the object hidden and ended once; the sound object
/// stopped and released; without an object the process is marked done.
pub fn end_process(p: &mut Process, h: &mut dyn ProcessHost) {
    if p.flags_28 & 2 != 0 {
        return;
    }
    p.flags_28 |= 2;
    if p.behavior_48 != 0 {
        h.behavior_end(p.behavior_48);
    }
    if p.obj_3c != 0 {
        end_obj_once(h, p.obj_3c);
    }
    if p.sound_40 != 0 {
        h.sound_stop(p.sound_40);
        h.sound_release(p.sound_40);
        p.sound_40 = 0;
    }
    if p.obj_3c == 0 {
        p.flags_28 |= 1;
    }
}

fn end_obj_once(h: &mut dyn ProcessHost, obj: u32) {
    let f = h.obj_flags_4c8(obj);
    if *f & 2 == 0 {
        *f |= 2;
        h.obj_hide(obj);
        h.obj_end(obj);
    }
}

/// The create parameters (`param_2`) and the descriptor at its +0xC.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateDesc {
    /// param +4 factory, +8 arg, +0x10 custom flag.
    pub factory: u32,
    pub arg: u32,
    pub custom: u32,
    /// desc [0] name, [1] id, [2] class.
    pub name: Option<String>,
    pub id: u32,
    pub class: u32,
    /// desc [3]: pointer to a resource id (`res_ptr`, and its value).
    pub res_ptr: u32,
    pub res_ptr_value: u32,
    /// desc [4]: the resource id when [3] is null.
    pub res_id: u32,
    /// desc [5] flags (bit 31 / bit 30 used).
    pub flags: u32,
    /// desc [6]: source object to copy from (0 = none), with its
    /// +0x584, +0x494 / +0x498, +0x4B4 class and +0x4B8 resource.
    pub src: u32,
    pub src_584: u32,
    pub src_494: [u32; 2],
    pub src_4b4: u32,
    pub src_4b8: u32,
    /// desc [7]..[11]: the model arguments.
    pub model: [u32; 5],
}

/// Original: 0x00A80E70 (process create). Returns false on any failure (the
/// partial state is left for the caller, as in the exe).
pub fn create_process(p: &mut Process, d: &CreateDesc, h: &mut dyn ProcessHost) -> bool {
    let bit31 = d.flags & 0x8000_0000 != 0;
    p.id_24 = d.id;
    if let Some(n) = &d.name {
        p.name = n.chars().take(0x1F).collect();
    }
    p.custom_4c = d.custom;
    let r = h.a802e0(p);
    if r == 0 {
        return false;
    }
    p.res_2c = r;
    let res = if d.res_ptr != 0 { d.res_ptr_value } else { d.res_id };
    p.res_id_58 = res;
    if !h.a01170(true, d.id, res) {
        return false;
    }
    p.factory_38 = d.factory;
    let obj;
    if p.custom_4c == 0 {
        let src_work = if d.src != 0 { d.src_584 } else { 0 };
        p.arg_44 = d.arg;
        p.behavior_48 = h.aa4d20(p, d.class, src_work);
        if p.behavior_48 == 0 {
            return false;
        }
        h.de3530();
        if d.src == 0 {
            if bit31 {
                h.a00a60(d.id, res);
            }
            if !h.a01170(false, d.id, res) {
                return false;
            }
        }
        obj = p.behavior_48;
        p.obj_3c = obj;
        if d.src != 0 {
            h.a005f0(d.class, res, d.src_4b4, d.src_4b8, Some(d.src_494));
        } else {
            h.a005f0(d.class, res, d.class, res, None);
        }
        if d.res_ptr != 0 {
            h.f9f8940(d.res_ptr);
        }
        h.set_obj_process(obj);
        let ok = if d.flags & 0x4000_0000 == 0 { h.a008c0(d) } else { h.f9fd5e0(d) };
        if !ok {
            end_obj_once(h, obj);
            h.a006c0();
            return false;
        }
    } else {
        obj = h.factory_create(p.factory_38, d.id, d.res_ptr, bit31);
        p.obj_3c = obj;
        if obj == 0 {
            return false;
        }
        h.set_obj_process(obj);
    }
    if d.src == 0 || !h.f9f95c0(d.src_4b4) {
        if h.f9f95c0(d.id) {
            if !h.a7c810() {
                return false;
            }
            if !h.e3fb10(p, false) {
                h.a7ce60();
                return false;
            }
            if p.custom_4c == 0 {
                if d.id != d.class {
                    h.e26e90();
                    h.e272b0(d.id);
                }
                h.aa91c0();
            }
        }
    } else {
        if !h.a7c810() {
            return false;
        }
        h.set_obj_class_4b0(p.obj_3c, d.src_4b4);
        if !h.e3fb10(p, true) {
            h.a7ce60();
            return false;
        }
        if p.custom_4c == 0 {
            if d.src_4b4 != d.class {
                h.e26e50(1);
                h.e26e90();
                h.e272b0(d.src_4b4);
            }
            h.aa91c0();
        }
        h.set_obj_class_4b0(p.obj_3c, d.id);
    }
    h.register_id(p.id_24);
    p.registered_5c = 1;
    if p.custom_4c == 0 {
        h.attach_parts(p.obj_3c);
        if !h.behavior_init(p.behavior_48) {
            return false;
        }
        p.factory_38 = d.factory;
        h.factory_attach(p.factory_38, p.behavior_48);
    } else if h.f9f9670(d.class) {
        p.arg_44 = d.arg;
        p.behavior_48 = h.aa4d20(p, d.class, 0);
        if p.behavior_48 == 0 {
            return false;
        }
    }
    p.w50 = 0;
    p.w54 = 0;
    p.flags_28 = 0;
    h.aa1290(p.behavior_48);
    true
}

/// Original: 0x00A81290 (process destroy): behaviour detached from its
/// factory (built-in processes) and freed, the id unregistered, the sound
/// object released, a custom object destroyed by its factory, then
/// `0x00E060F0` and the resource slot freed (`0x00A803A0`).
pub fn destroy_process(p: &mut Process, h: &mut dyn ProcessHost) {
    if p.behavior_48 != 0 {
        if p.custom_4c == 0 {
            h.factory_detach(p.factory_38, p.behavior_48);
        }
        h.aa12a0(p.behavior_48);
        p.arg_44 = 0;
        p.behavior_48 = 0;
    }
    if p.registered_5c != 0 {
        h.unregister_id(p.id_24);
    }
    if p.sound_40 != 0 {
        h.sound_release(p.sound_40);
        p.sound_40 = 0;
    }
    if p.custom_4c != 0 && p.obj_3c != 0 {
        h.factory_destroy(p.factory_38, p.obj_3c);
        p.factory_38 = 0;
        p.obj_3c = 0;
    }
    h.e060f0();
    h.a803a0(p.res_2c);
    p.res_2c = 0;
}

// ---------------------------------------------------------------------------
// Work array, radius query, fixed list
// ---------------------------------------------------------------------------

/// The 12-byte-element work array header of `0x00A80CF0`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorkArray {
    /// +4 storage (0 = none), +8 capacity, +0xC count, +0x18 end address.
    pub data_4: u32,
    pub cap_8: i32,
    pub count_c: i32,
    pub end_18: u32,
}

/// Original: 0x00A80CF0 (allocate the work array): only when none yet;
/// `n * 12 + 12` bytes, 32-aligned (`0x00DD29B0`); then `0x008781B0`.
pub fn alloc_work_array(
    w: &mut WorkArray,
    n: i32,
    alloc: impl FnOnce(u32, u32) -> u32,
    init: impl FnOnce(),
) -> bool {
    if w.data_4 != 0 {
        return false;
    }
    let size = (n as u32).wrapping_mul(12).wrapping_add(12);
    w.data_4 = alloc(size, 0x20);
    if w.data_4 == 0 {
        return false;
    }
    w.cap_8 = n;
    w.count_c = 0;
    w.end_18 = w.data_4.wrapping_add((n as u32).wrapping_mul(12));
    init();
    true
}

/// One process of the manager's list as seen by [`collect_in_radius`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListedProcess {
    pub handle: u32,
    /// +0x28 flags (bit 1: ending).
    pub flags_28: u32,
    /// +0x48 behaviour present, its class +0x4B0 and position (vfunc +0x68).
    pub behavior: Option<(u32, [f32; 3])>,
}

/// Original: 0x00A81540 (collect the processes of a kind within a horizontal
/// radius of a point; `kind` is `0x009F94A0` on the class). Stops when the
/// output array is full (`count >= cap`); returns the number added.
pub fn collect_in_radius(
    list: &[ListedProcess],
    out: &mut Vec<u32>,
    cap: usize,
    radius: f32,
    point: [f32; 3],
    mut kind: impl FnMut(u32) -> bool,
) -> i32 {
    let mut n = 0;
    for p in list {
        if p.handle == 0 || p.flags_28 & 2 != 0 {
            continue;
        }
        let Some((class, pos)) = p.behavior else { continue };
        if !kind(class) {
            continue;
        }
        let dx = point[0] - pos[0];
        let dz = point[2] - pos[2];
        if (dz * dz + dx * dx).sqrt() < radius {
            if cap <= out.len() {
                break;
            }
            out.push(p.handle);
            n += 1;
        }
    }
    n
}

/// A `cFixedList<tC>` node: value, prev, next (indices; `None` = null).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FixedNode<T> {
    pub value: T,
    pub prev: Option<usize>,
    pub next: Option<usize>,
}

/// `cFixedList<tC>`: a node pool whose free nodes are chained through
/// `free_4`; `end` (word 0) doubles as the "no node" result.
#[derive(Clone, Debug, PartialEq)]
pub struct FixedList<T> {
    pub nodes: Vec<FixedNode<T>>,
    /// Word 0: the end marker.
    pub end: Option<usize>,
    /// Word 3: nodes in use.
    pub count_c: i32,
    /// Word 4: head of the free chain.
    pub free_10: Option<usize>,
    /// Word 5: first node of the list.
    pub head_14: Option<usize>,
}

/// The exe's full-list message.
pub const FIXED_LIST_FULL: &str = "cFixedList<tC>::insert  list max over!";

impl<T: Copy> FixedList<T> {
    /// Original: 0x00A816F0 (insert `value` before `pos`): takes the free
    /// head (unlinking it), links it before `pos`, moves the head when `pos`
    /// was the head. Full (free head == end): logs [`FIXED_LIST_FULL`] and
    /// returns `end`.
    pub fn insert(&mut self, pos: Option<usize>, value: T, log: impl FnOnce(&str)) -> Option<usize> {
        let mut node = self.end;
        if let Some(f) = self.free_10.filter(|_| self.free_10 != self.end) {
            let (prev, next) = (self.nodes[f].prev, self.nodes[f].next);
            if let Some(p) = prev {
                self.nodes[p].next = next;
            }
            if let Some(n) = next {
                self.nodes[n].prev = prev;
            }
            self.free_10 = next;
            self.count_c += 1;
            node = Some(f);
        }
        if node == self.end {
            log(FIXED_LIST_FULL);
            return self.end;
        }
        let n = node.expect("free node");
        self.nodes[n].value = value;
        let prev = pos.and_then(|p| self.nodes[p].prev);
        self.nodes[n].prev = prev;
        self.nodes[n].next = pos;
        if let Some(p) = prev {
            self.nodes[p].next = Some(n);
        }
        if let Some(p) = pos {
            self.nodes[p].prev = Some(n);
        }
        if self.head_14 == pos {
            self.head_14 = Some(n);
        }
        Some(n)
    }
}

// ---------------------------------------------------------------------------
// Object create
// ---------------------------------------------------------------------------

/// Engine calls of the object-create entry.
pub trait CreateHost: ProcessHost {
    /// `0x00C1C650()` vfunc +0x20: the cut-model count; vfunc +0x28: trim it.
    fn cut_models(&mut self) -> i32;
    fn cut_models_trim(&mut self);
    /// `0x00C1C650()` is non-null; vfunc +4(process): register a cut model.
    fn cut_manager(&mut self) -> bool;
    fn cut_register(&mut self, p: &Process);
    /// `0x00DD2BC0`: the 0x60-byte record (false = out of memory).
    fn alloc_record(&mut self) -> bool;
    /// `0x00DD5650` log.
    fn log(&mut self, msg: &str);
    /// Insert into the list at +0x50 (`0x00A816F0` at the end).
    fn list_insert(&mut self, p: &Process);
    /// `0x00A7D000(process)`.
    fn a7d000(&mut self, p: &Process);
    /// `0x00E085E0` + free of a failed record.
    fn free_record(&mut self, p: &Process);
}

/// The cut-model object ids: class 0x40000 with a low word in 0x2000..0x2FFF.
pub fn is_cut_model_id(id: u32) -> bool {
    id & 0xF_0000 == 0x4_0000 && (id & 0xFFFF).wrapping_sub(0x2000) < 0x1000
}

/// Original: 0x00A81B80 (object create). Trims the cut models over 90, makes
/// a process record and creates it ([`create_process`]); on success the
/// record goes to the list, cut models register with their manager and
/// `0x00A7D000` runs. On failure it is ended, destroyed and freed. The
/// record strings `DAT_0166402C` / `DAT_01664000` are logged as their
/// addresses (not read). The critical section is not modelled.
pub fn create_object(d: &CreateDesc, h: &mut dyn CreateHost) -> Option<Process> {
    let cut = is_cut_model_id(d.id);
    if h.cut_models() as f32 > 90.0 {
        h.cut_models_trim();
    }
    if !h.alloc_record() {
        h.log("DAT_0166402C");
        return None;
    }
    let mut p = Process::default();
    if create_process(&mut p, d, h) {
        h.list_insert(&p);
        if cut && h.cut_manager() {
            h.cut_register(&p);
        }
        h.a7d000(&p);
        return Some(p);
    }
    h.log("DAT_01664000");
    end_process(&mut p, h);
    destroy_process(&mut p, h);
    h.free_record(&p);
    None
}

// ---------------------------------------------------------------------------
// Em0010 scripted steps (0x005FA060, 0x005FA210, 0x005FB330)
// ---------------------------------------------------------------------------

/// The motion-name globals the steps play (`Em0010_<name>`); the strings are
/// exe data not read here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepMotion {
    /// `DAT_0163F42C`.
    M0163f42c,
    /// `DAT_016457D4`.
    M016457d4,
    /// `DAT_01645814`.
    M01645814,
}

/// Engine calls of the `Em0010` scripted steps.
pub trait Em0010StepHost {
    /// `DAT_018B9174`.
    fn phase(&self) -> u32;
    /// `0x00C13920()` vfunc +0x28(1) then `0x00A7C8A0` cast to the class
    /// record `DAT_01B35420` (0x005FA060 / 0x005FA210).
    fn player_class_obj(&mut self) -> bool;
    /// `0x00A81330()` then the same cast (0x005FB330): the partner.
    fn partner_obj(&mut self) -> bool;
    /// Load `Em0010_<m>.mot` / `_0_seq.bxm`: `always` picks 0x005F5B30 /
    /// 0x005F5AC0, else 0x005F5510 / 0x005F5570 (phase-gated).
    fn load_mot(&mut self, m: StepMotion, always: bool) -> u32;
    fn load_seq(&mut self, m: StepMotion, always: bool) -> u32;
    /// `0x00A9EFB0(mot, seq, 0, 0, 1.0, 0x8000000, -1.0, 1.0)`.
    fn play_direct(&mut self, mot: u32, seq: u32);
    /// `0x00AC80A0(1.0, 1.0)`.
    fn motion_tick(&mut self);
    /// `0x00A94CE0(0)`.
    fn motion_done(&mut self) -> u32;
    /// `0x00B345B0(+0x1748, 2.0)`.
    fn b345b0(&mut self, a: f32);
    /// vfunc +0x318 / +0x314.
    fn vt_318(&mut self);
    fn vt_314(&mut self);
    /// `0x00A92F90` + `0x00E26E90` model motion, and its frame
    /// (`0x00E36970(0)`); `None` without one.
    fn model_frame(&mut self) -> Option<f32>;
    /// `0x00C49970(1, +0xB20)`.
    fn c49970(&mut self);
    /// Motion flag 0x1C (`0x00A8C760`).
    fn motion_flag(&mut self, n: u32) -> bool;
    /// The partner follows the locator bone 0x0F00 (`0x00A8CE90`): its yaw
    /// (+0x94) becomes wrap(own yaw + locator yaw), then its vfunc +0x6C with
    /// the locator translation turned by the own matrix +0x10.
    /// DEVIATION: the vfunc +0x6C argument block is not decoded (Ghidra loses
    /// the stack layout); the host gets the two values.
    fn partner_follow(&mut self);
    /// `DAT_01BEA060` bit 6.
    fn bea060_bit6(&self) -> bool;
    /// `0x00A959F0(0)` (current frame, integer).
    fn frame_int(&mut self) -> i32;
    /// `0x00A5C570(+0x4B0, +0xB9C, vt68(vt84()), vt84())`.
    fn a5c570(&mut self);
    /// `0x00A930C0`.
    fn a930c0(&mut self);
    /// `0x00B39F00(id, 0, 0, 0)`.
    fn b39f00(&mut self, id: u32) -> u32;
    /// `0x008E5C50(5)` (when +0x764 is set).
    fn has_764(&self) -> bool;
    fn e5c50(&mut self, v: u32);
    /// `0x00DDE2A0(lo, hi)`.
    fn rand(&mut self, lo: i32, hi: i32) -> u32;
}

/// The `Em0010` fields the steps write.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Em0010Step {
    /// +0x61C step.
    pub step_61c: i32,
    /// +0x168C set to 1 by every step.
    pub w168c: u32,
    /// +0xDD8 flags (bit 21 set by 0x005FA060 / 0x005FA210).
    pub flags_dd8: u32,
    /// +0xDD4 flags (bit 11 set by 0x005FB330).
    pub flags_dd4: u32,
    /// +0x364 flags (bit 20 set at the sequence end / step 2).
    pub flags_364: u32,
    /// +0x95C once-flag of the frame-0x115 call.
    pub once_95c: u32,
    /// +0x940 cleared at the sequence end.
    pub w940: u32,
    /// +0x824 (u16) and +0x828 written by steps 2..5.
    pub w824: u16,
    pub w828: u32,
}

/// Plays `Em0010_<m>`: with the player class through the always-loaders,
/// else only at phase 0x230. Returns true when it played.
fn play_step(h: &mut dyn Em0010StepHost, m: StepMotion, player: bool) -> bool {
    if !player && h.phase() != LOAD_READY_230 {
        return false;
    }
    let mot = h.load_mot(m, player);
    let seq = h.load_seq(m, player);
    h.play_direct(mot, seq);
    true
}

/// Original: 0x005FA060 (`Em0010` scripted step). Step 0 plays
/// `DAT_0163F42C`, step 2 `DAT_016457D4` (each then moves on); steps 1..3
/// run the motion and go back to 0 when it ends; other steps return.
pub fn step_5fa060(s: &mut Em0010Step, h: &mut dyn Em0010StepHost) {
    let player = h.player_class_obj();
    s.w168c = 1;
    s.flags_dd8 |= 0x20_0000;
    match s.step_61c {
        0 | 2 => {
            let m = if s.step_61c == 0 { StepMotion::M0163f42c } else { StepMotion::M016457d4 };
            play_step(h, m, player);
            s.step_61c += 1;
        }
        1 | 3 => {}
        _ => return,
    }
    h.motion_tick();
    if h.motion_done() != 0 {
        s.step_61c = 0;
    }
}

/// Original: 0x005FA210 (`Em0010` scripted step): step 0 plays
/// `DAT_016457D4`, `0x00B345B0(+0x1748, 2.0)`, moves on; steps 0 and 1 run
/// the motion at rate 1. No end test.
pub fn step_5fa210(s: &mut Em0010Step, h: &mut dyn Em0010StepHost) {
    let player = h.player_class_obj();
    s.w168c = 1;
    s.flags_dd8 |= 0x20_0000;
    match s.step_61c {
        0 => {
            play_step(h, StepMotion::M016457d4, player);
            h.b345b0(2.0);
            s.step_61c += 1;
        }
        1 => {}
        _ => return,
    }
    h.motion_tick();
}

/// The model frame after which vfunc +0x314 runs in 0x005FB330.
pub const SEQ_FRAME_314: f32 = 4.616_667;
/// The action requested at the end of the first part of 0x005FB330.
pub const SEQ_END_ACTION: u32 = 0xA_0020;

/// Original: 0x005FB330 (`Em0010` scripted sequence). Returns the exe's
/// value: the action result at the end of part one, the random draw / 5 in
/// step 3, the end test in step 5, the step itself for steps over 5.
pub fn seq_5fb330(s: &mut Em0010Step, h: &mut dyn Em0010StepHost) -> u32 {
    let partner = h.partner_obj();
    h.vt_318();
    if let Some(f) = h.model_frame() {
        if SEQ_FRAME_314 <= f {
            h.vt_314();
        }
    }
    s.flags_dd4 |= 0x800;
    s.w168c = 1;
    let step = s.step_61c;
    match step {
        0 | 1 => {
            if step == 0 {
                if play_step(h, StepMotion::M01645814, partner) && h.phase() == LOAD_READY_230 {
                    h.c49970();
                }
                s.step_61c += 1;
            }
            h.motion_tick();
            if partner && !h.motion_flag(0x1C) {
                h.partner_follow();
            }
            if h.bea060_bit6() && s.once_95c == 0 && h.frame_int() > 0x115 {
                s.once_95c = 1;
                h.a5c570();
            }
            if h.motion_done() == 0 {
                return 0;
            }
            h.a930c0();
            s.flags_364 |= 0x10_0000;
            if h.phase() == LOAD_READY_230 {
                h.a5c570();
            }
            let r = h.b39f00(SEQ_END_ACTION);
            s.w940 = 0;
            r
        }
        2 | 3 => {
            if step == 2 {
                h.a930c0();
                s.flags_364 |= 0x10_0000;
                if h.has_764() {
                    h.e5c50(5);
                }
                play_step(h, StepMotion::M0163f42c, partner);
                s.step_61c += 1;
            }
            h.motion_tick();
            let mut r = 0;
            if h.motion_done() != 0 {
                let v = h.rand(0, 100) & 0xFFFF;
                r = v / 5;
                if v % 5 == 0 {
                    s.step_61c += 1;
                } else {
                    s.step_61c = 2;
                }
            }
            s.w824 = 4;
            s.w828 = 0x78;
            r
        }
        4 | 5 => {
            if step == 4 {
                play_step(h, StepMotion::M016457d4, partner);
                s.step_61c += 1;
            }
            h.motion_tick();
            let r = h.motion_done();
            if r != 0 {
                s.step_61c = 2;
            }
            s.w824 = 4;
            s.w828 = 0x78;
            r
        }
        _ => step as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Obj(Vec<&'static str>);
    impl EndCalls for Obj {
        fn hide(&mut self) {
            self.0.push("hide");
        }
        fn end(&mut self) {
            self.0.push("end");
        }
    }

    #[test]
    fn delete_request_once() {
        let mut f = 0u8;
        let mut o = Obj(vec![]);
        delete_request(false, &mut f, &mut o, || panic!());
        delete_request(false, &mut f, &mut o, || panic!());
        assert_eq!(o.0, ["hide", "end"]);
        assert_eq!(f, 2);
        let mut ended = false;
        delete_request(true, &mut 0, &mut o, || ended = true);
        assert!(ended);
    }

    #[test]
    fn work_array() {
        let mut w = WorkArray::default();
        let mut sz = 0;
        assert!(alloc_work_array(&mut w, 4, |s, a| { sz = s; assert_eq!(a, 0x20); 0x1000 }, || {}));
        assert_eq!((sz, w.cap_8, w.end_18), (60, 4, 0x1000 + 48));
        assert!(!alloc_work_array(&mut w, 4, |_, _| 1, || {}));
    }

    #[test]
    fn radius_query() {
        let l = [
            ListedProcess { handle: 1, flags_28: 0, behavior: Some((5, [1.0, 9.0, 0.0])) },
            ListedProcess { handle: 2, flags_28: 2, behavior: Some((5, [0.0, 0.0, 0.0])) },
            ListedProcess { handle: 3, flags_28: 0, behavior: Some((6, [0.0, 0.0, 0.0])) },
            ListedProcess { handle: 4, flags_28: 0, behavior: Some((5, [3.0, 0.0, 0.0])) },
            ListedProcess { handle: 5, flags_28: 0, behavior: Some((5, [0.0, 0.0, 0.5])) },
        ];
        let mut out = vec![];
        assert_eq!(collect_in_radius(&l, &mut out, 8, 2.0, [0.0; 3], |c| c == 5), 2);
        assert_eq!(out, [1, 5]);
        let mut out = vec![];
        assert_eq!(collect_in_radius(&l, &mut out, 1, 2.0, [0.0; 3], |c| c == 5), 1);
    }

    #[test]
    fn fixed_list_insert() {
        // nodes 0..2 free (chained), end marker = None.
        let mut l = FixedList {
            nodes: vec![
                FixedNode { value: 0, prev: None, next: Some(1) },
                FixedNode { value: 0, prev: Some(0), next: None },
            ],
            end: None,
            count_c: 0,
            free_10: Some(0),
            head_14: None,
        };
        let a = l.insert(None, 7, |_| panic!());
        assert_eq!(a, Some(0));
        assert_eq!(l.head_14, Some(0));
        let b = l.insert(Some(0), 8, |_| panic!());
        assert_eq!(b, Some(1));
        assert_eq!((l.head_14, l.nodes[0].prev, l.nodes[1].next), (Some(1), Some(1), Some(0)));
        let mut full = false;
        assert_eq!(l.insert(None, 9, |m| full = m == FIXED_LIST_FULL), None);
        assert!(full);
        assert_eq!(l.count_c, 2);
    }

    #[test]
    fn cut_model_ids() {
        assert!(is_cut_model_id(0x42000));
        assert!(is_cut_model_id(0x42FFF));
        assert!(!is_cut_model_id(0x43000));
        assert!(!is_cut_model_id(0x52000));
    }

    #[derive(Default)]
    struct H {
        phase: u32,
        player: bool,
        done: u32,
        rnd: u32,
        log: Vec<String>,
    }
    impl Em0010StepHost for H {
        fn phase(&self) -> u32 {
            self.phase
        }
        fn player_class_obj(&mut self) -> bool {
            self.player
        }
        fn partner_obj(&mut self) -> bool {
            self.player
        }
        fn load_mot(&mut self, m: StepMotion, a: bool) -> u32 {
            self.log.push(format!("mot {m:?} {a}"));
            1
        }
        fn load_seq(&mut self, _: StepMotion, _: bool) -> u32 {
            2
        }
        fn play_direct(&mut self, _: u32, _: u32) {
            self.log.push("play".into());
        }
        fn motion_tick(&mut self) {
            self.log.push("tick".into());
        }
        fn motion_done(&mut self) -> u32 {
            self.done
        }
        fn b345b0(&mut self, _: f32) {
            self.log.push("b345b0".into());
        }
        fn vt_318(&mut self) {}
        fn vt_314(&mut self) {
            self.log.push("314".into());
        }
        fn model_frame(&mut self) -> Option<f32> {
            Some(5.0)
        }
        fn c49970(&mut self) {
            self.log.push("c49970".into());
        }
        fn motion_flag(&mut self, _: u32) -> bool {
            false
        }
        fn partner_follow(&mut self) {
            self.log.push("follow".into());
        }
        fn bea060_bit6(&self) -> bool {
            false
        }
        fn frame_int(&mut self) -> i32 {
            0
        }
        fn a5c570(&mut self) {
            self.log.push("a5c570".into());
        }
        fn a930c0(&mut self) {}
        fn b39f00(&mut self, id: u32) -> u32 {
            id
        }
        fn has_764(&self) -> bool {
            false
        }
        fn e5c50(&mut self, _: u32) {}
        fn rand(&mut self, _: i32, _: i32) -> u32 {
            self.rnd
        }
    }

    #[test]
    fn step_a060_plays_and_resets() {
        let mut s = Em0010Step::default();
        let mut h = H { phase: 0x230, done: 1, ..Default::default() };
        step_5fa060(&mut s, &mut h);
        assert_eq!(h.log, ["mot M0163f42c false", "play", "tick"]);
        assert_eq!((s.step_61c, s.flags_dd8, s.w168c), (0, 0x20_0000, 1));
        let mut h = H::default();
        s.step_61c = 2;
        step_5fa060(&mut s, &mut h);
        assert_eq!(h.log, ["tick"]);
        assert_eq!(s.step_61c, 3);
        s.step_61c = 4;
        step_5fa060(&mut s, &mut h);
        assert_eq!(s.step_61c, 4);
    }

    #[test]
    fn step_a210() {
        let mut s = Em0010Step::default();
        let mut h = H { player: true, ..Default::default() };
        step_5fa210(&mut s, &mut h);
        assert_eq!(h.log, ["mot M016457d4 true", "play", "b345b0", "tick"]);
        assert_eq!(s.step_61c, 1);
    }

    #[test]
    fn seq_b330() {
        let mut s = Em0010Step::default();
        let mut h = H { player: true, phase: 0x230, done: 1, ..Default::default() };
        assert_eq!(seq_5fb330(&mut s, &mut h), SEQ_END_ACTION);
        assert_eq!(h.log[..5], ["314", "mot M01645814 true", "play", "c49970", "tick"]);
        assert!(h.log.contains(&"follow".to_string()));
        assert_eq!(s.flags_364, 0x10_0000);
        s.step_61c = 3;
        h.rnd = 10;
        assert_eq!(seq_5fb330(&mut s, &mut h), 2);
        assert_eq!((s.step_61c, s.w824, s.w828), (4, 4, 0x78));
        h.rnd = 11;
        s.step_61c = 3;
        seq_5fb330(&mut s, &mut h);
        assert_eq!(s.step_61c, 2);
        s.step_61c = 9;
        assert_eq!(seq_5fb330(&mut s, &mut h), 9);
    }
}
