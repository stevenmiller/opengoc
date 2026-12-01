# Far side of the street, business-step phases 0 / 1, cleanup dead branch 

Names: `re/names_run8misc.csv`. Notes for the `Entity_unlink_from_map` 0x712810 callers: unlink_callers.md.

## `Pos_street_spot_far` 0x60B5C0 (verified)

Fastcall, ECX = a position (6 bytes x, y, sx, sy), changed in place; called only by the outside forms of bomb
0x4D2E87, smash up 0x4D3748 and torch 0x4D4028 (through the thunk 0x402333), right after `Pos_is_building` on the
order's place `+0x14`; the step then walks there and puts the building's place back (order_steps3.md).

1. Copy the position into a local `d` and run `Building_street_door` 0x6071E0 on **the copy** (the old note "reads
   the position before the call" was the decompiler hiding the copy). No door → return 0, position unchanged.
2. By `d`'s place inside its block:
   - x % 5 = 0 → position = (x − 1, y, `0x60 − sx`, sy); x % 5 = 4 → (x + 1, y, `0x60 − sx`, sy);
   - else y % 5 = 0 → (x, y − 1, sx, `0x60 − sy`); y % 5 = 4 → (x, y + 1, sx, `0x60 − sy`);
   - else (the door is on no block edge): 0x6071E0 **again, on the position itself** (a second set of draws:
     1, or 2 with a door), and its result is returned.
3. Edge cases: the shifted spot passes when `Map_tile_at` finds a tile, its slot `+0x20` is 0 (a street) and the
   quarter byte `game + 0x1220 + 4·kind(+0x29) + 2·(sx / 0x30) + sy / 0x30` (signed byte division) is set; else
   only the mirrored coordinate goes back to `d`'s (the tile shift stays). Then the same test on the result; failing
   → position = `d`. Return 1.

Rust: `sim::path::street_spot_far`, used by `order_steps3::walk_phase(far)` on the order's place itself (the
old stub took the plain door spot). Golden: `tools/mapcase.py far` on town4 and a copy `far4` with a street tile
inside a block (the middle branch, 4 draws), 40 cases (`a simulator test`, 1 pass).

## `Lieutenant_schedule_cleanup` 0x494D50: the dead-person branch (verified)

EmuCall (`tools/cleanupcases.py dead` / `deadrust`, 8 cases, `a simulator test`
`dead_branch_matches_the_original`): a slot person with life bits `+0x24 & 0x38000000` set is replaced by
`Game_object_by_id(+0x40)` 0x664E30 (stubbed to a fabricated replacement):
- replacement alive → it stays in the slot and counts as live (no flag);
- none (0) → slot emptied, `+0x17A` **not** set;
- arrested or dead → slot emptied, `+0x17A` = 1 (`+0x280` stays for the arrested-alive branch only);
- a dead / arrested class 0x1D → also leaves his gangster's (`+0xBC`) list `+0x114` (count `+0x120` − 1; the node
  goes to the list's free pool `+0x124` / `+0x128` / `+0x12C`) and is added to the graveyard list game `+0x1C4`
  (0x45C670, count `+0x1D0` + 1).
The person pass of `order_run::schedule_cleanup` follows these rules (lookup by the game id, `actions::detach` for
the hood); the graveyard list `+0x1C4` is not modelled (`TODO(verify)` what reads it). The rest of each case
(compaction, re-placement, rand) matches `order_chain::cleanup_rest`.

## Phases 0 / 1 of extort / collect / bribe / intimidate (verified)

EmuSteps on save A (`tools/ordstepcases.py gen01` / `spec` / `golden`, cases and golden in
`crates/sim/tests/order_steps01_cases/`, test `order_steps01_golden` in `a simulator test`): 42 cases, all equal
after one port fix. Phase 0: the tile pick `Order_pick_tile` 0x4D8950 with an area grid `+0x28` written into the
order (BitGrid {data, w, h}: tile cells 200 × 160 for extort / intimidate without target, block cells 40 × 32 for
collect), the street door spot, the path (first and last goal compared byte for byte, goal count), the flags; for
bribe / intimidate with a person target the walk to his home `+0x3E/+0x3F`. Phase 1: the arrival tests
(enterable, rivals, the failure sound / report, flag 0x100 → squad wait stub), `Gangster_walk_squad`, the alarm
slot. The gangsters used have empty squads (always ready) and no car. The emulator skips the animation-frame
`% count` by 0 in `Hood_start_goal` 0x5D7291 / 0x5D7948 (no sprite data; `an analysis script` now also skips p-code
"Remainder by 0"); the compared goal bytes do not depend on it.

Port fix: **`Order_tile_test` 0x4D8EA0, collect (7)**: the tile's controller (slot `+0xA8`) must be a shopkeeper
(class byte `+0x0A` = 0x0F); the port only asked for a controller (case p17: a tile of ours whose controller is
not a shopkeeper was picked). Also seen in 0x4D8EA0: cases 0x0C (block grid, kind 1..11, enterable, slot
`+0x90(gang bits)` = 0, flag 2 clear) and 0x0F (tile grid, kind 3 / 9, enterable) — order types without a Rust
caller of the tile pick yet (`TODO(verify)` which steps use them).
