# Goal tree: state of the walk and the Extort node (helper aitree, 2026-10-28)

## What exists in Rust (checked 2026-10-28)

The goal-tree walk and the planning driver are ported and wired; the parity line "goal-tree walk/planning not in
Rust" is out of date:

- `sim::gang_ai_tree::expand` = `GangTreeNode_expand` 0x6773F0 — **verified** (tools/treecases.py, 6 emulator
  cases, test `gang_ai_turn::tree_walk_golden`).
- `sim::gang_ai_turn::tree_turn` = `GangTree_turn` 0x677DE0 on the World (tree read from / written back to the gang).
- `sim::gang_ai_turn::ai_plan` = `Gang_ai_plan` 0x6D4690 (tree, jobs, men, orders, recruit node, arming), called
  by `sim::week` in the weekly turn (`Gang_ai_plan` step).
- Handlers on the World: 49, 25, 22, 23, 1, 14, 45, 24 and now **15 (Extort)**. Every other type keeps its node
  (result 1, listed in `TreeTurn::unported`). Met on `save A` and still unported: 31 Officials, 32 FBI,
  41 Assets, 30 Recruit (as a tree node; the "more men" Recruit node is ported), 6 Set Up Illegal, 46 Buy Vehicles,
  26 Attack Enemy, 50 Elections.

## Extort (type 15, 0x695790) — `sim::gang_ai_extort`

Read from the disassembly (the decompiler hides the callback's grid `this` and the gang grid):

1. Grid 200 × 160 (map blocks × 5). Budget = `(i16)(Order_budget(18) × 9) × 6` (1296 on the shipped map:
   `Order_budget(18)` = 24).
2. Spiral 0x60AD60 from the HQ tile `+0x2D0/+0x2D2` over the map with callback 0x690F20 → 0x690F50
   (`this` = node; grid, &count, &budget):
   - `budget <= count` → stop (0);
   - the cell must be inside 200 × 160, clear in the grid **and in gang `+0x55C`**;
   - tile kind 3 or 9, its own anchor (0x5C4610: kind 3/9 virtual `+0x11C` = 0);
   - `Pos_street_tile_near` 0x609F40 with the gang index (draws: one `rand() % 4`, centre tiles search the ring);
   - not controlled by any gang 0..3 (virtual `+0x58(g)` for g = 0..3), not owned by us (`+0x60(gang)`);
   - then the cell is set in both grids and counted.
3. n = count / 24, at least 1 (only tested for zero): block orders 18 (`GangPlan_block_orders` 0x6753B0, manpower
   1), node `+0x44` = 1, result **2**; nothing → **0** (the parent re-plans).

Gang **`+0x55C`** (not saved): a 200 × 160 grid made by `Gang_ctor` (0x6CB116 region), cleared by
`Gang_week_update` (0x6D08A0) and used by nothing else (instruction search): the tiles the Extort nodes took this
week, so two Extort nodes of one tree do not plan the same tiles. Rust keeps it in `WorldHandlers::planned_55c`,
fresh per `tree_turn` (`TODO(verify)` that no plan runs twice between two weekly clears).

Verified: callback 0x690F50 on a fabricated 1 × 1 block map, 15 EmuMap cases (`python -I tools/extortcase.py`):
result, count, both grid bits and the draw count equal `gang_ai_extort::extort_cell` (test `cell_golden`).
On `save A` (`tests/gang_ai_extort.rs`, needs the assets for the door table): gang 1 fills the budget
(1296 tiles, 10 orders), gang 2 takes 1124 tiles (10 orders).

Open (`TODO(verify)`): the tile virtuals `+0x58` / `+0x60` are read from the saved controller / owner links
(`tile_links` `+0x2C` / `+0x30`); the world without assets has no door table, so every street-spot test fails and
Extort returns 0 there (as the other street-spot handlers).
