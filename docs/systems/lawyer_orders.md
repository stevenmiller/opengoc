# Lawyer orders, club tail test, riders off the map 

Names: `re/names_tickstubs3.csv`. Rust: `sim::tick::lawyer_orders`, `sim::tick::club_tail`,
`World::unlink_from_map` / `World::place_on_map` (`world/tile_people.rs`), `Election::{enter, is_candidate}`.

## Lawyer orders (`Hood1B_tick` 0x75E0E0) — code-read, ported

- Life state other than 0 / 4 → `HoodBase_tick`. No order → `Lawyer_next_order` 0x75EEA0; still none, in a gang,
  away from his home tile `+0x3E/+0x3F`, not `+0x84` bit 7 → a return order 0x10 to his home tile, slot `+0x80`.
- Lists (disassembly): queue `+0x88`; a finished order is appended to **`+0x110`** (`Type1B::routes`), goals deleted.
- With goals: vehicle goal (kind 10) → the car part below; a walk (kind 2) during employ police (0x26, phase 0,
  `counter & 0xF` ≠ 0) looks for a policeman (0x7607C0: square rings 0..9, 0x760690) and offers the bribe
  (run 22 F, below), then `HoodBase_tick`; any other goal → `HoodBase_tick`.
- Without goals, by type: 0 (x = −1 → order deleted), 13, 16: phase 0 → `& 0x87FF | 0x400` (phase 1) and
  `Lawyer_go` (16 with `+0x84` bit 23: `0x60B040(25)` target spread); phase 1 → done; done → next order.
  4 and unknown types → next order. 0x26 employ police 0x75FFF0, 0x29 bribe officials 0x75F940: run 22 F, below.
  0x27 go straight 0x761CC0: done; gang `+0x4E8` 0 → 1 and then every AI gang's stance towards this gang
  (`+0x4BB + g`) = 3; report 0x439560. 0x28 run for office: done; not a candidate (0x4BCCC0) → gang `+0x4CB` = 1,
  `Election_enter` 0x4BC040; report kind 0xF (0x439470). 0x2A back to crime: done; gang `+0x4E8` = 0; report kind
  0x12 (0x439740). 0x2B drop out: done; a candidate → `+0x4CB` = 0, `Election_withdraw`; report kind 0x11
  (0x439650). Each then → next order.
- In the human turn (`Lawyer_week_plans` 0x760E00 → `Lawyer_start_plan` 0x75F2A0) a 0x2A plan also ends the
  current order at once: the new order is queued, the current one gets `+0xC |= 1`, gang `+0x4E8` = 0, report 0x12,
  then `Lawyer_next_order` 0x75EEA0 (`human_turn::lawyer_next_order_now`, run 50 d; was left to the tick).
- `Lawyer_go` 0x75EC00 = `Detective_go`'s drive test (`patrol::point::drives`) on his car `+0xEC`; walking: the
  order is planned with type 0 and `+0x50` = 0, slot `+0x80`. `Lawyer_drive` 0x75ED20 = the detective's `board`
  for one person (door picked from his own position).
- Vehicle goal: phase 1 — door asked for (0x615240) every tick; open → that door closes (0x615260), he leaves the
  map (0x712810), phase 2, and unless `+0x84` bit 7 joins the car's passengers and the car is sent (0x617010).
  Phase 2 — counter + 1, slot `+0x58` when `(old + 9) & 0xF == 0`, position = the car's. Phase 3 (message 6) —
  door open → out at the door (set position: back on the map), off the passenger list, goal popped, walk to the
  goal's destination planned (type 0 for the call), slot `+0x80`; else the door is asked for. Other phases → pop.
- Run 22 F: the candidate test 0x4BCCC0 / enter / withdraw run on the election of chunk 23
  (`election_week::load` / `store`, gang slots = gang objects); the last-week report entries 0xF / 0x10 / 0x11 /
  0x12 (0x439470 / 0x439560 / 0x439650 / 0x439740: `+0` = 0, a one-byte buffer with the gang index) are made.
- Note: `accountant_orders::go` tests `Type1A.vehicle`, which the World builder moves out into the `vehicle` child,
  so the accountant never sees his car (the lawyer uses the child).

## `Election_enter` 0x4BC040 / candidate test 0x4BCCC0 — verified (440 emulator cases)

`tools/electioncases.py`, `a simulator test`. Enter compares the first `count − 2` slots by the
gangs' index byte `+0xF8`, then writes slot `max(count − 2, 0)` unless that index is 4 and counts up (with fewer
than 2 candidates the gang lands in slot 0). The test searches all four slots whatever the count (`3 + slot`).

## `Gangster_club_tail_test` 0x4E1F00 — verified (360 emulator cases)

`tools/clubtailcases.py`, `a simulator test`, `tick::club_tail`. The tile walked is the
**target's** (0x4E2050). Not a club at `pos` → 0. `best` = max intimidation `+0xB2` of the gangster and his squad
`+0x114`; a hood-class target (0x1A..0x1F) gives its gang (else 0xF) and for 0x1C / 0x1D / 0x1F stealth
`+0xB0 >> 2`; "may go in" is cleared for a boss (0x1E) or a target on a kind-2 tile with `+0x54` = 10 (code-read,
not in the golden). Each gangless 0x1D on the target's tile: `(att(target gang) − att(own gang)) / 8 − stealth +
best` > 0x10 → 2 at once when ≥ 0x30 and "may go in", else result 1. The caller (tail phase 1, 0x5DE990 /
0x5DF4C0) is ported: [tail_phase1.md](tail_phase1.md).

## Riders off the map (`Entity_unlink_from_map` 0x712810)

`World::unlink_from_map` (tile at the entity's position must exist: leave its entity list and the body list, mark
off the map) and `World::place_on_map` (the tile part of `Entity_set_pos` 0x7125C0). While off the map
`sync_tile` keeps the entity off every tile. Wired: police / detective / FBI boarding (`patrol::officer` phase 1,
`patrol::squad::board_wait`) and the lawyer; getting out (`officer` phase 3, `squad::leave_car`, lawyer phase 3)
places them again. Not saved: after a load riders are on their tiles again (`Entity_load` attaches them too).
Other callers of 0x712810 (Hood_tick, Hood1C_tick, Civilian_behave, Person11/13_tick, 0x4BF6CE accountant, Gang_add_member,
the week cleanup …): all 38 sites and their state in [tail_phase1.md](tail_phase1.md).

## Bribe officials 0x75F940, employ police 0x75FFF0 (run 22 F)

Names: `re/names_run22f.csv`. Rust: `lawyer_orders::{bribe_officials, employ_police, look_for_police,
find_police, detective_bribe, pick_place}`. Emulator golden: `tools/run22_lawyer.py`, `crates/sim/tests/run22_lawyer.rs`.

- Bribe officials (0x29, target `+0x1C`): done → `GoalList_push_stop`(1, 0) + slot `+0x80` (the order never
  finishes by itself). Phase 0: target type 0x11 / 0x12 / 0x15 / 0x16 / 0x20 / 0x21 → place = his home tile
  (`+0x3E/+0x3F`, sub 0x30), phase 1, `Lawyer_go`; else done. Phase 1: no / dead target or the place not a
  building (tile kind 1..10) → done. `Actor_attitude`(g) > lawyer `+0x80` + 0x30 → refused: speech (CRT rand % 3,
  human gang), done, hostility + 0x10 (vt `+0x6C`), squeal byte `+0x20 + g` > 200 → crime event 0x7615F0
  (`crime_commit::tip_simple`),
  the order-failed report 0x481290 unless gang 0xF. Accepted: phase 2 (`& 0x8BFF | 0x800`), speech (one CRT draw); type 0x12
  with a police event (0x579770) / 0x15 with a police or FBI event (`+0x30`) → the event drops (`+0x14 & ~0x1C | 3`,
  `+0x28` = 1); 0x16 with an event (`+0x34`) → every witness (`+0x1C`) and juror (`+0x3C`) not already marked for the briber's gang receives the one-based
  case marker for the lowest gang slot represented among the event's perpetrators (`+0x10`); witnesses use the
  civilian marker `+0x64` bits 13–15, jurors the actor marker `+0x24` bits 24–26 (0x7250F0 / 0x5DDC60 /
  0x5A47E0 / 0x5DDCD0 / 0x5A4870);
  otherwise (and 0x11 / 0x20 / 0x21) hostility × 80 % (vt `+0x68`) and fear × 110 % (clamped). Then price
  vt `+0x64`(g) (police 0x51B290, detective 0x74AA20, judge 0x487220, attorney 0x4FBF20, mayor 0x4C3250, chief
  0x579820) from gang `+0x514` to `+0x500`, vt `+0x34` (`+0x24` bit 16 + g; actor-save byte 7, implemented by `tick::order_business::set_bribed_flag`). Phase 2: timer `+8` −=
  game speed `+0x16D8` while > 0, then done.
- Employ police (0x26): phase 0 → place 0x760560 (random set block of the order's grid `+0x28`, then tiles
  `5·block + rand % 5` until `Pos_walkable`(1), pavement sub-position) and `Lawyer_go` — the phase stays 0. While
  walking (walk head goal, `+0x44 & 0xF` ≠ 0) 0x7607C0 searches his tile and rings 1..9 for a policeman (→ his
  detective `+0x88`) or detective on a street tile, not on the payroll (`+0x90` bit g; `+0x94` bit g is not kept,
  taken as clear), alive, in line of sight. Found: spot iterator at the detective (0x60BE40, one draw), free street
  tile (0x608B00), first spot = meeting place; `Detective_bribe` 0x74A090: hostility − fear > lawyer `+0x80` →
  hostility + 0x10, refused (speech 0x42, `crime_commit::tip_simple` when he is a squealer); else his `+0xC0` event with a gang perpetrator drops, he
  (new order if none) and every member with an order: walk to the next spot, watch the lawyer 12000, walk back
  (run 0), slot `+0x80`. Accepted → order target = detective, phase 1, goals cleared, watch him
  `rand % 0xA0 + 0xA0`, walk (run 1) to the meeting place, slot `+0x80`. Phase 1 without goals: 0x75D3B0 on the
  detective and each member (not on payroll → bribe entry `{attitude / 2 + 0x32, him, 0}` on the lawyer's
  `+0xCC`, hostility −= hostility / 2, `+0x90` |= bit g), message 1 to the detective (release), phase 0, speech
  (one CRT draw).
