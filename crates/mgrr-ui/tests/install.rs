//! mgrr-ui against the retail install (no GPU): layouts instantiate, atlas
//! references and fonts resolve, text lays out. `#[ignore]`d; run with
//! `cargo test -p mgrr-ui -- --include-ignored`.

use mgrr_formats::dat::Dat;
use mgrr_formats::mcd::Mcd;
use mgrr_formats::uid::UidDraw;
use mgrr_ui::hud::{HudStyle, PlayerHud};
use mgrr_ui::package::MessageBank;
use mgrr_ui::subtitle::Subtitles;
use mgrr_ui::text::{layout_paragraph, TextStyle};
use mgrr_ui::title::{Entry, MenuInput, TitlePhase, TitleScreen};
use mgrr_ui::{UiLibrary, UiPackage};
use mgrr_vfs::Vfs;

fn library(packages: &[&str]) -> (Vfs, UiLibrary) {
    let vfs = Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
    let mut lib = UiLibrary::empty();
    let d = vfs.read("core/coreui.dat").unwrap();
    lib.common = Mcd::parse(Dat::parse(&d).unwrap().get("MessCommon.mcd").unwrap()).unwrap();
    for p in packages {
        lib.packages.insert(p.to_string(), UiPackage::load(&vfs, p).unwrap());
    }
    (vfs, lib)
}

#[test]
#[ignore = "needs the retail game install"]
fn player_hud_atlas_resolves() {
    let (_, lib) = library(&mgrr_ui::hud::PACKAGES);
    for style in [HudStyle::Black, HudStyle::White] {
        let hud = PlayerHud::new(&lib, style).unwrap();
        let mut layouts = vec![&hud.layout];
        layouts.extend(hud.layout.children.values());
        let cells = hud.layout.children.values().filter(|c| c.package == "hud_black" && c.layout == 0x21).count();
        assert_eq!(cells, if style == HudStyle::Black { 5 } else { 0 }, "fuel cells of the {style:?} gauge");
        let (mut refs, mut found) = (0, 0);
        for l in layouts {
            let uid = l.uid(&lib);
            for n in &uid.nodes {
                let uv = match &n.draw {
                    UidDraw::Image(i) if i.uv != 0 => i.uv,
                    UidDraw::ThreeGrid(g) | UidDraw::NineGrid(g) => g.uv,
                    _ => continue,
                };
                refs += 1;
                if let Some(e) = lib.uv_entry(&l.package, uv) {
                    assert!(lib.packages.values().any(|p| p.textures.contains_key(&e.texture)), "texture of {}", e.name);
                    found += 1;
                }
            }
        }
        eprintln!("{style:?} gauge: {found}/{refs} atlas references resolved");
        // hud_white0022's red "ASSIST" box (`6dd955f6`) is in no atlas; it
        // stays hidden (state 0).
        assert!(found + 1 >= refs, "{style:?}: {found}/{refs}");
    }
    // The "RAIDEN" label is event 0x7EBB5493 of messcore.mcd; the prologue
    // gauge shows its font-8 paragraph (variant 1, draw data +0x24).
    let core = lib.package("core").unwrap().mcd.as_ref().unwrap();
    let raiden = core.message_by_event(0x7EBB_5493).unwrap();
    let white = lib.package("hud_white").unwrap().layout(0x22).unwrap();
    let UidDraw::Message(m) = &white.nodes[white.node_by_id(1).unwrap()].draw else { panic!("RAIDEN node") };
    assert_eq!(mgrr_ui::draw::paragraph(raiden, m).unwrap().font, 8);
    // Strip extension data: the cream scanline overlay has 8 rows, grid on.
    let overlay = &white.nodes[white.node_by_id(7).unwrap()];
    let p = mgrr_ui::strip::StripParams::of(overlay).unwrap();
    assert_eq!((p.ext, p.rows, p.grid), (501, 8, true));
    // The percentage reads "100.0%" at full life.
    let mut hud = PlayerHud::new(&lib, HudStyle::White).unwrap();
    hud.update(&lib, 1.0 / 60.0);
    let int = hud.layout.node(&lib, 4).unwrap();
    let dec = hud.layout.node(&lib, 5).unwrap();
    assert_eq!(hud.layout.overrides[int].text.as_deref(), Some("100"));
    assert_eq!(hud.layout.overrides[dec].text.as_deref(), Some(".0%"));
}

#[test]
#[ignore = "needs the retail game install"]
fn subtitle_and_title_text() {
    let (vfs, mut lib) = library(&["core", "title"]);
    lib.banks.insert("ckmsg_pa10".into(), MessageBank::load_ckmsg(&vfs, "pa10").unwrap());
    let bank = &lib.banks["ckmsg_pa10"];
    let msg = bank.mcd.message_by_seq(5).unwrap();
    let block = layout_paragraph(&bank.mcd, &lib.common, &msg.paragraphs[0], &TextStyle { spacing: -1.5, line_spacing: 0.0, align: [3, 1] });
    // "Raiden, the limo is in trouble!": 26 glyphs + 5 spaces.
    assert_eq!(block.glyphs.len(), 26);
    assert!(block.size[0] > 300.0 && block.size[0] < 900.0, "width {}", block.size[0]);
    assert!(block.glyphs.iter().all(|g| bank.textures.contains_key(&g.texture)));
    let subs = Subtitles::new(&lib, "ckmsg_pa10").unwrap();
    assert_eq!(subs.layout.clocks.len(), 1);
    let mut title = TitleScreen::new(&lib, None).unwrap();
    let uid = title.start.uid(&lib);
    let UidDraw::Message(m) = &uid.nodes[1].draw else { panic!("PRESS ANY KEY node") };
    let mcd = lib.package("title").unwrap().mcd.as_ref().unwrap();
    let press = mcd.message_by_event(m.message).unwrap();
    let block = layout_paragraph(mcd, &lib.common, &press.paragraphs[0], &TextStyle { spacing: m.spacing, line_spacing: 0.0, align: m.align });
    assert_eq!(block.glyphs.len(), 11);

    // Key press → menu (fresh save: STORY / OPTIONS / EXIT in the lowest
    // slots 6..8) with the cursor on STORY (text 31, overlay 32) in the
    // focus-in state; moving down plays focus-out on it.
    title.press(&lib);
    for _ in 0..60 {
        title.update(&lib, 1.0 / 60.0);
    }
    assert_eq!(title.phase, TitlePhase::Menu);
    let menu_uid = title.menu.layout.uid(&lib);
    let (focus_in, focus_out) = (menu_uid.state(1).unwrap().end, menu_uid.state(2).unwrap().end);
    let window_end = |t: &TitleScreen, id: u32| t.menu.layout.clocks[t.menu.layout.node(&lib, id).unwrap()].window.map(|w| w.1);
    assert_eq!(title.menu.cursor, 6);
    assert_eq!(title.menu.selected(), Some(Entry::Story));
    assert_eq!(window_end(&title, 31), Some(focus_in));
    assert_eq!(window_end(&title, 32), Some(focus_in));
    assert!(title.move_cursor(&lib, true));
    assert_eq!(title.menu.selected(), Some(Entry::Options));
    assert_eq!(window_end(&title, 31), Some(focus_out));
    assert_eq!(window_end(&title, 21), Some(focus_in));
    // Down from EXIT wraps to the top entry, up from the top to EXIT.
    title.move_cursor(&lib, true);
    title.move_cursor(&lib, true);
    assert_eq!(title.menu.selected(), Some(Entry::Story));
    title.move_cursor(&lib, false);
    assert_eq!(title.menu.selected(), Some(Entry::Exit));
    // EXIT asks "Exit game?"; NO closes the window after its fade-out.
    let decide = MenuInput { decide: true, ..Default::default() };
    title.update_with(&lib, 1.0 / 60.0, decide);
    assert!(title.menu.window.is_some());
    for _ in 0..12 {
        title.update(&lib, 1.0 / 60.0);
    }
    title.update_with(&lib, 1.0 / 60.0, MenuInput { right: true, ..Default::default() });
    title.update_with(&lib, 1.0 / 60.0, decide);
    for _ in 0..14 {
        title.update(&lib, 1.0 / 60.0);
    }
    assert!(title.menu.window.is_none() && title.menu.idle());
    // STORY → NEW GAME → the difficulties with the cursor on NORMAL.
    title.move_cursor(&lib, true);
    title.update_with(&lib, 1.0 / 60.0, decide);
    for _ in 0..40 {
        title.update(&lib, 1.0 / 60.0);
    }
    assert_eq!(title.menu.selected(), Some(Entry::NewGame));
    title.update_with(&lib, 1.0 / 60.0, decide);
    for _ in 0..40 {
        title.update(&lib, 1.0 / 60.0);
    }
    assert_eq!(title.menu.selected(), Some(Entry::Normal));
}
