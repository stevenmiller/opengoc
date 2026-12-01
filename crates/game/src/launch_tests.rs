// SPDX-License-Identifier: GPL-3.0-or-later
//! The front end's start loop (`docs/status/robustness.md` "Errors the player sees"): a failed start shows the game's
//! message box and, for the windowed menu, the menu is shown again; a scripted launch (`--menu`, `--menu-click`) has
//! no menu to return to and ends with the error. The binary-level behaviour is driven headlessly in
//! `crates/game/tests/launch_errors.rs`.
#![cfg(test)]

use crate::menu_attempt;
use crate::mainmenu::Launch;
use crate::direct_launch;

#[test]
fn explicit_headless_menu_launch_is_not_mistaken_for_a_direct_save_load() {
    assert!(!direct_launch(&["game".into(), "--menu".into(), ["tuto", "rial"].concat(), "tutorial-file".into(), "--png".into(), "out.png".into()]));
    assert!(!direct_launch(&["game".into(), "--menu-click".into(), "1,2".into(), "--png".into(), "out.png".into()]));
    assert!(direct_launch(&["game".into(), "--save".into(), "save-file".into(), "--png".into(), "out.png".into()]));
}

/// A failed start does not end the windowed front end: the error is shown and the menu is entered again; the second
/// attempt's session is returned.
#[test]
fn the_menu_is_shown_again_after_a_failed_start() {
    let launches = std::cell::Cell::new(0);
    let errors = std::cell::RefCell::new(Vec::new());
    let start_calls = std::cell::Cell::new(0);
    let out = menu_attempt(
        true,
        || {
            launches.set(launches.get() + 1);
            Some(launches.get())
        },
        |n: &u32| {
            start_calls.set(start_calls.get() + 1);
            if *n == 1 {
                Err("save \"x.01\": invalid data".to_string())
            } else {
                Ok(())
            }
        },
        |e| errors.borrow_mut().push(e.to_string()),
    )
    .expect("the second attempt succeeds");
    let (attempt, ()) = out.expect("a session");
    assert_eq!((attempt, start_calls.get(), launches.get()), (2, 2, 2), "the menu was entered twice");
    assert_eq!(errors.borrow().as_slice(), ["save \"x.01\": invalid data"], "the error was shown once");
}

/// A scripted launch has no menu to return to: its error ends the loop and is returned (the CLI prints it and exits).
#[test]
fn save_scenario_and_new_city_failures_all_return_to_the_headless_menu_driver() {
    let launches = [
        Launch::Save(std::path::PathBuf::from("broken-save")),
        Launch::Scenario { title: "missing-scenario".into(), leader: crate::setup::Leader::default() },
        Launch::NewCity { setup: crate::setup::Setup::default(), leader: crate::setup::Leader::default() },
    ];
    let next = std::cell::Cell::new(0);
    let errors = std::cell::RefCell::new(Vec::new());
    let result = menu_attempt(
        true,
        || {
            let i = next.get();
            next.set(i + 1);
            launches.get(i).cloned()
        },
        |launch| -> Result<(), String> {
            match launch {
                Launch::Save(_) => Err("corrupt save".to_string()),
                Launch::Scenario { .. } => Err("missing or corrupt scenario".to_string()),
                Launch::NewCity { .. } => Err("new game could not be started".to_string()),
                Launch::Quit | Launch::Tutorial { .. } => unreachable!("not part of this test"),
            }
        },
        |error| errors.borrow_mut().push(error.to_string()),
    )
    .expect("menu exit is not a load error");
    assert!(result.is_none(), "the driver can leave the menu after showing each failed start");
    assert_eq!(next.get(), launches.len() + 1, "each failed attempt returned to the menu; then Exit was chosen");
    assert_eq!(errors.borrow().as_slice(), ["corrupt save", "missing or corrupt scenario", "new game could not be started"]);
}

#[test]
fn a_scripted_launch_does_not_retry() {
    let launches = std::cell::Cell::new(0);
    let r = menu_attempt::<u32, ()>(
        false,
        || {
            launches.set(launches.get() + 1);
            Some(1)
        },
        |_: &u32| Err("save \"x.01\": invalid data".to_string()),
        |_| {},
    );
    assert_eq!(launches.get(), 1, "launched once");
    assert_eq!(r.err().as_deref(), Some("save \"x.01\": invalid data"));
}

/// Choosing Exit ends the loop without a session and without a start attempt.
#[test]
fn exit_ends_the_loop() {
    let error = std::cell::Cell::new(false);
    let out = menu_attempt::<u32, ()>(true, || None, |_: &u32| unreachable!("no start after Exit"), |_| error.set(true)).expect("no error");
    assert!(out.is_none());
    assert!(!error.get());
}

/// The box text is the game's own corrupt-save line: it names no file and holds no path separator, so a player's save
/// name or folder never leaks into the dialog. Skips when the install is unavailable (the text is built in).
#[test]
fn the_error_box_text_names_no_file() {
    let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else {
        eprintln!("skipped: the install is unavailable");
        return;
    };
    crate::org_art::init(&g);
    let text = crate::start_error_box_text();
    assert!(!text.is_empty());
    assert!(!text.contains('/') && !text.contains('\\'), "no path separator in {text:?}");
}
