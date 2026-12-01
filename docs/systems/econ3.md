# Economy 3: kinds 5 / 8 / 9 weekly, property sales, people cleanup, construction cost

Status: **ported and partly verified** (EmuCall oracle `tools/econ3_cases.py`, 14 cases; tests
`a simulator test`). Rust: `sim::legal_week` (wiring, `Block_clear_destroyed` 0x557A40, week step 15),
`sim::tile_sale` (sale, cleanup, look re-roll), `sim::building_window::fields` (cost / weeks). Names: `re/names_econ3.csv`.
Continues [legal_business.md](legal_business.md) "Weekly turn".

## Slot `+0x18` per tile class (VtSlot)

| Kind (vtable) | Slot `+0x18` |
|---------------|--------------|
| 1 (0x77F710), 10 (0x7801B0) | `Tile_week_generic` 0x527640 |
| 2, 4 (0x781600, 0x781B58) | 0x6ED000 |
| 3 (0x780AC0), **5 (0x77E140), 9 anchor (0x77FF68)** | `TileKind3_week` 0x6272B0 |
| 6 (0x77F8B0) / 7 (0x77FAC8) | 0x52D330 / 0x55F270 |
| **8 (0x781A10)** | 0x6FD880 |

Correction: 0x6FD880 belongs to **kind 8** (ctor 0x6FD6B0 installs 0x781A10; kind 10's ctor 0x5A89E0 installs 0x7801B0),
not kind 10 as legal_business.md said; the "kind-10 state 4 branch" is kind 8's byte `+0x44 == 4`.
(`tools/tileweek_cases.py` maps 8 -> 0x7801B0 and 10 -> 0x781A10, i.e. swapped.)

Kinds 5 / 9 use kind 3's layout (cost `+0x60`, counters `+0x64 / +0x66 / +0x68`), so they share the kind-3 path in
`legal_week` (hood / gang: cleanup, construction instalments, statistics, sale; else generic + hostility). Kind 9
linked parts (`a != -1`, class 0x781260) are not anchors and are skipped as before.
Oracle: `k9_hood_build`, `k9_gang_build_state4`, `k5_hood_build`, `k9_gang_open` = Rust.

### Kind 8, 0x6FD880

Dead controller dropped; then if byte `+0x44 == 4` and countdown `+0x35 != 0`: `Look_reroll` 0x726670(tile look `+0x0C`,
state) and countdown := 0, **nothing else** this week (no band, no profit, no flags); otherwise `Tile_week_generic`.
0x726670 clears look byte `+0x12`; for state 3 it re-rolls (game rand 0x712500) colours `+0x0E` / `+0x10`, piece 0 =
the record's ground piece, and for 3 <= n <= 5 the middle pieces 1..n-2 and the top piece from one sequence of the
record (count and record kept). Rust: `tile_sale::look_reroll` (needs the data-file tables; without them only `+0x12`).
Oracle: `k8_44_4_cd3`, `k8_44_4_cd0`, `k8_44_3_cd3`. The state-3 re-roll itself: 10 EmuTrace runs of 0x726670 on
fabricated look tables (`tools/reroll_cases.py`: n = 1..6, states 0 / 2 / 3; n = 2 and n = 6 change only piece 0)
= test `tile_sale::tests::golden_look_reroll` (run 9).

## People cleanup 0x61FD20

Called by `Tile_week_generic` (after the band) and by the hood / gang branches of 0x6272B0 / 0x52D330 / 0x55F270.
1. tile slot `+0x3C` (0x61F290): the body list `+0x24` is emptied into game list `+0x24`;
2. each entity of the list `+0x20` leaves the tile (slot `+0x34`, 0x524710 -> 0x61EEF0) when: type `< 4` with word
   `+0x0C == 0x1F`, or type 7 (both first `List_append_unique` to game `+0x24`); position `+4 / +6` not the tile's and
   `+4 != -1`; **type >= 0x10 (every person)**; type 0x0C..0x0E whose id `+0x80` names an object that is in game list
   `+0x24` (an unknown id: the entity is destroyed, virtual `+8`). After each removal the walk restarts at the head
   (same result as one pass).

So once a week every person standing on a building tile (any kind that runs the generic path or a hood / gang
branch) is taken off its entity list; he returns when his position is set again. `TODO(verify)`: Rust's
`World::sync_tile` re-adds a person at the next sync even if he did not move. Oracle: `cleanup_keep1`,
`cleanup_person1`, `cleanup_a1`, `cleanup_a2`, `cleanup_b` (the 8-entity case exceeds the cmd line length of
analyzeHeadless.bat, split in a1 / a2) = `tile_sale::cleanup_rule`.

## Gang_sell_property 0x6D8E60

`this` = selling gang, arg = tile. Nothing unless `Tile_controlled_by_gang(this +0xF8)` (virtual `+0x58` 0x61FBE0:
tile kind byte `+7` in 1..10, controller type 0x1C..0x1F with `+0x84 & 0x1F` == the slot). By kind (virtual `+0x20`):
kind 1 needs the controller to be the gang itself; kinds 2 / 3 / 9 / 6 / 7 a 0x1C whose `+0x74` is the gang; 4 / 5 / 8 /
10 never sell. Then cash `+0x514` and other income `+0x4F8` += virtual `+0xE8`, and the tile leaves the gang list
`+0x1FC` (2) / `+0x1DC` and `+0x21C` (3, 9) / `+0x23C` (6) / `+0x25C` (7). Returns 1 when sold.

Virtual `+0xE8`: kinds 1 / 2 / 6 / 7 / 8 / 10 0x527890 = `+0xAC(0)` (drop the controller, which closes the building)
then `+0xE0(0xF)` (the net-worth value: land price / 0x52C8D0 / 0x55EBF0); kinds 3 / 5 / 9 0x626FA0 = a new Actor
(`Actor_ctor` + virtual `+0xC`, appended to list `+0x27C`) becomes the controller, then
`LegalBusiness_earning_value` 0x627DE0 (the raw earning value, no x 6 / 5; side effect `+0x56`).

Callers in the week (flag 0x200 = the player's sell order): `Tile_week_generic` only for a 0x1C controller (seller =
its `+0x74`), so a kind-1 lot never sells there; the hood / gang branches with any controller (seller = the gang
controller itself, else `+0x74`). The sale does not clear flag 0x200; the new controller (none / an Actor) stops
further sales.

Oracle `k6_hood_sell` 4400 (kind 6, land 0x35), `k7_hood_sell` 1100, `k6_gang_sell` / `k6_hood_sell_other_gang` no sale.
These ran with the kind-6 / 7 controller getters 0x52D030 / 0x55ED70 (they follow `Tile_anchor`, which fails on the
fabricated block once `+7` holds the kind) and the set-controller virtuals 0x52CFA0 / 0x55ECE0 / 0x525710 stubbed, so the
value is the one of the **open** building; Rust drops the controller first (`tile_controller::set_controller`, which
closes it) and so credits the closed value (kind 6 land 0x35: 3300), as the unstubbed code should. `TODO(verify)`:
an unstubbed run with real person objects; the new owner Actor of 0x626FA0 is a copy of the first Actor of `+0x27C`
(its virtual `+0xC` init and draws are not reproduced).

## Kinds 2 / 4 weekly 0x6ED000 (run 22, `sim::kind2_week`)

1. dead controller dropped; 2. controller neither 0x1E nor 0x1C (or none): `Tile_week_generic` 0x527640, then 6.;
3. hood / gang: people cleanup; countdown `+0x35` != 0: first week (`+0x40` bit 0 clear) bit 0 set and `+0x68 / +0x6A /
+0x6C` (u16, zeroed) added to game `+0x84F0 / 4 / 8 + 0x8C g` (g = the seller gang's `+0xF8`); works bit: `+0x70 /
countdown` to `+0x508` (state 4) / `+0x504`, off cash and `+0x70`, countdown - 1; at 0: 0x558EC0, bit 0 cleared, state
0, bit 14 cleared, flag 0x100; 4. flags 0x40 = NOT 0x100, `& ~0x400`; 5. flag 0x200: `Gang_sell_property(seller)` and
**return**; 6. `Kind2_suspicion_reset` 0x6EC950; 7. controller of the hood classes (0x1A..0x1F), state 0, flag 0x100:
`Fbi_new_racket_event` 0x4F7750 (new FBI event unless one, not dropped, already names this tile, type and controller;
event type 0x2D.. by illegal type, none for type 10; evidence = tile `+0x44`); 8. illegal type 2: 0x6EC740, 8: 0x6EC640
(weekly production `+0x4C`, counter `+0x6C` / `+0x68` capped at record capacity `+0x4F` x 100 / x 1000, `+0x50` +=).

## Construction cost / weeks (building window)

"Cost:" / "Time: %i weeks" while the state (virtual `+200` 0x5268B0) is not 0: cost getters 0x628D10 (kinds 3 / 5 / 9,
`+0x60`), 0x6EE4D0 (2 / 4, `+0x70`), 0x52D6E0 (6, `+0x6C`), 0x55F530 (7, `+0x4C`); weeks = virtual `+0xC0` 0x526890
(byte `+0x35`). The only caller of 0x628D10 is `BuildingWindow_build_text`. Rust: `building_window::fields` fills
`text::Fields::construction`.

## Save A after the change

One `legal_week::week`: 2645 generic runs (was 2154: the kind-9 anchors), 1813 owner fear messages, 102 hostility
changes, 1398 entities / bodies taken off building tiles, no sale, no kind-8 `+0x44 == 4` tile.
