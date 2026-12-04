# End of game and Hall of Fame

Status: the ending checks and Hall of Fame score are **verified** against the original (EmuCall oracle); the table insertion is ported from the disassembly, covered by unit tests and **compared with the original's own rewrite** (`EmuWeek.java 667da0 Ag200 Hp7012d0:4:68` on `city1.01`: the 11 rows `HallOfFame_add` writes, see "Insertion" below). Endings and Hall of Fame handling are wired through `game::Session` / `game::hof`.
Rust: `sim::game_end`, `game::gameover`, `game::hof`.

`Week_end` 0x65FA00 runs these at the very end of the week (see weekly_turn_C.md for the surrounding steps).
The ending code goes to game byte `+0x16D0`; the main loop then switches to program state 11 (main_loop.md).

## `GameEnd_check` 0x666F40 (`this` = game)

Inputs: `me` = game `+0x505` (local player's gang), gang `i` = game `+0x1FC + 4i`, alive bytes game `+0x20C + i`,
player gang = game `+0x210`, objective byte `+0x25A8` with targets `+0x25AC` (blocks), `+0x25B0` (net worth),
`+0x25B4` (week), week `+0x2594`, and the newest row of the weekly history (`g_last_week_report` 0x7C0038, row
`+0x320 − 1`, see weekly_report.md): net worth, blocks, hoods per gang.

Checked in this order; the first match sets `+0x16D0` and returns ("4E4" = value written to the player gang's
`+0x4E4`, later a Hall of Fame bonus):

| Code | 4E4 | Condition |
|-----:|----:|-----------|
| 2 | 20 | no rival left: no gang `j ≠ me` that is alive with `gang[j]+0x4BB+me` or `gang[me]+0x4BB+j` non-zero |
| 3 | 10 | objective 0 and player `+0x4CC` set |
| 4 | 1 | objective 0 and player `+0x4E8 > 2` |
| 6 | 20 | objective 1 and `target_blocks ≤ blocks[me]` |
| 7 | 20 | objective 3, week == target week, `score[me] > score[j]` for all three others |
| 5 | 20 | objective 2 and `target_money ≤ net_worth[me]` |
| 8 | – | player out (`+0x24 & 0x38000000`) |
| 9 | – | player cash `+0x514 < 1` |
| 10 / 11 | – | player `+0x4CD` set: **CRT** `_rand()` (0x76B160) odd → 10, even → 11 |
| 12 | – | objective 0 and `+0x4CC` set in one of the gangs {1,2,3} / {0,2,3} / {0,1,2} / {1,2,3} for me = 0/1/2/3 |
| 14 | – | objective 1 and some other gang has `target_blocks ≤ blocks` |
| 15 | – | objective 3, target week, `score[me] < score[j]` for some other gang |
| 13 | – | objective 2 and some other gang has `target_money ≤ net_worth` |

Checks 3/4 and 8–10 need a non-null player pointer. `score = net_worth` if below 20 000 000, else
`blocks × hoods × 20 000 000` in i32 (wraps; compared as signed). Scores of dead gangs count too.
The rows for me = 2 and 3 in check 12 are an **original bug** (me = 2 ignores gang 3, me = 3 ignores gang 0 and
checks itself) — verified in the emulator, reproduced (`LOSE_4CC_GANGS`).

Meanings (run 49 d7, from the writers): `+0x4BB + j` is the stance towards gang j (0 alliance … 4 war), so code 2
is "allied both ways with every living gang"; `+0x4CC` = the gang's boss won the mayor election
(`election_week`); `+0x4E8` = weeks since the gang went straight (`gang_week_update::lawyer_weeks`), code 4 after
more than 2; `+0x4CD` = out of the game because the boss was convicted (`court_week`; codes 10 / 11 pick one of
two videos). Codes 2–7 are wins (bonus 10/20), 8–15 losses.

## In `Week_end` around it
- Week 1 or 2 with game byte `+0x2EC2` set: no checks, `+0x16D0 = 1`, `+0x16D1 = 6`. The byte is set only by a tutorial start (`App_start_game` 0x72BA90 launch mode 6 and the organiser's reload of one, 0x703BC0 / 0x7047D0; cleared by `Game_ctor` / `Game_clear`): `World::tutorial` (run 34 V2).
- Otherwise `GameEnd_check`, then `HallOfFame_add(gang i)` for every **human** gang (players byte `+0x5FC + i`
  == 0, see weekly_turn_C.md), then if `+0x16D0` is set: rank `+0x16D4` 0..2 → `+0x16D1 = 2`, > 2 → 3
  (`ending_video`; `+0x16D1` selects the closing-video/menu page by the player's Hall of Fame rank).

## `HallOfFame_add` 0x667DA0 (`this` = game, argument = gang)

Score (0..100) = sum of four steps + bonus, each step = index of the first table entry **greater** than the value
(20 if none):

| Value | Table (21 entries) |
|-------|--------------------|
| blocks controlled (0x6DEAE0: blocks with byte `+0x6A + gang` set) + gang `+0x4D4` | 0x7B9B28: 10, 17, 30, 50, 76, 109, … 1380 |
| people in the gang (0x6D8B80) + gang `+0x4D8` | 0x7B9B80: 10, 11, 13, 16, 20, 25, … 220 |
| net worth (0x6DD2A0) + gang `+0x4DC` | 0x7B9BD8: 10 000, 20 000, … 1 060 000, **121 000**, 1 370 000, … 2 110 000 |
| gang `+0x4F4 + +0x4F0 + +0x4E0` | 0x7B9C30: 2000, 2200, 2600, … 44 000 |

(Full tables in `sim::game_end`.) The 16th net-worth entry is a typo in the original (121 000 for 1 210 000):
a net worth of 1 060 000..1 209 999 scores 16 instead of 15 — kept (new bug note for docs/BUGS.md).

Bonus, only if game `+0x16D0 > 1`: gang `+0x4E4` == 0 → −5 if objective 0; `+0x4E4 > 1` → `+ +0x4E4`.
Clamp to 0..100.

Table: `Data\Hall Of Fame.dat`, 11 entries of 0x68 bytes read raw through `TextFile` (missing → written with
defaults by `HallOfFame_write_default`, and that call records no entry for the gang; a file that opens but cannot
supply 11 rows is left unchanged). Entry: `+0x00` score, `+0x04` blocks, `+0x08` people, `+0x0C` net worth,
`+0x10` gang `+0x4D0`, `+0x14` / `+0x22` / `+0x30` names (gang vtable `+0x70(15)`, `+0x74(15)`, `+0x12C`), `+0x40..`
face bytes (from gang `+0x28`, `+0x3C`, `+0x3D`, `+0x70`, `+0x24`, `+0x40`), `+0x60` gang id (`+0x824`, `GetTickCount`
at `Gang_ctor` 0x6CB406..0x6CB411, for the new city's gangs and for a successor / breakaway gang), `+0x64` 0.
Insertion: nothing happens unless some entry has `score ≤ new` and another gang id; an older entry of the same
gang is removed (later entries move up); the new entry goes before the first entry with `score ≤ new` (later
entries move down, the last drops out); the file is rewritten. If the gang is the player's (`+0x210`), its rank goes to game `+0x16D4` and global 0x80CB94. Only an accepted entry writes `+0x16D4`: a rejected score leaves the
previous week's rank in place, which still selects the page (`+0x16D1`, see `ending_video`) after a later ending.
Rust uses ordered entry removal/insertion, covered by `hall_of_fame_insert` and
`game::hof::table_defaults_and_insert`; the open/read and retention rules by
`a_truncated_table_is_not_treated_as_missing` and `rejected_final_score_keeps_the_previous_weeks_rank`.

**Emulator comparison (lane-ai 2026-11-29).** `EmuWeek.java <install> city1.01(emulator save) 667da0 Ag200
Hp7012d0:4:68` runs `HallOfFame_add` for gang slot 1 on a loaded game and dumps each 0x68-byte row the routine
passes to `TextFile_write` 0x7012D0 (all 11 rows of the rewrite; nothing is written to disk). On `city1.01` the
original writes the shipped default table with the new entry at **row 9**: score 10, blocks 8, people 11, net worth
20 105, `+0x10` 0, names "Jun" / "Foo" / "Speedy", gang id `+0x824`; rows 0..8 unchanged, the old row 9 (score 10)
pushed to row 10, the old row 10 (score 5) dropped. The port gives the same: `hof_score` 10 from the sums 16 / 22 /
41 915 (base counts plus the gang's records `+0x4D4..+0x4DC`), the **base** counts 8 / 11 / 20 105 in the row's
`+0x04..+0x0C` (0x667DA0 stores `local_24 / local_20 / local_1c`, only the score adds the records), the same names
and gang id, rank 9 and the same 11 (score, gang id) rows. The rule is pinned by
`game::hof::tests::entry_stores_the_plain_counters_not_the_record_sums`. `EmuWeek.java` gained the `Ag<off>` (a
pointer argument from game+off) and `Hs` / `Hp` (a hex dump at [esp+off] / at the pointer it holds when a pc is hit)
options for this probe.

## Verified
- `0x666F40` in the emulator (game at 0x30000000, gangs at 0x20000000 + 0x1000·i, report at 0x20010000):
  13 input sets (codes 0, 0, 12, 7, 15, 8, 2, 6, 14, 13, 4, 9 and 10/11 with `_rand` stubbed to 41 / 2) equal
  `check_game_end` (test `golden_endings`, `jailed_boss_uses_crt_rand`).
- `0x667DA0` score: jump hook `J667f18:514d82` stores ESI (the clamped score) to 0x7C48AC; three input sets gave
  42, 16, 16 = `hof_score` (test `hall_of_fame_score`; the third shows the typo).
- The whole weekly path with the human `HallOfFame_add` call left enabled, on 30 constructed states (one per end type,
  including the tutorial stop, all codes 2..15, the free game at weeks 207..209, a generated city's live win and a
  table with an older entry of the same gang): end code `+0x16D0`, page `+0x16D1`, rank `+0x16D4`, the serialized
  save and the written table are equal to the original's (`docs/status/endings.md`, 2026-12-04).
