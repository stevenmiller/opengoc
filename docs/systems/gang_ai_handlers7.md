# Goal tree: Rob Business candidates, Obtain Info (helper aihandlers7, 2026-10-28)

Rust: `sim::gang_ai_handlers7` (`crates/sim/src/gang_ai_handlers7.rs`), wired into `WorldHandlers`
(`crates/sim/src/gang_ai_turn.rs`: nodes 12 and 29). Tests: `crates/sim/tests/gang_ai_handlers7.rs` and the unit
test `pos_random_near_golden`. Names: `re/names_aihandlers7.csv`. Pattern as [gang_ai_handlers5.md](gang_ai_handlers5.md).

Goldens:
- `python -I tools/handlers7case.py` (EmuCases, 23 cases): 0x6911E0 itself on a fabricated 3 x 2 block map (fake
  tile vtable for kind / controller / security / linked record, the real `Tile_anchor`, `BitGrid_get`, list
  appends; `Actor_attitude` 0x5A4400 and `Pos_street_tile_near` 0x609F40 replaced by table lookups). Test
  `handlers7_rob_list_golden`.
- `python -I tools/handlers7info.py` (EmuCases, 15 cases): the Obtain Info handler 0x6761B0 on a fabricated 8 x 6
  block map (fake vtable: kind, `+0x90` known, linked record; real BitGrid functions, `Spiral_walk` 0x60AD60, the
  callback 0x675D30 / 0x675D60, `Tile_anchor`); 0x60B040 replaced by `ret 4`, `GangPlan_block_orders` 0x6753B0 by a
  grid dump. Result, `+0x44`, draws, the found grid, gang `+0x57C` after. Test `handlers7_info_golden`.
- `tools/mapcase.py near` (EmuMap on the path_maps test maps): 0x60B040 alone, cases / golden in
  `crates/sim/tests/near_cases/` (10 cases on town4; 0x60B040 never returns on maps without an enterable building).

Both tools accept `H7_SPEC=<file>` (write the spec only) / `H7_OUT=<file>` (parse a saved output), since PowerShell
may refuse to run `the analysis runner` from Python.

## Rob Business candidates 0x6911E0 - verified

thiscall (ECX = node, arg = list), `ret 4`.

1. The police chief's (game `+0x29C`, actor `+0x48`) attitudes `Actor_attitude(g)` for g = 0..3 go into
   `att = [127, a0, a1, a2, a3]`. `best` = the first strict maximum; **its entry is zeroed**; `second` = the
   maximum of the zeroed array.
2. Blocks, x outer, y inner (game `+0` block table, index `by * w + bx`). A block is skipped when:
   - it is in our territory (gang `+0x54C`);
   - temper `+0x4BA` != 2 and it is in the territory of another gang slot (0x666AC0, pointer != ours) whose
     stance `+0x4BB + g` is not 3 / 4 (Aggression / War);
   - a patrol byte `+0x6A + i` (i = 0..3) is set and `att[i + 1]` (zeroed array) equals `best` or `second` —
     so the best-liked gang's own patrol never blocks (its entry is 0), case `patrol_best`;
   - no patrol byte is set and `best` or `second` is 127 (the chief likes nobody more than neutral).
3. In a kept block, the inner tiles (x offset 1..3 outer, y offset 1..3 inner): kind (vt `+0x20`) 3 only (not 9),
   **`Tile_anchor` of the absolute position compared with the offsets (a, b)** (bug **GA16**: only block (0, 0),
   or a linked tile whose anchor record sits at (a, b), qualifies), controller (vt `+0x68`, compared as a byte)
   0xF or a gang other than us at Aggression / War, security (vt `+0xE4`) < 4, `Pos_street_tile_near` 0x609F40
   (position = block corner + (a, b), arg = our slot; draws) non-zero. Appended unless already present.

`rob_candidates(.., fix_ga16)`: the fix compares the anchor with the tile's position.

World (`rob_candidates_world`): chief attitudes from `lists.t21` (128 without a police object, `TODO(verify)`),
temper `personality[6]`, stance `+0x4BB`, block `v_6a` patrol bytes, the street test as the Extort callback
(block centre: `centre_search`, else `building_enterable`), controller from the tile link `+0x2C` (hood types
0x1C..0x1F: `+0x84 & 0x1F`, gang object: its slot), security as the building window (0x524720), linked kind-3
parts (`a != -1`) taken as non-anchors (`TODO(verify)`: the linked record's position is not followed). Profit
group = economics record `+0x34` of the tile's business type (`k3.b_44`).

**Wiring** (`rob_business_world`): candidates, then `gang_ai_handlers5::rob_business` with
`hoods::gang_size` and `Tile_gang_bits` of the HQ tile (`TODO(verify)` the ECX of 0x528FB0 there); raid orders
(21) at the business tiles with the manpower. GA5 (`Err`) -> the node is kept, unported. On `save A`
gangs 1 and 2 run node 12 (twice each): the list is empty (GA16), result 0, no draws.

## Obtain Info (29, 0x6761B0) - verified (informer flag 0x80: run 24)

Node `+0x08`: target t = low 4 bits, 0x40 (asked by the building attacks: no effect here), 0x80 (asked by Attack
People: informer purchase).

Without 0x80:
1. A local block grid (map blocks); budget `info_search_budget(game +0x86E8, game +0x1878)` (unsigned).
2. Centre: when our intel grid about t (gang `+0x5A8 + 0x94 t`, BitGrid) has cells, its mean cell (0x411FF0) —
   no draws; that is a block cell but it is used as a tile position (divided by 5 below), so the search starts
   near the map's top-left corner (`TODO(verify)` the intel grid's size; cases `intel_mean`, `intel_far`). Else the
   HQ `+0x2D0` of gang slot t (0..3; an empty slot leaves the position uninitialised), our own for t = 15, any
   other t -> **0** (no draws); x then y `+= rand() % 100 - 50` (16-bit, clamped 0..199 / 0..159), then 0x60B040
   with radius `info_search_radius(gang +0x80)`.
3. `Spiral_walk` 0x60AD60 from (x / 5, y / 5) over map width x height blocks with callback 0x675D30 ->
   0x675D60(node; x, y, grid, &budget): skip a block set in gang `+0x57C`, with **x <= 0** (column 0 never
   searched) or outside the grid; budget <= 0 stops the walk; else the tiles x offset 1..3 (outer), **y offset
   0..3** (inner): the first of kind 1..10 (signed byte), not known to us (vt `+0x90(our slot)` = 0) and its own
   anchor sets the block in the grid and in `+0x57C` and takes one from the budget.
4. No block -> 0. Else `GangPlan_block_orders` 0x6753B0(grid, 12): explore orders over the blocks; `+0x44` = 1,
   result 2.

With 0x80 (run 24, disassembly 0x676228..0x676356, `sim::gang_ai_handlers7::obtain_info_informer`; EmuWeek golden
`crates/sim/tests/run24_aiplan.rs`): every informer of game list `+0x144` (sold this week or not) with
`Informer_knows(t) > 0` (0x631F10: `+0x9C[t]`, 0 in a network game) is priced with `Informer_price(t, our slot +0xF8)`
(0x631F40); the first one with the lowest price wins (a later one only when **strictly** cheaper); none -> 0
(`+0x44` untouched). Price < allowance `+0x518`: 0x631FC0 on the chosen informer (we get to know the first
`+0x9C[t]` members of gang t we did not know), allowance and cash `+0x514` - price, `+0x44` = 1, 2. Else a Gain Money
child (type 1, `+0x08` = price, 0x674590) expanded at once (0x6773F0): 0 -> deleted, 0; else kept (child slot
`+0x48 + 4 n`, at most 20, a full list deletes it, 0), `+0x44` = 0, 1 (a finished child, 2, is kept too). t is the
low nibble; t >= 5 reads past the five `+0x9C` slots (`TODO(verify)`, taken as 0).

`+0x9C` is not saved: the constructor 0x630B30 zeroes it and only the organiser's informer list 0x751230 (called by
0x5FD8A0) fills it through 0x6317B0 for the player's slot (`World::informer_knows`, `informer::store_knowledge`; the
Rust front end does not call it yet). So after a load nobody knows anything and the branch returns 0. Only Attack
People (28, never created) sets 0x80, so the branch is latent in the original as well.

### 0x60B040 (`Pos_random_enterable_near`)

thiscall (pos; r). Up to 50 tries: x = `rand() % 2r - r + x`, y likewise (16-bit, clamped 0..199 / 0..159);
`Map_tile_at` non-null, kind 1..11, `Pos_building_enterable` 0x609CF0 (one more draw) -> the position becomes
`Tile_anchor` of the tile, sub 0x30 / 0x30, return 1. After 50 misses r += 5 and again (never gives up; Rust stops
after r > 1000, `TODO(verify)`). `sim::gang_ai_handlers7::pos_random_near`.

### World

`obtain_info_world`: the intel grid of t from `h3.intel` (rebuilt by `GangIntel_update` at the start of the tree
turn, [gang_intel.md](gang_intel.md); the grid holds blocks, so the mean-cell branch's `/ 5` is bug **GA22**), game
`+0x1878` = crime record 12's order time (explore; run 34 J emulator save D: 36 blocks = 4 × 9, was taken as 0),
gang `+0x80` = the gang object's intelligence,
gang `+0x57C` kept in `h3.planned_57c` (fresh each tree turn: the original clears it in the weekly update
0x6D08A0), the explore areas through `gang_ai_recruit::block_orders` with the explore order time from our HQ.
On `save A` gangs 1 and 2 each run two Obtain Info nodes (children of 55 and 57); 9 explore orders per gang.

## Open

- Obtain Info with an empty gang slot t (0..3) uses an uninitialised position (stack garbage) as the centre:
  still `Err(Unported)` (node kept, 1); not reachable while Attack Enemy drops missing targets.
- Our intel records (gang `+0x5A4 + 0x94 t`: grids, business lists) in the World: needed by 29 (centre), 55 / 57
  / 56 / 59.
- The ECX of `Tile_gang_bits` in Rob Business (gang_ai_handlers5.md).
- Game `+0x1878`: no writer found in the decompiled code.
