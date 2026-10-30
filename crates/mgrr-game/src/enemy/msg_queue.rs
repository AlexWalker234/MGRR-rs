//! The enemy manager's message queue (`0x00C5E350` → update `0x00C61D10`).
//!
//! A message is a pooled record of 0x864 bytes (pool of 0x100 at the queue's
//! `+0x58`, id counter `+0x8645C`): `+0x00` id, nine target words
//! `+0x04..+0x24`, twelve message words `+0x28..+0x54`, `+0x5C` the time it
//! has been dispatched (passed to the receivers), `+0x60` the receivers
//! that took it, `+0x64` a 0x800-byte bit set, one word per (corps, group):
//! bit `0x80000000 >> slot` for a member, `0x8000` for the group object.
//!
//! Once a frame the enemy manager update (`0x00A54490`) runs `0x00C61D10`
//! after its spawn passes and before the alert director `0x00C49270`: each
//! record's delay counts down first, then it is dispatched every frame
//! (`0x00C59EB0`) until its duration runs out or enough receivers took it.
//! A receiver gets it through its vtable `+0x268` (sender, `+0x5C`, the
//! message words) and returns whether it took it.

use bevy::prelude::Vec3;

/// The pool size (`0x00C5E290` links 0x100 records of 0x864 bytes).
pub const CAPACITY: usize = 0x100;
/// The corps table `DAT_01C78CD0` (stride 0x7170).
pub const CORPS: usize = 32;
/// Groups per corps (stride 0x660).
pub const GROUPS: usize = 16;
/// Member slots per group.
pub const MEMBERS: usize = 16;
/// The group object's bit in a (corps, group) word.
const GROUP_BIT: u32 = 0x8000;

/// The area a receiver's position (`+0x40`) must be in (message words
/// `+0x2C..+0x44`, the switch of `0x00C41910`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Area {
    /// Kind 0: anywhere.
    None,
    /// Kind 1 (`0x00C15BE0`): centre ± half extents, both ends inclusive.
    Box { center: Vec3, half: Vec3 },
    /// Kind 2 (`0x00C283D0`): distance² < radius².
    Sphere { center: Vec3, radius: f32 },
    /// Kind 3 (`0x00C28410`, built by `0x00C15BB0`): horizontal distance²
    /// < radius², 0 ≤ height above the base ≤ `height`.
    Cylinder { base: Vec3, radius: f32, height: f32 },
    /// Any other kind: nobody.
    Other(u32),
}

impl Area {
    pub fn contains(&self, p: Vec3) -> bool {
        match *self {
            Area::None => true,
            Area::Box { center, half } => {
                let (lo, hi) = (center - half, center + half);
                lo.x <= p.x && p.x <= hi.x && lo.y <= p.y && p.y <= hi.y && lo.z <= p.z && p.z <= hi.z
            }
            Area::Sphere { center, radius } => (p - center).length_squared() < radius * radius,
            Area::Cylinder { base, radius, height } => {
                let (dx, dz) = (p.x - base.x, p.z - base.z);
                let dy = p.y - base.y;
                dz * dz + dx * dx < radius * radius && dy >= 0.0 && dy <= height
            }
            Area::Other(_) => false,
        }
    }
}

/// The twelve message words (`+0x28`), what the receivers read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Message {
    /// `+0x28`: the message id (`MSG_EM_*`).
    pub id: u32,
    /// `+0x2C..+0x44`.
    pub area: Area,
    /// `+0x48..+0x50`: the point (the handlers' caution point).
    pub point: Vec3,
    /// `+0x54`: -1 from the group senders, the trigger's `+0xC` word from
    /// `0x00C88350`; the Em0030 / Em0010 handlers read it for 0x15.
    pub word: i32,
}

/// The nine target words (`+0x04..+0x24`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    /// `+0x04`: seconds before the first dispatch.
    pub delay: f32,
    /// `+0x08`: seconds of dispatching.
    pub duration: f32,
    /// `+0x0C`: receivers wanted (the record ends once `+0x60` reaches it;
    /// -1 ends it after the first dispatch).
    pub max_count: i32,
    /// `+0x10`: the corps (< 0 every corps).
    pub corps: i32,
    /// `+0x14`: the group (< 0 every group).
    pub group: i32,
    /// `+0x18`: the member slot; -1 the group object only, -2 the group
    /// object and every member.
    pub member: i32,
    /// `+0x1C`: the receiver's `+0x80C` must match (0 = any).
    pub kind: i32,
    /// `+0x20`: the receiver's action `+0x4B0` must match (-1 = any).
    pub action: i32,
    /// `+0x24`: deliver again to receivers that took it already.
    pub repeat: bool,
    /// `+0x25`: the sender may receive its own message.
    pub to_self: bool,
    /// `+0x26`: set by every sender seen, not read by the queue.
    pub b26: bool,
    /// `+0x27`: no sender check (also forced when there is no sender).
    pub no_sender: bool,
}

impl Target {
    const COMMON: Target = Target {
        delay: 0.0,
        duration: 0.0,
        max_count: -1,
        corps: -1,
        group: -1,
        member: -2,
        kind: 0,
        action: -1,
        repeat: false,
        to_self: false,
        b26: true,
        no_sender: true,
    };

    /// Original: 0x00A85670 (group message to the sender's corps): 0.5 s
    /// delay, no duration, every group (-1) and member (-2) of `corps`.
    pub fn corps_alarm(corps: i32) -> Target {
        Target { delay: 0.5, corps, ..Target::COMMON }
    }

    /// Original: 0x00A85780 (the same message to every corps): 0.5 s, 180 s,
    /// all corps / groups / members (the area limits it).
    pub fn broadcast() -> Target {
        Target { delay: 0.5, duration: 180.0, ..Target::COMMON }
    }

    /// Original: 0x00C88350 (`cActEmMsgDirectByNumber`): no delay, the
    /// trigger's corps / group / member, no sender.
    pub fn direct(corps: i32, group: i32, member: i32) -> Target {
        Target { corps, group, member, ..Target::COMMON }
    }
}

impl Message {
    /// `0x00A85670` / `0x00C88350`: no area, the point.
    pub fn at(id: u32, point: Vec3, word: i32) -> Message {
        Message { id, area: Area::None, point, word }
    }

    /// `0x00A85780`: the cylinder from 20 m under the sender (`0x00C15BB0`
    /// with the caution manager's `+0x138` and 40 m).
    pub fn around(id: u32, sender_pos: Vec3, radius: f32, point: Vec3) -> Message {
        Message { id, area: Area::Cylinder { base: sender_pos - Vec3::Y * 20.0, radius, height: 40.0 }, point, word: -1 }
    }
}

/// One queued record.
#[derive(Clone, Debug)]
pub struct Record<H> {
    pub id: u32,
    pub target: Target,
    pub msg: Message,
    pub sender: Option<H>,
    /// `+0x5C`.
    pub elapsed: f32,
    /// `+0x60`.
    pub taken: i32,
    /// `+0x64`: one word per (corps, group).
    bits: Box<[u32; CORPS * GROUPS]>,
}

/// What the queue sees of a receiver.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// `+0x40`.
    pub pos: Vec3,
    /// `+0x4B0`.
    pub action: i32,
    /// `+0x80C`.
    pub kind: i32,
}

/// The enemy manager's tables as the dispatch reads them.
pub trait Receivers<H> {
    /// The sender's handle still resolves and its `+0x4E4` is clear.
    fn sender_ready(&self, h: H) -> bool;
    /// The sender object if its handle still resolves (`0x00A81330`).
    fn sender_object(&self, h: H) -> Option<H>;
    /// The group object (`0x00C9EA70`: the group's word is 1 and its handle
    /// is live).
    fn group_object(&self, corps: usize, group: usize) -> Option<H>;
    /// A live member in a group slot.
    fn member(&self, corps: usize, group: usize, slot: usize) -> Option<H>;
    fn view(&self, h: H) -> View;
    /// The receiver's vtable `+0x268`: did it take the message.
    fn deliver(&mut self, to: H, sender: Option<H>, elapsed: f32, msg: &Message) -> bool;
}

/// The queue (the enemy manager's object at the `0x00C5E350` `this`).
#[derive(Clone, Debug)]
pub struct MessageQueue<H> {
    pub records: Vec<Record<H>>,
    /// `+0x8645C` (reset to 0 by `0x00C5E290`).
    pub next_id: u32,
}

impl<H> Default for MessageQueue<H> {
    fn default() -> Self {
        MessageQueue { records: Vec::new(), next_id: 0 }
    }
}

impl<H: Copy + PartialEq> MessageQueue<H> {
    /// Original: 0x00C5E350 (queue a message): a free record (`0x00C5A1D0`,
    /// none left → -1) appended to the active list (`0x00C56A80`), the next
    /// id, both word blocks copied, `+0x5C` / `+0x60` / the bits cleared; no
    /// sender sets `+0x27`. Returns the id.
    pub fn send(&mut self, sender: Option<H>, mut target: Target, msg: Message) -> i32 {
        if self.records.len() >= CAPACITY {
            return -1;
        }
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        if sender.is_none() {
            target.no_sender = true;
        }
        self.records.push(Record { id, target, msg, sender, elapsed: 0.0, taken: 0, bits: Box::new([0; CORPS * GROUPS]) });
        id as i32
    }

    /// Original: 0x00C61D10 (queue update): every active record runs
    /// `0x00C5E5E0`; the finished ones go back to the pool in list order.
    /// `dt` is the frame's seconds (the time scale × 1/60).
    pub fn update(&mut self, dt: f32, r: &mut impl Receivers<H>) {
        let mut i = 0;
        while i < self.records.len() {
            if step(&mut self.records[i], dt, r) {
                self.records.remove(i);
            } else {
                i += 1;
            }
        }
    }

    /// Original: 0x00C62090 (drop a sender's messages): removes the records
    /// whose sender is `sender`; returns how many. No caller in the image.
    pub fn remove_sender(&mut self, sender: H) -> usize {
        let before = self.records.len();
        self.records.retain(|m| m.sender != Some(sender));
        before - self.records.len()
    }
}

/// Original: 0x00C5E5E0 (one record's frame): the delay counts down first;
/// with a sender check the sender must resolve with `+0x4E4` clear (else
/// the record ends); then the dispatch, the duration counts down, `+0x5C`
/// counts up, and the record ends at duration ≤ 0 or `max_count ≤ taken`.
fn step<H: Copy + PartialEq>(m: &mut Record<H>, dt: f32, r: &mut impl Receivers<H>) -> bool {
    if m.target.delay > 0.0 {
        m.target.delay -= dt;
        return false;
    }
    if !m.target.no_sender && !m.sender.is_some_and(|s| r.sender_ready(s)) {
        return true;
    }
    dispatch(m, r);
    m.target.duration -= dt;
    m.elapsed += dt;
    m.target.duration <= 0.0 || m.target.max_count <= m.taken
}

fn full(m: &Record<impl Sized>) -> bool {
    m.target.max_count >= 0 && m.target.max_count <= m.taken
}

/// Original: 0x00C59EB0 (dispatch): every corps (each one's group loop
/// stops early once enough took it, the corps loop goes on), one group
/// (`0x00C4F330`), or every group of one corps (stops once enough took it).
fn dispatch<H: Copy + PartialEq>(m: &mut Record<H>, r: &mut impl Receivers<H>) {
    if m.target.corps < 0 {
        for c in 0..CORPS {
            for g in 0..GROUPS {
                deliver_group(m, c as u32, g as u32, r);
                if full(m) {
                    break;
                }
            }
        }
    } else if m.target.group >= 0 {
        deliver_group(m, m.target.corps as u32, m.target.group as u32, r);
    } else {
        for g in 0..GROUPS {
            deliver_group(m, m.target.corps as u32, g as u32, r);
            if full(m) {
                return;
            }
        }
    }
}

/// Original: 0x00C41910 (receiver filter): the action matches (-1 any), not
/// the sender unless `+0x25`, inside the area.
fn accepts<H: Copy + PartialEq>(m: &Record<H>, sender: Option<H>, to: H, v: &View) -> bool {
    (m.target.action == -1 || v.action == m.target.action) && (m.target.to_self || sender != Some(to)) && m.msg.area.contains(v.pos)
}

/// Original: 0x00C4F330 (dispatch to one group): the group object first
/// (skipped for a member slot ≥ 0; -1 stops after it), then the member
/// slots 0..15 (a slot or kind filter stops at the first match).
fn deliver_group<H: Copy + PartialEq>(m: &mut Record<H>, corps: u32, group: u32, r: &mut impl Receivers<H>) {
    if corps as usize >= CORPS || group as usize >= GROUPS {
        return;
    }
    let (c, g) = (corps as usize, group as usize);
    let word = c * GROUPS + g;
    let sender = m.sender.and_then(|s| r.sender_object(s));
    'group: {
        if !(m.target.repeat || m.bits[word] & GROUP_BIT == 0) {
            break 'group;
        }
        let Some(obj) = r.group_object(c, g) else { break 'group };
        let v = r.view(obj);
        if !accepts(m, sender, obj, &v) {
            break 'group;
        }
        let (mut go, mut stop) = (true, false);
        if m.target.kind != 0 {
            go = m.target.kind == v.kind;
            stop = go;
        }
        if m.target.member >= -1 {
            if m.target.member != -1 {
                break 'group;
            }
            stop = true;
        }
        if go {
            if r.deliver(obj, sender, m.elapsed, &m.msg) {
                if m.bits[word] & GROUP_BIT == 0 {
                    m.bits[word] |= GROUP_BIT;
                    m.taken += 1;
                }
                if m.target.max_count > 0 && m.target.max_count <= m.taken {
                    return;
                }
            }
            if stop {
                return;
            }
        }
    }
    for slot in 0..MEMBERS {
        let bit = 0x8000_0000u32 >> slot;
        if !(m.target.repeat || m.bits[word] & bit == 0) {
            continue;
        }
        let Some(obj) = r.member(c, g, slot) else { continue };
        let v = r.view(obj);
        if !accepts(m, sender, obj, &v) {
            continue;
        }
        let mut stop = false;
        if m.target.kind != 0 {
            if m.target.kind != v.kind {
                continue;
            }
            stop = true;
        }
        if m.target.member >= 0 {
            if m.target.member as usize != slot {
                continue;
            }
            stop = true;
        }
        if r.deliver(obj, sender, m.elapsed, &m.msg) {
            if m.bits[word] & bit == 0 {
                m.bits[word] |= bit;
                m.taken += 1;
            }
            if m.target.max_count > 0 && m.target.max_count <= m.taken {
                return;
            }
        }
        if stop {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Receivers: (id, corps, group, slot, pos, ready).
    struct World {
        members: Vec<(u32, usize, usize, usize, Vec3, bool)>,
        groups: Vec<(u32, usize, usize)>,
        got: Vec<(u32, u32)>,
    }

    impl Receivers<u32> for World {
        fn sender_ready(&self, h: u32) -> bool {
            self.members.iter().any(|m| m.0 == h && m.5)
        }
        fn sender_object(&self, h: u32) -> Option<u32> {
            self.members.iter().find(|m| m.0 == h).map(|m| m.0)
        }
        fn group_object(&self, c: usize, g: usize) -> Option<u32> {
            self.groups.iter().find(|o| o.1 == c && o.2 == g).map(|o| o.0)
        }
        fn member(&self, c: usize, g: usize, s: usize) -> Option<u32> {
            self.members.iter().find(|m| m.1 == c && m.2 == g && m.3 == s).map(|m| m.0)
        }
        fn view(&self, h: u32) -> View {
            let pos = self.members.iter().find(|m| m.0 == h).map_or(Vec3::ZERO, |m| m.4);
            View { pos, action: 0, kind: 0 }
        }
        fn deliver(&mut self, to: u32, _: Option<u32>, _: f32, msg: &Message) -> bool {
            self.got.push((to, msg.id));
            true
        }
    }

    fn world() -> World {
        World {
            members: vec![(1, 3, 0, 0, Vec3::ZERO, true), (2, 3, 0, 1, Vec3::X, true), (3, 3, 1, 0, Vec3::new(50.0, 0.0, 0.0), true), (4, 5, 0, 0, Vec3::Z * 10.0, true)],
            groups: vec![],
            got: vec![],
        }
    }

    #[test]
    fn corps_alarm_waits_half_a_second_and_skips_the_sender() {
        let mut w = world();
        let mut q = MessageQueue::default();
        assert_eq!(q.send(Some(1), Target::corps_alarm(3), Message::at(2, Vec3::ZERO, -1)), 0);
        for _ in 0..29 {
            q.update(1.0 / 60.0, &mut w);
        }
        assert!(w.got.is_empty());
        for _ in 0..3 {
            q.update(1.0 / 60.0, &mut w);
        }
        assert_eq!(w.got, vec![(2, 2), (3, 2)]);
        assert!(q.records.is_empty());
    }

    #[test]
    fn broadcast_reaches_other_corps_inside_the_cylinder() {
        let mut w = world();
        let mut q = MessageQueue::default();
        let mut t = Target::broadcast();
        t.delay = 0.0;
        q.send(Some(1), t, Message::around(2, Vec3::ZERO, 30.0, Vec3::ZERO));
        q.update(1.0 / 60.0, &mut w);
        // Member 3 is 50 m away; -1 receivers ends the record after one pass.
        assert_eq!(w.got, vec![(2, 2), (4, 2)]);
        assert!(q.records.is_empty());
    }

    #[test]
    fn direct_member_slot_stops_at_the_match() {
        let mut w = world();
        let mut q = MessageQueue::default();
        q.send(None, Target::direct(3, 0, 1), Message::at(0xA, Vec3::ZERO, 0));
        q.update(1.0 / 60.0, &mut w);
        assert_eq!(w.got, vec![(2, 0xA)]);
    }

    #[test]
    fn group_object_only_for_member_minus_one() {
        let mut w = world();
        w.groups.push((9, 3, 0));
        let mut q = MessageQueue::default();
        q.send(None, Target::direct(3, 0, -1), Message::at(1, Vec3::ZERO, 0));
        q.update(1.0 / 60.0, &mut w);
        assert_eq!(w.got, vec![(9, 1)]);
    }

    #[test]
    fn dead_sender_ends_a_checked_record() {
        let mut w = world();
        w.members[0].5 = false;
        let mut q = MessageQueue::default();
        let mut t = Target::corps_alarm(3);
        t.no_sender = false;
        t.delay = 0.0;
        q.send(Some(1), t, Message::at(1, Vec3::ZERO, -1));
        q.update(1.0 / 60.0, &mut w);
        assert!(w.got.is_empty() && q.records.is_empty());
    }

    #[test]
    fn duration_and_count_keep_a_record() {
        let mut w = world();
        let mut q = MessageQueue::default();
        let mut t = Target::direct(3, -1, -2);
        t.duration = 1.0;
        t.max_count = 5;
        q.send(None, t, Message::at(1, Vec3::ZERO, 0));
        q.update(1.0 / 60.0, &mut w);
        q.update(1.0 / 60.0, &mut w);
        // Three receivers once each (the bits), the record waits for five.
        assert_eq!(w.got.len(), 3);
        assert_eq!(q.records[0].taken, 3);
        assert_eq!(q.remove_sender(7), 0);
    }

    #[test]
    fn area_kinds() {
        let b = Area::Box { center: Vec3::ZERO, half: Vec3::ONE };
        assert!(b.contains(Vec3::ONE) && !b.contains(Vec3::new(1.1, 0.0, 0.0)));
        assert!(!Area::Sphere { center: Vec3::ZERO, radius: 1.0 }.contains(Vec3::X));
        let c = Area::Cylinder { base: Vec3::ZERO, radius: 2.0, height: 4.0 };
        assert!(c.contains(Vec3::new(1.0, 4.0, 0.0)) && !c.contains(Vec3::new(0.0, -0.1, 0.0)));
        assert!(!Area::Other(4).contains(Vec3::ZERO));
    }
}
