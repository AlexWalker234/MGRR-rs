# UI (`crates/mgrr-ui`, `mgrr-render::ui`)

Formats:
* `docs/formats/uid.md`: UID layouts and UVD atlases.
* `docs/formats/mcd.md`: messages and fonts.
* `docs/formats/usm.md`: movies (the title logo).
* `docs/formats/wta-wtp.md`: WTB textures.

```
UiLibrary
  ├─ load_package("hud_black")  ui/ui_hud_black[_us].dat + .dtt → UiPackage
  │                             (layouts by id, UVD atlas, MCD, WTB textures → UiPass)
  ├─ common                     core/coreui.dat MessCommon.mcd + coreui.dtt font sheet (codes 0x4000+)
  └─ banks                      ckmsg/ckmsg_<phase>_us.dat (radio / subtitle lines)

LayoutInstance(package, id)
  ├─ locator nodes → child instances (hud_black0022 → 5 × hud_black0021)
  ├─ play_state(i)   clocks of the nodes the state lists jump to [start, end] (looped or held)
  ├─ update(dt)      60 Hz ticks
  └─ evaluate        per node: world = parent · T · Rz·Ry·Rx · S, colour × parent colour,
                     visibility, channels 16–18 (text parameters)

draw::Builder  ─► UiDrawList (quads TL, TR, BL, BR; batches by texture + blend)
UiPass.draw    ─► 1280x720 layout space, scaled uniformly and centred on the target
```

## Exe map

| Address | What |
|---|---|
| `0x018B3A30` | UI DAT name table (index → `core`, `hud`, `hud_black`, …, `title`, `codec`) |
| `0x00CC9000` | layout load: member name `"%s%04x.uid"` |
| `0x00CC93B0` | package open: name from the table, then `<name>.uvd` + `<name>.wtb` (skipped for `chapter`, `nowloading` and two more) |
| `0x00D0CAB0` | UID node parser + draw-type factory |
| `0x00CC83E0` | curve evaluation per node (channel groups) |
| `0x00CC86D0` | channels 16–18 → message parameters |
| `0x00CABEC0`, `0x00CAC190` | keyed curve sample / loop wrap |
| `0x00CABFF0` | step curve |
| `0x00CAB9F0` | channel noise (random flicker) |
| `0x00CE5440`, `0x00CF9BF0` | image quad (UV rect, crop, size, alignment) |
| `0x00CFB8E0` | 3-/9-grid quads |
| `0x00CAF060` | per-vertex colours (gradient modes), vertex order |
| `0x00CCBA80` | primitive render (blend state from `cUIPrimWork+0x70`) |
| `0x00FCEC90` | texture mode → `uibaseshader.pso` c223 |
| `0x00CCABB0` | `cUIPrimWork` setup: matrix (+0x20), blend (+0x70), texture mode (+0xE0) |
| `0x00CE66F0` | `cUIDrawMessage` |
| `0x00CCEF90` | byte 0x34: animated text parameters |
| `0x00CB1C40`, `0x00CB1CD0` | message lookup by sequence / by event id |
| `0x00D1FCF0`, `0x00D1E780` | message → glyph quads; line layout |
| `0x00D11C90` | MCD text stream → glyph items (0x8001 space = font width, `0x00CB1B60`) |
| `0x00CB1440` | glyph quad |
| `0x00CCF210`, `0x00CE4450` | `cUIDrawString` (code-set text with a MessCommon font) |
| `0x00CB1F60` | MessCommon load (`core/coreui.dat`) |
| `0x018B5CB8` | `cUIEx<n>` extension factories |
| `0x016B741C` | `cUIEx0501` vtable (glitch strips: `0x00CCFAB0`, `0x00D29DF0`, `0x00D20740`) |
| `0x00D22B70` | `cDryCellGauge2Base`: player gauge, `hud_black0022` |
| `0x00D236C0` | `cEnemyEnergyGaugeBase`: boss gauge, `hud0022` |
| `0x00D23FA0` | `cEnergyGaugeWhiteRaidenBase`: prologue gauge, `hud_white0022` |
| `0x00D29A10` | `cCkMsgDisp`: radio subtitles, `core0006` |
| `0x009A71B0` | `cTitleStartBase`: `title0000` |
| `0x009A6420` | `cTitleMenuBase`: `title0001` |
| `0x009B50A0` | `cTitleMenu` update (vtable `0x016577F8`): cursor, focus states, decide / cancel, menu → phase jumps |
| `0x009A6590` | `cTitleMenu`: builds the entry list |
| `0x00CE4CE0` | play a state on one node object |
| `0x009A7220` | title start task (key press, start sound) |
| `0x009B6670` | title logo movie (`movie_ui/Title_Alpha.usm`) |

## Drawing

* **Space**: every layout is authored for 1280x720, y down. `UiPass` maps it to the
  target with one uniform scale, centred (bars for other aspect ratios).
* **Gamma**: D3D9 blends the UI in gamma space. The pass renders into a non-sRGB
  view (`view_formats`) of the sRGB frame, so texel colours, vertex colours and
  blending use the same 8-bit maths (DEVIATION, CLAUDE.md §9: an extra view
  instead of a gamma-space backbuffer).
* **Blend** per primitive:
  * 0 alpha (SRCALPHA, INVSRCALPHA);
  * 1 additive (SRCALPHA, ONE);
  * 2 reverse-subtract;
  * −1 opaque.

  Destination alpha is kept.
* **Texture mode** (`ui.wgsl`), applied before the vertex colour:
  * 0 RGBA;
  * 1 white, alpha = (r+g+b)/3;
  * 2 white, alpha = texture alpha.

  Colours are straight-alpha RGBA.
* **Gradients**: per-vertex colours from colour 1 / colour 2 by mode 1–4, with
  the mix at `+0x5C` pulling one colour toward the other.
* **Images**:
  * the UVD entry is searched in the node's own package first, then in every
    loaded package (`hud_black` uses `hud`'s `hud_parts_*`);
  * the crop is in texels; use-UV-size takes the size from the atlas;
  * then alignment, then the flips (bytes 4/5);
  * the screen flag gives a full-screen quad.
* **3-/9-grids**: the caps stay at texel size (the node scale is divided out),
  and the middle stretches. Gauges stretch a locator's x scale.
* **Messages**:
  * MCD message by event id (byte 0x35) or by sequence number;
  * paragraph variant from byte 0x36;
  * letter and line spacing come from the data, or from channels 16/17 when
    byte 0x34 is set;
  * alignment 0/1/2 (3 centres each line: subtitles).
* **Text effects** (outline or shadow, two per node): eight copies offset by
  `size` px in the effect colour, using the glyph alpha (mode 2), drawn before
  the glyphs.
* **Strings** (`cUIDrawString`): a MessCommon font, text set by code. Only the
  HUD's numbers use them, and those are hidden for now.

## Screens

### Title (`title.rs`)

* **Logo**: `movie_ui/Title_Alpha.usm`, 136 frames at 30 fps.
  * The `@SFV` and `@ALP` MPEG-1 streams are demuxed by `mgrr_formats::usm` and
    decoded by the ffmpeg executable (DEVIATION until subsystem 9).
  * The alpha is limited-range luma, remapped from 16–235 to 0–255.
  * Frames are cropped to the alpha bounding box, uploaded each frame and drawn
    over the full 1280x720 frame.
* **`title0000`** (`cTitleStart`):
  * "PRESS ANY KEY" is messtitle event `0x3A55EBD5` = seq 24, font 8. It is
    drawn by two message nodes:
    * id 12: white, with a cyan outline;
    * id 11: a teal gradient copy with extension 501, the glitch.
  * The letter spacing comes from channel 16 (byte 0x34): −8 when idle.
  * The copyright line is four `copylight` image layers: shadow, text and an
    additive glow.
  * State 0 is idle. State 1 is the key press: the spacing opens from −8 to
    800 px while the text fades, over 0.5 s.
  * We fade the text in for 0.3 s after the logo; the game's exact timing is
    not traced.
* **`title0001`** (`cTitleMenu`):
  * Nine slots: locator ids 10, 20, … 90 from the bottom (y = 629 up to 413),
    with the text at id + 1 and its glitch overlay (extension 501) at id + 2.
  * We fill the lowest eight, top to bottom, with messtitle seqs
    `[6, 5, 7, 10, 12, 9, 8, 28]`: CONTINUE, NEW GAME, CHAPTER, VR MISSIONS,
    CUSTOMIZE, COLLECTION, OPTIONS, EXIT.
  * messtitle also has STORY, DOWNLOAD, the DLC NEW GAME entries,
    difficulties, save slots and CUTSCENES / CODECS / CREDITS.
  * Cursor logic, as in `cTitleMenu`'s update (`0x009B50A0`; states are
    played per node by `0x00CE4CE0`):
    * the cursor starts on the top entry;
    * up / down wrap around; they play state 2 (focus out: text alpha
      1 → 0.7, overlay off) on the old entry's text and overlay nodes, state 1
      (focus in: overlay on) on the new one's, and post `core_se_sys_cursor`;
    * deciding plays state 3 (text spreads out and fades) on the entry and
      state 4 on the other slots' locators, with `core_se_sys_decide_l` / `_s`;
      cancel plays 4 on all slots, with `core_se_sys_cancel`;
    * states 0 and 5 are the idle and disabled (dark) poses.
  * The real list depends on the save and DLC and is built in code
    (`0x009A6590`; DEVIATION).
  * Our focused entry looks only slightly different (overlay drawn without
    its glitch strips).
* **Sound**:
  * `se_pf09_title_logo_thunder` when the logo starts (`core.bnk`);
  * `core_se_sys_title_start` on the key press;
  * BGM `bgm_pstart_pf09` from `phf/pf09.dat` (`BGM_pf09.bnk`), played by
    `mgrr-audio::music`.
* **Missing**: the 3D background (the rf04 sword model `0118` plus effects).
  The menu is drawn over black.

### HUD (`hud.rs`)

`PlayerHud` = `hud_black0022` (`cDryCellGauge2`), packages `hud`, `hud_black` and
`core`. Node ids:

| Node id | What |
|---|---|
| `0x63` | root locator at (256, 84) |
| `0x01` | "RAIDEN" label (messcore event `0x7EBB5493`) |
| `0x0b` | life bar locator; x scale 8.77 = full; layers `0x0c..0x0f` (`bar_01` 3-grids, orange, additive) |
| `0x15`, `0x16`, `0x17` | energy (fuel) bar layers; x scale 3.38 / 3.39 / 3.46 = full |
| `0x47..0x4b` | fuel cells (locators of `hud_black0021`), shown up to the cell count |
| `0x20` | "FC" label |
| `0x22`, `0x23` | "FULL" labels, shown when the bar and all five cells are full |
| `0x04`, `0x05`, `0x21`, `0x28`, `0x32`, `0x62` | numeric strings, BP row, pickup popup, markers — hidden |

* **States** (from the state table; meanings partly inferred):

  | State | Nodes | Use |
  |---|---|---|
  | 29 / 30 | `0x3c`, `0x5a` | normal / assist layout |
  | 7 | most nodes | idle |
  | 0 / 1 / 2 / 28 | the energy layers and the FC row | energy colour sets (normal / charged / ripper); we play 0 and 28 at start |
  | 16 | `0x63`, `0x0f` | damage: the whole gauge shakes for 0.2 s and the life layer flashes |
  | 3 / 4 | background panel `0x5d` | animate the panel; the demo plays 3 when a cell is gained |
  | 5 / 6 | the FC row and the cells | not used |
* **Bars**: the shown bars slide toward their values at 0.8 (life) and
  0.6 (energy) of the full bar per second. The values come from the caller
  (no player state yet: DEVIATION).
* **Other gauges**:
  * the boss gauge is `hud0022` (`cEnemyEnergyGauge`, bottom right);
  * the R-00 prologue really shows `hud_white0022`
    (`cEnergyGaugeWhiteRaiden`), not this one.

### Subtitles (`subtitle.rs`)

`cCkMsgDisp` uses `core0006.uid`: one message node (id 1) at (640, 592), with
alignment 3 (each line centred), letter spacing −1.5 and a dark outline. Its
message is 0, so code sets the text: a line of the phase's
`ckmsg/ckmsg_<phase>_us.dat`, chosen by sequence number. Those lines use
font 3 (11x39). State 0 fades the node in over 0.1 s (alpha curve).

Examples from `ckmsg_pa10`:
* label `pa10_0000` (event `crc32("pa10_0000")`) = seq 297, "Head to the
  limousine.";
* seq 5 = "Raiden, the limo is in trouble!".

Which radio script triggers which line is not traced, so the viewer schedules
the cues.

## Viewer and tools

```
mgrr-viewer --title                       # window: any key = press, Up/Down = menu, Esc quits
mgrr-viewer --title --press-at -1 --screenshot re/shots/t.png --anim-time 6.5
mgrr-viewer --title --record re/shots/t.mp4 --seconds 10 --press-at 7     # + title BGM / SFX
mgrr-viewer --ui hud_black:22 --ui-packages hud,core --ui-state 29,7,0 --screenshot re/shots/u.png --anim-time 1
mgrr-viewer --stage pa10 --hud            # HUD + subtitles over the stage (demo values)
  --hud-at "3.5:life=0.58,state=16"       # timed values: life, energy, cells, bp, state
  --subtitle-at 1.0:5:2.6                 # seconds:seq[:duration] from ckmsg_<phase>
mgrr-viewer --title --stage pa10 --hud --record x.mp4 --seconds 15 --title-seconds 8 --press-at 6
  # title → key press → fade to black → stage fades in with the HUD; title + stage audio
mgrr-tool uid ui/ui_hud_black.dat [hud_black0022.uid]   # layouts / one layout's nodes, curves, states
mgrr-tool mcd ckmsg/ckmsg_pa10_us.dat --filter limo     # messages decoded to text
mgrr-tool usm movie_ui/Title_Alpha.usm                  # streams, headers
mgrr-tool wtb ui/ui_title_us.dtt re/uitex               # UI textures → PNG
```

## Gaps

* **Glitch strips** (`cUIEx0501`, 61k nodes) are drawn whole and steady. Other
  extensions (2, 3, 500, 502, 1000, 1010) are ignored, and so is channel
  noise (`0x00CAB9F0`).
* **HUD numbers** (`cUIDrawString`) are hidden, because their offsets next to
  the labels are not traced. The BP row and pickups are hidden too.
* **Life bar** layers are additive, so they wash out over a bright sky. That is
  probably how the game looks, but it is not compared side by side.
* **Title**: no 3D background. The menu contents and the timing of the
  start / menu phases are assumptions. The logo depends on ffmpeg on PATH.
* **Masks and hit areas** (`cUIDrawMask`, `cUIDrawHit`) are not used. There is
  no input handling beyond the title window.
