# Goal tree: Recruit (30) as a node, Recruit Lawyer (39), Recruit Accountant (53) (helper aihandlers8, 2026-10-28)

Rust: `sim::gang_ai_handlers8` (`crates/sim/src/gang_ai_handlers8.rs`), wired into `WorldHandlers` (types 30, 39, 53;
tree bytes `+0x49` / `+0x4A` in `WorldHandlers::h8`). Tests: `crates/sim/tests/gang_ai_handlers8.rs`.
Names: `re/names_aihandlers8.csv`. Pattern as [gang_ai_handlers5.md](gang_ai_handlers5.md); the Recruit node itself
and the block orders are [goldens_aiweek.md](goldens_aiweek.md) / `sim::gang_ai_recruit`.

## Recruit (30, 0x6760B0) as a tree node

`recruit_node` (verified earlier, 25 draws for gang 1): no tile → **0**; else its block orders (type 15, manpower 1,
`+0x54` = node `+0x40`) go on the planning list, `+0x44` = 1, **2**. Made by Make me Strong (22).

## Recruit Accountant (53, 0x6768D0) — verified (office branch)

1. Gang accountant `+0x488` set → **0**.
2. Candidates `+0x27C` in order (cursor `+0x284`, `+0x298`): the **first of type 0x1A** is hired, no money test:
   if he belongs to a gang (`+0x74`) `Gang_remove_member` 0x6D87A0 there, and when his life state is 3
   (`+0x24 & 0x38000000 == 0x18000000`) he is taken out of game list `+0x24` and the state cleared; then
   `Gang_add_member` 0x6D8D10 (wage paid = demand), budget `+0x518` −= wage paid (`i16 +0x7E`), `+0x488` = him →
   **2** (`+0x44` untouched).
3. Tree byte `+0x4A` already set (offices searched this turn) → `+0x44` = 1, **2**.
4. `+0x4A` = 1; the office grid (200 × 160): every block (y outer, x inner), its inner 3 × 3 tiles (block tile
   array `+0x18`, x outer 1..=3, y inner 1..=3): kind 3 (vt `+0x20`) with business type (vt `+0x12C`) **0 or 'C'**,
   its own anchor (`Tile_anchor` 0x5C4610), `Pos_street_tile_near` 0x609F40(gang `+0xF8`) ≠ 0 → cell set (the Pos
   passed is not changed: the cell is the tile). One `rand() % 4` per door scan (block centres not of kind 2: the
   gang-owned search, as the Recruit node).
5. Node `+0x40` −= 6 (also when nothing was found). Cells → `GangPlan_block_orders` 0x6753B0(grid, 15),
   `+0x44` = 1, **2**; none → **0** (the flag stays set).

## Recruit Lawyer (39, 0x676D60) — verified (office branch)

1. Lawyer `+0x48C` set → **0**.
2. Candidates of type **0x1B** in order: affordable when `Gang_wage_bill` 0x6D3B20 + `Hood_wage_demand` 0x4607B0
   (him, gang `+0xF8`) < `+0x4F0 + +0x4F4` (this week's legal + illegal income) **or** `+0x4FC` (wages) < `+0x514`
   (cash) / 20 (C division). The first affordable one is hired as in 53 (into `+0x48C`) → **2**.
3. Some 0x1B candidate was not affordable → a **Gain Money** (1) child with `+0x08` = the **last** such candidate's
   demand (not the total), expanded at once: kept on 1 (≤ 20 children) and `+0x44` = 1 → **1**; otherwise it is
   deleted and the handler goes on.
4. As 53 steps 3–5 with tree byte **`+0x49`**, offices = kind-3 tiles of business type **'F'** (70) and kind-8 tiles
   of sub-type (0x6FD860, byte `+0x44`) **1**, both their own anchors; **no** priority change.

## Verification

`EmuWeek` on `save A` (loader seed −1506190143), one load, a chain of node calls (new EmuWeek option
`F<func>:N<slot>`: a fresh node for the gang at game+slot, `+0x14` = its tree, the shared `An` list):

```
EmuWeek <install> <save.bin> 6768d0 Ng200 An Dn X7c4708:1:4 Xg200+48c:0:4 Xg204+488:0:4 q C5c1d80 C727660:7b8
  727db0:0:1 72e160:0:1 5ce720:16:0 5cee30:8:0 F676d60:N200 F6768d0:N200 F676d60:N200 F6768d0:N204 F676d60:N204
  F6768d0:N1fc F6760b0:N208 O<log>
```

Gang 1's lawyer and gang 2's accountant are taken away first (the X writes; the port detaches them). Original and
port agree on every call (test `handlers8_chain_golden`; ~33 min emulator run, mostly the loader):

| Call | Result | `+0x40` | `+0x44` | Draws | Seed after |
|---|---|---|---|---|---|
| 53 gang 1 (no accountant: accountants' offices) | 2 | −6 | 1 | 9 | 382131016 |
| 39 gang 1 (no lawyer: law offices, one kind-8 tile) | 2 | 0 | 1 | 9 | 1365823891 |
| 53 / 39 gang 1 again (tree bytes set) | 2 / 2 | 0 | 1 | 0 | same |
| 53 gang 2 (no accountant) | 2 | −6 | 1 | 9 | −314772206 |
| 39 gang 2 (has a lawyer) | 0 | 0 | 0 | 0 | same |
| 53 gang 0 (has an accountant) | 0 | 0 | 0 | 0 | same |
| 30 gang 3 (Recruit node) | 2 | 0 | 1 | 25 | −699300283 |

The 12 type-15 orders (manpower 1) of the shared list have the same cells in the same order. On this map the
accountants' offices are 8 kind-3 tiles of business type **0** and one of type 'C' (so type 0 really counts); the
law offices 8 type-'F' tiles and one kind-8 sub-type-1 tile; every tile passed 0x609F40 with one draw (no block
centre was met).

## Open

- ~~The hire branches are code-read only~~ **verified (run 9, helper run9_elect2)**: `tools/hirecase.py` runs the real
  0x6768D0 / 0x676D60 on fabricated gangs / candidates (empty map; `Gang_remove_member` / `Gang_add_member` /
  `Gang_wage_bill` / the child's expansion stubbed, `Hood_wage_demand` returning a preset), 17 / 17 equal to
  `accountant_pick` / `lawyer_pick` + the hire rules (test `hire_golden`): first 0x1A; first affordable 0x1B (strict
  `<` on both tests, C division of a negative cash); the Gain Money child's `+0x08` = the last too-dear demand, kept
  only on 1 (else deleted and the handler goes on to the office flag); life state 3 cleared (`& 0xC7FFFFFF`) and out
  of game list `+0x24` only for a candidate with `+0x74`; budget −= `i16 +0x7E`; 53 with no office: `+0x40` −= 6 and
  0, 39: no change. `TODO(verify)`: the original leaves the hired person in
  `+0x27C` until step 9 of `Gang_ai_turn` (taken out there without release, `+0x74` being set); the port detaches
  him at once. A candidate who already belongs to a gang is sacked through `actions::sack` (0x6D87A0).
- What business type 0 on a kind-3 tile is (8 of the 9 accountants' offices on `save A`) is `TODO(verify)`.
- The candidate list order (`+0x27C`): the port walks the World's "any" child list in its order (taken as the list
  order).
