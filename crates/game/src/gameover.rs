// SPDX-License-Identifier: GPL-3.0-or-later
//! Game over (program state 11, `App_game_over` 0x72C570) and the way back to the front end.
//!
//! `Week_end` 0x65FA00 runs `GameEnd_check` 0x666F40 (ending code to game `+0x16D0`), then `HallOfFame_add`
//! 0x667DA0 for every human gang (hof.rs), then, with an ending, sets `+0x16D1` from the player's Hall of Fame rank
//! (`sim::game_end::ending_video`: rank 0..2 -> 2, more -> 3). The main loop sees `+0x16D0` at once (the
//! week-ended box never shows) and goes to state 11: everything is freed, 640x480; codes 0 / 1 (1 = Quit
//! Game in the organiser) go straight to the front end (state 6), codes 2.. play `Video\Cut\<name>.smk` (state 12)
//! first. State 6 runs `MainMenu_init` 0x634B20 with `+0x16D1` as its page: 2 the Hall of Fame, 3 Top Gangsters,
//! 6 the tutorial list, others the Main Menu.
//!
//! Here the game process starts itself again with `--game-over <code> --menu-page <page> [--hof-rank <k>]` (the
//! front end then shows the ending screen in place of the video and opens that page) and exits; the original
//! frees the game in place.

use std::process::Command;

/// What `Week_end` left for state 11: the ending code (`+0x16D0`) and the front end's first page (`+0x16D1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameOver {
    pub code: u8,
    pub page: u8,
    /// The player's Hall of Fame rank (global 0x80CB94: the entry the Hall of Fame pages show in red).
    pub rank: Option<usize>,
}

/// The ending video names of 0x72C570 (`Video\Cut\%s.smk`), codes 2..=15.
pub fn ending_name(code: u8) -> Option<&'static str> {
    Some(match code {
        2 => formats::tables::ui_text::exe(0x7C06CC),
        3 => formats::tables::ui_text::exe(0x7C06E4),
        4 => formats::tables::ui_text::exe(0x7C06F4),
        5 => formats::tables::ui_text::exe(0x7C0700),
        6 => formats::tables::ui_text::exe(0x7C070C),
        7 => formats::tables::ui_text::exe(0x7C071C),
        8 => "Killed",
        9 => formats::tables::ui_text::exe(0x7C0730),
        10 => "Prison",
        11 => "Chair",
        12 => formats::tables::ui_text::exe(0x7C074C),
        13 => formats::tables::ui_text::exe(0x7C075C),
        14 => formats::tables::ui_text::exe(0x7C0768),
        15 => formats::tables::ui_text::exe(0x7C0778),
        _ => return None,
    })
}

/// Fan "up to 8 gangs" (run 82 ac): the ending screen of the "Hold the city" endings (`sim::hold_city`, codes
/// 16 win / 17 loss), which the original does not have: a title, two lines of text and the original ending video
/// it reuses (no new art: the win-territory row / the lose-territory row, whose cut scenes show the same kind of end).
pub struct FanEnding {
    pub title: &'static str,
    pub text: [String; 2],
    pub video: &'static str,
}

/// [`FanEnding`] of `code` (None for the original's codes).
pub fn fan_ending(code: u8) -> Option<FanEnding> {
    let (pct, weeks) = (sim::hold_city::SHARE_PCT, sim::hold_city::WEEKS);
    let held = format!("held at least {pct}% of the city's businesses for {weeks} weeks in a row.");
    match code {
        sim::hold_city::ENDING_WIN => Some(FanEnding {
            title: "You Hold the City",
            text: [format!("Your gang has {held}"), "The city is yours.".to_string()],
            video: formats::tables::ui_text::exe(0x7C070C),
        }),
        sim::hold_city::ENDING_LOSS => Some(FanEnding {
            title: "A Rival Holds the City",
            text: [format!("A rival gang has {held}"), "Your gang is finished in this city.".to_string()],
            video: formats::tables::ui_text::exe(0x7C0768),
        }),
        _ => None,
    }
}

/// `Week_end` step 29 after the weekly turn: the Hall of Fame entries and, with an ending, the game over. A game
/// started from a tutorial (game `+0x2EC2`, `World::tutorial`) stops in week 1 / 2 with code 1 (`+0x16D0`) and
/// page 6 (`+0x16D1`, the Tutorials page), skipping `GameEnd_check` and `HallOfFame_add` (`sim::game_end::early_stop`;
/// the simulation reports that stop as ending 1, which `GameEnd_check` never gives).
pub fn week_end(w: &mut sim::world::World, ending: Option<u8>) -> Option<GameOver> {
    if w.tutorial && ending == Some(1) {
        return Some(GameOver { code: 1, page: 6, rank: None });
    }
    let code = ending.unwrap_or(0);
    let rank = crate::hof::week_end(w, code);
    if code == 0 {
        return None;
    }
    let page = rank.and_then(|r| sim::game_end::ending_video(r as i32)).unwrap_or(0);
    Some(GameOver { code, page, rank })
}

/// The command line of the restarted process: the arguments without the ones that pick a game.
pub fn restart_args(args: &[String], over: Option<GameOver>) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 1;
    while i < args.len() {
        let a = &args[i];
        if ["--save", "--new", "--png", "--save-out", "--game-over", "--menu-page", "--hof-rank"].contains(&a.as_str()) {
            i += 2;
            continue;
        }
        // `--menu new|load NAME|scenario TITLE|tutorial FILE` and `--menu-click CLICKS` (mainmenu.rs) pick a game too
        if a == "--menu" {
            i += if matches!(args.get(i + 1).map(String::as_str), Some("load" | "scenario" | "tutorial")) { 3 } else { 2 };
            continue;
        }
        if a == "--menu-click" {
            i += 2;
            continue;
        }
        out.push(a.clone());
        i += 1;
    }
    // the opening videos (states 3 / 4) play once: not again in the restarted front end (run 35 J)
    out.push("--no-intro".to_string());
    if let Some(o) = over {
        out.extend(["--game-over".to_string(), o.code.to_string(), "--menu-page".to_string(), o.page.to_string()]);
        if let Some(r) = o.rank {
            out.extend(["--hof-rank".to_string(), r.to_string()]);
        }
    }
    out
}

/// State 11: back to the front end (a game over with its ending, or `None` for Quit Game). Does not return.
pub fn restart(over: Option<GameOver>) -> ! {
    let args: Vec<String> = std::env::args().collect();
    if let Ok(exe) = std::env::current_exe() {
        if let Err(e) = Command::new(exe).args(restart_args(&args, over)).spawn() {
            eprintln!("game over: cannot start the front end again: {e}");
        }
    }
    std::process::exit(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_args() {
        assert_eq!(ending_name(5), Some(formats::tables::ui_text::exe(0x7C0700)));
        assert_eq!(ending_name(1), None);
        // the Fan "Hold the city" endings have their own screen, reusing an original video's name
        assert_eq!(ending_name(16), None);
        assert_eq!(fan_ending(16).map(|e| e.video), Some(formats::tables::ui_text::exe(0x7C070C)));
        assert_eq!(fan_ending(17).map(|e| e.video), Some(formats::tables::ui_text::exe(0x7C0768)));
        assert!(fan_ending(17).unwrap().text[0].contains("60% of the city's businesses for 4 weeks"));
        assert!((0..16).all(|c| fan_ending(c).is_none()));
        let args: Vec<String> = ["game", "--save", "Week 25.011", "--res", "640", "--game-over", "9"].iter().map(|s| s.to_string()).collect();
        assert_eq!(restart_args(&args, Some(GameOver { code: 5, page: 2, rank: Some(1) })), ["--res", "640", "--no-intro", "--game-over", "5", "--menu-page", "2", "--hof-rank", "1"]);
        assert_eq!(restart_args(&args, None), ["--res", "640", "--no-intro"]);
        // a tutorial started from the command line or by menu clicks is not started again
        let args: Vec<String> = ["game", "--menu", "tutorial", "Tutorial1.dat", "--menu-click", "1,2;wait", "--mute"].iter().map(|s| s.to_string()).collect();
        assert_eq!(restart_args(&args, Some(GameOver { code: 1, page: 6, rank: None })), ["--mute", "--no-intro", "--game-over", "1", "--menu-page", "6"]);
    }

    /// A short game won on wealth: `Week 25.011` with objective 2 and a target of $1 ends at the next weekly turn
    /// (`GameEnd_check` code 5, "Win Money"); without Hall of Fame recording the front end opens the Main Menu.
    #[test]
    fn weekly_turn_ends_a_short_game() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return };
        assert_eq!(s.game_over, None);
        s.world.game.settings.g_25a8[0] = 2;
        s.world.game.settings.g_25a8[2] = 1;
        s.end_week();
        let o = s.game_over.expect("game over");
        assert!(ending_name(o.code).is_some(), "{o:?}");
        assert_eq!((o.page, o.rank), (0, None));
        let args: Vec<String> = ["game".to_string()].into();
        assert_eq!(restart_args(&args, Some(o))[..3], ["--no-intro".to_string(), "--game-over".to_string(), o.code.to_string()]);
    }

    /// A port-generated city takes the same `Week_end` → game-over handoff: set a trivially met block objective,
    /// finish one week, and ensure the end state reaches the front-end session.
    #[test]
    fn generated_city_win_reaches_game_over() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let Ok(mut s) = crate::session::Session::new_city(
            &g,
            &crate::setup::Setup::default(),
            &crate::setup::Leader::default(),
            3,
        ) else { return };
        s.world.game.settings.g_25a8[0] = 1; // objective: blocks
        s.world.game.settings.g_25a8[1] = 0; // target already met because block count is non-negative
        s.end_week();
        let over = s.game_over.expect("generated-city win must reach game over");
        assert_eq!(over.code, 6);
        assert!(ending_name(over.code).is_some());
    }
}
