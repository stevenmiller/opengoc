# Winning and losing

Watch the deadline and keep cash available. At the weekly check the **first matching result wins**, even if a later condition also applies. Tutorial starts have a separate early stop in weeks 1 and 2.

## Decision order

Code | End condition
---|---
2 | Win if every surviving opponent is allied with you in both directions. Eliminating all rivals also qualifies.
3 | Free game win for becoming mayor.
4 | Free game win when the clean counter exceeds 2.
6 | Territory win at or above the block target.
7 | Deadline win on the exact target week with a strictly higher score than all three others.
5 | Wealth win at or above the net worth target.
8 | Lose when your boss is marked out.
9 | Lose below $1 cash.
10, 11 | Boss conviction loss. Odd and even random results select different versions.
12 | Free game loss to another elected boss.
14 | A rival reaches the territory target.
15 | A rival beats your score on the target week.
13 | A rival reaches the wealth target.

G4 starts on. GOC's election loss check skips the fourth gang for a player in slot three. In slot four it skips the first gang and includes the player's own gang. OpenGOC checks the other three.

<details><summary>Details and formulas</summary><p>Deadline score is net worth below $20,000,000. At or above that threshold it becomes blocks × hoods × 20,000,000 with signed 32-bit wraparound. Even eliminated gangs count. A tie for first passes neither deadline test. The deadline tests do not repeat after the target week.</p></details>


> Source: game_end::golden_endings, jailed_boss_uses_crt_rand, early_stop and check_game_end_with.

## How the final ranking is scored

Blocks, people, wealth and crime each add up to 20 points. Each category counts steps reached up to the first threshold strictly above the value. G5 corrects wealth threshold index 15 to $1,210,000 by default. Most victories add 20, election adds 10 and going straight marks a win without adding points. A free game loss costs 5. The result stays between 0 and 100.


> Source: game_end::hall_of_fame_score and hof_score_with.
