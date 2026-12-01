# Block trouble counters (block `+0x76` / `+0x74`)

Rust: `crates/sim/src/trouble.rs` (`World::block_trouble`, `set_hot_spot`, `clear_hot_spots`, `week_heat_map`,
`trouble_near`). Decoded in run 22 (piece D).

## Fields

| Block field | Type | Meaning |
|---|---|---|
| `+0x76` | i16 | hot-spot sets on the block's tiles since the block was last cleared |
| `+0x74` | u8 | heat map of the last `Week_end`: `+0x76 × 255 / max over all blocks` (0 when the max is ≤ 0) |

Neither is saved. `Block_ctor` 0x545890 zeroes both; the block reader 0x54EE90 / `Tile_read` 0x61F530 read the
tile flag `+8` straight into the tile (no setter call), so after a load both are 0 even where tile `+8` is set.
The World keeps them in `World::block_trouble` (not written by the save, so save round trips are unchanged).

## Writers

- `Tile_set_hot_spot` 0x61F7F0 (tile vtable slot `+0x2C`; building tiles forward it to their anchor `+0x6C`,
  0x6B79E0): tile `+8` = flag; the block of the tile's own coordinates (`+4 / 5`, `+5 / 5`, width from
  `Map_width_blocks`) gets `+0x76` += 1 (wrapping) when the flag is non-zero, and `+0x76` = 0 when it is zero.
  Note: it counts calls, not flagged tiles, and one zero call clears the whole block.
  Callers (slot `+0x28` value | bit):
  - `| 2` a body laid on its tile: `Hood_tick`, `Civilian_behave`, `Person11_tick`, `Person13_tick`
    (Rust `World::lay_body`, also from `patrol::officer::killed` since run 22 piece J).
  - The callers all do `tile->vt[+0x2C](tile->vt[+0x28]() | bit)` on the tile itself (Rust `World::or_hot_spot`).
    On a linked part of a kind-3 / 9 business (vtable 0x781260) `+0x28` is `Tile_get_flag8` 0x61F7E0 on the part's
    own byte but `+0x2C` is 0x6B79E0 (forward to the anchor `+0x6C`, emulator golden `fwd_*`): the anchor's `+8`
    becomes the part's byte with the bit, the part keeps its byte, the anchor's block counts.
  - `| 1` bomb / `| 4` fire: `Building_attacked` 0x524820 (Rust `tick::building_attack`).
  - `0` on every tile: `Map_clear_hot_spots` 0x602E80, called first thing by `Organiser_close` 0x5FDDB0, i.e. when
    the planning screen is left and the week's action starts (Rust: the organiser's the streets button, the soak
    loop after the week box).
  - `| 0x50` the raid (`order_steps3` phase 3, after the land value −16; Rust `raid_act`).
- `Week_end` 0x65FA00, right after `Week_fix_references`: the heat map `+0x74` (`weekly_report::normalise_blocks`).
  `+0x76` is not touched there.

## Readers

- `Police_trouble_near` 0x666EA0(x, y): any block within ±4 blocks of tile (x, y)'s block with `+0x76` ≠ 0; the
  block table is indexed as 40 × 32 (`row · 40 + col`) whatever the map size. Used by the business guard / patrol
  steps 0x575330 / 0x575F40 (wanted + 2 when there is trouble near).
- `Police_allocate_patrols` 0x577450: `+0x74` summed per 4 × 4 cell (score part `Σ / 16`).
- City Plan the crime-hot-spots overlay (flag 0x400; 0x4EE5B0 and 0x757B18): colour `+0x74 >> 5` where `+0x76` ≠ 0.

So within a week: the counters start at 0 when the action starts, rise with deaths and building attacks during
the ticks, `Week_end` turns them into the heat map and the police weekly (inside the same week processing) reads
both; the plan overlay shows them during planning; leaving the organiser clears `+0x76` again.

## Verification

Emulator (`tools/troublecase.py`, `an analysis script`, Ghidra copy 14): 0x6B79E0 3 cases `fwd_*` (run 22 piece J,
unit test `forward_golden`; integration `part_forwards_to_anchor`), `Tile_set_hot_spot` 5 cases (count up, clear,
i16 wrap 0x7FFF → 0x8000, first set, clear of a negative count) and `Police_trouble_near` 10 cases (window edges,
negative tile coordinates truncating towards 0, a negative counter counts as trouble, rows ≥ 32 skipped) — unit
tests `trouble::tests`. Integration: `crates/sim/tests/run22_trouble.rs` (counters 0 after loading save A; with
trouble in every block the business steps create 39 patrol officers instead of 0).
