# Object life cycle (weekly clean-up)

Status: **first draft**. What `Week_end` 0x65FA00 does with dead objects and references between objects.
Rust: `sim::lifecycle`.

## Life state
Every world object has a flags word at `+0x24`; bits 27–29 (`& 0x38000000`) are its **life state**:

| State | Mask | Meaning (from the code that tests it) |
|------:|------|---------------------------------------|
| 0 | 0 | alive |
| 1 | `0x08000000` | removed (the gang drops its `+0x488` / `+0x48C` hood when it is in this state) `TODO(verify)` |
| 2 | `0x10000000` | killed: set by `Game_tick` (≈`0x664A00`), which also unlinks the object from the graveyard list game `+0x1C4` handling `TODO(verify)` |
| 3 | `0x18000000` | **replaced**: a new object with the same id (`+0x40`) took its place (e.g. a hood changing class); references follow the id |
| 4 | `0x20000000` | tested in `Game_tick` `TODO(verify)` |

`0x664E30` (game method) finds an object by id: lists `+0x04, +0x144, +0x44` (and the type-0x23 sub-lists via
`0x6F02E0`), `+0x64, +0x124, +0x1A4, +0xE4, +0x104`, the four gangs (`0x6D7F20`), police `+0x29C` (`0x573430`),
FBI `+0x2A0` (`0x4F5740`), the mayor `+0x2A4` (id at `+0x88`, returns `+0x48`), `+0x27C`, `+0x218`, vehicles
(`0x52BE00`, lists `+0x21C/+0x23C/+0x25C` by id `+0x80`), `0x41F9D0` × 4, `+0x1C4`, `+0x2EC4`, `+0x24`.

## `Week_fix_references` 0x6635D0 (`this` = game)

Called from `Week_end` right after the week counter is incremented. In order:

1. Compacts the id array game `+0x1E4` (count `+0x2EE4`; entries whose object is not alive are removed with
   `memcpy`, order kept). `Week_end` zeroes the first 6 entries and the count right afterwards, so this has no
   lasting effect.
2. Mayor `+0x2A4` (type 0x20): cleared if its state (`+0x6C` here, the Civilian part) is not alive.
3. Calls the **weekly virtual method (vtable slot `+0x54`)** of: mayor (`+0x2A4`, Civilian part at `+0x48`),
   police `+0x29C` (`0x578690`), FBI `+0x2A0` (`0x4F7E00`), the gangs `+0x1FC, +0x200, +0x204, +0x208`
   (`0x6D9F00`); then `LastWeekReport_update` `0x43BDA0` on `g_last_week_report` 0x7C0038 (if any; walks the
   report's entries, `TODO` part B); then every object of the lists **`+0x27C, +0x144, +0xE4, +0x104, +0x44,
   +0x64, +0x124`**, in that order, each list from head to tail (the iterator tolerates removal of the current
   element: cursor `+0x0C`, "advance" flag `+0x1C`, helpers `0x43D7F0` / `0x48A490`).

Slot `+0x54` per class (`an analysis script 54 <vtables>`) — all of them only **repair
references**; none uses `rand` or changes game numbers:

| Class (vtable) | `+0x54` | What it does |
|----------------|---------|--------------|
| Actor 0x0F (0x780118) | `0x5A41B0` | up to 3 linked actors `+0x2C..` (count = bits 5–6 of `+0x28`): a dead one is replaced by the id lookup or removed (array shifted, 2-bit fields of `+0x51` shifted, count − 1); `+0x48`: strict fix-up, `+0x4C` = 0 |
| Civilian 0x10 and 0x15, 0x16, 0x18, 0x19, 0x24, mayor (0x7803C0 …) | `0x5DD6B0` | Actor step; `+0x68` cleared when `(+0x68)+0x20 == -1`; route `+0x54` deleted when its target (`+0x1C` of the route) is gone (`0x568E80`: replaced → follow id) |
| 0x11 (0x77F530), 0x13 (0x77E000) | `0x51B080`, `0x4295A0` | Civilian step; `+0x88` strict fix-up; `0x5698C0`: delete each route of the list `+0x04` whose target `+0x1C` is gone |
| 0x12 (0x782360) | `0x74A810` | 0x11 step; slot `+0x54` of each element of list `+0x98`; `+0xBC` fix-up; `+0xC0` re-resolved with `0x5785E0` while alive and `+0x8C` set, else 0; `0x514B80` (drop dead targets from a pointer list, freeing nodes) |
| 0x14 (0x77FD68) | `0x5870D0` | 0x13 step; list `+0x94` slot `+0x54`; `+0xB8` fix-up; `+0xBC` via `0x4F79D0`; `0x514B80` |
| HoodBase (`0x462590`) | — | Civilian step; routes; `+0x78` strict fix-up (looked up even when alive); `+0xA4` fix-up (not for type 0x1C) |
| 0x1A (0x77EC80) | `0x4C0E40` | HoodBase step; `+0xF4` fix-up |
| Hood 0x1D (0x781878) | `0x6F9680` | HoodBase step; `+0xC0`, `+0xBC`: follow id when replaced |
| 0x1C (0x77EF60) | `0x4DB5E0` | 0x1D step; `0x514B80`; list `+0x114` slot `+0x54`; `+0xA4` fix-up; `+0x154` = 0 when itself not alive |
| 0x1F (0x77E848) | `0x49B410` | 0x1C step; lists `+0x1A0, +0x1E0, +0x1C0` slot `+0x54` |
| 0x1B (0x782568) | `0x761170` | (507 bytes, not read in detail) `TODO(verify)` |
| 0x23 (0x781748) | `0x6F0AE0` | Civilian step; list `+0x7C` slot `+0x54` |
| Gang 0x1E (0x781428) | `0x6D9F00` | HoodBase step; list `+0x17C` (paths: `0x4A7790`, freed with `0x6E8690`/`0x4A6B20` when `+4` = 0); lists `+0xFC, +0x11C, +0x13C, +0x15C, +0x1BC` slot `+0x54`; `+0x48C` / `+0x488` cleared when in state 1, else their slot `+0x54`; `0x6787D0` (tree); list `+0x27C`: dead → `0x4A8430` (remove), replaced → remove and re-add the new object with `0x434960` |
| FBI 0x22 civilian part (0x77F298) | `0x4F7E00` | Civilian step; list `+0xB0` same remove / re-add as the gang's `+0x27C`; list `+0xF0` `0x724770` (crime events); lists `+0x70, +0x90` slot `+0x54` |
| Police 0x21 civilian part (0x77FC20) | `0x578690` | (830 bytes, same pattern, not read in detail) `TODO(verify)` |

**Rust**: references are ids in the Rust world model, so this whole pass becomes "drop or re-target references
to objects that are not alive", with the two rules `sim::lifecycle::fix_reference` (alive → keep, replaced →
follow id, else drop) and `fix_reference_strict` (any non-alive → look up, keep only an alive result). The order
of the pass matters only through list membership changes (gang `+0x27C`, FBI `+0xB0`), which keep list order
except that a re-added object goes where `0x434960` puts it (`TODO(verify)`: head or tail).

## Graveyard (list game `+0x1C4`)
Later in `Week_end` (after the EventLog line): every object of the list game `+0x1C4` is unlinked with
`List_remove` 0x4A1740 and its vtable slot `+8` ("remove from the world": unlink from the map and lists, delete
its route; e.g. Civilian `0x5DC040`, Actor `0x5A3830`, Hood `0x6F98F0`) is called. The list is walked from the
head; the loop restarts from the iterator's saved position when the slot `+8` call modified the list.

`List_remove` 0x4A1740 (generic list, header `{head +0, tail +4, cursor +8, count +0C, free-node pool +10/+14,
pool size +18, flag +1C}`, nodes `{value, next, prev}`): finds the first node whose value equals `*arg`, unlinks
it (count − 1; if it was the cursor, the cursor moves to the previous node, or the head with flag = 0), trims the
free pool to 2 nodes when it holds more than 5, and puts the node in the pool. Container code only.

## Vtable slot `+8` of the people ("replaced", run 10 chunk-12 fix)
Code-read (Ghidra, helper run10_chunk12): the chain lieutenant `0x49C150` (`+0x27C`, `+0x240` = 0, schedule
`+0x248` freed) -> gangster `0x4E05D0` (order lists, `+0x54` freed, `+0x154` = 0) -> Hood `0x6F98F0` (`+0xBC` =
`+0xC0` = 0; each person of the own seen list `+0x2C` gets vt `+0x94(+0x84 & ~0xE0)`, count bits cleared) ->
HoodBase `0x4633C0` (`+0x74`, `+0x78`, `+0xA4` = 0) -> Civilian `0x5DC040` (`+0x68`, route `+0x54`) -> Actor
`0x5A3830` (out of game list `+0x27C`; the tile at his home `+0x3E` / `+0x3F` (`Map_tile_at`), kind 1..11: vt
`+0xAC(0)` when its vt `+0xA8` names him — a linked kind-3 / 9 part forwards both to its anchor, kinds 6 / 7 / 8 to
the tile at their `Tile_anchor` (of their own `+4` / `+5`), run 34 AC `building_attack::actor_release_home`; **life state 3**:
`+0x24 & ~0x20000000 | 0x18000000`) -> Entity `0x7127B0` (off the map tile, `List_append_unique` on game
`+0x24`). The object is **not freed**: it is the state-3 copy kept in list `+0x24` (and saved in chunk 15 — the
shipped saves hold chains of such Hood / 0x1C copies with one id). Callers: every class change (hood copies
`0x6F8B60` / `0x6F8C60`, gangster from lieutenant `0x4D9E10`) and the dying members of the gang lists.
Rust: `sim::actions::retire` (used by `convert_to_hood`, `takings::lt_week`). Before the fix the old object was
removed from the World, so seen lists that still named it wrote its id, and a reloaded World resolved the id to an
older dead copy (save round trip differed in chunk 12).

## Map markers (list game `+0xA4`, `0x51CE40`)
List game `+0xA4` holds 0x24-byte marker objects (ctor `0x51CC50` / `0x51CC80`, created by `0x524820`; save chunk
19, first list) that sit on a map tile (`+0x0C` → tile, tile byte `+4` = x, `+5` = y) and count themselves in
their block: `u8` block `+0x78` (`+1` on creation). Blocks are 5 × 5 tiles: block index =
`(y / 5) * blocks_w + x / 5` (`blocks_w` = game `+0x2C8`, block pointers at `*game`). `0x5C7430` refuses
something in a block whose counter is non-zero (`TODO(verify)` what the markers are). **Every week all markers
are deleted** (`0x51CE40` decrements the counter, wrapping, then the object is freed) and the list is emptied.

**Verified**: `0x51CE40` in the emulator with tile (37, 23), 7 blocks per row: block 35's counter 0 → 0xFF,
block 34 untouched (test `lifecycle::tests::marker_matches_the_original`).
