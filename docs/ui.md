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
| `0x00D3AD30`, `0x00D426F0` | `cDryCellGauge2` init (node ids from the layout's id table `+0x86 + 2·id`, `":"` strings) / update (boot-up blink sequence, `0x00D2CFE0` batteries → FC state `HUD_PIECE_37..40`, colour states 0/1/2) |
| `0x00D13D50` | black gauge percentage: nodes 6/7 `"%d"`, 8/9 `".%d%"`, decimal locator 5 at `(max ratio − 1)·280 + 200`, integer locator 4 left of it |
| `0x00D236C0` | `cEnemyEnergyGaugeBase`: boss gauge, `hud0022` |
| `0x00D23FA0` | `cEnergyGaugeWhiteRaidenBase`: prologue gauge, `hud_white0022` (UI DAT 4) |
| `0x00D3C4E0`, `0x00D3C7D0` | `cEnergyGaugeWhiteRaiden` init (state 7, nodes 1/13/97/98 visibility) / update (boot-up blink, `0x00D24020`) |
| `0x00D24020` | white life: slide `max(|shown − life|·0.2, 0.5)` per frame; bar node 14 x scale `0.009 + 0.991·ratio`; lost part node 13 (x = bar·240 − 1.5, width = old − bar, states 12 / 13 after 30 frames) |
| `0x00D14440` | white percentage: node 4 `"%d"` right-aligned at `+0xCC` − width(node 5), node 5 `".%d%"` (0.1 % shown for a sliver) |
| `0x00CCF8F0`, `0x00CCFAB0` | `cUIEx0003` / `cUIEx0501` setup from the extension data (rows, interval, chance, grid flag, red offset, amplitudes) |
| `0x00CB4810`, `0x00CB48A0` | strip offsets (game LCG `0x01DD0814`) / update (lerp over the interval) |
| `0x00CE8060`, `0x00CE8F90`, `0x00D20740` | strip geometry: images (ext 3), images (0501: draw mode 5 or 7), text (`cMsgPrimWorkStrip`, ≤ 3 rows) |
| `0x00CCBA80` (draw modes) | prim `+0x0C`: 0 `uibaseshader`, 1 overlay, 5 `uicustomobjshader`, 6 its black-alpha variant, 7 `uicustomobjlightshader`, 8 its black-alpha variant; blend `+0x70` 3–6 pick overlay / dodge / screen / black-alpha shaders |
| `0x00D0D500` | UI shader setup (`uibaseshader`, `uioverlayshader`, `uidodgeshader`, `uiscreenshader`, `uiblackalphashader`, `uigaussshader`, `uipunchthrough`, `uicolorslideshader`, `uicustomobj*`) |
| `0x00FCF010` | `g_GridScale` (c71) = back buffer size / grid texture size; grid texture `0x01DC2D08` = `core/coreui.dtt` `grid_tex_01.wtb` (freed with `img_b` / `img_c` by `0x00D385C0`), point-sampled, repeating |
| `0x00D29A10` | `cCkMsgDisp`: radio subtitles, `core0006` |
| `0x00CE3040` → `0x00CE2DB0` | subtitle of a radio line (MCD event of the line id, page timing over the line's length) |
| `0x00D212D0`, `0x00D2B2D0` | `cCodecRealTimeDispParts`: the radio face window `hud0016` (states, name plate, face SE) |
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
* **Programs** (`mgrr_render::ui::UiProgram`, the game's draw modes): ordinary
  primitives use `uibaseshader.pso`; `cUIEx0501` nodes use
  `uicustomobjshader.pso` (the red channel sampled at the UV + the node's red
  offset, each channel weighted by its sample's alpha, the alpha × the 8×8
  `grid_tex_01.wtb` tiled per **screen pixel** — the HUD's 2-pixel scanlines)
  or, with the extension's no-grid flag, `uicustomobjlightshader.pso`. The game
  crate draws with these shaders **translated from the install**
  (`mgrr-game/src/ui/render.rs`; our vertex stage feeds them the `.vso`'s
  varyings); `ui.wgsl` (viewer, `--standin-shaders`) mirrors their maths.
* **Strips** (`strip.rs`, `cUIEx0003` / `cUIEx0501`): the node's quad cut into
  rows that shift sideways (new random targets every `interval` frames, the
  large amplitude with `chance` %); all vertices take the first corner's
  colour. Text nodes cut each glyph into at most 3 rows.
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
  the glyphs. The effect's `kind` field (message `+0x40` / `+0x44`, string
  `+0x2C` / `+0x30`) is its **blend** (0 alpha, 1 additive, 2 subtract). A
  subtracted outline removes the complement of its colour (inferred: the
  prologue gauge's (0.235, 0, 1) then gives the dark brown edge of gameplay
  footage).
* **Paragraph** of a message: the font variant at draw data `+0x24` (the
  prologue gauge's "RAIDEN" shows variant 1, font 8), else byte 0x36's.
* **Strings** (`cUIDrawString`): a MessCommon font (0 small, 6 big digits, 8
  medium), text set by code: the HUD's percentages, `:` and battle points.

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

`PlayerHud` draws one of two gauges (`HudStyle`), packages `hud`, `hud_black`,
`hud_white` and `core`. The game picks the class by player category
(`docs/re/player.md`): **the prologue (R-00) shows `cEnergyGaugeWhiteRaiden`
(`hud_white0022`), every later chapter `cDryCellGauge2` (`hud_black0022`)**;
`mgrr --hud-style white|black` overrides. Both were compared with 1080p
gameplay footage (R-00 and R-01 PC walkthroughs; frames not stored).

**White gauge** (`hud_white0022`, node ids):

| Node id | What |
|---|---|
| 99 | root locator (256, 95) |
| 97 | the gauge (states 6 then 5 fade it in; the game blinks it in first, `0x00D3C7D0`) |
| 6 | dark panel: `hud_w_hp_02` × 1.2, subtract (0.17, 0.14, 0.28), `cUIEx0003` |
| 7 | cream scanlines: the same box, alpha blend (0.95, 0.88, 0.45), `cUIEx0501` (8 rows, grid) |
| 8 | `hud_w_hp_01`, subtract (0.20, 0.31, 0.47) |
| 1 | "RAIDEN" (messcore `0x7EBB5493`; paragraph variant 1 = font 8; × 0.6; subtracted outline) |
| 4, 5 | "100" and ".0%" (MessCommon font 0, right-aligned at x 260 / 251) |
| 14 → 15, 16 | life bar: `hud_w_hp_03` 3-grids, subtract blue (0501, grid) + additive (0.86, 0.47, 0.35); x scale `0.009 + 0.991·ratio` |
| 11 → 13 → two 3-grids | lost life: subtract cyan + additive orange (0501); x = bar · 240 − 1.5, width old − bar; states 12 / 13 |
| 60, 61, 62 | "ASSIST" box (state 0 hides it) |
| 98 | an icon the game hides at init |

No Blade Mode meter: the prologue has none.

**Black gauge** (`hud_black0022`, node ids):

| Node id | What |
|---|---|
| 99 | root locator (256, 84) |
| 1 | "RAIDEN" (messcore `0x7EBB5493`) |
| 4 → 6, 7 / 5 → 8, 9 | percentage: integer (font 6, × 0.8) and decimal (× 0.6); 7 and 9 are 0501 copies with a 2-texel red offset; decimal locator at x 200, integer locator right-aligned against it |
| 11 → 12..15 | life bar (`bar_01` 3-grids, additive orange, 0501 grid; 13 is the red lost part); x scale 8.8 = full |
| 21, 22, 23 | energy bar (`cell_01` / `cell_02`, cyan, 0501); x scale 3.4 / 3.5 = full |
| 71..75 | fuel cells (`hud_black0021` via locators), shown up to the cell count |
| 93 | cyan glow (`bg_01`) behind the energy bar when every battery is full (state 3) |
| 31, 32, 33, 34 | marker (`cell_03`), `FC`, `:` and the state FULL / MID / LOW / EMPTY (`HUD_PIECE_37..40`); 35, the red copy, hidden |
| 41, 42, 43, 44 | marker, `BP`, `:` and the battle points (font 8, 0501) |
| 46, 50, 60, 98 | BP gain popup, item row, "ASSIST", an icon: hidden |

Each row part starts where the previous one's pen ends (its width plus its
letter spacing); a half-cell space follows the colon.

* **States**: 29 / 30 assist off / on (30 moves the gauge down 23 px), 7 idle,
  0 / 1 / 2 energy colours (MID / LOW / EMPTY, `0x00D2CFE0`: fewer than two
  charged batteries → LOW / EMPTY), 28 at start, 3 the glow, 16 the damage
  shake (the demo plays it on a hit).
* **Values** come from the caller (DEVIATION: no player state yet; `--hud-at`
  scripts life / energy / cells / BP). The white life slides as the game's
  (`0x00D24020`, in units of a 1000-point bar); the black bars slide at 0.6
  of the bar per second.
* The boss gauge is `hud0022` (`cEnemyEnergyGauge`, bottom right) after the
  prologue and `hud_white0023` (`cEnemyEnergyGaugePrologue`) in R-00; the low-life
  redout (`hud0005` / `hud0018`), the combat manual (`hud0004`), gauge boot-ups and
  battery states: `docs/screen.md`.

### Subtitles (`subtitle.rs`)

`cCkMsgDisp` uses `core0006.uid`: one message node (id 1) at (640, 592), with
alignment 3 (each line centred), letter spacing −1.5 and a dark outline. Its
message is 0, so code sets the text: a line of the phase's
`ckmsg/ckmsg_<phase>_us.dat`. Those lines use font 3 (11x39). State 0 fades
the node in over 0.1 s (alpha curve).

The radio (`docs/radio.md`) picks the message by **event**: the line id of
the codec step (`S0003000_121010`), hashed `crc32(lowercase) & 0x7FFFFFFF`,
is the MCD event (`Subtitles::set_line(Some(event))`, drawn through
`MessageSource::BankEvent`). The viewer's `--subtitle-at` cues pick by
sequence number (seq 5 of `ckmsg_pa10` = "Raiden, the limo is in trouble!")
and win over a radio line. In play mode the game has no scripted cues; the
subtitles come from the radio only.

### Radio face window (`radio.rs`)

`hud0016` (package `hud`, `cCodecRealTimeDispParts`): the box at (163, 414)
with a subtracted dark panel and the scanline grid, the face (node 10,
extension **500**: a 3D model drawn into the UI — we draw a texture set
through `NodeOverride::texture`, the face camera's render target), the name
plate (node 1, `messcore` `HUD_CHARA_NAME_S_00xx`), the corner marker. States
0 open, 1 close, 2 hold. `RadioWindow` runs the exe's sequence: the face
blinks in (two 12-frame blinks, shown while `(frame & 3) < 2`), state 0 with
`core_se_sys_radio_face_on`, 30 frames, a 12-frame blink of the whole window,
then state 2; closing plays state 1 with `core_se_sys_radio_face_off`.
`update` returns the sound effect to post.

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

* **Strips** (`cUIEx0003` / `0501`) follow the exe's data, random generator
  and shaders, but the jitter timing is not compared frame by frame. Other
  extensions (2, 502, 1000, 1010) are ignored. Channel noise (`0x00CAB9F0`) is
  drawn: a new random offset per channel every `duration / steps` (stepping
  inferred). `0x8003 n` button icons are drawn from the `core` atlas (pad icons). Extension 500 (3D model) draws only a texture the caller
  sets (the radio face).
* **Radio**: subtitle paging of long lines (`0x00CE2DB0`) is not done; the
  codec call menu (`codec` package, `cCodecMenu`) is not implemented.
* **HUD**: the gauges' boot-up blink sequences (`0x00D3C7D0` cases 0–8) are
  a plain fade; the item row, BP gain popup and pickups are hidden; SOP / EXP
  rows are not decoded. Over a bright sky our white panel reads a little
  lighter than in footage. Text outline colours for subtract effects are
  inferred (complement colour).
* **Title**: no 3D background. The menu contents and the timing of the
  start / menu phases are assumptions. The logo depends on ffmpeg on PATH.
* **Masks and hit areas** (`cUIDrawMask`, `cUIDrawHit`) are not used. There is
  no input handling beyond the title window.
