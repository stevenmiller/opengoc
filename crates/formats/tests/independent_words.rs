// SPDX-License-Identifier: GPL-3.0-or-later
//! Own process: the UI and simulation register a single source for their whole lifetime.
use formats::tables::{exe, exe_news::News, ui_text};
use std::collections::BTreeMap;

#[test]
fn independent_words_do_not_require_an_image_or_fall_back_to_install_text() {
    let root = std::env::temp_dir().join(format!("pack-words-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let path = root.join(exe::PACK_WORDS);
    std::fs::create_dir(path.parent().unwrap()).unwrap();
    let mut words: BTreeMap<u32, String> = (0..57).map(|i| (i, format!("Aim {i}"))).collect();
    for (id, s) in [
        (0x7B4174, "First step"), (0x7A3E5C, "Leave this test?"), (0x7B5B58, "Test mode"),
        (0x79D738, "Guide missing"), (0x7B5D08, "State: %s"), (0x7A1268, "Example"),
        (0x7B2960, "Test channel"),
    ] {
        words.insert(id, s.into());
    }
    std::fs::write(&path, serde_json::to_vec(&words).unwrap()).unwrap();
    let rules = root.join(exe::PACK_ENCOUNTERS);
    std::fs::write(&rules, [1; 64]).unwrap();
    let dir = formats::GameDir::new(&root).with_pack(&root, false).with_independent(vec!["*".into()]);
    exe::register_install(&dir);
    assert_eq!(ui_text::exe(0x7B4174), "First step");
    assert_eq!(ui_text::fill(0x7B5D08, "ready"), "State: ready");
    assert_eq!(ui_text::exe(0x7B4180), ui_text::MISSING);
    let text = exe::ExeTexts::install();
    assert_eq!(text.goal_name(49), Some("Aim 49"));
    assert_eq!(text.leader_first, "Example");
    assert_eq!(text.news(News::River), "Test channel");
    assert_eq!(text.order_fight, [1; 64]);
    std::fs::remove_file(rules).unwrap();
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_dir(path.parent().unwrap()).unwrap();
    std::fs::remove_dir(root).unwrap();
}
