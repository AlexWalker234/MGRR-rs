//! mgrr-ui against the retail install (no GPU): layouts instantiate, atlas
//! references and fonts resolve, text lays out. `#[ignore]`d; run with
//! `cargo test -p mgrr-ui -- --include-ignored`.

use mgrr_formats::dat::Dat;
use mgrr_formats::mcd::Mcd;
use mgrr_formats::uid::UidDraw;
use mgrr_ui::hud::PlayerHud;
use mgrr_ui::package::MessageBank;
use mgrr_ui::subtitle::Subtitles;
use mgrr_ui::text::{layout_paragraph, TextStyle};
use mgrr_ui::title::{TitlePhase, TitleScreen};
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
    let hud = PlayerHud::new(&lib).unwrap();
    let mut layouts = vec![&hud.layout];
    layouts.extend(hud.layout.children.values());
    let cells = hud.layout.children.values().filter(|c| c.package == "hud_black" && c.layout == 0x21).count();
    assert_eq!(cells, 5, "five fuel cells");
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
    eprintln!("player HUD: {found}/{refs} atlas references resolved");
    assert_eq!(found, refs);
    // The "RAIDEN" label is event 0x7EBB5493 of messcore.mcd.
    let core = lib.package("core").unwrap().mcd.as_ref().unwrap();
    assert!(core.message_by_event(0x7EBB_5493).is_some());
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

    // Key press → menu with the cursor on the top entry (slot 80: text 81,
    // overlay 82) in the focus-in state; moving down plays focus-out on it.
    title.press(&lib);
    for _ in 0..60 {
        title.update(&lib, 1.0 / 60.0);
    }
    assert_eq!(title.phase, TitlePhase::Menu);
    let menu_uid = title.menu.uid(&lib);
    let (focus_in, focus_out) = (menu_uid.state(1).unwrap().end, menu_uid.state(2).unwrap().end);
    let window_end = |t: &TitleScreen, id: u32| t.menu.clocks[t.menu.node(&lib, id).unwrap()].window.map(|w| w.1);
    assert_eq!(title.selected, 0);
    assert_eq!(window_end(&title, 81), Some(focus_in));
    assert_eq!(window_end(&title, 82), Some(focus_in));
    assert!(title.move_cursor(&lib, true));
    assert_eq!(title.selected, 1);
    assert_eq!(window_end(&title, 81), Some(focus_out));
    assert_eq!(window_end(&title, 71), Some(focus_in));
    // Up from the top wraps to EXIT.
    title.select(&lib, 0);
    title.move_cursor(&lib, false);
    assert_eq!(title.selected, mgrr_ui::title::MENU.len() - 1);
}
