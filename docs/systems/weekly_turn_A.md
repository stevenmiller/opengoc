# Weekly turn, part A (first 13 calls of `Week_end` 0x65FA00)

Names: `re/names_weekly_A.csv`. "State" = changes the simulation; "UI" = display, sound, network plumbing only.

| # | Address | Name | Kind | Purpose | Status |
|--:|---------|------|------|---------|--------|
| 1 | `0x6ABA70` | `Sound_week_reset` | UI | `this` = sound manager `0x7C0040`: empties the sound queues and deletes the playing sound objects | done (no Rust needed) |
| 2 | `0x46AAD0` | `Net_week_flush` | UI/net | `this` = network object `0x7C0014`: discards the queued in/out network messages (`+0x238`, `+0x23C`); networked → `+0x1F4 = 1` | done (no Rust needed) |
| 3 | `0x74E470` | `Clock_week_reset_speed` | State (speed) | only when `0x7C0084` is 0 (normal play; set = self-running mode, `TODO(verify)`). Before the call `Week_end` sets game speed `+0x16D8 = 1` and `+0x16D9 = 1`; the function releases the clock panel's button (`+0x50 = 0`) and sets the speed to 1 again, or, networked, sends net message 0x11 "speed = 1" when `players+0x630 == 0`. `Week_end` then sets cursor `0x7B3B6C` to 8 if it was −1. So **every week ends at game speed 1** | done; Rust: trivial (speed := 1 unless auto-continue) |
| 4 | `0x6635D0` | `Week_fix_references` | State (references) | weekly repair of references to dead / replaced objects, class by class (vtable slot `+0x54`); no `rand`, no numbers changed. See [object_lifecycle.md](object_lifecycle.md) | decoded (2 classes not read in detail: `0x761170`, `0x578690`); Rust `sim::lifecycle::fix_reference*` |
| 5 | `0x482450` (× 4) | `MessageLog_week_clear` | UI | for the 4 per-player message logs (game `+0x24D4..+0x24E0`): clears the four message lists (Combat Messages, Gangsters and Police, Failed Orders, Waiting/Priority); `+0x90` = 1 unless it is the local player's log (game `+0x24D0`) | done (no Rust needed) |
| 6 | `0x62CC00` | `Window_open` | UI | opens window type 0x12 week-ended box at (0, 0), 200 × 60 (`fastcall(0, 0x12, 0, 0, 200, 60, -1)`); closing it restarts the clock (`game+0x944` = game time) | done |
| 7 | `0x62EBD0` | `Window_get` | UI | window index → window object | done |
| 8 | `0x4A6010` | `Window_center` | UI | centres that window on the screen | done |
| 9 | `0x62ECF0` | `Window_current_layer` | UI | returns byte `0x80C9E0` (layer/owner id), the argument of #10 | done |
| 10 | `0x753150` | `Popups_close_all` | UI | `this` = popup manager game `+0x14E0`: closes all person (type 6) and location (type 7) popups of that layer | done |
| 11 | `0x51CE40` | `MapMarker_remove` | State | for every marker in list game `+0xA4` (then freed; list emptied): its block's counter (`u8` block `+0x78`) − 1. Block = `(y/5)*blocks_w + x/5` | **verified** (emulator); Rust `sim::lifecycle::{block_index, remove_marker}` |
| 12 | `0x4A1740` | `List_remove` | (container) | used on the graveyard list game `+0x1C4`: each dead object is unlinked and its vtable slot `+8` ("remove from the world") is called | done; see object_lifecycle.md |
| 13 | `0x46EE80` | `Economy_week_drift` | **State (economy, RNG)** | `this` = economy game `+0x998`: random walk of CC (city capacity) of every business type in code slots 0, 1, 3, 7; one game `rand()` per record. See [economy.md](economy.md) | **verified** (emulator, golden test); Rust `sim::economy::weekly_drift_all` |

Other things `Week_end` does between these calls (for part B / the caller): week counter `game+0x2594` += 1;
`game+0x86F8 = 0` (before #1); after #4 the id array `+0x1E4` (6 entries) and its count `+0x2EE4` are zeroed;
the per-block value `block+0x74 = block+0x76 * 255 / max(block+0x76)` (int, C division; all 0 when the max is
0); the list `+0x2EC4` (count `+0x2ED0`) is freed; after #10 the "WEEK %d" EventLog line; list `+0x84`
objects are deleted (slot 0 with 1) and the list emptied; then #11 on list `+0xA4`, the graveyard (#12), #13.

## RNG use in part A
Only #13: one game `rand()` (0x712500) per drifting business record, slot order 0, 1, 3, 7, records in array
order: with the shipped `economics.txt` (file ids 0: 117, 1: 33, 4 → slot 3: 1, 7: 1, checked by the
`formats` test) that is **152 draws per week**.

## Open TODOs
- `0x7C0084` meaning (auto-continue / demo mode?); what game `+0x16D9` is (set to 1 with the speed).
- What the map markers (list `+0xA4`, `0x524820`) are and what `0x5C7430` refuses in a marked block.
- Slot `+0x54` of type 0x1B (`0x761170`) and police (`0x578690`) not read in detail; where `0x434960` re-adds a
  replaced object (list position).
- Meaning of CC drift for the game (who reads CC `+0x58`).
