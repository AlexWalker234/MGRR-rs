//! UI layouts (`.uid`, "UI data"): the node trees behind every 2D screen —
//! title, HUD, menus, subtitles. One `ui/ui_<name>[_us].dat` holds the
//! layouts `<name><id %04x>.uid` plus the atlas (`.uvd`) and messages
//! (`.mcd`); the textures are WTBs in the matching `.dtt`.
//!
//! ```text
//! header (0x24)
//!   0x00 u32 node count      0x04 u32 id-table count  0x08 u32 state count
//!   0x0C u32 extra count     0x10 u32 → nodes         0x14 u32 → id table
//!   0x18 u32 → states        0x1C u32 → extra (u32s)  0x20 f32 frame time (1/60)
//! node (0x1B0)
//!   0x00 f32[3] position   0x0C f32[3] rotation (rad)   0x18 f32[3] scale
//!   0x24 f32[4] colour     0x34 f32[4] colour 2 (gradient end)
//!   0x44 i32 parent (-1 root)   0x48 u32 id (state/code addressing)
//!   0x4C u32 visible   0x50 u32 depth in the tree   0x54 u32 ?
//!   0x58 u32 gradient mode (0 flat, 1/2 vertical, 3/4 horizontal)   0x5C f32 gradient mix
//!   0x60 u32[4][3] channel groups (pos, rot, scale, colour): (?, animated, noise mode)
//!   0x90 16 × (f32 duration, u32 steps, f32 amplitude, u32 flags): random noise per channel
//!   0x190 u32 draw type   0x194 u32 layer   0x198 u32 extension id (cUIEx<id>)
//!   0x19C u32 curve count 0x1A0 u32 → draw data   0x1A4 u32 → extension data
//!   0x1A8 u32 → curves (0x20 each)   0x1AC u32 → step curve
//! ```
//! Offsets are from the file start. Draw types (`cUIDraw*` in the exe,
//! factory `0x00D0CAB0`): 0 locator (sub-layout), 1 image, 2 nine-grid,
//! 3 message (MCD text), 4 string (code-set text), 5 mask, 8 three-grid,
//! 9 hit area. Animation: a node's curves are evaluated at the layout time;
//! a *state* is a time window `[start, end]` of that timeline (`0x00CC83E0`,
//! curve sampling `0x00CABEC0`). See `docs/formats/uid.md`.

use crate::error::{slice, Error, Result};
use byteorder::{ByteOrder, LittleEndian as LE};

pub const NODE_SIZE: usize = 0x1B0;

/// One keyframe curve driving a node channel.
///
/// Channels: 0–2 position, 3–5 rotation, 6–7 scale x/y, 8–11 colour RGBA,
/// 12–15 colour 2 RGBA, 16–18 draw-specific parameters (message letter
/// spacing, ...).
#[derive(Debug, Clone, PartialEq)]
pub struct UidCurve {
    pub channel: u32,
    /// value = key * step + base
    pub base: f32,
    pub step: f32,
    pub start: f32,
    pub end: f32,
    /// Times outside [start, end] wrap into it.
    pub looped: bool,
    /// (time in seconds, quantised value)
    pub keys: Vec<(f32, u16)>,
}

impl UidCurve {
    fn value(&self, k: u16) -> f32 {
        k as f32 * self.step + self.base
    }

    /// Value at layout time `t` (`0x00CAC190` time wrap + `0x00CABEC0`
    /// linear interpolation, clamped to the first / last key).
    pub fn sample(&self, t: f32) -> Option<f32> {
        let t = wrap_time(t, self.start, self.end, self.looped);
        let (first, last) = (self.keys.first()?, self.keys.last()?);
        if t <= first.0 {
            return Some(self.value(first.1));
        }
        if t >= last.0 {
            return Some(self.value(last.1));
        }
        let i = self.keys.partition_point(|k| k.0 <= t).max(1);
        let (a, b) = (self.keys[i - 1], self.keys[i]);
        let f = (t - a.0) / (b.0 - a.0).max(1e-9);
        let (va, vb) = (self.value(a.1), self.value(b.1));
        Some(va + (vb - va) * f)
    }
}

/// `0x00CAC190`: maps `t` into `[start, end]` when the curve loops.
pub fn wrap_time(t: f32, start: f32, end: f32, looped: bool) -> f32 {
    if !looped || end <= start || (t >= start && t <= end) {
        return t;
    }
    start + (t - start).rem_euclid(end - start)
}

/// Step curve (`node+0x1AC`, `0x00CABFF0`): the value of the last key at or
/// before `t`.
#[derive(Debug, Clone, PartialEq)]
pub struct UidStepCurve {
    pub start: f32,
    pub end: f32,
    pub looped: bool,
    pub keys: Vec<(f32, f32)>,
}

impl UidStepCurve {
    pub fn sample(&self, t: f32) -> Option<f32> {
        let t = wrap_time(t, self.start, self.end, self.looped);
        let mut v = self.keys.first()?.1;
        for &(kt, kv) in &self.keys {
            if kt <= t {
                v = kv;
            } else {
                break;
            }
        }
        Some(v)
    }
}

/// Random per-channel flicker (`0x00CAB9F0`): `steps` new random offsets of
/// up to `amplitude` over `duration` seconds.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct UidNoise {
    pub duration: f32,
    pub steps: u32,
    pub amplitude: f32,
    pub flags: u32,
}

impl UidNoise {
    pub fn is_active(&self) -> bool {
        self.duration > 0.0 && self.steps > 0 && self.amplitude > 0.0
    }
}

/// A reference to another layout (`cUIDrawLocator`): `name` is a UI DAT
/// name (`hud_black`), `uid` the layout id (`hud_black0021.uid` = 0x21).
#[derive(Debug, Clone, PartialEq)]
pub struct UidLocator {
    pub layout: String,
    pub uid: u32,
    /// Passed to the sub-layout on creation (state to start in).
    pub param: u32,
}

/// `cUIDrawImage` (0x3C bytes, parsed by `0x00CF9B00`).
#[derive(Debug, Clone, PartialEq)]
pub struct UidImage {
    /// Quad size in layout pixels (ignored when `use_uv_size`).
    pub size: [f32; 2],
    /// 0 = node at the left/top edge, 1 = centred, 2 = right/bottom edge.
    pub align: [u32; 2],
    /// 0 alpha blend, 1 additive, 2 subtractive (`0x00CCBA80`).
    pub blend: u32,
    /// Texture interpretation (`0x00FCEC90`): 0 RGBA, 1 white with the
    /// texture's luminance as alpha, 2 white with the texture's alpha.
    pub tex_mode: u32,
    /// 1 = full-screen quad (`0x00CF9DF0`).
    pub screen: u32,
    /// WTB texture id (= UVD texture id).
    pub texture: u32,
    /// UVD entry id.
    pub uv: u32,
    /// Quad size = the UV rectangle's size.
    pub use_uv_size: bool,
    pub bytes: [u8; 8],
    /// Texels cropped from the UV rect: left, top, right, bottom.
    pub crop: [f32; 4],
}

impl UidImage {
    pub fn flip_u(&self) -> bool {
        self.bytes[4] != 0
    }
    pub fn flip_v(&self) -> bool {
        self.bytes[5] != 0
    }
}

/// `cUIDraw3Grid` (0x2C bytes, `0x00CFB800`) and `cUIDraw9Grid` (0x30
/// bytes, `0x00CFAF70`): a texture rect sliced into fixed-size caps and a
/// stretched middle.
#[derive(Debug, Clone, PartialEq)]
pub struct UidGrid {
    pub size: [f32; 2],
    /// Cap size in texels (x for 3-grids; x and y for 9-grids).
    pub border: [f32; 2],
    pub align: [u32; 2],
    pub blend: u32,
    pub tex_mode: u32,
    pub texture: u32,
    pub uv: u32,
    pub flag: u32,
    pub bytes: [u8; 4],
}

/// One of the two glyph passes of a text node (`+0x34` / `+0x50` blocks of
/// the message object, copied to `cMsgPrimWork +0xA8` / `+0xC4` by
/// `0x00CE4380` and drawn by `0x00CCCCD0`): pass 0 at the node's shadow
/// offset (`tail`), pass 1 in place; each in `color` × the glyph's vertex
/// colour with blend `kind`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct UidTextEffect {
    /// `mode != 3` (the pass is drawn).
    pub enabled: bool,
    /// `+0xA8`: 3 = pass skipped.
    pub mode: u32,
    /// Blend: 0 alpha, 1 additive, 2 reverse subtract (3..5 other shaders).
    pub kind: u32,
    pub size: u16,
    pub color: [f32; 4],
}

/// `cUIDrawMessage` (0x74 bytes, `0x00CE66F0`): one MCD message.
#[derive(Debug, Clone, PartialEq)]
pub struct UidMessage {
    pub box_size: [f32; 2],
    /// 0 left/top, 1 centre, 2 right/bottom.
    pub align: [u32; 2],
    /// UI DAT whose MCD holds the message (`title` → `messtitle.mcd`).
    pub layout: String,
    /// Event id (`crc32(label) & 0x7FFFFFFF`) with `by_event`, else the
    /// message's sequence number. 0 = set by code.
    pub message: u32,
    pub param: u32,
    /// Letter spacing in pixels added after every glyph and space (animated
    /// by channel 16).
    pub spacing: f32,
    /// Added to each line's height (channel 17).
    pub line_spacing: f32,
    pub extra: f32,
    /// Byte 0x34: channels 16–18 drive spacing / line spacing / extra
    /// (`0x00CCEF90`).
    pub animate_params: bool,
    /// Byte 0x35: `message` is an event id (`0x00CB1CD0`), else a sequence
    /// number (`0x00CB1C40`).
    pub by_event: bool,
    /// Bytes 0x36 (paragraph / font variant, as we read it), 0x37.
    pub bytes: [u8; 2],
    pub effects: [UidTextEffect; 2],
    pub tail: [u32; 2],
}

/// `cUIDrawString` (0x60 bytes, `0x00CCF210`): text set by game code
/// (numbers) drawn with a MessCommon font.
#[derive(Debug, Clone, PartialEq)]
pub struct UidText {
    pub box_size: [f32; 2],
    pub align: [u32; 2],
    pub spacing: f32,
    pub unknown: [u32; 2],
    /// MCD font id (0, 6 or 8 in MessCommon).
    pub font: u32,
    pub bytes: [u8; 4],
    pub effects: [UidTextEffect; 2],
    pub tail: [u32; 2],
}

#[derive(Debug, Clone, PartialEq)]
pub enum UidDraw {
    /// A grouping node without data.
    None,
    Locator(UidLocator),
    Image(UidImage),
    NineGrid(UidGrid),
    Message(UidMessage),
    Text(UidText),
    ThreeGrid(UidGrid),
    /// `cUIDrawMask` (0x14 bytes).
    Mask { mode: [i8; 3], values: [u32; 4] },
    /// `cUIDrawHit` (0x20 bytes): an input area.
    Hit([u32; 8]),
}

impl UidDraw {
    pub fn kind_name(&self) -> &'static str {
        match self {
            UidDraw::None => "locator",
            UidDraw::Locator(_) => "locator",
            UidDraw::Image(_) => "image",
            UidDraw::NineGrid(_) => "9grid",
            UidDraw::Message(_) => "message",
            UidDraw::Text(_) => "string",
            UidDraw::ThreeGrid(_) => "3grid",
            UidDraw::Mask { .. } => "mask",
            UidDraw::Hit(_) => "hit",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UidNode {
    pub position: [f32; 3],
    pub rotation: [f32; 3],
    pub scale: [f32; 3],
    pub color: [f32; 4],
    pub color2: [f32; 4],
    pub parent: i32,
    pub id: u32,
    pub visible: bool,
    pub depth: u32,
    pub unknown_54: u32,
    pub gradient: u32,
    pub gradient_mix: f32,
    pub channel_groups: [[u32; 3]; 4],
    pub noise: [UidNoise; 16],
    pub draw_type: u32,
    pub layer: u32,
    /// `cUIEx<id>` extension (1, 2, 3, 500, 501, 502, 1000, 1010) and the
    /// offset of its data.
    pub extension: u32,
    pub extension_offset: u32,
    /// The first 8 words of the extension data (zeros without one). For
    /// `cUIEx0003` / `cUIEx0501` (`0x00CCF8F0` / `0x00CCFAB0`): strip count,
    /// interval (frames), chance (%), no-grid flag, red offset (texels, i32),
    /// ?, small / large jitter amplitude (f32).
    pub extension_data: [u32; 8],
    pub draw: UidDraw,
    pub curves: Vec<UidCurve>,
    pub step_curve: Option<UidStepCurve>,
}

impl UidNode {
    /// Whether channel `ch`'s group is animated (`0x00CC83E0` checks
    /// `node+0x64/0x70/0x7C/0x88`).
    pub fn channel_enabled(&self, ch: u32) -> bool {
        let g = match ch {
            0..=2 => 0,
            3..=5 => 1,
            6..=7 => 2,
            8..=15 => 3,
            _ => return true,
        };
        self.channel_groups[g][1] != 0
    }
}

/// A named time window of the layout's timeline that game code plays
/// (`0x40` bytes): e.g. "appear", "idle", "flash".
#[derive(Debug, Clone, PartialEq)]
pub struct UidState {
    pub index: u32,
    pub start: f32,
    pub end: f32,
    pub looped: bool,
    /// Ids (`UidNode::id`) of the nodes the state animates.
    pub nodes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Uid {
    pub frame_time: f32,
    pub nodes: Vec<UidNode>,
    /// (node id, node index).
    pub ids: Vec<(u32, u32)>,
    pub states: Vec<UidState>,
    pub extra: Vec<u32>,
}

fn f32s<const N: usize>(b: &[u8], o: usize) -> [f32; N] {
    std::array::from_fn(|i| LE::read_f32(&b[o + 4 * i..]))
}

fn u32s<const N: usize>(b: &[u8], o: usize) -> [u32; N] {
    std::array::from_fn(|i| LE::read_u32(&b[o + 4 * i..]))
}

fn cstr(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).into_owned()
}

fn effect(mode: u32, kind: u32, size: u16, color: [f32; 4]) -> UidTextEffect {
    UidTextEffect { enabled: mode != 3, mode, kind, size, color }
}

/// The shadow pass offset of a text node (`tail`, f32 pixels: `+0x2C` /
/// `+0x30` of the message object, `0x00D1FCF0`).
pub fn shadow_offset(tail: [u32; 2]) -> [f32; 2] {
    [f32::from_bits(tail[0]), f32::from_bits(tail[1])]
}

impl Uid {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let h = slice(data, 0, 0x1C)?;
        // An older header without the extra table (0x1C bytes: three counts,
        // three offsets, frame time) survives in ui_test's test0100.uid.
        let old = LE::read_u32(&h[0xC..]) == 0x1C && LE::read_u32(&h[0x10..]) == 0;
        let (count, id_count, state_count, extra_count, nodes_off, ids_off, states_off, extra_off, frame_time) = if old {
            let [c, i, s, no, io, so] = u32s::<6>(h, 0);
            (c, i, s, 0, no, io, so, 0, LE::read_f32(&h[0x18..]))
        } else {
            let h = slice(data, 0, 0x24)?;
            let [c, i, s, e, no, io, so, eo] = u32s::<8>(h, 0);
            (c, i, s, e, no, io, so, eo, LE::read_f32(&h[0x20..]))
        };
        if count > 0x4000 || id_count > 0x4000 || state_count > 0x1000 || extra_count > 0x1000 {
            return Err(Error::Invalid(format!("UID: implausible counts {count}/{id_count}/{state_count}/{extra_count}")));
        }
        let table = slice(data, nodes_off as usize, count as usize * NODE_SIZE)?;
        let mut nodes = Vec::with_capacity(count as usize);
        for raw in table.as_chunks::<NODE_SIZE>().0 {
            nodes.push(Self::parse_node(data, raw)?);
        }
        for (i, n) in nodes.iter().enumerate() {
            if n.parent >= count as i32 || n.parent < -1 || n.parent == i as i32 {
                return Err(Error::Invalid(format!("UID: node {i} has parent {}", n.parent)));
            }
        }
        let ids = slice(data, ids_off as usize, id_count as usize * 8)?
            .as_chunks::<8>()
            .0
            .iter()
            .map(|e| (LE::read_u32(e), LE::read_u32(&e[4..])))
            .collect();
        let states = slice(data, states_off as usize, state_count as usize * 0x40)?
            .as_chunks::<0x40>()
            .0
            .iter()
            .map(|s| UidState {
                index: LE::read_u32(s),
                start: LE::read_f32(&s[4..]),
                end: LE::read_f32(&s[8..]),
                looped: LE::read_u32(&s[0xC..]) != 0,
                nodes: s[0x10..].iter().copied().take_while(|&b| b != 0xFF).collect(),
            })
            .collect();
        let extra = if extra_count == 0 {
            Vec::new()
        } else {
            slice(data, extra_off as usize, extra_count as usize * 4)?.as_chunks::<4>().0.iter().map(|b| LE::read_u32(b)).collect()
        };
        Ok(Uid { frame_time, nodes, ids, states, extra })
    }

    fn parse_node(data: &[u8], r: &[u8]) -> Result<UidNode> {
        let groups: [u32; 12] = u32s(r, 0x60);
        let noise = std::array::from_fn(|i| {
            let o = 0x90 + 0x10 * i;
            UidNoise {
                duration: LE::read_f32(&r[o..]),
                steps: LE::read_u32(&r[o + 4..]),
                amplitude: LE::read_f32(&r[o + 8..]),
                flags: LE::read_u32(&r[o + 12..]),
            }
        });
        let [draw_type, layer, extension, curve_count, draw_off, ext_off, curves_off, step_off] = u32s::<8>(r, 0x190);
        let draw = Self::parse_draw(data, draw_type, draw_off as usize)?;
        let mut curves = Vec::new();
        if curves_off != 0 {
            if curve_count > 64 {
                return Err(Error::Invalid(format!("UID: {curve_count} curves")));
            }
            let recs = slice(data, curves_off as usize, curve_count as usize * 0x20)?;
            for c in recs.as_chunks::<0x20>().0 {
                let keys_off = LE::read_u32(c) as usize;
                let n = LE::read_u32(&c[4..]) as usize;
                if n > 0x10000 {
                    return Err(Error::Invalid(format!("UID: curve with {n} keys")));
                }
                let raw = if keys_off == 0 { &[][..] } else { slice(data, keys_off, n * 8)? };
                let keys = raw.as_chunks::<8>().0.iter().map(|k| (LE::read_f32(k), LE::read_u16(&k[4..]))).collect();
                curves.push(UidCurve {
                    channel: LE::read_u32(&c[8..]),
                    base: LE::read_f32(&c[0xC..]),
                    step: LE::read_f32(&c[0x10..]),
                    start: LE::read_f32(&c[0x14..]),
                    end: LE::read_f32(&c[0x18..]),
                    looped: LE::read_u32(&c[0x1C..]) != 0,
                    keys,
                });
            }
        }
        let step_curve = if step_off == 0 {
            None
        } else {
            let s = slice(data, step_off as usize, 0x14)?;
            let n = LE::read_u32(&s[4..]) as usize;
            if n > 0x10000 {
                return Err(Error::Invalid(format!("UID: step curve with {n} keys")));
            }
            let raw = slice(data, LE::read_u32(s) as usize, n * 8)?;
            Some(UidStepCurve {
                start: LE::read_f32(&s[8..]),
                end: LE::read_f32(&s[0xC..]),
                looped: LE::read_u32(&s[0x10..]) != 0,
                keys: raw.as_chunks::<8>().0.iter().map(|k| (LE::read_f32(k), LE::read_f32(&k[4..]))).collect(),
            })
        };
        if ext_off as usize > data.len() {
            return Err(Error::Eof(ext_off as usize));
        }
        let mut extension_data = [0u32; 8];
        if extension != 0 && ext_off != 0 {
            for (i, w) in extension_data.iter_mut().enumerate() {
                let o = ext_off as usize + 4 * i;
                if o + 4 <= data.len() {
                    *w = LE::read_u32(&data[o..]);
                }
            }
        }
        Ok(UidNode {
            position: f32s(r, 0),
            rotation: f32s(r, 0xC),
            scale: f32s(r, 0x18),
            color: f32s(r, 0x24),
            color2: f32s(r, 0x34),
            parent: LE::read_i32(&r[0x44..]),
            id: LE::read_u32(&r[0x48..]),
            visible: LE::read_u32(&r[0x4C..]) != 0,
            depth: LE::read_u32(&r[0x50..]),
            unknown_54: LE::read_u32(&r[0x54..]),
            gradient: LE::read_u32(&r[0x58..]),
            gradient_mix: LE::read_f32(&r[0x5C..]),
            channel_groups: [
                [groups[0], groups[1], groups[2]],
                [groups[3], groups[4], groups[5]],
                [groups[6], groups[7], groups[8]],
                [groups[9], groups[10], groups[11]],
            ],
            noise,
            draw_type,
            layer,
            extension,
            extension_offset: ext_off,
            extension_data,
            draw,
            curves,
            step_curve,
        })
    }

    fn parse_draw(data: &[u8], kind: u32, off: usize) -> Result<UidDraw> {
        if off == 0 {
            return Ok(UidDraw::None);
        }
        let size = match kind {
            0 => 0x18,
            1 => 0x3C,
            2 => 0x30,
            3 => 0x74,
            4 => 0x60,
            5 => 0x14,
            8 => 0x2C,
            9 => 0x20,
            _ => return Err(Error::Invalid(format!("UID: unknown draw type {kind}"))),
        };
        let d = slice(data, off, size)?;
        let u = |i: usize| LE::read_u32(&d[4 * i..]);
        let f = |i: usize| LE::read_f32(&d[4 * i..]);
        Ok(match kind {
            0 => UidDraw::Locator(UidLocator { layout: cstr(&d[..0x10]), uid: u(4), param: u(5) }),
            1 => UidDraw::Image(UidImage {
                size: [f(0), f(1)],
                align: [u(2), u(3)],
                blend: u(4),
                tex_mode: u(5),
                screen: u(6),
                texture: u(7),
                uv: u(8),
                use_uv_size: d[0x24] != 0,
                bytes: d[0x24..0x2C].try_into().unwrap(),
                crop: [f(0xB), f(0xC), f(0xD), f(0xE)],
            }),
            2 => UidDraw::NineGrid(UidGrid {
                size: [f(0), f(1)],
                border: [f(2), f(3)],
                align: [u(4), u(5)],
                blend: u(6),
                tex_mode: u(7),
                texture: u(8),
                uv: u(9),
                flag: u(10),
                bytes: d[0x2C..0x30].try_into().unwrap(),
            }),
            3 => UidDraw::Message(UidMessage {
                box_size: [f(0), f(1)],
                align: [u(2), u(3)],
                layout: cstr(&d[0x10..0x20]),
                message: u(8),
                param: u(9),
                spacing: f(10),
                line_spacing: f(11),
                extra: f(12),
                animate_params: d[0x34] != 0,
                by_event: d[0x35] != 0,
                bytes: [d[0x36], d[0x37]],
                effects: [
                    effect(u(0xE), u(0x10), LE::read_u16(&d[0x68..]), [f(0x12), f(0x13), f(0x14), f(0x15)]),
                    effect(u(0xF), u(0x11), LE::read_u16(&d[0x6A..]), [f(0x16), f(0x17), f(0x18), f(0x19)]),
                ],
                tail: [u(0x1B), u(0x1C)],
            }),
            4 => UidDraw::Text(UidText {
                box_size: [f(0), f(1)],
                align: [u(2), u(3)],
                spacing: f(4),
                unknown: [u(5), u(6)],
                font: u(7),
                bytes: d[0x20..0x24].try_into().unwrap(),
                effects: [
                    effect(u(9), u(0xB), LE::read_u16(&d[0x54..]), [f(0xD), f(0xE), f(0xF), f(0x10)]),
                    effect(u(0xA), u(0xC), LE::read_u16(&d[0x56..]), [f(0x11), f(0x12), f(0x13), f(0x14)]),
                ],
                tail: [u(0x16), u(0x17)],
            }),
            5 => UidDraw::Mask { mode: [d[0] as i8, d[1] as i8, d[2] as i8], values: [u(1), u(2), u(3), u(4)] },
            8 => UidDraw::ThreeGrid(UidGrid {
                size: [f(0), f(1)],
                border: [f(2), 0.0],
                align: [u(3), u(4)],
                blend: u(5),
                tex_mode: u(6),
                texture: u(7),
                uv: u(8),
                flag: u(9),
                bytes: d[0x28..0x2C].try_into().unwrap(),
            }),
            _ => UidDraw::Hit(u32s(d, 0)),
        })
    }

    /// Index of the node with id `id` (via the id table).
    pub fn node_by_id(&self, id: u32) -> Option<usize> {
        self.ids.iter().find(|e| e.0 == id).map(|e| e.1 as usize).filter(|&i| i < self.nodes.len())
    }

    pub fn state(&self, index: u32) -> Option<&UidState> {
        self.states.iter().find(|s| s.index == index)
    }

    /// Latest curve key time (the layout timeline's length).
    pub fn duration(&self) -> f32 {
        let curves = self.nodes.iter().flat_map(|n| &n.curves).flat_map(|c| c.keys.last().map(|k| k.0));
        let states = self.states.iter().map(|s| s.end);
        curves.chain(states).fold(0.0, f32::max)
    }
}

/// `<name><id>.uid` member name of a layout id (`%04x`, as `0x00CC9000`).
pub fn member_name(dat_name: &str, id: u32) -> String {
    format!("{dat_name}{id:04x}.uid")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(data: &mut [u8], at: usize, parent: i32, draw_type: u32, draw_off: u32) {
        let r = &mut data[at..at + NODE_SIZE];
        LE::write_f32(&mut r[0..], 640.0);
        LE::write_f32(&mut r[4..], 360.0);
        for i in 0..3 {
            LE::write_f32(&mut r[0x18 + 4 * i..], 1.0);
        }
        for i in 0..8 {
            LE::write_f32(&mut r[0x24 + 4 * i..], 1.0);
        }
        LE::write_i32(&mut r[0x44..], parent);
        LE::write_u32(&mut r[0x4C..], 1);
        LE::write_u32(&mut r[0x190..], draw_type);
        LE::write_u32(&mut r[0x1A0..], draw_off);
    }

    #[test]
    fn two_nodes_with_image_and_curve() {
        let img = 0x24 + 2 * NODE_SIZE;
        let curves = img + 0x3C;
        let keys = curves + 0x20;
        let states = keys + 16;
        let mut d = vec![0u8; states + 0x40];
        LE::write_u32(&mut d[0..], 2);
        LE::write_u32(&mut d[8..], 1);
        LE::write_u32(&mut d[0x10..], 0x24);
        LE::write_u32(&mut d[0x18..], states as u32);
        LE::write_f32(&mut d[0x20..], 1.0 / 60.0);
        node(&mut d, 0x24, -1, 0, 0);
        node(&mut d, 0x24 + NODE_SIZE, 0, 1, img as u32);
        let n1 = 0x24 + NODE_SIZE;
        LE::write_u32(&mut d[n1 + 0x88..], 1); // colour channels animated
        LE::write_u32(&mut d[n1 + 0x19C..], 1);
        LE::write_u32(&mut d[n1 + 0x1A8..], curves as u32);
        LE::write_f32(&mut d[img..], 64.0);
        LE::write_f32(&mut d[img + 4..], 32.0);
        LE::write_u32(&mut d[img + 8..], 1);
        LE::write_u32(&mut d[img + 0x1C..], 0xABCD);
        LE::write_u32(&mut d[curves..], keys as u32);
        LE::write_u32(&mut d[curves + 4..], 2);
        LE::write_u32(&mut d[curves + 8..], 11);
        LE::write_f32(&mut d[curves + 0x10..], 1.0 / 65535.0);
        LE::write_f32(&mut d[keys..], 0.0);
        LE::write_u16(&mut d[keys + 4..], 0);
        LE::write_f32(&mut d[keys + 8..], 1.0);
        LE::write_u16(&mut d[keys + 12..], 65535);
        LE::write_u32(&mut d[states..], 3);
        LE::write_f32(&mut d[states + 8..], 1.0);
        d[states + 0x10] = 7;
        d[states + 0x11] = 0xFF;
        let u = Uid::parse(&d).unwrap();
        assert_eq!(u.nodes.len(), 2);
        assert_eq!(u.nodes[1].parent, 0);
        let UidDraw::Image(i) = &u.nodes[1].draw else { panic!("not an image") };
        assert_eq!(i.size, [64.0, 32.0]);
        assert_eq!(i.align, [1, 0]);
        assert_eq!(i.texture, 0xABCD);
        let c = &u.nodes[1].curves[0];
        assert!((c.sample(0.5).unwrap() - 0.5).abs() < 1e-4);
        assert_eq!(c.sample(-1.0), Some(0.0));
        assert!((c.sample(2.0).unwrap() - 1.0).abs() < 1e-6);
        assert!(u.nodes[1].channel_enabled(11));
        assert!(!u.nodes[1].channel_enabled(0));
        assert_eq!(u.states[0].index, 3);
        assert_eq!(u.states[0].nodes, vec![7]);
        assert_eq!(member_name("hud", 0x22), "hud0022.uid");
    }

    #[test]
    fn wrap() {
        assert_eq!(wrap_time(0.5, 0.0, 1.0, false), 0.5);
        assert!((wrap_time(1.25, 0.0, 1.0, true) - 0.25).abs() < 1e-6);
        assert!((wrap_time(2.5, 1.0, 2.0, true) - 1.5).abs() < 1e-6);
    }
}
