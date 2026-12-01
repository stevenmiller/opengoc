# Weekly turn, part C (last 13 calls of `Week_end`) and the body of `Week_end`

Status: decoded from the disassembly (the analysis project); verified parts are marked. Names:
`re/names_weekly_C.csv`. Systems docs: [goods.md](goods.md), [game_end.md](game_end.md),
[weekly_report.md](weekly_report.md), [population.md](population.md).

## The 13 functions

| Address | Name | `this` | Purpose | Kind | Status |
|---------|------|--------|---------|------|--------|
| `0x624550` | `Junction_week` | each object of game list `+0xC4` | new random tile, direction and marker offsets (8 RNG draws: x, y, two directions, four marker bytes) | state (+RNG) | **verified**, `sim::population::place_junction` |
| `0x47F150` | `Slot_clear_week` | each of the 1353 map slots `+0x6F78` | unlink the slot's intrusive building list, clear bit 0x40 of `+0x140` | bookkeeping | decoded |
| `0x41E260` | `GoodsWeek` | gang ledger `+0x84A4 + 0x8C·i`, i = 0..3 | deliveries into buildings, backlog, weekly sale income | state | sale **verified**, passes decoded, `sim::goods` |
| `0x663A00` | `World_cleanup_week` | game | delete expired map objects, empty weekly lists, clear building flag bits | state | decoded |
| `0x5D1D20` | `Civilian_ctor` | new 0x70-byte object | civilian constructor; `Week_end` tops the civilians up to `g_const_civilians` | state (+RNG in vtable `+0x0C`) | count decoded, init `TODO` |
| `0x434660` | `List_add_unique` | game list `+0x04` | append unless present (free-node reuse) | bookkeeping | decoded |
| `0x6633F0` | `Type24_week` | game | keep 3 type-0x24 objects; replacements after 2/4/8 weeks | state (+RNG) | **verified**, `sim::population::type24_week` |
| `0x661160` | `Population_week` | game | refill list `+0x64` to 10; house hoods in residential/business buildings (create or reuse, random attributes) | state (+RNG) | decoded, rolls in `sim::population` |
| `0x6608E0` | `PowerShare_week` | game | gang power shares in % → `+0x2598` | state | **verified**, `sim::weekly_report::power_shares` |
| `0x5C4C20` | `MostWanted_week` | game | six most suspicious people → `+0x1E4`, mark them known to all gangs | state | decoded, `MostWanted` |
| `0x43B370` | `History_week` | `g_last_week_report` 0x7C0038 | 8-week statistics history (net worth, blocks, hoods, …) | state (shown in reports, read by game end) | decoded, `History` |
| `0x666F40` | `GameEnd_check` | game | win/lose conditions → `+0x16D0` (ending code) | state | **verified and wired**, `sim::game_end::check_game_end` |
| `0x667DA0` | `HallOfFame_add` | game, arg gang | Hall of Fame score and table update; player rank → `+0x16D4` | file + state | score **verified**; insertion implemented and unit-tested in `game::hof` (emulator file-rewrite comparison open) |

Correction for other docs: `0x46C4B0` (called `IsHumanGang` in police_fbi.md) returns players byte `+0x5FC + gang`,
which is **1 for AI gangs** (all saves: `[0, 1, 1, 1]` with the player as gang 0). It is `IsAiGang`; the
`human` flag in `sim::police::FbiInputs` is therefore inverted (`TODO(verify)` / fix by the owner of that module).

## Body of `Week_end` 0x65FA00 (`this` = game)

List iteration below = the game's linked lists (`head`, `tail`, `cur`, `count`, free list, `advance` flag): the
loop keeps `cur` in the list object and only advances when the callee did not remove the current element.

1. `local pending[4] = 0`; week `+0x2594 += 1`; `+0x86F8 = 0`.
2. `0x6ABA70` (this = `[0x7C0040]`), `0x46AAD0` (this = players `[0x7C0014]`).
3. If `[0x7C0084] == 0`: speed bytes `+0x16D8 = +0x16D9 = 1`; `0x74E470` (this = `[0x7C0020]`); if global
   `0x7B3B6C == -1` it becomes 8.
4. `0x6635D0(game)`; most-wanted slots `+0x1E4` (6) and count `+0x2EE4` cleared.
5. Block heat map: `+0x74 = +0x76 × 255 / max` (weekly_report.md).
6. Free the nodes of list `+0x2EC4` (count `+0x2ED0`); zero it.
7. `0x482450` on each of the 4 objects at `+0x24D4..+0x24E0`.
8. `0x62CC00(0, 0, 200, 60, -1)` (EDX = 0x12, ECX = 0) → `0x62EBD0` → `0x4A6010` (chained on the results);
   `0x753150(0x62ECF0())` (this = `+0x14E0`).
9. EventLog (if `[0x7C008C]`): `"WEEK %d"`.
10. List `+0x84`: every object deleted (vtable `+0(1)`), nodes freed, list zeroed. List `+0xA4`: every object
    `0x51CE40` + freed, nodes freed, zeroed.
11. List `+0x1C4`: for each object: `0x4A1740(&obj)` (this = `+0x1C4`; `TODO(verify)`: removes it) and its vtable `+8`.
12. `0x46EE80` (this = economy `+0x998`); `0x5511A0` on every block (row by row).
13. `0x6654C0(game)`.
14. AI gangs first: for i = 0..3 with alive byte `+0x20C+i` and `IsAiGang(i)`: if `gang_must_go` (flags
    `+0x24 & 0x38000000`, `+0x4CD`, cash `+0x514 < 0`) → `0x6D1410(gang)`; if it still holds → alive byte = 0.
15. `0x6E0890` on each existing gang; `0x557A40` on every block.
16. `0x660B70(game)`, `0x663080(game)`, `0x4BD310(+0x2554)`.
17. Objects `+0x2A4`, `+0x29C` (their sub-object `+0x48`: vtable `+0x50`), `+0x2A0` (`+0x48`: `+0x54`, `+0x50`).
18. `0x484CF0(+0x6F20)`; for each gang 0..3: gang vtable `+0x54`, then `0x6CFB30(gang)`.
19. If the FBI object `+0x2A0` exists: `FbiSuspicion_week` 0x4F5860 for gangs 0..3.
20. `0x669390(game)`.
21. Per-object weekly calls, in this list order: vtable `+0x50` on lists `+0xE4`, `+0x104`;
    **`Junction_week` 0x624550** on list `+0xC4`; vtable `+0x50` on lists `+0x27C`, `+0x64`, `+0x124`.
22. **`Slot_clear_week` 0x47F150** for each non-null slot pointer `+0x6F78 + 4k`, k = 0..1352.
23. vtable `+0x34` on lists `+0x23C`, `+0x25C`, `+0x21C`.
24. **`GoodsWeek` 0x41E260** for ledgers `+0x84A4 + 0x8C·i`, i = 0..3.
25. **`World_cleanup_week` 0x663A00**.
26. Civilians: `g_const_civilians − count(+0x04)` times `Civilian_ctor` 0x5D1D20 + vtable `+0x0C` +
    `List_add_unique` 0x434660 (list `+0x04`).
27. **`Type24_week` 0x6633F0**, **`Population_week` 0x661160**, **`PowerShare_week` 0x6608E0**,
    **`MostWanted_week` 0x5C4C20**, **`History_week` 0x43B370** (this = `[0x7C0038]`).
28. Human gangs: for i = 0..3 with alive byte and `!IsAiGang(i)` and `gang_must_go`: `pending[i] = 1` and the
    alive byte is cleared (the elimination itself is deferred).
29. If week is 1 or 2 and `+0x2EC2`: `+0x16D0 = 1`, `+0x16D1 = 6` (`early_stop`). Else:
    **`GameEnd_check` 0x666F40**; **`HallOfFame_add` 0x667DA0** for each human gang 0..3; if `+0x16D0` set:
    `+0x16D1` = 2 for rank `+0x16D4` 0..2, 3 for a higher rank (`ending_video`).
30. For each `pending[i]`: alive byte = 1, `0x6D1410(gang)`; if `gang_must_go` still holds → alive byte = 0.

Rust pieces: `sim::week::run_week` and `sim::game_end::{gang_must_go, early_stop, ending_video}` implement the
calls at `0x666F40` and `0x667DA0`; the front-end integration is in `game::{gameover,hof}`. Remaining verification
boundaries are in [week_run.md](week_run.md) and [game_end.md](game_end.md).
