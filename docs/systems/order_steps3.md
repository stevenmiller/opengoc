# Guard, raid, bomb, smash up, torch order steps 

Rust: `sim::tick::order_steps3` (`guard_step`, `raid_step`, `attack_step`), wired in `order_steps::step` for order
types 1, 21, 25, 27, 28. Names: `re/names_ordsteps3.csv`. Status: **code-read** from the decompile (no emulator
golden yet); save test `crates/sim/tests/order_steps3_saves.rs` (4 cases on save A).

Shared pieces (as the buy / extort steps): phase 0 = squad ready (`+0xD0`) or a mode-1 stop goal; the walk to the
street spot next to the building (`Pos_is_building` 0x6064C0 → `Pos_street_spot` 0x607530; the order keeps the
building's place); arrival = `Pos_street_tile_near` 0x609F40 (taken as `Pos_building_enterable` for a building,
a street tile passes); line up = bit 8 → bit cleared + squad wait order 0x4DC130 (stub), else `Gangster_walk_squad`
0x4C56E0 and slot `+0x8C(x, y, 0xB, 3, 0)`, phase 2. A failed arrival: sound `4 + (rand() & 1)` (human gang, CRT
draw), **report 0x481290** when the gang ≠ 0xF and flags & 0xA0, done.

## Guard business (1) 0x4CBD00
- Done: on the order's tile → stop goal (mode 0, 12000 ticks: the whole week), slot `+0x80`; else 0x609F40 passes →
  bit 0 and the phase cleared (`& 0xFFFF83FE`, start over); else `Gangster_next_order`.
- Phase 0: squad ready → on the tile: done; else the walk, phase 1. Phase 1: 0x609F40 → line up (sound 0x18, no
  draw), else failure. Phase 2: ready → done, else stop-wait. Other: done. No rival check.

## Raid (21) 0x4D2250
- Done: `Gangster_next_order` when the squad is ready. Phase 1: 0x609F40 and the rival check 0x4DD1B0 → line up
  (sound 0xB); else failure. Phase 2 → phase 3 + `Squad_enter_building` 0x665A90. Phase 3: timer `+8` −= game
  speed while > 0; then on a kind-3 / 9 tile: attack alarm `+0x88(3, 2, 10, 1)` (= `Person_alarm_area` 0x5DD630, mode 1: slot `+0x5C(me, 10)` at once on every person of the street tiles within 3, run 28 G), take = tile slot `+0x110(gangster +0x120
  + 1, +0xAF)` → order `+0x20` and takings `+0x134`, phase 4; with a car `+0x154`: goods 0x628A90 / 0x6287C0 /
  0x628500 limited by the car's room (`+0x120`→`+3` minus `+0x4E`) through 0x6E1150(kind 2 / 1 / 0), then
  `+0x108() / 400 + 1` of kind 1; the controller: 0x1C → `+0x6C(gang, 0xC)` and 0x6DF6E0(gang, 0xC), 0x1E →
  `+0x6C(gang, 0x10)`, other → police tip `+0x144` and `+0x6C(gang, 0xC)`; block `+0x6A` 0x5A2AE0(0xC); block
  `+0x68` (land value) −16 (not below 0); tile `+0x2C(+0x28() | 0x50)`. Done in any case.
- Ported (run 22 M, emulator golden `a simulator test`, 21 cases): the take (a linked part forwards
  `+0x110` / `+0x108` / `+0xA8` to its anchor), the goods (0x6E1150 = `order_steps3::gang_store_goods`: HQ kind 2
  with `+0x54` = 10, then the kind-6 stores of gang list `+0x23C`; non-positive spaces are still summed, so the
  car's load byte can wrap), the controller (0x1C: `+0x6C` and 0x6DF6E0 on its gang `+0x74`; 0x1E: `+0x6C(g,
  0x10)`; others `+0x6C(g, 0xC)`), 0x5A2AE0 = police `+0x48` hostility +0xC for each gang byte of block `+0x6A`
  set. Block `+0x6A` / `+0x68` are those of the **gangster's** block (`+4`, `+6`), not the order's. Stubs left:
  police tip `+0x144` (no draws in any case). The `+0x88` call is the attack alarm (ported run 28 G, `order_steps3::attack_alarm`).

## Bomb (25) 0x4D2950, smash up (27) 0x4D3290, torch (28) 0x4D3AB0
Order flag bit 2 picks the form.

**Inside** (bit 2): phase 0 walk; phase 1 arrival = 0x609F40 + rivals + no officers near the building
(`Other_officers_near` 0x4C6A10 on the order place) → line up (no sound), else failure; phase 2 → 3 + 0x665A90;
phase 3 timer, then:
- bomb: controller of a kind-3 / 9 tile; 0x4DFB70(place) fails → sound 0x28, report, done, hit effects 0x4DE430(50);
  else phase 4, `Projectile_spawn` 0x6651D0(3, place, 0, me, 1), 0x6DF6E0(gang, 100) on a 0x1C / 0x1E controller,
  tip unless kind 2, speech 0xF, bombs (below), effects 400, sound `0x24 + rand % 3`.
- smash: controller of any tile; sound (2 draws: `0x1D + rand % 3`, `0x2D + rand % 3`), tile slot `+0xD0(3, me)`
  (`building_attack::attacked`), tip unless kind 2, phase 4, projectile 1, attitude hit 0x21, block `+0x68` −8,
  effects 100, 0x4C64C0(place) (stub).
- torch: 0x4E03F0(place) fails → sound (1 draw), report, done, effects 50; else sound (1 draw), phase 4,
  projectile 0, attitude hit 0x42, tip, block `+0x68` −16, speech 10, effects 200.

**Outside**: phase 0 the walk to 0x60B5C0 (the door spot, then the far side of the street; stub: the door spot);
phase 1: bit 8 → squad wait order; officers near **him** (0x4C6A10 on his own position) → sound `2 + (rand & 1)`,
stop goal (0, 0xA6); else smash: throw goal (`GoalList_push_throw` 0x5659F0(place, 1, 1)) behind a stop (0, 0x20),
slot `+0xC8` (squad copy), face (0x5D7FA0), speech 3; bomb / torch: stop (0, 0x20), face, speech 0xF / 10; phase 2.
Phase 2:
- smash: 2 draws, tip, attitude 0x21, effects 100, land −8, phase 3 + done.
- bomb / torch: test 0x4DFB70 / 0x4E03F0; fail → throw goal (3 / 0, flag 0), sound 0x27 (no draw), report,
  effects 50 (bomb: bombs), done; success → phase 3, throw goal (flag 1), bomb: sound `0x20 + (rand & 3)`, attitude
  100, tip, effects 400, bombs; torch: attitude 0x42, tip, land −16, effects 200, sound `0x20 + (rand & 3)`; done.

Bombs: lieutenant (`+0xC0`) `+0x198` −1 when it is > 0 or the gang's explosives `+0x340` > 0 (it can go below 0).
Done: smash / torch `Gangster_next_order`; bomb only when the squad is ready (else slot `+0x80`).

## Open (`TODO(verify)`)
- 0x4DFB70 / 0x4E03F0 not decoded: the Rust takes both as success. 0x60B5C0's far-side shift, the raid take
  (tile slot `+0x110`), goods 0x628A90.. / 0x6E1150, block `+0x6A` 0x5A2AE0, tile `+0x28 / +0x2C` flags, the
  controller's `+0x6C`, 0x4C64C0, speech `+0x88`, police tip `+0x144`, 0x6DF6E0: stubs (tick report).
- Emulator goldens (EmuSteps + tools/ordstepcases.py) for these types: not run.
- Not ported: kidnap 0x4D45B0 (1100 lines), export 0x4CB340, own business 0x4CC070, set up 0x4CCEF0, donate
  0x4CE040, recruit 0x4CF0A0 (still named stubs in `order_steps::step`).

## Bomb / torch tests, raid take 

Names: `re/names_ordsteps4.csv`. Rust: `order_steps3::attack_test` / `raid_take_value` (unit tests with the
emulator goldens: `bomb_torch_tests_golden` 15 cases, `raid_take_golden` 8 cases; EmuCall on fabricated objects).

**`Order_bomb_test` 0x4DFB70 / `Order_torch_test` 0x4E03F0** (thiscall, gangster, arg = the order place): no map tile
(`Map_tile_at`) → 0. Else the highest value over the tile's entity list `+0x20` (0x61EF40 / 0x61EF60, head to tail):
officers 0x11..0x14 byte `+0x70` (bomb: `>> 2`), hoods 0x1C / 0x1D / 0x1F whose `+0x84 & 0x1F` differs from the
gangster's: stealth `+0xB0`; everyone else (0x1E, 0x1A, civilians...) 0. Success (1) when that maximum is ≤ the
gangster's explosives `+0xB1` (bomb) / arson `+0xAC` (torch), signed compares. Failure: 0x4C64C0(place) (police
tip `+0x144` when the gang's heat 0x5A4380 > 200, stub) and 0. No random draws, so the draw order is unchanged.

**Raid take**: tile slot `+0x110` = `Tile_raid_take` 0x626620 for kinds 3 / 5 / 9 (vtables 0x780AC0 / 0x77E140 /
0x77FF68); a linked part (class 0x6B7540, `a != -1`) forwards it to its anchor `+0x6C` (not in the World: stub, 0,
`TODO(verify)`). The first argument (squad size + 1) is unused. Business type `+0x44` = 0x96 → 0, nothing else;
otherwise `p` = i16 `+0x56` (last week's profit), take = `p < 1 ? 0 : skill × p / 0x7E + p / 2` (skill = the
gangster's business `+0xAF`) and the flag word gets 0x20 (`+0x88` / `+0x8C`). The raid stores it in the order's
`+0x20` and adds it to the gangster's takings `+0x134`.

Still open: the far side of the street 0x60B5C0 (code-read only: after the door spot 0x6071E0 it moves one tile
across the street when the spot is on a block edge, mirroring the sub-tile `0x60 − s`, checked against the street
piece table `map + 0x1220`; the decompile reads the position before the 0x6071E0 call, check the disassembly).
## Attack alarm (run 28 G)
Slot `+0x88(radius, 2, 10, 1)` of the gangster is `Person_alarm_area` 0x5DD630, **not** a speech (runs 22-27 listed it
as "speech slot +0x88"): code 10 ("attacked", mode 1 = handler `+0x5C` at once) to everybody on the street tiles
(`flags & 2`) within `radius` (civilians flee). Sites (decompile 0x4D0000.c): raid act 3 (before the take), smash up
outside phase 1 3 (after the squad copy, start and face), bomb outside phase 1 0xF and torch outside phase 1 10 (after
push_stop and face, before the start), bomb act 0xF (after the police tip, before the bomb count and `hit_effects`
400), torch act 10 (after the land value −16, before `hit_effects` 200). Rust: `attack_alarm` over
`squad_enter::alarm_area_mode`. Verified: `run23_attackfx_golden` (36) and `run22_raid_golden` (21) still match the
emulator with the alarm touching 49-154 people; `tests/run28_attack_alarm.rs` (radius edges 15 / 10 with a civilian).
