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
//! Graphical play returns to the front end in the same process and window. `main.rs` keeps the game window for
//! direct and scripted launches too, then switches it to the menu frame when the game is left.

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

/// Independent captions follow sim::game_end::check_game_end_with, independently of film keys.
/// Code 8 only tells us the gang is out. Codes 10 and 11 are a coin toss after the same conviction.
pub fn independent_ending(code: u8) -> Option<(&'static str, &'static str)> {
    Some(match code {
        2 => ("No rivals left", "Every other gang is out of the running or allied with you."),
        3 => ("Elected mayor", "You won the election for mayor."),
        4 => ("A clean start", "Your gang has left crime behind."),
        5 => ("Fortune made", "Your net worth reached the target."),
        6 => ("Turf secured", "You control enough blocks to win."),
        7 => ("Top of the table", "Your gang had the highest score at the deadline."),
        8 => ("Out of the running", "Your gang has been eliminated."),
        9 => ("Flat broke", "Your gang has run out of cash."),
        10 | 11 => ("Convicted", "The court found you guilty."),
        12 => ("Election lost", "A rival boss was elected mayor."),
        13 => ("A rival makes a fortune", "A rival gang reached the net worth target first."),
        14 => ("Turf war lost", "A rival gang controls enough blocks to win."),
        15 => ("Beaten on points", "A rival gang had a higher score at the deadline."),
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
pub fn week_end(w: &mut sim::world::World, ending: Option<u8>, rank: &mut Option<usize>) -> Option<GameOver> {
    if w.tutorial && ending == Some(1) {
        return Some(GameOver { code: 1, page: 6, rank: None });
    }
    let code = ending.unwrap_or(0);
    finish_week(code, rank, crate::hof::week_end(w, code))
}

fn finish_week(code: u8, rank: &mut Option<usize>, inserted: Option<usize>) -> Option<GameOver> {
    // A failed insertion never writes +0x16D4. A previous week's rank still selects the return page.
    *rank = inserted.or(*rank);
    if code == 0 {
        return None;
    }
    let page = rank.and_then(|r| sim::game_end::ending_video(r as i32)).unwrap_or(0);
    Some(GameOver { code, page, rank: *rank })
}

/// Arguments for the returned front end, with the previous game's selection removed.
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
    // the opening videos (states 3 / 4) play once: not again when the front end resumes (run 35 J)
    out.push("--no-intro".to_string());
    if let Some(o) = over {
        out.extend(["--game-over".to_string(), o.code.to_string(), "--menu-page".to_string(), o.page.to_string()]);
        if let Some(r) = o.rank {
            out.extend(["--hof-rank".to_string(), r.to_string()]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejected_final_score_keeps_the_previous_weeks_rank() {
        let mut rank = None;
        assert_eq!(finish_week(0, &mut rank, Some(1)), None);
        assert_eq!(finish_week(6, &mut rank, None), Some(GameOver { code: 6, page: 2, rank: Some(1) }));
        let mut next_game_rank = None;
        assert_eq!(finish_week(6, &mut next_game_rank, None), Some(GameOver { code: 6, page: 0, rank: None }));
    }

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

    /// The recording callback must see the defeated boss before the remainder of the turn dissolves the gang.
    #[test]
    fn scores_the_human_gang_before_succession() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let mut s = crate::session::Session::new_city(&g, &Default::default(), &Default::default(), 3).unwrap();
        sim::week::gang_data_mut(&mut s.world, 0).base.base.base.base.bits_24b = 1;
        let mut before = None;
        let opts = sim::week::WeekOptions { ai_turn: false, news_build: false, ..s.opts };
        sim::tick::week_turn::end_week_with_ending(&mut s.world, &mut s.tick, &opts, &mut |w, ending| {
            assert_eq!(ending, Some(8));
            assert!(!sim::week::gang_alive(w, 0));
            before = crate::hof::entry_of(w, 0, 8).map(|(e, _)| e.data.people());
        });
        let (after, _) = crate::hof::entry_of(&mut s.world, 0, 8).unwrap();
        assert!(before.unwrap() > after.data.people());
    }

    /// A trivially met block objective ends the session instead of offering the next week.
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
        assert!(s.week_box.is_none());
        assert!(!s.processing_due);
        let ended = (s.world.week(), s.tick.clock.time, s.world.rng.seed);
        s.close_week_box();
        assert!(!s.hit_the_streets());
        assert!(!s.week_step(0));
        s.skip_to_week_end();
        assert!(!s.tick());
        s.end_week();
        assert_eq!((s.world.week(), s.tick.clock.time, s.world.rng.seed), ended);
        assert_eq!(s.game_over, Some(over));
    }
}
