// SPDX-License-Identifier: GPL-3.0-or-later
use crate::{court_week::CourtCase, rng::GameRng, trial::*};

#[test]
fn fractional_jury_average_and_exact_defence_tie() {
    for seed in [0, 17, 920, u32::MAX] {
        for skill in [Some(0u8), Some(1), Some(95), Some(254), None] {
            let mut draws = GameRng::new(seed);
            let actual_skill = skill.map(i32::from).unwrap_or_else(|| draws.below(40) + 80);
            let defence = (actual_skill >> 1) + draws.below(66) + 255;
            let mut jury = [[0; 8]; 3];
            jury[0][1] = 1;
            // A single point over three jurors rounds up to one. At an
            // exact tie the defence wins. One more point changes the verdict.
            for (extra, expected) in [(0, ACQUITTED), (1, CONVICTED)] {
                let judge = Judge {
                    strictness: (defence % 2) as u8 + extra,
                    ..Default::default()
                };
                let input = VerdictIn {
                    found: true,
                    event_state: 1,
                    accused_gang: Some(1),
                    jury: &jury,
                    judge: Some(judge),
                    weight: defence / 2 - 1,
                    lawyer: skill,
                };
                let mut rng = GameRng::new(seed);
                assert_eq!(
                    verdict(&input, &[], &COURT_CONSTS, &mut rng),
                    (expected, None)
                );
                assert_eq!(rng, draws);
            }
        }
    }
}

#[test]
fn court_officer_selection_preserves_first_equal_minimum_and_zero_stop() {
    let loaded = |n| {
        let mut judge = Judge::default();
        judge.cases[3] = n;
        judge
    };
    assert_eq!(pick_judge(&[loaded(8), loaded(3), loaded(3)]), Some(1));
    assert_eq!(pick_judge(&[loaded(9999), loaded(10000)]), None);
    assert_eq!(pick_judge(&[loaded(8), loaded(0), loaded(-1)]), Some(1));
}

#[test]
fn cooperation_waits_then_releases_only_at_a_verdict() {
    let mut case = CourtCase {
        state: 0,
        weeks: 3,
        police: true,
        verdict: 0,
        event: 1,
    };
    let accused = Accused {
        arrested: true,
        squealer: false,
        dead: false,
        loyalty: 31,
        gang: Some(1),
        boss: false,
    };
    let mut event = TrialEvent {
        state: 1,
        investigator: Some(32),
        people: vec![
            accused,
            Accused {
                arrested: false,
                ..accused
            },
        ],
        ..Default::default()
    };
    let mut calls = 0;
    for (state, weeks) in [
        (2, 4),
        (2, 3),
        (2, 2),
        (2, 1),
        (1, 4),
        (1, 3),
        (1, 2),
        (1, 1),
        (3, 1),
        (3, 0),
    ] {
        progress_case(&mut case, Some(&mut event), &COURT_CONSTS, false, |_| {
            calls += 1;
            ACQUITTED
        });
        assert_eq!((case.state, case.weeks), (state, weeks));
        assert_eq!(event.people[0].arrested, state != 3);
        assert_eq!(event.people[1].squealer, state != 3);
    }
    assert_eq!(calls, 1);
    let p = progress_case(&mut case, Some(&mut event), &COURT_CONSTS, false, |_| {
        panic!("second verdict")
    });
    assert_eq!(p, Progress::Removed);
    assert_eq!(event.state, 6);
}

#[test]
fn custody_prosecution_begins_only_above_the_loyalty_threshold() {
    let c = CourtConsts {
        loyalty_add: 20,
        ..COURT_CONSTS
    };
    for kind in [0x24, 0x25, 0x26, 0x29, 0x2b, 0x2c, 0x3a, 0x3b] {
        for strictness in [100, 101] {
            let member = Accused {
                arrested: true,
                squealer: false,
                dead: false,
                loyalty: 80,
                gang: Some(1),
                boss: false,
            };
            let mut event = TrialEvent {
                state: 1,
                kind,
                weight: 900,
                judge_strictness: Some(strictness),
                people: vec![
                    member,
                    Accused {
                        gang: None,
                        boss: true,
                        ..member
                    },
                ],
                ..Default::default()
            };
            let r = convict(&mut event, &c);
            assert_eq!(r.jailed, vec![0]);
            assert_eq!(r.bosses, vec![1]);
            assert!(!event.people[0].arrested && event.people[1].arrested);
            let federal = matches!(kind, 0x25 | 0x29 | 0x2c | 0x3a);
            assert_eq!(
                r.prosecutions.len(),
                usize::from(federal && strictness > 100)
            );
        }
    }
}
