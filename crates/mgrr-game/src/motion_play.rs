//! Motion play nodes: seek / rate refresh on `Animation::Motion::NodePlay`,
//! the play cursor step, the node registry handles, grid-node children and
//! the sequence port lookups (Output / Input / ParamS32 / ParamF32).
//!
//! Pure port of 0x00E2F580..0x00E34CC0; callers wire the engine pieces in
//! through closures.
#![allow(dead_code)]

/// Warning a port logged through 0x00DD5650, named by its format global.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Warn(pub u32);

/// Play flags at NodePlay +0xF4 / cursor word 0.
pub const PLAY_SEEK: u32 = 0x04;
/// Seek that keeps the previous frame for a delta (0x00E2F650).
pub const PLAY_SCRUB: u32 = 0x10;
/// Set by the cursor step when the event pass reports an end.
pub const PLAY_ENDED: u32 = 0x40;

/// The play state fields of a NodePlay that the ports below touch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayState {
    /// +0x60: the node that owns this one (None = free).
    pub owner_60: Option<usize>,
    /// +0x68 local weight, +0x6C effective weight.
    pub weight_68: f32,
    pub weight_6c: f32,
    /// +0x70 local rate, +0x74 rate scale, +0x78 effective rate.
    pub rate_70: f32,
    pub scale_74: f32,
    pub rate_78: f32,
    /// +0xEC cached weight.
    pub weight_ec: f32,
    /// +0xF4 play flags.
    pub flags_f4: u32,
    /// +0xF8 cached rate.
    pub rate_f8: f32,
    /// +0xFC frame, +0x100 previous frame.
    pub frame_fc: f32,
    pub prev_100: f32,
    pub f104: u32,
    /// +0x110 length.
    pub length_110: f32,
    /// +0x118 completed loops.
    pub loops_118: i32,
}

impl Default for PlayState {
    fn default() -> Self {
        Self {
            owner_60: None,
            weight_68: 1.0,
            weight_6c: 1.0,
            rate_70: 1.0,
            scale_74: 1.0,
            rate_78: 1.0,
            weight_ec: 1.0,
            flags_f4: 0,
            rate_f8: 1.0,
            frame_fc: 0.0,
            prev_100: -1.0,
            f104: 0,
            length_110: 0.0,
            loops_118: 0,
        }
    }
}

impl PlayState {
    /// Original: 0x00E2F580 (refresh effective rate). `+0x78 = parent
    /// +0x78 * +0x70 * +0x74` (or `+0x74 * +0x70` at the root), children
    /// refreshed through vtable +0x60, then cached into +0xF8.
    pub fn refresh_rate(&mut self, parent_78: Option<f32>, mut children: impl FnMut(f32)) {
        self.rate_78 = match parent_78 {
            Some(p) => p * self.rate_70 * self.scale_74,
            None => self.scale_74 * self.rate_70,
        };
        children(self.rate_78);
        self.rate_f8 = self.rate_78;
    }

    /// Original: 0x00E2F6E0 (refresh effective weight). `+0x6C = parent
    /// +0x6C * +0x68` (or +0x68), children via vtable +100, cached in +0xEC.
    pub fn refresh_weight(&mut self, parent_6c: Option<f32>, mut children: impl FnMut(f32)) {
        self.weight_6c = match parent_6c {
            Some(p) => p * self.weight_68,
            None => self.weight_68,
        };
        children(self.weight_6c);
        self.weight_ec = self.weight_6c;
    }

    /// The owner check shared by 0x00E2F5D0 / 0x00E2F650: a caller other
    /// than the node itself may only act when the node is free or owned by it.
    fn may_act(&self, self_id: usize, caller: usize) -> bool {
        caller == self_id || self.owner_60.map_or(true, |o| o == caller)
    }

    /// Frame `-1` means "the start": 0, or the length when the cached rate
    /// is negative or NaN (playing backwards).
    fn resolve_start(&self, frame: f32) -> f32 {
        if frame == -1.0 {
            let r = self.rate_f8;
            if r.is_nan() || r < 0.0 { self.length_110 } else { 0.0 }
        } else {
            frame
        }
    }

    /// Original: 0x00E2F5D0 (seek). Warns `DAT_016CD49C` and does nothing
    /// when another node owns this one.
    pub fn seek(&mut self, frame: f32, self_id: usize, caller: usize) -> Result<(), Warn> {
        if !self.may_act(self_id, caller) {
            return Err(Warn(0x016C_D49C));
        }
        self.frame_fc = self.resolve_start(frame);
        self.prev_100 = -1.0;
        self.flags_f4 = (self.flags_f4 & !1) | PLAY_SEEK;
        Ok(())
    }

    /// Original: 0x00E2F650 (scrub: seek that keeps the old frame as the
    /// previous one unless a seek is already pending). Warns `DAT_016CD4D8`.
    pub fn scrub(&mut self, frame: f32, self_id: usize, caller: usize) -> Result<(), Warn> {
        if !self.may_act(self_id, caller) {
            return Err(Warn(0x016C_D4D8));
        }
        let f = self.resolve_start(frame);
        if self.flags_f4 & 5 == 0 {
            self.prev_100 = self.frame_fc;
        }
        self.frame_fc = f;
        self.flags_f4 = (self.flags_f4 & !1) | PLAY_SEEK | PLAY_SCRUB;
        Ok(())
    }

    /// Original: 0x00E2F720 (reset play state).
    pub fn reset(&mut self) {
        self.flags_f4 = 1;
        self.prev_100 = -1.0;
        self.loops_118 = 0;
        self.f104 = 0;
    }
}

/// Original: 0x00E2FD20 (warn about a bad port id). `names` is the 47-entry
/// `(id, name)` table at `DAT_018CFA38`; a named id warns `DAT_016CD584`
/// with the name, anything else `DAT_016CD5B8` with the id.
pub fn port_id_warning<'a>(names: &[(i32, Option<&'a str>)], id: i32) -> (Warn, Result<&'a str, i32>) {
    match names.iter().take(47).find(|(c, _)| *c == id) {
        Some((_, Some(n))) => (Warn(0x016C_D584), Ok(n)),
        _ => (Warn(0x016C_D5B8), Err(id)),
    }
}

/// Which kind of node data 0x00E30000 reports as needed.
/// Original: 0x00E30000 (need mask).
#[derive(Debug, Clone, Copy, Default)]
pub struct NeedInputs {
    /// node +8 bit 1
    pub node_flag2: bool,
    /// node +0x84
    pub node_84: f32,
    /// this +0x30 present
    pub has_30: bool,
    /// node +0x10 → +100 flags
    pub model_flags: u32,
    /// node +0x90 present
    pub has_90: bool,
    /// this +0x18 / +0x24 present
    pub has_18: bool,
    pub has_24: bool,
}

/// Original: 0x00E30000.
pub fn need_mask(n: &NeedInputs) -> u32 {
    let mut m = 0;
    if !n.node_flag2 || n.node_84 != 0.0 {
        m |= 1;
    }
    if n.has_30 && n.model_flags & 0x20_0000 == 0 {
        m |= 2;
    }
    if n.has_90 {
        m |= 4;
    }
    if n.model_flags & 0x8_0000 != 0 {
        m |= 8;
    }
    if n.has_18 {
        m |= 0x10;
    }
    if n.has_24 {
        m |= 0x20;
    }
    m
}

/// Original: 0x00E30070 / 0x00E30140 (blend a 4-float sample into `acc`;
/// the two differ only in the sampler, 0x00E23BB0 vs 0x00E23FD0).
pub fn blend_sample(acc: &mut [f32; 4], w: f32, s: [f32; 4]) {
    acc[0] += w * (s[0] - acc[0]);
    for i in 1..4 {
        acc[i] = (s[i] - acc[i]) * w + acc[i];
    }
}

/// Original: 0x00E307A0 (non-zero test of 0x00E433A0).
pub fn is_nonzero(v: i32) -> bool {
    v != 0
}

/// Original: 0x00E30950 (find motion by name). `kind` is 0x00E23740's
/// classification; 2 builds `prefix + name` (64-byte buffer) for 0x00DE4850.
pub fn find_motion<R>(
    kind: i32,
    name: &str,
    prefix: &str,
    by_kind0: impl FnOnce(&str) -> Option<R>,
    by_kind1: impl FnOnce(&str) -> Option<R>,
    by_path: impl FnOnce(&str) -> Option<R>,
) -> Option<R> {
    match kind {
        0 => by_kind0(name),
        1 => by_kind1(name),
        2 => {
            let mut s = String::with_capacity(64);
            s.push_str(prefix);
            s.push_str(name);
            by_path(&s)
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Layer index / cursor step
// ---------------------------------------------------------------------------

/// Original: 0x00E33270 (layer index by name): 0x00E269C0's slot, else the
/// tree node 0x00E2CF80 finds under the root (its +0x18), else -1.
pub fn layer_index(slot: i32, tree_find_18: impl FnOnce() -> Option<i32>) -> i32 {
    if slot != -1 {
        return slot;
    }
    tree_find_18().unwrap_or(-1)
}

/// The play cursor 0x00E333A0 steps (nine words).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PlayCursor {
    pub flags: u32,
    pub speed: f32,
    pub frame: f32,
    pub prev: f32,
    pub delta: f32,
    pub dir: i32,
    pub step: f32,
    pub length: f32,
    pub w8: u32,
}

impl PlayCursor {
    /// Original: 0x00E333A0 (advance by `dt`). `boundary` is 0x00E2D8E0
    /// (step, frame), `events` is 0x00E25BB0 (delta, hold) followed by the
    /// 0x00E25D10 end test.
    pub fn advance(
        &mut self,
        dt: f32,
        scale: f32,
        duration: f32,
        hold: bool,
        boundary: impl FnOnce(f32, f32) -> f32,
        events: impl FnOnce(f32, bool) -> bool,
    ) -> bool {
        self.step = 0.0;
        self.w8 = 0;
        self.dir = 0;
        if self.length <= 0.0 {
            return false;
        }
        if self.speed != 0.0 {
            self.flags &= !PLAY_ENDED;
        }
        let old = self.frame;
        let dt = if duration > 0.0 { self.length * dt / duration } else { dt };
        let step = boundary(dt * scale * self.speed, old);
        self.step = step;
        let flags = self.flags;
        let delta;
        if flags & 5 == 0 {
            self.frame += step;
            self.prev = old;
            delta = step;
            self.dir = sign(step);
        } else if self.prev < 0.0 {
            delta = 0.0;
            self.dir = sign(self.speed);
        } else {
            let mut d = self.frame - self.prev;
            if d < 0.0 {
                d += self.length;
            }
            self.frame = self.prev + d;
            delta = d;
            self.dir = sign(d);
        }
        self.delta = delta;
        let mut f = flags;
        for (from, to) in [(1u32, 2u32), (4, 8), (0x10, 0x20)] {
            if f & from != 0 { f |= to } else { f &= !to }
        }
        self.flags = f & 0xFFFF_FFEA;
        if events(delta, hold) {
            self.flags |= PLAY_ENDED;
            if !hold {
                self.speed = 0.0;
            }
        }
        true
    }
}

fn sign(v: f32) -> i32 {
    if v > 0.0 {
        1
    } else if v < 0.0 {
        -1
    } else {
        0
    }
}

/// Field set picked by 0x00E33580's bit mask (slot offsets
/// +0x38/+0x5C/+0x74/+0x94/+0xAC/+0xF0/+0x108).
pub const SLOT_FIELD_COUNT: usize = 7;

/// Original: 0x00E33580 (write `value` to the masked fields of each listed
/// slot; indices outside 0..24 select no slot).
pub fn set_slot_fields(
    slots: &mut [Option<[u32; SLOT_FIELD_COUNT]>; 24],
    indices: &[i32],
    mask: u32,
    value: u32,
) {
    for &i in indices {
        // DEVIATION: the exe writes through a null slot (crash) for an index
        // outside 0..24 or an empty slot; those are skipped here.
        let Some(Some(slot)) = usize::try_from(i).ok().filter(|&i| i < 24).map(|i| slots[i].as_mut()) else {
            continue;
        };
        for (b, f) in slot.iter_mut().enumerate() {
            if mask & (1 << b) != 0 {
                *f = value;
            }
        }
    }
}

/// One of 0x00E33780 / 0x00E33870's 24 slots: the bound node's flags (+0x64)
/// and its current frame (vtable +0x34).
#[derive(Debug, Clone, Copy)]
pub struct SlotNode {
    pub flags_64: u32,
    pub frame: f32,
}

/// Original: 0x00E33780 (OR of 0x00E2DD80 over the unmuted slots).
pub fn or_slot_events(slots: &[Option<SlotNode>; 24], mut held: impl FnMut(f32) -> u32) -> u32 {
    slots
        .iter()
        .flatten()
        .map(|n| if n.flags_64 & 0x1000 == 0 { held(n.frame) } else { 0 })
        .fold(0, |a, v| a | v)
}

/// Original: 0x00E33870 (collect 0x00E2DBC0 results of the unmuted slots
/// into `out`; `collect(out_tail, frame)` returns how many it wrote).
pub fn collect_slot_events(
    slots: &[Option<SlotNode>; 24],
    out: &mut [u32],
    mut collect: impl FnMut(&mut [u32], f32) -> usize,
) -> usize {
    let mut n = 0;
    for s in slots.iter().flatten() {
        if s.flags_64 & 0x1000 == 0 {
            n += collect(&mut out[n..], s.frame);
        }
    }
    n
}

/// Original: 0x00E338F0 (fire the enabled keys whose mask matches and whose
/// start passes the 0x00E25F70 range test). Keys are `(mask, start, flags)`.
pub fn fire_matching_keys(
    present: bool,
    gate: impl FnOnce() -> bool,
    keys: &[(u32, f32, u32)],
    mask: u32,
    mut in_range: impl FnMut(f32) -> bool,
    mut fire: impl FnMut(usize),
) {
    if !present || !gate() {
        return;
    }
    for (i, &(m, start, flags)) in keys.iter().enumerate() {
        if flags & 0x8000 == 0 && m & mask != 0 && in_range(start) {
            fire(i);
        }
    }
}

// ---------------------------------------------------------------------------
// Nodes
// ---------------------------------------------------------------------------

/// Node header written by 0x00E339B0.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NodeHeader {
    pub owner_1c: usize,
    pub name_20: String,
    pub flags_64: u32,
    pub f68: f32,
    pub f6c: f32,
    pub f70: f32,
    pub f74: f32,
    pub f78: f32,
    pub user_80: usize,
    pub f84: f32,
}

impl NodeHeader {
    /// Original: 0x00E339B0 (node init). The name is `sprintf_s`'d into 64
    /// bytes (at most 63 characters kept).
    pub fn init(owner: usize, name: &str, flags: u32, user: usize) -> Self {
        let mut n = String::new();
        for c in name.chars() {
            if n.len() + c.len_utf8() > 63 {
                break;
            }
            n.push(c);
        }
        Self {
            owner_1c: owner,
            name_20: n,
            flags_64: flags,
            f68: 1.0,
            f6c: 1.0,
            f70: 1.0,
            f74: 1.0,
            f78: 1.0,
            user_80: user,
            f84: 0.0,
        }
    }
}

/// A grid node's child table (+0x90 entries, +0x94 capacity, +0x98 count).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GridChildren {
    /// `None` = growable (-1).
    pub capacity: Option<usize>,
    pub entries: Vec<([f32; 3], usize)>,
}

/// Original: 0x00E33A10 (add a child at integer grid coords). Fails when
/// full (fixed capacity) or when the child already has a parent
/// (`DAT_016CD628`). On success the child's parent and owner become `self`.
pub fn grid_add_child(
    g: &mut GridChildren,
    child: usize,
    child_has_parent: bool,
    xyz: [i32; 3],
) -> Result<(), Option<Warn>> {
    if let Some(cap) = g.capacity {
        if cap <= g.entries.len() {
            return Err(None);
        }
    }
    if child_has_parent {
        return Err(Some(Warn(0x016C_D628)));
    }
    g.entries.push(([xyz[0] as f32, xyz[1] as f32, xyz[2] as f32], child));
    Ok(())
}

/// Original: 0x00E33DB0 (bind slot `n`): slots above 15 warn `DAT_016CDAB4`.
/// `bind` (0x00E44030) runs only when the slot is empty.
pub fn bind_slot(occupied: &[bool; 16], n: u32, bind: impl FnOnce(usize)) -> Result<(), Warn> {
    if n > 15 {
        return Err(Warn(0x016C_DAB4));
    }
    if !occupied[n as usize] {
        bind(n as usize);
    }
    Ok(())
}

/// Original: 0x00E33DF0 / 0x00E33E50 (identical: node by handle). Handles
/// below 16 are local slots; others index the global table
/// (`DAT_01DD9498`, count `DAT_01DD9488`) by bits 8..24 and must match its
/// tag in bits 8..32. An index past the table warns `DAT_01663FB0`.
pub fn node_by_handle<T: Copy>(
    local: &[Option<T>; 16],
    table: &[(u32, Option<T>)],
    h: u32,
) -> (Option<T>, Option<Warn>) {
    if h == u32::MAX {
        return (None, None);
    }
    if h < 16 {
        return (local[h as usize], None);
    }
    let idx = ((h as i32 >> 8) & 0xFFFF) as usize;
    match table.get(idx) {
        Some(&(tag, v)) if (tag ^ h) & 0xFFFF_FF00 == 0 => (v, None),
        Some(_) => (None, None),
        None => (None, Some(Warn(0x0166_3FB0))),
    }
}

/// Intrusive list (head/tail ids; nodes carry prev/next).
#[derive(Debug, Clone, Default)]
pub struct LinkList {
    pub head: Option<usize>,
    pub tail: Option<usize>,
    /// prev (+4) / next (+8) per node id.
    pub links: Vec<(Option<usize>, Option<usize>)>,
    /// +0xC owner flag per node id.
    pub owned: Vec<bool>,
}

impl LinkList {
    pub fn with_nodes(n: usize) -> Self {
        Self { links: vec![(None, None); n], owned: vec![false; n], ..Default::default() }
    }

    /// Original: 0x00E33EB0 (init via vtable +4, then append after the
    /// tail). An already-linked node warns `DAT_016C5D80` but still succeeds.
    pub fn init_append(&mut self, id: usize, init_ok: bool) -> (bool, Option<Warn>) {
        if !init_ok {
            return (false, None);
        }
        let (p, n) = self.links[id];
        if p.is_some() || n.is_some() {
            return (true, Some(Warn(0x016C_5D80)));
        }
        if self.head.is_none() {
            self.head = Some(id);
        }
        if let Some(t) = self.tail {
            let after = self.links[t].1;
            if let Some(a) = after {
                self.links[a].0 = Some(id);
            }
            self.links[id] = (Some(t), after);
            self.links[t].1 = Some(id);
        }
        self.tail = Some(id);
        (true, None)
    }

    /// Original: 0x00E33D50 (unlink every node, clearing their owner word).
    pub fn clear(&mut self) {
        let mut cur = self.head;
        while let Some(i) = cur {
            let (prev, next) = self.links[i];
            self.owned[i] = false;
            if self.head == Some(i) {
                self.head = next;
            }
            if self.tail == Some(i) {
                self.tail = prev;
            }
            if let Some(p) = prev {
                self.links[p].1 = next;
            }
            if let Some(n) = next {
                self.links[n].0 = prev;
            }
            self.links[i] = (None, None);
            cur = next;
        }
    }
}

// ---------------------------------------------------------------------------
// Sequence ports
// ---------------------------------------------------------------------------

/// A sequence's port tables (header bytes 4/5/6 give the counts).
#[derive(Debug, Clone, Default)]
pub struct SeqPorts {
    pub outputs: Vec<(i32, i32)>,
    pub inputs: Vec<(i32, i32)>,
    /// `(id, kind, raw value)`; kind 0/2 = S32, 1 = F32.
    pub params: Vec<(i32, i32, u32)>,
}

/// A failed port lookup's warning: `DAT_016CD518` (label, name) for an id in
/// the name table, `DAT_016CD54C` (label, id) otherwise, or the
/// 0x00E2FD20 type-mismatch pair.
#[derive(Debug, Clone, PartialEq)]
pub enum PortWarn<'a> {
    Missing { label: &'static str, name: Result<&'a str, i32> },
    WrongType { name: Result<&'a str, i32> },
}

fn missing<'a>(names: &[(i32, Option<&'a str>)], label: &'static str, id: i32) -> PortWarn<'a> {
    let name = match names.iter().take(47).find(|(c, _)| *c == id) {
        Some((_, Some(n))) => Ok(*n),
        _ => Err(id),
    };
    PortWarn::Missing { label, name }
}

impl SeqPorts {
    /// Original: 0x00E33F30 (output slot by id, -1 when missing).
    pub fn output<'a>(&self, names: &[(i32, Option<&'a str>)], id: i32) -> Result<i32, (i32, PortWarn<'a>)> {
        match self.outputs.iter().find(|(i, _)| *i == id) {
            Some(&(_, v)) => Ok(v),
            None => Err((-1, missing(names, "Output", id))),
        }
    }

    /// Original: 0x00E33FB0 (input slot by id, -1 when missing).
    pub fn input<'a>(&self, names: &[(i32, Option<&'a str>)], id: i32) -> Result<i32, (i32, PortWarn<'a>)> {
        match self.inputs.iter().find(|(i, _)| *i == id) {
            Some(&(_, v)) => Ok(v),
            None => Err((-1, missing(names, "Input", id))),
        }
    }

    /// Original: 0x00E34030 (S32 parameter; kinds 0 and 2 accepted).
    pub fn param_s32<'a>(&self, names: &[(i32, Option<&'a str>)], id: i32) -> Result<i32, (i32, PortWarn<'a>)> {
        match self.params.iter().find(|(i, _, _)| *i == id) {
            Some(&(_, k, v)) if k == 0 || k == 2 => Ok(v as i32),
            Some(_) => Err((0, PortWarn::WrongType { name: port_id_warning(names, id).1 })),
            None => Err((0, missing(names, "ParamS32", id))),
        }
    }

    /// Original: 0x00E340C0 (F32 parameter; kind 1 only).
    pub fn param_f32<'a>(&self, names: &[(i32, Option<&'a str>)], id: i32) -> Result<f32, (f32, PortWarn<'a>)> {
        match self.params.iter().find(|(i, _, _)| *i == id) {
            Some(&(_, 1, v)) => Ok(f32::from_bits(v)),
            Some(_) => Err((0.0, PortWarn::WrongType { name: port_id_warning(names, id).1 })),
            None => Err((0.0, missing(names, "ParamF32", id))),
        }
    }
}

/// Original: 0x00E34180 (bone record list): one entry per 0xB0-byte record
/// of the base model (+0x360, else the model itself; count short +0x358),
/// sorted with the 0x00E26D40 comparator through 0x00E41350.
pub fn bone_records<T: Clone>(records: &[T], mut cmp: impl FnMut(&T, &T) -> std::cmp::Ordering) -> Vec<T> {
    let mut v = records.to_vec();
    v.sort_by(&mut cmp);
    v
}

/// Original: 0x00E34230 (rewind every camera track: +0x2C = 0, +0x1C = -1,
/// then 0x00E24230). The exe also computes a 1/512 snap of +0x54 for
/// flag 0x100000 and discards it, so it is not repeated here.
pub fn rewind_tracks(tracks: &mut [(f32, i32)], mut restart: impl FnMut(usize)) {
    for (i, t) in tracks.iter_mut().enumerate() {
        t.0 = 0.0;
        t.1 = -1;
        restart(i);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seek_and_scrub() {
        let mut p = PlayState { length_110: 50.0, frame_fc: 7.0, ..Default::default() };
        p.owner_60 = Some(3);
        assert_eq!(p.seek(5.0, 1, 2), Err(Warn(0x016C_D49C)));
        p.seek(-1.0, 1, 3).unwrap();
        assert_eq!((p.frame_fc, p.prev_100, p.flags_f4), (0.0, -1.0, PLAY_SEEK));
        p.rate_f8 = -1.0;
        p.seek(-1.0, 1, 1).unwrap();
        assert_eq!(p.frame_fc, 50.0);
        p.rate_f8 = 0.0;
        p.flags_f4 = 0;
        p.frame_fc = 9.0;
        p.scrub(12.0, 1, 1).unwrap();
        assert_eq!((p.prev_100, p.frame_fc, p.flags_f4), (9.0, 12.0, 0x14));
        p.scrub(13.0, 1, 1).unwrap();
        assert_eq!(p.prev_100, 9.0);
        p.reset();
        assert_eq!((p.flags_f4, p.prev_100), (1, -1.0));
    }

    #[test]
    fn rate_and_weight() {
        let mut p = PlayState { rate_70: 2.0, scale_74: 0.5, weight_68: 0.25, ..Default::default() };
        let mut seen = 0.0;
        p.refresh_rate(Some(3.0), |r| seen = r);
        assert_eq!((p.rate_78, p.rate_f8, seen), (3.0, 3.0, 3.0));
        p.refresh_weight(None, |_| {});
        assert_eq!((p.weight_6c, p.weight_ec), (0.25, 0.25));
    }

    #[test]
    fn cursor_step() {
        let mut c = PlayCursor { speed: 1.0, frame: 10.0, length: 20.0, flags: 1, ..Default::default() };
        // flags & 1 set: seek path, prev < 0 → no delta, dir from speed
        c.prev = -1.0;
        assert!(c.advance(1.0, 1.0, 0.0, false, |s, _| s, |_, _| false));
        assert_eq!((c.delta, c.dir, c.flags), (0.0, 1, 2));
        // free running
        c.flags = 0;
        c.advance(2.0, 1.0, 0.0, false, |s, _| s, |_, _| true);
        assert_eq!((c.frame, c.prev, c.delta, c.dir), (12.0, 10.0, 2.0, 1));
        assert_eq!((c.flags & PLAY_ENDED, c.speed), (PLAY_ENDED, 0.0));
        // scrub with wrap
        c = PlayCursor { speed: 1.0, frame: 2.0, prev: 18.0, length: 20.0, flags: 0x14, ..Default::default() };
        c.advance(0.0, 1.0, 0.0, true, |s, _| s, |_, _| false);
        assert_eq!((c.frame, c.delta, c.dir, c.flags), (22.0, 4.0, 1, 0x28));
        let mut z = PlayCursor::default();
        assert!(!z.advance(1.0, 1.0, 0.0, false, |s, _| s, |_, _| false));
    }

    #[test]
    fn handles_and_lists() {
        let local = [Some(1u8); 16];
        let table = [(0x0000_0000u32, Some(5u8)), (0x1200_0100, Some(9))];
        assert_eq!(node_by_handle(&local, &table, 3).0, Some(1));
        assert_eq!(node_by_handle(&local, &table, 0x1200_0123).0, Some(9));
        assert_eq!(node_by_handle(&local, &table, 0x1300_0100).0, None);
        assert_eq!(node_by_handle(&local, &table, 0x0000_0500).1, Some(Warn(0x0166_3FB0)));
        let mut l = LinkList::with_nodes(3);
        l.init_append(0, true);
        l.init_append(1, true);
        assert_eq!(l.init_append(1, true).1, Some(Warn(0x016C_5D80)));
        assert_eq!((l.head, l.tail, l.links[0].1, l.links[1].0), (Some(0), Some(1), Some(1), Some(0)));
        l.clear();
        assert_eq!((l.head, l.tail, l.links[1]), (None, None, (None, None)));
    }

    #[test]
    fn ports() {
        let names = [(7, Some("Speed")), (8, None)];
        let s = SeqPorts {
            outputs: vec![(1, 10)],
            inputs: vec![],
            params: vec![(2, 2, 5), (3, 1, 1.5f32.to_bits())],
        };
        assert_eq!(s.output(&names, 1), Ok(10));
        assert_eq!(s.input(&names, 7), Err((-1, PortWarn::Missing { label: "Input", name: Ok("Speed") })));
        assert_eq!(s.param_s32(&names, 2), Ok(5));
        assert_eq!(s.param_f32(&names, 3), Ok(1.5));
        assert_eq!(s.param_f32(&names, 2), Err((0.0, PortWarn::WrongType { name: Err(2) })));
        assert_eq!(port_id_warning(&names, 8), (Warn(0x016C_D5B8), Err(8)));
    }

    #[test]
    fn misc() {
        let mut a = [0.0; 4];
        blend_sample(&mut a, 0.5, [2.0, 4.0, 6.0, 8.0]);
        assert_eq!(a, [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(need_mask(&NeedInputs { node_flag2: true, has_30: true, model_flags: 0x8_0000, ..Default::default() }), 0xA);
        let mut slots: [Option<[u32; 7]>; 24] = [None; 24];
        slots[2] = Some([0; 7]);
        set_slot_fields(&mut slots, &[2, 30, -1, 5], 0b101, 9);
        assert_eq!(slots[2], Some([9, 0, 9, 0, 0, 0, 0]));
        let mut g = GridChildren { capacity: Some(1), entries: vec![] };
        assert!(grid_add_child(&mut g, 4, false, [1, 2, 3]).is_ok());
        assert_eq!(grid_add_child(&mut g, 5, false, [0, 0, 0]), Err(None));
        assert_eq!(NodeHeader::init(1, "abc", 2, 3).f78, 1.0);
        assert_eq!(layer_index(-1, || Some(4)), 4);
        let mut sl = [None; 24];
        sl[0] = Some(SlotNode { flags_64: 0, frame: 1.0 });
        sl[1] = Some(SlotNode { flags_64: 0x1000, frame: 2.0 });
        assert_eq!(or_slot_events(&sl, |f| f as u32 * 4), 4);
    }
}
