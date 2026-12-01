# Tail phase 1 and the callers of `Entity_unlink_from_map` (helper tailp1, 2026-10-28)

## Tail goal phase 1 (car 0x5DE990 at 0x5DED8F, foot 0x5DF4C0 at 0x5DF8B1)

Read from the disassembly; Rust `tick::tail::{phase1_decide, phase1}` (unit test `tail::tests::phase1_rules`).
Only when the tail goal's sub list is empty (`GoalList_head` 0x563190 = 0):

| His own tile (`Pos_is_club_tile` 0x60B900) | slot `+0xDC` 0x4E1F00(own pos, target) | Then |
|---|---|---|
| no club | — | spot = slot `+0xE0`(target) |
| club | 0 | spot = slot `+0xE0`(no target) |
| club | 1 | spot = slot `+0xE0`(target); spot no club → place `+0x10` = the target's position, phase 2 |
| club | 2 | place = the target, phase 2; car `Tail_walk_to`(place, 1); foot sub list cleared, slots `+0xCC`, `+0x80` |
| club | other | car slot `+0xEC`, pop, slot `+0x80`, return (unreachable: 0x4E1F00 returns 0..2) |

To the spot: car `Tail_walk_to` 0x5E03A0(spot, 1); foot a stop goal 0x565C30(0, 0x50) first (not in case 1 when
the spot is no club), `Path_plan` 0x564060(own pos → spot, 1, 0) into the sub list, slots `+0xCC`, `+0x80`. Then
(all but the pop) `Tail_follow` 0x5E0160. 0x4E1F00 is the emulator-verified `tick::club_tail` (360 cases); the
dispatch itself has no emulator golden (it needs a full game image with vtables) — `TODO(verify)` by EmuCall.
Detectives (0x12 / 0x14, gang 0xF) never reach phase 1. `watch_spot` without an order gives no spot: the Rust
goal then waits (`TODO(verify)`, the original always has an order here).

## `Entity_unlink_from_map` 0x712810 — all 38 call sites (via the thunk 0x405FD3)

Semantics in Rust: `World::unlink_from_map` (off until `World::place_on_map`) and, new,
`World::unlink_until_moved` (off until he stands on another tile: the people's inlined moves join the new tile;
used for the people for hire).

| Site | Function | Rust |
|---|---|---|
| 0x65C45B / 0x4547A3 | `Game_load_saved` / `Game_load_scenario`: every object of list `+0x24` (chunk 15) right after loading | **wired** `World::build_tile_people` (bodies are on no tile after a load) |
| 0x6D8D31 | `Gang_add_member` (then vtable `+4` to the HQ) | **wired** `actions::add_member` (unlink + `place_on_map`) |
| 0x6F9565 / 0x4C0CB2 / 0x760402 | `Hood_released` (alive only) / `Accountant_released` / `Lawyer_released` | **wired** `actions::release_person` (`unlink_until_moved`) |
| 0x663B0F / 0x663B79 | `World_cleanup_week`, list `+0x24` type < 0x0F | **wired** `week_people::world_cleanup_week` |
| 0x74404B / 0x581923 / 0x51905B / 0x4275A7 | Person12 / Person14 / Person11 / Person13 tick, vehicle goal get-in | wired earlier (`patrol::officer` phase 1, shared engine; `TODO(verify)` each class reaches it) |
| 0x75E3B6 | `Hood1B_tick` (lawyer get-in) | wired earlier (`tick::lawyer_orders`) |
| 0x4BF6CE | `Hood1A_tick` (accountant get-in, door 0x615260) | not wired: the accountant never sees his car (`Type1A.vehicle` moved to a child) |
| 0x6F5D5C / 0x4C4351 / 0x460B73 | `Hood_tick` / `Hood1C_tick` / `HoodBase_tick` vehicle goal get-in | not wired: `hood_goals::hood_vehicle_tick` phases 1 / 3 are stubs (doors not ported) |
| 0x5D4E00 | `Civilian_behave` goal kind 9 phase 1 (then 0x622410) | not wired: civilian ride not ported |
| 0x49744A / 0x497452 / 0x49784D | 0x496FF0 (gangster replaced while riding: new + old) | not wired (`officer_die` stub; file busy) |
| 0x4C7A53 / 0x4C7A5B | 0x4C7700 (same, lieutenant) | not wired |
| 0x582B7A / 0x582B82 | `Leader_die` 0x582820 (riding: new + promoted) | counted stub in `tick::officer_die` |
| 0x745308 / 0x745310 | `Detective_die` 0x7450F0 (two) | not wired |
| 0x6643FE | `Game_tick` B2, finished type-7 effects (list `+0x164`) | not in the World |
| 0x51DAD5 / 0x51DF5B | `Effect04_tick` 0x51DAB0 | not in the World |
| 0x6E086A | `Gang_end` 0x6E01B0 | not wired `TODO(verify)` context |
| 0x6D9C90 | after `Gang_sell_property` (function start unknown) | not wired |
| 0x6EFA7D / 0x6EFADF | 0x6EFA50 type-0x23 group back home + refill to 8 members | not wired |
| 0x6F0480 / 0x6F05F1 / 0x6F06B9 | after `Type23_object_by_id` 0x6F02E0 (function start unknown) | not wired |
| 0x618CE0 | 0x618CD0 | not wired |

Note: `population_week::Occupants` finds people by position, so a released hood (off the map in the original)
can still be evicted by `Building_residents` 0x660E60 in Rust (`TODO(verify)`: filter `is_off_map`).

## Getting in and out of a car: the vehicle goal (kind 10) of the other classes (helper getin, 2026-10-28)

Rust: `hood_goals::{hood_vehicle_tick, hoodbase_vehicle_tick, gangster_vehicle_tick, civilian_vehicle_tick}`,
`accountant_orders::vehicle_goal`; save tests `tests/car_get_in_saves.rs` (off the map while riding, back on the
car's tile at get-out, the gangster waiting for his squad, the accountant in the passenger list). Door methods
(`ECX` of each call read with `CallEcx.java 0x615360`): the car is the goal's `+8` for `Hood_tick` / `HoodBase_tick`
/ `Civilian_behave`, the gangster's `+0x154`, the accountant's `+0xAC`, the lawyer's `+0xEC`.

| Class | get in (phase 1) | riding (2) | get out (3) |
|---|---|---|---|
| `Hood_tick` 0x6F5D20 | door open → phase 2, unlink 0x6F5D5C; else ask (no close, no passenger) | look / slot `+0x58`; 0x1D at the gangster's car | door open → at the door (virtual `+4`), pop (no `+0x80`); else ask. Other phase: pop, slot `+0x80` (was missing) |
| `HoodBase_tick` 0x460B38 | phase 2, unlink 0x460B73 (no door) | counter, slot `+0x58` | virtual `+4` to the car's position, pop |
| `Hood1C_tick` 0x4C4212 | ask every tick; waits for the squad `+0x114` seated (kind 10 past phase 1, through a tail goal's head) and on a kidnap (0x14) for a squad-leading target; then unlink 0x4C4351, phase 2, unless `+0x84` bit 7: doors close 0x6152B0, passenger, `Vehicle_go_to` | `Hood_tick`; doors close; at the car | door open and no squad hood in a vehicle goal → door, passengers, pop, path to `+0x10` unless tailing on a 0x12 order ≥ 0x240 away (`TODO(verify)` the base of 0x60AC90), doors close, slots `+0xC8`, `+0x80` |
| `Hood1A_tick` 0x4BF68C | as the lawyer: ask, open → close 0x615260, unlink 0x4BF6CE, passenger, `Vehicle_go_to` | as the lawyer | as the lawyer |
| `Civilian_behave` 0x5D4DBC (kind **10**, jump table 0x5D6A64 index kind − 1; not 9) | unlink 0x5D4E00, then 0x622410 (tram stop list `+0x164`, not modelled → 0) → phase 3 (else 2) | at the vehicle | virtual `+4` to the vehicle, out of `+0x28`, pop; the order becomes a goto (type 0, flag bit 4, place `+0x10`) for good, planned, slot `+0x80` |

`TODO(verify)`: no emulator golden (the parts are door / list book-keeping without arithmetic; an EmuCall would
need a person, a car and its squad in the image). Nothing in Rust creates these goals yet for hoods / gangsters /
accountants (drives are stubs): they come from saved games.

Other callers of 0x712810 rechecked:
- 0x6E086A is not in `Gang_end`: it is `Gang_delete` 0x6E0840 = Gang virtual `+8` (vtable 0x781428). **Wired**:
  `succession` unlinks the old gang object before deleting it.
- 0x6EFA50 (`Group23_regroup_home`, called through the thunk 0x407F22 only) and 0x618CD0 (a vehicle virtual,
  thunk 0x407667, with `Vehicle_slot0_release` / `Vehicle_slots_count_down`) have no Rust counterpart yet
  (`objects_week::t23_week` is 0x6F0320, which moves the members by a plain write): not wired.
