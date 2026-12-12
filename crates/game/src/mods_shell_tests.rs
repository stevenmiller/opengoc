// SPDX-License-Identifier: GPL-3.0-or-later
//! Full headless profile/screen/host-dispatch check. Run by itself with installed data.
use super::*;
use crate::shell_tests::{fixture, ui};

#[test]
#[ignore = "isolated headless shell check; needs installed data and mods feature"]
fn mod_screen_persists_toggles_and_host_dispatch_changes_zoom_and_art_only() {
    let Some((g, art, mut s)) = fixture() else {
        return;
    };
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            mods_glue::clear_test_profile();
        }
    }
    let dir = std::env::temp_dir().join(format!("opengoc-shell-mods-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    mods_glue::install_test_profile(mods::Profile::vanilla().renamed("shell"), dir.clone());
    let _reset = Reset;
    let mut ui = ui(&g, &art, &s, 1);
    let mut frame = Frame::new(800, 600);
    let draw = |frame: &mut Frame, s: &Session, ui: &mut Ui| {
        render(frame, &art, s, ui, &[]);
        mods_glue::draw_over_street(frame, &art, s, ui.street.as_ref().unwrap(), &[], (400, 300));
    };
    draw(&mut frame, &s, &mut ui);
    let vanilla = frame.px.clone();
    let world = format!("{:?}", s.world.objects);
    assert!(
        mods_glue::key(platform::KEY_CTRL | 0x4D),
        "Ctrl+M opens manager"
    );
    draw(&mut frame, &s, &mut ui);
    assert!(
        frame.px != vanilla,
        "manager draws over the frame even with no enabled mods"
    );
    assert!(mods_glue::key(0x20), "first mod row toggles minimap");
    assert!(
        mods_glue::key(platform::KEY_CTRL | 0x4D),
        "Ctrl+M closes manager"
    );
    assert_eq!(mods_glue::test_manager_state().0, vec!["minimap"]);
    draw(&mut frame, &s, &mut ui);
    assert!(frame.px != vanilla, "enabled minimap changes drawn art");
    let saved = mods::profile::load(&dir, "shell").unwrap();
    assert!(
        saved.entry("minimap").unwrap().enabled,
        "checkbox persisted"
    );
    mods_glue::clear_test_profile();
    let mut saved = saved;
    saved.entries.push(mods::ModEntry {
        id: "streetzoom".into(),
        enabled: true,
        settings: Default::default(),
    });
    mods_glue::install_test_profile(saved, dir.clone());
    draw(&mut frame, &s, &mut ui);
    assert!(mods_glue::key(0xBB), "zoom mod consumes plus");
    dispatch_mod_requests(&mut s, &mut ui, &art, (800, 600), (400, 300));
    assert_eq!(
        ui.street.as_ref().unwrap().q(),
        5,
        "host applies requested 1.25x zoom"
    );
    assert!(
        format!("{:?}", s.world.objects) == world,
        "UI mods leave simulation objects unchanged"
    );
    let saved = mods::profile::load(&dir, "shell").unwrap();
    assert_eq!(
        saved
            .entry("streetzoom")
            .unwrap()
            .settings
            .get("zoom")
            .map(String::as_str),
        Some("5")
    );
    mods_glue::clear_test_profile();
    std::fs::remove_dir_all(dir).unwrap();
}
