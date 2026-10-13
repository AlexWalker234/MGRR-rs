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
* **Text passes** (*exe*: `cMsgPrimWork`, render `0x00CCCCD0`,
  `fontshader.pso`): every message / string is drawn as **two glyph
  passes** from the draw data's two "effect" blocks (copied by
  `0x00CE4380`). Pass 0 sits at the node's shadow offset (the f32 pair
  `UidMessage::tail`, divided by the back buffer size in `0x00D1FCF0`, i.e.
  half a pixel each), pass 1 in place; a pass whose mode is 3 is skipped.
  The **mode** selects the font texture channel through the shader's
  per-vertex selector (`0x00FCE3C0`: 0 → (0,0,1) the thin fill in the
  texture's alpha, white; 1 → (0,1,0) the thick blurred outline in the
  colour channels, white; 2 → (1,0,0) the texture's own colours). The pass
  colour multiplies the node colours (the glyph vertex colours); `kind` is
  the blend (0 alpha, 1 additive, 2 reverse subtract; 3–5 other shaders,
  not ported). The prologue gauge's "RAIDEN": pass 0 subtracts blue
  (0.235, 0, 1) through the outline, pass 1 adds peach (0.98, 0.75, 0.61)
  through the fill: cream text with a dark edge, as in footage. Button
  icons (`0x8003`) are drawn once in their own colours.
* **Paragraph** of a message: the font variant at draw data `+0x24` (the
  prologue gauge's "RAIDEN" shows variant 1, font 8), else byte 0x36's.
* **Strings** (`cUIDrawString`): a MessCommon font (0 small, 6 big digits, 8
  medium), text set by code: the HUD's percentages, `:` and battle points.

## Screens

### Title (`title.rs`)

* **Logo**: `movie_ui/Title_Alpha.usm`, 136 frames at 30 fps.
  * The `@SFV` and `@ALP` MPEG-1 streams are decoded by `mgrr-movie` (pure
    Rust, `docs/movies.md`; 11-bit intra DC precision).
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
* **`title0001`** (`cTitleMenu`, init `0x009B4B30`, update `0x009B50A0`,
  re-implemented in `mgrr_ui::title::TitleMenu`):
  * Nine slots (table `0x016555F4`): slot 0 at the top (locator 90, text 91,
    overlay 92, y = 413) … slot 8 at the bottom (10 / 11 / 12, y = 629). A
    level's entries fill the lowest slots; the rest hide. Entry texts are
    messtitle labels `TITEL_SEL_xx` (event = `crc32(lowercase label)`).
  * **Levels** (from the save, `crate::save`):
    * 0 (`0x009A6590`): [CONTINUE] STORY [VR MISSIONS] [COLLECTION] OPTIONS
      [CUTSCENES] [CODECS] EXIT — CONTINUE with a checkpoint (`0x009C45B0`),
      VR MISSIONS with VR results or a checkpoint, CODECS once the story is
      cleared (`0x009C51B0(7, −1)`), CUTSCENES once the DLC stories are too;
    * 1 (`0x009A6BA0`, after STORY): [CHAPTER] NEW GAME [NEW GAME
      (JETSTREAM)] [NEW GAME (BLADE WOLF)] [CUSTOMIZE];
    * 2 (`0x009A6EE0`): EASY NORMAL HARD [VERY HARD] [REVENGEANCE] — VERY
      HARD after a clear on Normal / Hard, REVENGEANCE after Hard / Very Hard
      (`0x009C7D30` / `0x009C7DA0`); the cursor starts on NORMAL.
  * Cursor: starts on the top entry; up / down wrap; state 2 (focus out) on
    the old entry's text + overlay, state 1 (focus in) on the new one's,
    `core_se_sys_cursor`. Deciding: state 3 on the entry, 4 on the other
    locators, `core_se_sys_decide_l` (`_s` for VR MISSIONS, the difficulties
    and the questions); when state 4 has played the next level is built with
    every node at state 2's end pose (`0x00CE4DC0(2)`). Cancel: state 4 on
    every locator, `core_se_sys_cancel`, one level up (the cursor back on the
    entry decided there) or, from level 0, back to PRESS ANY KEY.
  * Questions (the message window, below): EXIT → "Exit game?" (0x0E); NEW
    GAME with story progress → "Starting a New Game will reset…" (0x2F);
    EASY → "Activate Easy Assist mode…" (0x28); then "Play Tutorial?" (0x0C;
    Blade Wolf skips it). A difficulty starts the game: `0x009C8990` (new
    game data) and the jump to `pa10` / `btl_01_start` (or `PEF3_START`, the
    VR tutorial, with YES — DEVIATION: not ported, R-00 starts).
  * NEW GAME plays the opening movie ev0000 (`crate::movie`) before
    `pa10`; CONTINUE jumps to the checkpoint (`0x00A4D650`) without it. OPTIONS, CHAPTER, VR
    MISSIONS, COLLECTION, CUSTOMIZE, CUTSCENES and CODECS lead to screens
    not ported yet (DEVIATION: back on the menu). Mouse hit tests
    (`0x00D0D3E0`) are not ported.
  * Our focused entry looks only slightly different (overlay drawn without
    its glitch strips).

### System message window (`messwin.rs`)

`cMessWindow` (`core0002`) opened by `cMessWindowCtrl::open` (`0x009AAC10`)
with a message index (labels `CORE_SYS_MES_xx`, table `0x0188EC60`: 0..35,
then 42, 45..58, 61..89) and a kind (yes/no, OK, yes/cancel). Setup
(`0x009AA670` case 0): layout states 1 + 5 / 2 + 5 / 7 + 5 by kind
(`0x00999D20`), locator 50 shown, the text on nodes 52 / 53, the frame
(locator 51) widened for text wider than 360 px (`(w/360 − 1)·0.5 + 1`) or
more than three lines (`(lines − 3)·0.25 + 1`), the buttons moved out. The
layout fades in / out by 0.1 a frame. Control (`0x00999FA0`): left / right
toggle YES / NO (state 5 then 1 / 0, or 7 / 6), decide closes
(`core_se_sys_decide_l` on YES, `_s` on NO), cancel moves to NO then closes
with `core_se_sys_cancel`; the result after the fade-out is 2 YES / 1 NO.
The cursor starts on YES except for messages 8 / 10. The backdrop node 91
(`cUIEx1000`, a quad sampling the frame, `0x00CEA020`) is not drawn.

### Pause and game over (`pause.rs`)

* **Pause** (`cPauseMenu`, `pause0002`; init `0x009A5060`, update
  `0x009B4730`, input `0x009A5400`): entries by type — RESUME (locator 10,
  highlight 11, normal 12), HELP (20), OPTIONS (30), TITLE (40), RESTART
  (70, moved 33 px below TITLE), CHAPTER (50), VR MISSIONS (60); story mode
  lists RESUME / HELP / OPTIONS / TITLE / RESTART. The cursor's entry plays
  state 0 on its two nodes, the others state 1 (`0x009940C0`); the
  description line (node 1, `PAUSE_MSG_xx`, `0x00994150`) replays state 5;
  state 4 is the glow loop; fade 0.066 a frame (`0x00CACF20`). Opening posts
  `bgm_Paused_Enter` + `core_se_sys_pause_in`, closing `bgm_Paused_Exit` +
  `core_se_sys_pause_out`. TITLE asks 0x25, RESTART 0x26 (YES → the
  action). HELP and OPTIONS are not ported (DEVIATION: the menu closes).
* **Game over** (`cGameOverNormalMenu`, `gameover0000`; init `0x00990D40`,
  update `0x009A2600`): RETRY (nodes 11..13) / TITLE (21..23); state 2 on
  the first entry at the start, then 0 focused / 1 not (`0x00990EC0`);
  `bgm_Mission_Failed_Enter2`; fade in by 0.066; TITLE asks 0x35.

### CHECKPOINT (`checkpoint.rs`)

`cCheckPointDispParts` (`core0011`, init `0x00CEAF00`, update
`0x00CEAF50`): a saved checkpoint in a story phase shows the parts and
plays state 2 (fade in), then state 0 (the text loop) for 180 frames, then
state 1 (fade out), then hides. `crate::save` requests it.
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
* **Title**: no 3D background; the timing of the start / menu phases is an
  assumption; the screens behind OPTIONS, CHAPTER, VR MISSIONS, COLLECTION,
  CUSTOMIZE, CUTSCENES and CODECS (`cOptionMenu` `0x009BF9E0`,
  `cSaveDataLoadMenu` `0x009BD760`, ...) are not ported.
* **Not ported HUD parts** (located): the combat log `cChainCombo` /
  `cChainComboParts` (`hud0039`, init `0x00D2A6E0`, update `0x00D2AC60`:
  "COMBAT LOG", hits / kills, with its own body lines to the target), the
  battle results `hud0040` ("COMBAT RESULTS": TIME, BP, ZANDATSU, LONGEST
  COMBO, KILLS, NO DAMAGE, rank), the ALERT / CAUTION counter
  (`hud0544` on `hud0512`, see below), the enemy log `cEnemyLog` (`hud0026`), the results
  screens `cResultDisp` (`ui_result`).
* **Masks** (`cUIDrawMask`, vtable `0x016B7884`, draw `0x00CFB4D0`; 2026-10-13, r00-fix): a mask with mode byte 0 != 0
  is a scissor rect (stored at `0x01DC2CF0..CFC`): x, y from the node matrix translation, w = `+0x18` x |row 0|,
  h = `+0x1C` x |row 1|, alignment `+0x10` / `+0x14` (1 = centre, 2 = right / bottom). The layout walk `0x00CF9000`
  gives the nodes after the mask, down to the first node shallower than it, state `0xB`, which `0x00CCBA80` /
  `0x00CCCCD0` turn into the scissor (`0x00F98510`); `mgrr-ui` `draw.rs` `MaskWalk` and the batches' `scissor`.
  Fixes the radar's map / grid lines drawn over the whole screen. Stencil masks (states 2/4/7/9 write, 5/10 test)
  are *not ported*: their writing children are skipped (`09-deviations.md`).
* **Hit areas** (`cUIDrawHit`) are not used. There is
  no input handling beyond the title window.

## Not found / open (2026-10-12, UI helper)

* Panel transparency (combat manual, combat log, battle results): cause was 3-/9-grid
  nodes with ext 501 drawn through `uicustomobjshader` (scanline grid alpha 0.74 / 0.09).
  `0x00CFB8E0` builds 3-grids with draw mode 0 only, so `draw.rs` ignores the strip for grids.
  Dev: `MGRR_CHAIN_TEST=hits,parts,kills` forces the combat log. The big HITS counter did
  not show in the capture (not investigated).
* Combat log HITS counter (fixed 2026-10-12): `0x00D2A6E0` does not hide id 1 (the hits row, slot
  `+0x90`), only ids 3/4/5/11/21/31/44/46/47/14/16/18/93/98; a hidden node hides its subtree
  (`0x00CF9000` skips deeper nodes), so hiding id 1 hid the big counter. `chain.rs` no longer hides it.
* Radar and ALERT counter (2026-10-12, second pass; ALERT logic ported in `ui/alert.rs`, not drawn yet).
  `cRadarMapManager` (`DAT_01BEA190`, ctor `0x00C54210`, update `0x00C46690` from `0x00CF68C0`) owns the
  `cRadarMap` ctrl at `+0xA0` (`0x00D32290`, ctor `0x00CD5EF0`, kind `0x37`, global `DAT_01DC1500`; vftable
  `0x016B8230`: setup `0x00D3E590`, update `0x00D43400`). Layout `hud0512` (origin (1094,144)); node slots use
  the id table `+0x86 + 2*id` (the earlier "160/194/195" were misread): ids 2, 4, 5, 7, 12, **80**, 97, 98.
  **The ALERT counter is `hud0544`**, the child layout on `hud0512` node id 80 (`+0xA8`; root (968,56):
  label messages ids 2 / 3 (`HUD_PIECE_12` "ALERT" / `HUD_PIECE_13` "CAUTION", messhud), 3-grid boxes ids 1 / 21,
  digit strings ids 11/12 (integer, slots `+0x128`/`+0x12C`) and 13/14 (hundredths, `+0x130`/`+0x134`)).
  Setup: `DAT_01DC2D70 == 0` hides id 97 (the radar root) and id 98 and the icons; ids 5 hidden / 7 shown; state 0.
  Id 80 shows while `+0x48` (radar shown, `0x00CBDBD0`) and not (boot state `+0x3C` < 6 with `+0x58`).
  **Feeding** (all from the alert director `0x00C49270` through `DAT_01BEA190+0xA0`): mode 2 and 4 call
  `0x00CBD9A0` (alert) every frame, mode 5 and `0x00C3CDF0(.., alt=1)` call `0x00CBD9F0` (caution), mode 2 -> 3
  calls `0x00CBDA10` (alert + countdown), modes 1/3 call `0x00CBDAD0(rate, meter)` (`+0x144` = rate x 60,
  `+0x140` = meter x 60: 99.99 x 60 = 5999.4), the flush to mode 0 calls `0x00CBD9C0(0)` (end). The director
  enters mode 2 from the soldier's level-4 entry `0x00A87550` (`0x00C3CCB0`) and mode 1 from the level-2 entry
  `0x00A87430` (`0x00C3CDF0(0,1)`), both only when `0x00C20560` (mode 2 or 4) is false. Display machine
  `0x00D3E950` (+ `0x00D02CD0` alert, `0x00D02F20` caution, `0x00CBDA30` end) and digits `0x00CD6290`
  (seconds = max(value/60, 0) truncated "%02d"; hundredths = trunc(frac x 100), ones digit re-rolled
  `0x00DDE2A0(0,9)` when the value is non-zero and the ones digit equals last frame's; at >= 5999.4 "99" ".99")
  are in `ui/alert.rs`. `0x00CE4DD0(n)` = `hud0512` state n finished; `0x00CDEEC0(n)` = play state n on every
  node the state lists; `0x00CDEF90(n,1)` the same with a flag (*not read*); `0x00CCDF90(node,1,3)` = message
  type-on reset (not colour). Red ALERT colour: not found (the `hud0544` curves are orange).
  **Director parameters**: `0x00C20290` is called only from `0x00AC2180` (`PlBaseDLC` init, players
  0x11400 / 0x11500; Raiden is `Pl0000`); the ctor `0x00C609A0` zeroes them, so for Raiden they stay 0 (rate =
  1/0 + 0.01: any countdown ends in one frame; the soldiers are dropped by the director, `docs/enemies.md`). **Radar map**: not a texture file; `0x00C46690` builds a top-down view
  (`0x00C2FD40`, yaw from the camera `DAT_01BEA630..648`) and copies the matrix into the object of
  `0x00A7C800` (vfuncs `+0x1C` on / `+0x20` off): a render of the scene into the radar (render-to-texture,
  *not ported*). The player's screen position minus (1094,144) goes to `+0x70`; `+0x84` = zoom `+0xAC`
  (2.0 -> 1.0 by 0.1 while `+0xA8`, else back to 1.8). Shown when `0x00C2EAF0` (gameplay gate) returns 1;
  the boot sequence `0x00D322E0` (states 0..11, "core_se_sys_map_on", parts kinds 4 / 5) or `DAT_01DC2D60`.
  **Drawn and wired (2026-10-12, third pass)**: `ui/radar.rs` loads `hud0512` (its locator id 80 instantiates `hud0544`),
  runs setup `0x00D3E590` (ids 5 / 97 / 98 hidden, 7 shown), the boot `0x00D322E0` (states 0..9; the map root blinks on,
  "core_se_sys_map_on", id 98 corner; the counter's id 80 shows from boot state 6) and `AlertDisplay`; the child plays its own
  states, `hud0512` its own (`0x00CDEEC0` does not recurse). Digits go to ids 11/12 and 13/14, the label message
  (`HUD_PIECE_12` / `13`, package `hud`) to ids 2 and 3. The **red** is not set by code: the layout's orange colours render red
  through the existing ext-501 draw path (checked against `alert_radar.png`: red box, dark digits, pale label; the label and
  its box pulse through state 6). Feed: `enemy/alert.rs` `AlertState` (a resource run at the start of `enemy_tick` over last
  tick's soldier levels): a soldier's level rise to 4 / to 2 is the entry `0x00A87550` / `0x00A87430` (also through group
  messages, as in the exe: the send flag only gates the corps message), `queries` ports the soldier queries (`+0x3C` level,
  0 for the dead via `0x00A85390`; battle = level 4 and the sight bit `+0x134` bit 25; calm = all level 1; alarm = a level-4
  soldier while not in modes 2/4; `+0x137` bit 0 is a *lock* (`0x00A82AC0`), clear normally, so `0x00A82EC0(4)` is false and
  `0x00C3CF00` is true), `HudCall`s go to `ui::update_hud`. With Raiden's zero parameters mode 2 holds "ALERT 99.99" while a
  soldier is in battle; once the last one is out of sight the countdown ends in one frame, but while a soldier is still at level 4
  the alarm query sends the director back to mode 2 (a soldier that refuses the drop, `0x00B321D0`, stays at 4), so ALERT stays until
  it is lowered; then a CAUTION "00.00" flash and the end.
  The gameplay gate `0x00C2EAF0` (2026-10-13, r00-fix, `ui::radar_phase_off`): needs Raiden (`DAT_01DC1490`), no event
  flags (`DAT_01BEA060 & 0x2000000` / `0x08000000` / `0x00800000`, `DAT_01BEA094 & 0x08000000`, `DAT_01BEA090` bit 6), no
  results screen (`DAT_01DC1308 == 0`, `DAT_01BE9F94 - 1 > 6`; the port uses `BattleResults::showing`) and, in phase `0xA15`
  (pa15), a sub-phase other than `btl_ray02_2_start` / `btl_ray02_2` / `btl_ray02_2_end` / `btl_ray02_3_start` / `btl_ray02_3`
  / `btl_ray02_3_end` (`0x00D45A70`). So the radar is hidden in RAY's second half and on the results, but shown in
  `btl_ray01` as in the exe. The UI-manager fields `+0xD48..D54` are set only by other phases and the BP display.
  *Inferred / not found*: the event-flag bits (taken as player active + HUD up + no movie), boot state 1's wait
  (3 frames), `0x00D466F0`'s `this` (taken false), `DAT_01BEA060 & 0x2000000` (false), the action-id branches
  (0x20040..0x21010, states R-00 soldiers do not enter), director parameters of Raiden (a loader other than `0x00C20290`
  was searched for: no writer of the static director at `0x01D64250 + 0x24..0x60` exists, only `0x00C20290`), the
  director's commands to soldiers (`0x00A87EA0`) are applied (`Soldier::director_command`; the return actions `0x20` / `0x21` are not ported), the label type-on, the
  boot effect parts (kinds 4/5), the map zoom `+0xAC` and the radar **map render** `0x00C46690` / `0x00C2FD40` (the square
  shows only the layout's overlays and frame), the icons `0x00D32910` and enemy markers. Original soldier queries:
  `0x00C3C970` (nearest), `0x00C3CA80`, `0x00C3CC30`, `0x00C3CF00`, `0x00C3CFE0`, `0x00C3D150`.
* **Radar map render, read (2026-10-12, fourth pass; not ported)**. The map is **not a scene render**: it is a flat
  mesh drawn through a dedicated perspective camera. Phase id `DAT_018b9174` P: `0x00C2E6A0` (map load, when P changes;
  0x138 -> 0x140, 0x520 -> 0x510; P & 0xff0 == 0 means no map) takes resource id `(P | 0xA000) << 4`, i.e. the file
  `ui/ui<P hex>0.dat` (`ui/uia100.dat` for R-00 phase 0xA10: **one mesh `uia100_0000`, 129 verts / 73 tris, material
  `cnm20_SxvXX`, vertex format Position/Uv/Normal/Tangent/Color, flat in the XZ plane**: a background quad at y = -1 over
  the whole world extent (x -701..1079, z -684..677) and the roads / blocks at y = -0.1). Other maps have per-area/floor
  meshes `ui%03x0_%02d%02d` (area, floor; `0x00C2ECA0` / `0x00C2EFA0` show the floor whose height range, from
  `radarmapinfo.bxm` in `core/coreui.dat` (phases 0x91, 0x128, 0x140, 0x210, 0x220, 0x410, 0x430, 0x458: rects with height
  bands), contains the player; Raiden's phase 0xA10 has none). `0x00C46540` creates the object (type `0xAF000`, name
  "RaderMap", `RadarMapObj`) at manager `+4`; its hidden/shown state is vfunc `+0x20` / `+0x1C` of `+4`'s `+0x3C`.
  Map scale `+0xB0` = 0.00015 (0.0004 for phase 0xA70); drawn scale `+0xB4` = `+0xB0` x zoom `+0xAC`. Base yaw `+0xB8`
  by phase: 0xA10 / 0xA15 / 0x710 / 0x510 = +pi/2, 0x220 / 0x2D0 / 0x310.. = -pi/2, 0xD30..0xD60 = pi, most others 0.
  `0x00C46690` each frame (map shown): yaw = `+0xB8`, or while `+0xC0` (= `DAT_01B77E44 == 0`, rotate with the camera) the
  game camera's heading `-(atan2(cam.x - target.x, cam.z - target.z) - pi/2)`; matrix `0x00C2FD40` (D3D row vectors):
  M = Scale(s) x BaseRot x RotY(yaw) read right to left as `v * RotY(yaw) * BaseRot * Scale`, BaseRot = RotZ(pi/2) x RotY(pi/2)
  (world X -> view up, world Z -> view right, world Y -> toward the camera: the map is seen from above), translation
  = (player pos x -1, 0, z -1) transformed by the rotation/scale part + the unprojection (`0x00D9FAB0`) of the screen point
  (1094, 144) x (screen width / 1920, height / 1080) through the radar camera (`DAT_01BEB1F0`, a `Hw::CameraProj`: aspect
  w / h, eye (0,0,10), target origin, up (0,1,0)) - this unprojected point's unit direction x -0.0001 is added too (the map
  sits just in front of the near plane) - plus a constant (pi/2, 0, pi/2) that the tracer showed as an initial vector
  (*unclear if it is really added*). The matrix is copied into the map object's matrix (+0x10, 64 bytes) and committed
  (`0x00A17A40`). The camera's FOV / near / far come from `Hw::CameraProj`'s ctor (*not read*). Icons (`0x00CD61A0`
  enemies, `0x00CD6210`, `0x00CD6250`) are placed by M x position, then projected through the same camera
  (`0x00D9FA80`) and the origin (1094, 144) x screen scale subtracted (the player icon is placed without M: its
  position `+0x90..` is already in camera space). The layout ids of the map pieces are in `core/core.dat`
  `uiRadarMap.bxm`: PlayerSymbol 0xA1000, Ground 0xA1001, Camera 0xA1002, Objective 0xA1004, ObjectivePeriphery
  0xA1005, Frame 0xA1006, Mask 0xA1008, EnemyPeriphery 0xA1012, EnemyFrustum 0xA1013, symbols (obj 0x20010 -> 0xA1010,
  0x20200 -> 0xA1011). Still to read before porting: the camera's projection parameters, the render state of the
  map object (material `cnm20_SxvXX` shader, vertex colours, the `Mask` clip), the 0xA10xxx layouts (Ground / Mask /
  icons, `cRadarMapBase` ctrl) and the enemy icon colours (`cRadarMapEnemy{L,M,S}IconParts`).
* **Radar map drawn (2026-10-12, fifth pass)**: `ui/radar_map.rs`. The radar camera `DAT_01BEB1F0` is the sub-camera
  `cCameraGame + 0x1020` (3 sub-cameras built by `0x00C12690` with the defaults of `0x00DA8390`: vertical FOV 0.87266463,
  near 0.1, far 10000, aspect 16:9); no other writer of its FOV / near / far exists, so those defaults hold (`0x00C1CFF0`
  per frame sets aspect = screen w / h, eye (0,0,10), target the origin, up +Y). The projection is D3DX RH
  (`0x00DDCCC0`: y scale cot(fov/2), x scale / aspect). `0x00C2FD40`'s point from (1094,144) is the near-plane point
  (depth 0), moved 0.0001 farther; the constant (pi/2,0,pi/2) is a dead initial value (the transform output overwrites it,
  *inferred*). Vertex colours of `uia100_0000`: background (0.055,0.153,0.173,0.8) y -1, roads (0.384,0.510,0.549,0.6)
  y -0.1, blocks (0.498,0.620,0.631,1.0) y 0; its material's pixel shader (`modelshadercnm20_sxvxx.pso`) is texture x
  vertex colour x `ambient_rate` x `prefogcolor_enhance` (alpha-test above 0.01, near-grey forced to grey); texture =
  `core.dtt` `pre_texture.wtb` id 1482990159 (flag 0x63, a 160-byte DDS). Rotation follows the game camera
  (`DAT_01B77E44` is 0 in the image). Drawn on the CPU into the 1280x720 UI pass under the layout, clipped to the 180 x 180
  `Mask` (id 3) around the anchor. *Inferred*: mask centred on the anchor; painter order by height. Not found / not
  ported: enemy icon colours and markers, the alerted zoom 1.0 (flag `+0xA8` of the manager unclear), `ambient_rate`'s
  value, orientation checked only by reasoning (forward = up).
`hud0045` is `cAttentionDisp`'s plate (`0x00D254F0`, parts `0x00D31D80`), not the counter.

## Combat results (`hud0040`)

The battle record and its scoring are in `crates/mgrr-game/src/results.rs` (exe map in
the module docs: `0x00C2C6E0` start, `0x00C1B430` per frame, `0x00C2C7D0` end,
`0x00C2B5F0` scoring against the common room's `battleresult.bxm`). `ResultSetDisp`
raises the display flag `DAT_01DC1308` for 360 frames (`0x00D334C0`); the panel is
`cResultDispParts` (`mgrr_ui::results`: init `0x00CF11C0`, update `0x00D32E60`, rows
`0x00D15CF0`, values `0x00CD7670`, bonuses `0x00CBE9D0`, numbers `0x00CA84A0` with the
narrow `#` for a leading 1). In the prologue (phases 0xA00..0xAFF) every bonus and
BATTLE POINTS show 0; the rank still comes from the bonuses. Not ported: the text
reveal effects, the frame lines from Raiden, the panel following Raiden (it sits at
the exe's fixed (660, 80) plus the record's `POS_X` / `POS_Y`). Dev:
`MGRR_RESULT_TEST=PA15_RAY01:173.25` shows the panel at the stage start.

## Pick-up marker (`ui/pickup.rs`, `hud0002`) *(exe)*

`cItemTargetCursor` (`0x00D30ED0` slot pass, `0x00CBB410` registration, parts `0x00D30E40`
factory 0x27, update `0x00D01450`): every item still lying (viscera: `0x0094D560`) registers
each frame; within 20 m of the camera it gets a `hud0002` part (ring `combo_01` 57x56 with two
`sign_14` brackets; name and count nodes hidden: count -1, name only with `DAT_01BEA090` bit 6,
setter not found). Scale `1.2 - min(distance * 0.05, 1) * 0.3`, moved 0.1 a frame; layout
state 0 appears, state 1 leaves; drawn only once the item has been drawn for 3 frames (the
exe's `+0x470` / `+0x488` of the item object, *inferred* as on screen) at its projected root.
The pick-up itself (touch → `0x005EC410`) has no hit-point condition in the exe (checked
`0x005EC410`, `0x00950420`, `0x0094D560`, `0x00BE8310`, `0x00B877B0`: gain is unconditional,
capped by the gauge); inventory items (`0x009544C0`) only check the possession count.
* **Radar enemy markers and zoom (2026-10-12, sixth pass)**: `ui/radar_icons.rs`, `ui/radar_map.rs` `ZoomState`.
  Markers: `0x00C46690` walks the object list (`+0x4C0` bit 0); enemies (`+0x4B0` & 0xF0000 = 0x20000, life `+0x870`)
  put their world position (y 0) through the map matrix and radar camera and register with `0x00CD61A0` by id: `0x20200` /
  `0x2020A` (RAY) the L part (`hud0517`, 5 slots), `0x20030` (Gekko) / `0x20080` the M part (`hud0516`, 10), the rest (soldiers)
  the S part (`hud0511`, 10); next free slot, more are dropped (`0x00CBDF80` / `0x00CBE1A0` / `0x00CBE3E0`). The parts
  (`cCustomObjCtrlManager`, factory kinds 0x3A / 0x3B / 0x3C, update `0x00CD6A70` / `0x00CD6C30` / `0x00CF1050`) clamp the point to the
  180 x 180 box round (1094, 144) (`0x00CBE040`: offset / max(|dx|, |dy|) / 90, so outside enemies sit on the box edge) and
  draw their layout there. Colours / size are the layouts' (S red dot + pulse ring, M dark red, L pink-red); **alert level does
  not recolour them**: the S part plays layout state 2 / 0 / 1 for `+0x814` (soldier level `+0x3C`) 1 / 4 / other when it changes,
  but the three states of `hud0511` have the same window. **Zoom**: not alert-driven. `0x00C46690` counts frames in which
  Raiden is in free run (vtable `+0x330`, action `0x47`) or action `0x7A` (`+0x334`); after 30 the flag `+0xA8` zooms 2.0 down to 1.0
  by 0.1 a frame; jump / fall (`+0x2664`) and aerial `0x5E` step < 4 (`+0x350`) only keep it while it ran last frame (latch
  `+0xBC`); released: 30 more frames, then back up by 0.1 to 1.8 only. The start value (ctor `0x00C54210`) is 2.0 and it stays
  2.0 until the first run (the old "1.8 at rest" was wrong). Wired: `RadarMarks` (filled in `enemy_tick`), `ZoomState` from
  `PlayerStatus.state` (`NinjaRun` leads, `Jump` / `Fall` / `AirAttack` sustain: *inferred*). *Inferred / not found*:
  `+0xA50` / `+0x870` tests (taken active and alive), draw order (markers over the map, under the layout).
* **Radar markers of neighbours (2026-10-13)**: checked against `0x00C46690` / `0x00CBE3E0` after a capture showed a
  soldier next to another without a marker. The exe has no position or duplicate-position test and no distance cull:
  every listed enemy (`+0x4C0` bit 0, `+0xA50` != 0, life `+0x870` != 0, not the armoured skip) is projected and offered
  to its part; the slot take is keyed by the object pointer (first free slot after the last slot already holding that
  object, so one object never takes two slots) and only the slot count (L 5, M / S 10) drops markers. The projection
  `0x00D9FA80` → `0x00DE5B60` never fails (a depth outside 0..1 gives the point (0, 0)). At the radar's zoom (2.0 / 1.8)
  one metre is about 2 px, so two soldiers a few metres apart draw the same `hud0511` dot on top of each other: what
  the capture showed is the game's behaviour, not a rewrite bug. The rewrite's assignment is now `enemy_slots` (tested:
  neighbours and same-position enemies each take a slot, 12 soldiers fill 10). Not ported: `0x00CD61A0` picks the part by
  `+0x4B4`, not `+0x4B0` (the rewrite uses the object id; same for the R-00 classes, *inferred*); the far-plane
  (0, 0) point; the per-slot level copy `+0x118` is refreshed for empty slots too.
* **Radar leftovers (2026-10-12, seventh pass)**: `ui/radar_icons.rs`, `radio/objective.rs`.
  **Objectives**: `Trigger::cActObjectivePosSet` (`0x00C80390`, already ported as the `0x75` action) marks a record of the
  table `0x01D60B70` (64 x 0x20 bytes: `ePos` x y z w, `eId`, `eRoom`, type `+0x18`, flags `+0x1C` bit 0 = shown), loaded from
  `<phase>_ObjectivePos.bxm` at the stage start (`0x00C2D9B0` -> `0x00C1C170`, root `ObjectiveList`); it sets "shown" when its second
  argument is 1 and writes the third as the type (`0x00C1C0D0` / `0x00C1BFF0`; an unknown id fails and leaves the type). Each
  frame `0x00C2D880` (from the main update `0x00A54490`, while `PlayerManager +0x28(0)` returns Raiden) hands the shown records in
  table order to the radar manager: type 1 to the second list (`0x00C1D2F0`, up to 10), every other type to the first (`0x00C1D240`).
  `0x00C46690` puts (x, 0, z) through the map matrix and radar camera and registers them (`0x00CD6210` first list, `0x00CD6250` second):
  the **first list is the "Dest" part** (`cRadarMapDestIconParts` `0x00CD6710`, kind 0x38, `hud0513`: yellow ring, pulse and dot)
  and the **second the "Free" part** (`0x00CD6920`, kind 0x39, `hud0514`: green). Both clamp to the 180 x 180 box like the enemy
  parts (`0x00CBDC80` / `0x00CBDE20`, same constants), 10 slots, layout state 0, never changed. R-00 data: `pa10` has the action once
  (trigger 43, after codec `pa10_009`: objective 0 at (111.9, 10.1, -2.0)), `pa15` twice (157 after `pa15_003`: objective 1 at
  (237.8, 11, -6.1); 302 at `waterway_start` hides it again); all type arguments are 0, so only the Dest part is ever fed.
  `DAT_01DC0EC8` is the "jamming display" flag: set only by `cActJammingDispStart` (`0x00C804E0`), cleared by `cJammingDisp`
  (`0x00CD5220`, `0x00D31200`), hides every part's markers; no R-00 phase has that action, so it is 0 (`RadarIcons::jamming`).
  **Armoured skip**: ids `0x20140` / `0x20142` / `0x20144` / `0x20160` with `+0x4A0` = 8 and `+0x618` = `0xC0000` get no marker
  (`RadarMark::skipped`); R-00's soldiers are `0x20140` / `0x20142` but their `SetType` is 0 / 1 / 4 / 7 and no code writes a literal
  8 to `+0x4A0`, so it cannot hit in R-00. **Action `0x7A`** (`Pl0000 +0x334`, `0x00B7E200`): the free-run strong attack. The
  free-run input `0x00C07A90` enters it (`0x00A8CAF0(0x7A)`, the only caller in the image) on a strong press when `+0x40CC` is set
  and `0x00B80980` is 0; its execute (`0x00B9D430`, table `0x00C054D4`) plays unit `0x4B` and leaves with `vtable +0x388(0)`.
  **No counterpart in the port** (a strong press in `Act::NinjaRun` enters the ordinary strong chain, exe action `0x51`, with unit
  `0x188`), so the zoom does not see it and none is invented; the zoom's "lead" stays `NinjaRun` only. Not ported: the `0x00CB7850` /
  `0x00CB8E60` companions of the radar registration (another manager, not the radar).
`hud0045` is `cAttentionDisp`'s plate (`0x00D254F0`, parts `0x00D31D80`), not the counter.

## Combat results (`hud0040`)

The battle record and its scoring are in `crates/mgrr-game/src/results.rs` (exe map in
the module docs: `0x00C2C6E0` start, `0x00C1B430` per frame, `0x00C2C7D0` end,
`0x00C2B5F0` scoring against the common room's `battleresult.bxm`). `ResultSetDisp`
raises the display flag `DAT_01DC1308` for 360 frames (`0x00D334C0`); the panel is
`cResultDispParts` (`mgrr_ui::results`: init `0x00CF11C0`, update `0x00D32E60`, rows
`0x00D15CF0`, values `0x00CD7670`, bonuses `0x00CBE9D0`, numbers `0x00CA84A0` with the
narrow `#` for a leading 1). In the prologue (phases 0xA00..0xAFF) every bonus and
BATTLE POINTS show 0; the rank still comes from the bonuses. Not ported: the text
reveal effects, the frame lines from Raiden, the panel following Raiden (it sits at
the exe's fixed (660, 80) plus the record's `POS_X` / `POS_Y`). Dev:
`MGRR_RESULT_TEST=PA15_RAY01:173.25` shows the panel at the stage start.

## Pick-up marker (`ui/pickup.rs`, `hud0002`) *(exe)*

`cItemTargetCursor` (`0x00D30ED0` slot pass, `0x00CBB410` registration, parts `0x00D30E40`
factory 0x27, update `0x00D01450`): every item still lying (viscera: `0x0094D560`) registers
each frame; within 20 m of the camera it gets a `hud0002` part (ring `combo_01` 57x56 with two
`sign_14` brackets; name and count nodes hidden: count -1, name only with `DAT_01BEA090` bit 6,
setter not found). Scale `1.2 - min(distance * 0.05, 1) * 0.3`, moved 0.1 a frame; layout
state 0 appears, state 1 leaves; drawn only once the item has been drawn for 3 frames (the
exe's `+0x470` / `+0x488` of the item object, *inferred* as on screen) at its projected root.
The pick-up itself (touch → `0x005EC410`) has no hit-point condition in the exe (checked
`0x005EC410`, `0x00950420`, `0x0094D560`, `0x00BE8310`, `0x00B877B0`: gain is unconditional,
capped by the gauge); inventory items (`0x009544C0`) only check the possession count.
* **Radar enemy markers and zoom (2026-10-12, sixth pass)**: `ui/radar_icons.rs`, `ui/radar_map.rs` `ZoomState`.
  Markers: `0x00C46690` walks the object list (`+0x4C0` bit 0); enemies (`+0x4B0` & 0xF0000 = 0x20000, life `+0x870`)
  put their world position (y 0) through the map matrix and radar camera and register with `0x00CD61A0` by id: `0x20200` /
  `0x2020A` (RAY) the L part (`hud0517`, 5 slots), `0x20030` (Gekko) / `0x20080` the M part (`hud0516`, 10), the rest (soldiers)
  the S part (`hud0511`, 10); next free slot, more are dropped (`0x00CBDF80` / `0x00CBE1A0` / `0x00CBE3E0`). The parts
  (`cCustomObjCtrlManager`, factory kinds 0x3A / 0x3B / 0x3C, update `0x00CD6A70` / `0x00CD6C30` / `0x00CF1050`) clamp the point to the
  180 x 180 box round (1094, 144) (`0x00CBE040`: offset / max(|dx|, |dy|) / 90, so outside enemies sit on the box edge) and
  draw their layout there. Colours / size are the layouts' (S red dot + pulse ring, M dark red, L pink-red); **alert level does
  not recolour them**: the S part plays layout state 2 / 0 / 1 for `+0x814` (soldier level `+0x3C`) 1 / 4 / other when it changes,
  but the three states of `hud0511` have the same window. **Zoom**: not alert-driven. `0x00C46690` counts frames in which
  Raiden is in free run (vtable `+0x330`, action `0x47`) or action `0x7A` (`+0x334`); after 30 the flag `+0xA8` zooms 2.0 down to 1.0
  by 0.1 a frame; jump / fall (`+0x2664`) and aerial `0x5E` step < 4 (`+0x350`) only keep it while it ran last frame (latch
  `+0xBC`); released: 30 more frames, then back up by 0.1 to 1.8 only. The start value (ctor `0x00C54210`) is 2.0 and it stays
  2.0 until the first run (the old "1.8 at rest" was wrong). Wired: `RadarMarks` (filled in `enemy_tick`), `ZoomState` from
  `PlayerStatus.state` (`NinjaRun` leads, `Jump` / `Fall` / `AirAttack` sustain: *inferred*). *Inferred / not found*: `+0xA50` /
  `+0x870` tests (taken active and alive), the armoured-id skip (`+0x4A0` = 8, action `0xC0000`), `DAT_01DC0EC8`, draw order
  (markers over the map, under the layout), action `0x7A` (free-run strong: `Act::FreeStrong`, leads the zoom), the Free / Dest parts
  (`0x00CD6210` / `0x00CD6250`, objectives).

## Enemy target reticle (`ui/enemy_target.rs`, `hud0021`) *(exe)*

Raiden's lock-on reticle is **`cEnemyTarget`** (vtable `0x016B7580`, ctor `0x00CB80B0`, made by
`0x00D3BDB0`'s owner `0x00D3BD70`; slot pass `0x00D433E0` → `0x00D3BDB0`), not `hud0523`.
* **Flags**: Raiden's upkeep `0x00B85D20` clears the lock parts' `+0x4C..+0x58` (`0x00C4D2F0`) and
  sets `+0x50` on the lock target `+0x129C`, `+0x54` on the forced target `+0x12A8`, `+0x58` on the
  attack target `+0x1290` (`0x00C4D350` / `0x00C4D3B0` / `0x00C4D410` set them by id, no callers).
* **Requests**: `cGameUIManager` update `0x00CF68C0` copies the active parts of `0x01BEB908`
  (`0x00C4E820`) into its `+0x20` list and calls `0x00CD3050` per part: enabled, owner shown
  (`+0x4C0` bit 0), kind `+0x4C` < 2 and one flag → a slot of 15 (`DAT_01DC03B8`, same owner + bone,
  else first free); lock raises `DAT_01DC08FC`, forced `DAT_01DC0900`. Kind 2 parts go to a second
  list of 30 (`DAT_01DC0340`, factory 0x17 parts, `0x00D3C080`; no R-00 kind-2 part).
* **Slot pass** `0x00D3BDB0`: unrequested slots drop their part (slot 0 keeps it); `0x00D2E320` makes
  a `cEnemyTargetParts` (factory 0x16 = `cEnemyTargetBase`, init `0x00D23B30`: `hud0021`, package
  `hud_white` when `DAT_01BEA090` bit 31 = prologue); fed with the part's point `0x00C15010` and state
  lock 2 > forced 3 > attack 1 (`0x00CD2FD0`..`0x00CD2FF0`), plus a gauge `+0x44 / +0x48` (writer not found).
* **Part** (`0x00CB7FE0`, `0x00CB7F00`, update `0x00CFF320`): projected point, scale
  `((1 − (clamp(d,5,30) − 5)/25) + 1)/2` from Raiden's distance, root tilt X `−(y−h/2)/(h/2)` and Y
  `1.5·(x−w/2)/(w/2)` rad; id 61 (ticks + red arcs) only in state 2, id 71 hidden, id 1 (gauge ring,
  arc id 2 = fraction × 3π/2) only with a gauge, id 3 message `HUD_PIECE_10` (state 2) / `HUD_PIECE_09`;
  to 1: hold state 0 + play 1; to 2 / 3: play 0; else hold 0. Drawn while fed and projected.
* **`hud0523`** (`cLockOnMarkerDisp`, init `0x00D252E0`, part `0x00D31520` kind 0x2B, update
  `0x00CEF720`): Raiden's bone 1, requested only by `0x00CD53E0` (no R-00 caller): the "enemy locking
  onto Raiden" warning. Unused in R-00.
* `cEnemyTargetDisp` (`0x00CB89A0`, kind 0x1F, `hud0044`, `0x00CD3E00` requests) and the other
  `0x00CF68C0` loop callees (`0x00CD35E0`, `0x00CD3BF0`, `0x00CD37C0`, `0x00CD3A70`, `0x00CD4720`) are
  other per-enemy displays, not traced.
