# Writing saves (packer + container writer)

Status: **verified byte for byte** — repacking the chunks of all 28 shipped state files (4 saves, 10 + 10
scenarios, 4 tutorials) and `Data/Names/Names.dat` gives the original files exactly
(`crates/formats/tests/save_write.rs`). Code: `formats::pack_write` (packer), `formats::save::write` (container).

Exe: save-file driver `0x42CA70` (container vtable slot 0x38 writes the chunks into a memory stream, then RLE
`0x42D000`, Huffman tree `0x42CDE0`, tree + codes `0x6CA660` / `0x6CA740`, bit writer `0x42CCD0`, file write
`0x7017F0`). With its third argument non-zero it writes the container unpacked (not used by the shipped files).
Game-state writer: `0x65D320` (chunks via `write 0x5F1220`; chunk 12 by `0x65F460`, see "Chunk 12 from the world").

## Container

`u32 count`, then per chunk `u8 id; u32 flags; u32 size; data`, in the order of the chunk list (saves: 25 … 19, 16
… 0, 18). No padding. Reading a file and writing its chunks back in the same order gives the same bytes.

## Stage 2 encoder: RLE (`0x42D000`)

Greedy, from the start:

- if the current byte equals the next one: a **run** of that byte, as long as it lasts, at most **126**
  (code `-n`, byte). A run longer than 126 continues with another code; a single equal byte left over starts a
  literal.
- otherwise a **literal**: bytes up to (not including) the first byte that equals its successor, at most **125**
  (code `n`, bytes).

So a pair of equal bytes is always a run (−2), literals never contain two equal neighbours, codes 126/127 and
−127/−128 are never written (the decoder accepts them).

## Stage 1 encoder: Huffman

Counts of each byte of the RLE stream go into a table of 257 slots (slot b = leaf of byte b, slot 256 empty).
Repeat: scan slots 0..256 in order for the smallest count **a** (the first one on ties: a later slot replaces it only
if strictly smaller, the old a then becomes b) and the second smallest **b** (replaced only if strictly smaller). If
there is no b, a is the root. Otherwise a new node (left = a, right = b, count = sum) goes into the **first empty
slot**, searched before slots a and b are cleared; then a and b are cleared.

The tree is written depth-first (`00 byte` / `02 'L' left 'R' right 00`, pack.md), then each byte's code (path from
the root, 0 = left) MSB first; the last byte is padded with **0 bits** (they decode to junk the reader ignores).

Original limits (not copied): `0x42CCD0` fails if a code is longer than 31 bits or 0 bits (a file with one distinct
byte); the Rust packer accepts long codes and refuses fewer than two distinct bytes. `TODO(verify)` whether a 31+
bit code can ever happen in a real save (needs very skewed data).

## Typed chunks

`formats::save::write_chunks` serialises **every chunk** from the parsed structs (`all_chunks(&save)`);
`write_chunks::chunks(&save)` takes only the chunk order and the container flags from `Save::raw`. Exact on all
28 files: each of the 25 chunks equals its stored bytes, and the whole file written from the parsed `Save` is
byte-identical (`crates/formats/tests/save_write.rs`).

- Game chunks 0–3, 11, 13, 16, 18–21, 23–25: `game_chunks`; chunk 4: `names_used`. Chunks 1, 2 and 18 follow the
  layout (saved games store names / phrases that scenarios leave out). Chunks 19 and 20 only support the empty
  lists (their object layouts are unknown, see save_state.md).
- Object chunks 5–10, 14, 15, 22: `object_chunks(&objects, layout)`. Trait `objects::Wr` is the inverse of
  `objects::Rd`: the `record!` macro generates both, the hand-written readers have their writers in
  `save/objects/write.rs`. The layout-dependent fields (`Wide`, `ActorBits`, `SaveOnly`, `ScenOnly`, the type 0x21
  list count) follow the same thread-local format as the readers (run 65 d: `ActorBits` writes 13 / 12 bytes and
  `SaveOnly` / `ScenOnly` write or leave out their value by the format, not by what the World holds). Type bytes come from the enum variant; objects of
  types 1–3 (one class) write their entity's `kind`.
- Chunk 12: `refs(&refs, &game)`; walks `Refs` in the loader's order. It needs `game` for the layout (scenarios store
  the type 0x19 id without a present flag) and for the report entry kinds, which chunk 12 stores again.

What the round trip normalises (identical for all shipped files; a hand-built state is written in this form):
present flags are written as 1 (the loaders accept any non-zero value), counts are written from the list lengths
(a negative stored count, which the loaders read as "none", becomes 0).

## Open

- Building the chunks from a live Rust game state: done (`World::to_save`, below), including chunk 12.
- `TODO(verify)` with the game: that the original writer `0x65D320` also writes present flags as 1 (all 28 files
  agree, but they come from the same writer).

## Saving the live world (`sim::World::to_save`)

`crates/sim/src/world/save_out.rs` is the inverse of the world builder (`world/build.rs`, `World::from_save`):
each object's data is cloned and its owned objects (`ChildList`s, matched by field name such as `members`,
`garage.cars`, `type12.2`, `any`) are put back into the `formats` struct fields, in their current order; objects in
`World::removed` are left out. The game lists give chunks 5, 14, 15, 22; `World::gangs` (boss + statistics block +
deliveries) give chunks 6–9; `World::values` the loose values (chunk 6 `g_505`/`g_214`/`per_player`, chunk 9 option
flags, chunk 14 templates, chunk 15 texts); `World::game` and `World::names_used` the other chunks.
Scenarios get no `mixed_b` (SaveOnly), saved games always do.

`World::to_save(raw)`: `raw` gives only the chunk order and container flags (take the loaded file's
`Save::raw`); chunk 12 is rebuilt from the world (`World::to_refs`, next section).

Test `cargo test --release -p sim --test world_save`: all 28 state files → `World` → `to_save` → packed bytes equal
the original file (chunk 12 included).

### Chunk 12 from the world (`World::to_refs`, `crates/sim/src/world/refs_out.rs`)

The original chunk-12 writer is **`0x65F460`** (called by `0x65D320` after chunk 4). It walks exactly the lists
and objects of the loader `0x65EBC0` (docs/formats/save_objects.md "Chunk 12") in the same order and calls each
object's vtable slot **`+0x1C`** (the loader's slot is `+0x18`; found with `an analysis script`,
names in `re/names_chunk12.csv`). Each pointer is written as `u32 present` (1 / 0) and, if present, the target's
id: `+0x40` (actors and derived), `+0x80` (vehicles: route steps of kind 10, 0x1C `+0x154`, 0x1F plan `+0x6C` and
slot `+0x14`, the city slots, the players' lists), `+0x88` (the civilian part of 0x20–0x22: 0x11/0x13 `+0x8C`),
`+0x08` (crime events: 0x12 `+0xC0`, 0x14 `+0xBC`, 0x23 list `+0x9C`). Counts (`Ids`, 0x23 events, the gang's
tile lists) are the list lengths. So chunk 12 is a function of the pointers at save time; `to_refs` takes the
pointers from the links and the structure (which route steps / plans / slots / tree nodes / report entries have a
reference) from the objects' data, as `formats::save::refs::parse` does, so the chunk always matches the written
object chunks.

Writer details that are not a plain mirror of the loader:

- **Civilian `+0x68`** (`0x5D2560`): always written as not present (the writer clears the field). Every shipped
  file agrees.
- **Actor** (`0x5A3760`): `+0x48` only while the actor is alive (life bits 27–29 of `+0x24` = 0, `bits_24b`);
  an alive actor first runs `Actor_drop_dead_links` 0x5A3F10 (its vtable `+0x48`), which drops seen-slot targets
  (`+0x2C…`) that are NULL, not alive, or for which the actor's virtual `+0x44` returns 0 (the dropped get their
  vt `+0x94`; the walk skips the slot after a dropped one); a dead actor's count is cleared and it writes count 0.
  The count byte is `(+0x28 >> 5) & 3`. Run 50 b: `World::game_save` runs this on the live world
  (`world::save_prune_seen`: per class the tick's prune, `Police_can_see` / `Fbi_can_see` / `Gangster_can_see` /
  `Hood_can_see` / `Actor_can_see_near` from the vtables) after the object chunks are encoded (chunk 12 is written
  last) and rebuilds chunk 12; `to_refs` writes the slots as stored. Verified: EmuSave12 on save A with
  hand-made far / near / dead seen lists (tests/run50_b_save_prune.rs) equals the Rust reload + prune + writer
  byte for byte (212909 bytes, input 212937).
- **Crime events** (`0x723700`): `+0x2C` is written with its id only when the event's `+0x20` is 0 or 1; the link
  lists write `u8; u32 present; id` and leave the id out for NULL while the loader `0x723300` always reads 9 bytes
  (bug GW3 in docs/BUGS.md; Rust leaves NULL entries out and always writes the id). No shipped file has event
  links.
- **Type7219** (`0x722850`): branches swapped (bug GW2); Rust writes the `Opt` the loader reads. No shipped file
  has Type7219 objects. The live projectiles of a played world are these objects (`tick::projectile`, test
  `projectile_save`).
- Gang tile lists: `u8 x, u8 y` of each tile (tile `+4`, `+5`); kept in `GangSlot::tiles` (a chunk-15 gang, none
  in the shipped files, would write empty lists).
- References to removed objects keep the removed object's id (the original pointer still points to it until
  `Week_fix_references` 0x6635D0); in the played saves every such id was found again on reload (the simulation
  replaces some objects by new ones with the same id).

Tests (`cargo test --release -p sim --test world_refs`):
- `refs_rebuilt_on_load`: `to_refs` equals the stored chunk 12 on all 28 state files (and `world_save` gives the
  same bytes);
- `played_saves_load_again`: each saved game, 300 ticks (or to the end of the week) + `run_week`, then written:
  the file parses (chunk 12 consumed exactly against the written object chunks), the read-back refs equal the
  written ones, the reloaded world writes the same bytes again, and no reference to a live object is lost (0
  unresolved ids after the reload on all 4 saves). The weekly turn runs without the data-file assets there, which
  skips the police patrol step: its pool puts dismissed 0x12 patrols into the 0x11 list of the police, which
  `to_objects` cannot write (open, `sim::police_week`).
- Emulator (`an analysis script` on the unpacked files that `WORLD_REFS_OUT=<dir>` writes): the
  original game object is loaded from the file by `0x657D90`, then the original writer `0x65F460` runs on it
  into a captured stream, and its bytes are compared with the file's chunk 12. Results (2026-10-23): on the original
  `save A` the writer gives the stored chunk 12 exactly (212 885 bytes; checks the method); on `save A`
  after 300 ticks + `run_week` written by Rust, the original loader loads the file (returns 1, every chunk
  consumed exactly except chunk 4's name pool as always in the emulator) and the original writer gives **exactly
  the chunk 12 that Rust wrote** (212 822 bytes). Takes ~15 min per file:
  `the analysis runner`.

Game front end: `cargo run --release -p game -- --save "save A" --save-out <path> [--weeks N] [--ticks N]`
loads the save, runs the weeks / ticks, writes the world and exits (no window, `crates/game/src/save_out.rs`).

### Save mode

OpenGOC appends record `0x35` to the optional block after the counted chunks. Its 34-byte payload holds
a version byte (1), a mode byte (0 for normal, 1 for Independent) and a 32-byte hash of the loaded tables
and simulation assets before city setup. Including its tag and length, the record adds 39 unpacked bytes.
If this is the first record, the block header adds another 12 bytes. Compression can change the entire file.
The record leaves all counted chunk bytes intact. The original chunk reader (0x5F1450) stops at that count.

The game accepts unmarked files, refuses a different mode and warns on a different hash in the same mode.
Saving again records the current data. LAN peers must match both because they simulate the same game.

#### Repeat the native load check

On 2026-12-31 the original loaded all four normal-mode pairs below (`faba3311` and `359bd373`).
For each pair all counted chunks matched byte for byte both immediately after loading and after
the weekly turn. The GZ3 pair had one arrest marker. This covers one example per case, with
the [known limits on mid-week saves](save_state.md#loading-a-save-with-markers).
The original also loaded and saved one Independent start at zero ticks. Play with Independent
data in the original remains unverified.

Use the private Windows runner and its matching door table. Build the release game from `faba3311`
and the candidate in separate directories. Run each command with both executables, using a different
unused output path outside git and the install each time. Keep the default fixes on.

| Case | Arguments to the game |
| --- | --- |
| Fresh | `--new Scene1.dat --save-out OUT` |
| Three played weeks | `--new Scene1.dat --png UNUSED.png --play-weeks 3 --play-out OUT` |
| Mid-week | `--new Scene1.dat --ticks 12000 --save-out OUT` |
| GZ3 | `--save PRIVATE_MARKER_SAVE --save-out OUT` with the same single-player arrest checkpoint |

For each pair, run the following command from the candidate checkout. Add `--normal-boundary` for
the fresh and three-week pairs to close the organiser before starting the street simulation.

```text
python tools/check_save_mode.py --oracle RUNNER_DIR --doors DOORS_FILE OLD_SAVE NEW_SAVE
```

The check skips without the private runner. It requires identical counted chunks and the same optional
records followed by one new normal-mode record. It passes the packed files directly to `run.py`.
Separate launches compare all counted bytes of the original's saves after zero ticks and after
24,000 ticks and the weekly turn. This checks saved city and organiser state. The runner draws no
screens. Keep the runner's inputs and outputs private.
