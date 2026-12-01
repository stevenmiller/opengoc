# Street phase (the per-tick simulation) against the original, field by field

Measured 2026-11-24 on the working tree of that evening (shared checkout, other work in progress in `crates/*/src`).
Counts, field paths, object ids and addresses only; no values from the game.

## Definition

For one saved game, the original's per-tick routine `Game_tick` 0x663EF0 (this = game) is called N times in the Ghidra
p-code emulator on the loaded save, then the original's own `Game_save` 0x65D320 writes the state (EmuWeekSave
"gamesave", as the week comparison, `docs/exactness-scoreboard.md` 2c). The port loads the same save, starts from the
seed the original's loader ended with, runs N calls of `sim::tick::run_tick` set up as `game::session::Session::load`
does, and saves with `World::game_save_with(.., Some(tick state))` (the game's own save path, `save_out.rs`). Both
files are parsed and flattened to `path = value` leaves by the week harness (`run35_week_fields` / `wf_install`); a
**difference** is a leaf whose value differs, **fields** are the distinct leaf paths (list keys removed) with at least
one difference. References are compared as the harness writes them (object ids, not pointers). The emulator's C
runtime `rand()` state starts at the value the emulator gives it (EmuWeekSave `hold`); the port's is set to the same.

Also compared: the game seed (global 0x9008E4) after **every** tick, read from emulator memory, against the port's.

Set-up checks (measured, not assumed):
- **The original's mid-run save does not change the run.** The tick-10 file of a run that also saved at tick 1 is
  byte-identical to the tick-10 file of a run that saved only at tick 10 (city save A). So one emulator run gives many
  checkpoints.
- **The port's mid-run save does not change the run either**: saving a copy (`TC_CLONE=1`) or the live world gives the
  same counts at ticks 1..10.
- The emulator is deterministic (`docs/exactness-scoreboard.md` 2c); seed before tick 1 equal on both saves.

## After the fixes (2026-11-25)

Five causes were found and four fixed in the port (A to D) by evidence (each: the original's routine read in the
read-only Ghidra project, a hand-made unit test, a comment naming the address); E was a save-format record the parser
did not know, now read, plus one port bug it uncovered. Counts with all fixes (same oracle files as the tables below):

| Save | N | Differences | Fields | Seed |
|---|---|---|---|---|
| city save A | 1, 2, 10, 100, 1,000, 24,000 | **0** | **0** | equal after all 24,000 ticks |
| tenth week-save | 1, 2, 10, 100, 1,000, 5,750, 5,825 | **0** | **0** | equal after all 24,000 ticks |
| tenth week-save | 5,850, 8,000, 12,000, 16,000, 20,000, 24,000 | **0** (was 3) | **0** (was 2) | |

The 3 that used to be left on the tenth save from tick 5,850 were `game.chunk20.people` (the length and the two ids).
The save writer now writes the listed markers' people (`crates/sim/src/world/save_out.rs`, `chunk20_for_save`: chunk 20's
objects and then the people ids flat, as `Save_write_refs` 0x65F460 -> 0x5215D0 writes them). Re-measured 2026-11-25 on
the same oracle files: tick 6,000 and tick 24,000 both **0 differences in 0 fields** (34 s and 57 s port time), and the
32 whole-week sweep rows keep their counts.

| Id | Fix | Where |
|---|---|---|
| A | `Civilian_new_walk` 0x5D25A0: the person's order takes the walk's fresh head whole (`Order_reset` 0x568810 -> 0x567220 copies every saved head field, both ids and all 16 flag bits) | `tick/people.rs` `walk_order_reset`, test `new_walk_order_takes_the_fresh_head` |
| B | `Vehicle_set_pos` 0x615E80: a tram (type 8) returns at 0x615F07 before the top-speed bit | `tick/vehicle_run.rs` `set_pos_flags_54`, test `tram_keeps_its_top_speed_bit` |
| C | `Hood_tick` 0x6F22D0 without an order calls vtable slot `+0x80`, which for hoods is `Hood_start_goal` 0x6F65C0: it returns at once without an order (no facing fold, no frame wrap); the port called `Person_start_goal` directly | `tick/people.rs` `hood_tick` (class dispatch `slot_80`), test `hood_slot_80_without_an_order_does_nothing` |
| D | `HoodBase_tick` 0x460AE0 returns without an order object (0x460B09) before `Civilian_tick`; the port ticked the civilian part anyway (a gang boss without an order counted `+0x44` up) | `tick/people.rs` `hoodbase_step`, test `hoodbase_tick_needs_an_order` |
| E | (1) chunk 12 holds, after the most-wanted list, the people of each chunk-20 marker (written by 0x5215D0 **without counts**); the parser now reads them (`Chunk20::people`, length found by fit). (2) a hood promoted to lieutenant on arrest mid-week (`Hood_arrest` 0x6F8F90 -> 0x499F80) got 0 as its copy of the plan-id global 0x79BE28; it now starts with the current value | `formats/save/refs.rs` `markers_then_tail`, `misc.rs`, `write_chunks.rs`, `mod.rs`; `sim/actions.rs` `new_lieutenant`; `tick/arrest_marker.rs` `saved_people` (test `saved_people_of_the_listed_markers`) |

Unchanged by the fixes (measured after them): the whole week (end and proc) on the city save and the tenth save, **0
differences** each; the sweep rows of `docs/exactness-scoreboard.md` 2f re-run on the port side against the same
original's files: install saves end 12 of 13 field-equal (the 13th keeps its 4 allocation-dependent pointer leaves, as
before), proc 13 of 13. Unit tests: sim library 371 passed; formats library 63 passed without an install (with the
install set, 5 tests fail on the install's changed save folder: a named shipped save is missing and the folder holds
37 state files where they expect 28; not caused by this change).

## Every shipped save, 1,000 and 24,000 ticks (2026-11-25)

The eleven shipped saves the tables above do not cover were measured the same way (one emulator run per save with the
checkpoints 1,000 and 24,000, the seed read after **every** tick, then the port on the same save and seed). The rows keep
the lanes' order; A and B are the two saves of the sections above (re-measured today, same oracle files).

| Save | 1,000 ticks | 24,000 ticks | Seed after every tick |
|---|---|---|---|
| A | 0 / 0 | 0 / 0 | equal, 24,000 of 24,000 |
| B | 0 / 0 | 0 / 0 | equal, 24,000 of 24,000 |
| C | 0 / 0 | 0 / 0 | equal |
| D | 0 / 0 | 0 / 0 | equal |
| E | 0 / 0 | 0 / 0 | equal |
| F | 0 / 0 | 0 / 0 | equal |
| G | 0 / 0 | 0 / 0 | equal |
| H | 0 / 0 | 0 / 0 | equal |
| I | 0 / 0 | 0 / 0 | equal |
| J | 0 / 0 | 0 / 0 | equal |
| K | 0 / 0 | 0 / 0 | equal |
| L | 0 / 0 | 0 / 0 | equal |
| **M** | **4 / 1** | **4 / 1** | equal |

Counts are differences / fields. 12 of the 13 saves are field-equal at both checkpoints; the 13th (M) has one field with
four differing bytes, which is an **allocation-dependent pointer** and not a behaviour difference (class N below).

Notes measured on the way:
- The end-of-week flag is set after the **23,999th** call of `Game_tick` on every save (`Clock::end` 0x664CDF..), so a
  24,000-tick run performs its last call with the flag already set. Both programs do the same there; the week-boundary
  runs below stop at 23,999.
- One emulator run per save at these two checkpoints takes about 23 min (24,000 ticks, 0.05-0.07 s per tick, and two
  saves); the port side 37-89 s including both comparisons.

### N. An A Case tree node's `+0x0C` is a live pointer (save M, both checkpoints)

What differs: `objects.chunk7.gang.tree...children[4].head.f_08[4..8]` of one tree node: four bytes, no other leaf.

Evidence:
- The node's kind byte is 40 (A Case). Its chunk-12 record (`refs.gangs[1].0.tree...children[4].court_case`) holds a
  court-case id and is **equal on both sides**, so both programs agree on which case the node refers to.
- The port's save after **1** tick, compared with the unpacked file it loaded, is field-equal in every leaf, these four
  bytes included: the port keeps the bytes it loaded.
- The original's four bytes at 1,000 ticks are a value of the saving process's heap (the emulator's bump allocator starts
  at 0x10000000 and the log prints its top; the value lies between them). The input file's own bytes are a third value,
  from the process that wrote that file. `GangTreeNode_save` 0x674BA0 writes the node's live `+0x0C` (the pointer
  `GangTreeNode_load_refs` 0x674C80 resolved at load with `CourtCases_find` 0x485800) as raw bytes; the refs writer
  0x675040 writes the case's `+4` id next to it.
- So the field is the same pointer written by two different processes: not reproducible, in the same class as the tree
  node's `+0x18` (parent pointer, written 0 by the port) and the `f_08` bytes of a node made in play. The port states
  this already in `crates/sim/src/world/tree_links.rs`.

Not fixed (nothing to fix: the value is an address). No other save has such a node, which is why the other 12 rows are 0.

### What the sweep does not cover, on the tick side

A save's own bytes that the port keeps as loaded (this pointer; the `+0x18` parent pointer of a node made in play) are
reproducible only up to addresses. Fields the save does not write (the end-of-week flag, the slow-phase flag, the tick
byte, the C runtime's `rand()` state) are compared indirectly: the flag by the week-boundary runs, the others through
behaviour.

## The week boundary (2026-11-25)

The full "play a week" path: `Game_tick` calls until the end-of-week flag, then `Week_end` 0x65FA00 with the UI jumps
(`tools/weeksavecase.py args`) and no week processing, then the save; the port runs `sim::tick::run_tick` until
`Clock::end_of_week` and `sim::tick::week_turn::end_week` with `ai_turn: false, news_build: false`.

**Which call sets the flag (measured):** the emulator's spec prints the game seed before every call; on saves A and B
the seed after the **23,999th** call equals the seed after the 24,000th, so the original's `Game_tick` does nothing on
the 24,000th. The port also reports `end_of_week` set by the 23,999th and `ran = false` on the 24,000th. A run with the
checkpoint 24,000 therefore measures the same path as one with 23,999, with one no-op call extra.

| Save | `Game_tick` calls | State at the last checkpoint | After `Week_end` |
|---|---|---|---|
| A | 24,000 (one no-op) | 0 / 0 | **0 / 0** |
| B | 24,000 (one no-op) | 0 / 0 | **0 / 0** |
| C | 24,000 (one no-op) | not compared yet (the original's run was in flight when the lane parked) | — |
| D | 23,999 | not started | — |
| M | 23,999 | not started | — |

Remaining, on resume: the port side of C's run, then the two 23,999-call runs (D = a shipped save, M = the save with the
class-N pointer) with the same comparison. `docs/status/sim-tick.md` "PARKED" has the commands.

## Results (before the fixes, 2026-11-24)

Kinds of differences, by the tick they first appear (the counts in the tables are per checkpoint, all fields):

| Id | Fields | First tick | Substance |
|---|---|---|---|
| **A** order ids | `objects.chunk5.residents[].base.route.head.f_04` / `.f_06` (2,000 each), `objects.chunk5.hoods[].base.base.base.route.head.f_04` / `.f_06` (10 each): 4,020 | city: **2**; tenth: **5** | **port bug** (below); ids only, no other field follows from it in 24,000 ticks |
| **B** tram flag | `objects.chunk14.trams[].base.b_0` (saved bit 7 = `+0x54` bit 0): up to 64 (one per tram) | city: **16**; tenth: **1** | **port bug** (below); no effect on speed on this install (the tram template's two top-speed bytes are equal) |
| **C** hood frames | `objects.chunk6..9.*.t1f_a[].hoods_a[].base.base.base.base.base.f_0f`: 143 hoods in the lieutenants' `+0x1A0` lists, all four gangs | tenth: **2** | open, see below (port writes frame 0, the original keeps the loaded frame) |
| **D** a gang counter | `objects.chunk7.gang.base.base.base.base.tick_counter`: 1 | tenth: **2** | open: the port's is one higher |
| **E** projectile reference | chunk 12 (references), the record list of chunk 5 `t7219` (projectiles, game list `+0x23CC`): the original's file has one 8-byte record (present flag + id) where the port's list is empty; the formats parser then stops short of the end of chunk 12, so no field comparison is possible from that checkpoint on | tenth: between **5,751 and 6,000** | open: substance (a projectile, or a reference to one, that the port does not have), see below |

Apart from these, nothing differs at any checkpoint on city save A up to 24,000 ticks, nor on the tenth save up to
tick 5,750 (from tick 6,000 on, E stops the field comparison there) (the end of the week: at tick 24,000 the
end-of-week flag is set and that call does not run). **The seed is equal after every one of the 24,000 ticks on both
saves** (first seed difference: none), so the earlier "draw-exact" claim holds as a seed measurement; the field
comparison adds A to E, none of which changes a random draw in these runs.

### City save A (shipped, 4 gangs), loader seed 0xE6DE46B5

| N | Differences | Fields | without A: differences / fields |
|---|---|---|---|
| 1 | 0 | 0 | 0 / 0 |
| 2, 3, 5, 10 | 4,020 | 4 | 0 / 0 |
| 11 .. 15 | 4,020 | 4 | 0 / 0 |
| 16 | 4,067 | 5 | 47 / 1 (B) |
| 17 .. 20, 50, 100, 200 | 4,084 | 5 | 64 / 1 |
| 500 | 4,080 | 5 | 60 / 1 |
| 1,000 | 4,084 | 5 | 64 / 1 |
| 2,000 | 4,083 | 5 | 63 / 1 |
| 3,000 | 4,081 | 5 | 61 / 1 |
| 5,000 | 4,084 | 5 | 64 / 1 |
| 8,000 | 4,082 | 5 | 62 / 1 |
| 12,000 | 4,083 | 5 | 63 / 1 |
| 16,000 | 4,084 | 5 | 64 / 1 |
| 20,000 | 4,083 | 5 | 63 / 1 |
| 24,000 | 4,083 | 5 | 63 / 1 |

(B varies between 60 and 64: a tram whose last tile change was off a block of kind 0x22..0x25 has the bit clear in the
port too.)

### The tenth week-save (4 gangs), loader seed 0x4D04EA3C

| N | Differences | Fields | without A: differences / fields |
|---|---|---|---|
| 1 | 6 | 1 | 6 / 1 (B) |
| 2 | 151 | 6 | 151 / 6 (B 7, C 143, D 1) |
| 3 | 153 | 6 | 153 / 6 |
| 5 | 4,158 | 8 | 158 / 6 |
| 10 | 4,166 | 8 | 166 / 6 |
| 20 | 4,182 | 8 | 182 / 6 |
| 50 .. 200 | 4,208 | 8 | 208 / 6 (B 64) |
| 500 | 4,205 | 8 | 205 / 6 |
| 1,000 | 4,207 | 8 | 207 / 6 |
| 2,000 .. 5,000 | 4,208 | 8 | 208 / 6 |
| 5,250 | 4,207 | 8 | 207 / 6 |
| 5,500 | 4,205 | 8 | 205 / 6 |
| 5,750 | 4,207 | 8 | 207 / 6 |
| 6,000 .. 8,000 (every 250), 12,000, 16,000, 20,000, 24,000 | not comparable: the original's file does not parse (E) | | |

## First divergence and causes

### A. `Civilian_new_walk` 0x5D25A0 does not give the person's order the new ids (port bug)

First tick: 2 on city save A (the first tick that runs the slow half, where the people tick), 5 on the tenth save.
What differs: the two id words of the order head (`+0x04` / `+0x06` of the order object, saved `route.head.f_04` /
`f_06`) of every person that started a new random walk: 2,000 residents and 10 hoods for hire. The order serial
itself (global 0x79D59C, saved in every head as `g_79d59c`) is **equal**: both programs take the same number of
serials; only which head carries them differs.

Evidence:
- Emulator, city save, ticks 1-2 with a probe on the order-head constructor 0x566900 (`-Extra "X568670 X566900"`):
  2,010 calls in tick 2, all from 0x5D25CD (inside 0x5D25A0), none from `Order_ctor` 0x568670.
- Instructions of 0x5D25A0 (read in Ghidra, not committed): it builds a fresh order head on its stack frame
  (0x566900), sets the walk's flags on that local head, then calls `Order_reset` 0x568810 on the person's order
  (`[person + 0x54]`) with the local head. 0x568810 calls 0x567220, which copies the head field by field (both id
  words at head `+0`/`+2`, i.e. order `+0x04`/`+0x06`, included), then frees the order's step list and clears its
  count, cursor and `+0x50`/`+0x60`. So after the walk the person's order carries the fresh ids.
- The port (`crates/sim/src/tick/people.rs` `new_walk`): "the local order head ... takes one order serial" -> it only
  advances the serial and edits the existing order in place (`f_10`, flags, `pos_14`); `f_04`/`f_06` keep the old ids.

Smallest reproduction: city save A, loader seed 0xE6DE46B5, 2 ticks: resident #2480's `route.head.f_04` differs (the
original's equals the first serial the walks take in tick 2; the port's is unchanged from the load).

Also note: because 0x567220 copies the *whole* fresh head, any other head field of the old order that is not at its
constructor default would be reset too; the port keeps it. Not observed in these runs (all other head fields equal),
so not proven to matter. `TODO(verify)` whether some caller reaches 0x5D25A0 with a non-default old head.

### B. Trams set the top-speed bit at a tile change (port bug)

First tick: 16 on city save A, 1 on the tenth save. What differs: `+0x54` bit 0 of trams (saved byte `b_0` bit 7):
set in the port, clear in the original.

Evidence:
- Emulator, city save, ticks 11-20 with a probe on `Vehicle_set_pos` 0x615E80: 64 calls for type 8 (trams), all from
  0x6130DE (the tile change in `Vehicle_move`), so the original's trams do reach it.
- Instructions of 0x615E80: after the tile-slot part it stores the tile (`+0x124`), then at 0x615F07 **type 8 jumps to
  `Entity_set_pos` 0x7125C0 and returns**; the block-kind test that sets or clears bit 0 comes after, for other types
  only.
- The port (`crates/sim/src/tick/vehicle_run.rs`, after `moved`): sets bit 0 from the block kind (0x22..0x25) for
  every vehicle, trams included.

Weight: bit 0 picks template byte 5 instead of byte 4 as the top speed; for the tram model (4) the two bytes are
equal on this install (the private test prints the comparison), so no position differs. Smallest reproduction: the
tenth save, loader seed 0x4D04EA3C, 1 tick: 6 trams differ in `b_0`.

### C and D (tenth save, tick 2): fixed 2026-11-25 (see "After the fixes"; the notes below are the first analysis)

Found (2026-11-25): the hoods of C have **no order object**; the original's `Hood_tick` 0x6F22D0 then calls vtable slot
`+0x80` (0x6F6268), which for hoods is `Hood_start_goal` 0x6F65C0 and returns at once when `+0x54` is 0 (0x6F65CA), so
nothing wraps the frame; the port called `goals::start_goal(.., false, ..)`, `Person_start_goal`'s fold and wrap. D: the
chunk-7 gang's boss has no order either, and `HoodBase_tick` 0x460AE0 returns before `Civilian_tick` without one
(0x460B09); the port ran `civilian_tick`, which counts `+0x44` up every slow tick.

C: 143 plain hoods (kind 0x1D) in the lieutenants' `hoods_a` lists (`+0x1A0`) of all four gangs: the port's frame
byte (`+0x0F`) is 0 after tick 2, the original keeps the loaded frame. Their position, facing, action and counters are
equal, so both programs tick them (the port walks `+0x1A0` in `Hood1F` tick, `crates/sim/src/tick/people.rs` near
the `hoods_a` walk) and only the frame differs. Emulator probe (`-Extra "P6f22d0"`, tenth save, ticks 1-2): at the
entry of the original's `Hood_tick` 0x6F22D0 in tick 2, hood #11018 has the loaded frame, action 2, and the frame
count of its animation and facing is **1**; the original leaves the frame as it is (above the count). So the frame
counts agree, and the port wraps a frame the original does not wrap on this path. Most likely place (not verified):
the port's goal start (`crates/sim/src/tick/goals.rs` `start_goal` -> `start_kind` kind 1 -> `frame_wrap_mod`,
`frame %= frame count`), reached from `hood_tick`'s "no goal, has an owner" branch. `TODO(verify)`: which original
routine runs for these hoods in tick 2 and whether it wraps (a probe at the original's goal start for #11018).
Weight: a frame number of a standing hood; no other field follows from it in these runs.

D: the person counter (`tick_counter`) of the gang in chunk 7: the port's is one higher after tick 2. `TODO(verify)`:
which call increments it once more in the port (candidates: `Gang_tick` 0x6D7C80's `HoodBase_tick` on the boss).

### E. A reference record only in the original (tenth save, from tick 5,826..5,850): found 2026-11-25

**Correction:** it is not a projectile. Emulator, tenth save, ticks to 6,000 with probes on `Projectile_spawn`
0x6651D0, `Projectile_setup` 0x721AC0 and the constructor 0x7219F0: **0 calls**; the port makes none either. Checkpoints
every 25 ticks (5,750..6,000, `-Reads "g+2ee4:4;g+1e4:40"`): the most-wanted list in memory does not change, and the
extra 8 bytes first appear in the file at tick 5,850 (none at 5,825). `Save_write_refs` 0x65F460 writes, after the
most-wanted list (count `+0x2EE4`, ids from `+0x1E4`), the game list **`+0x2A8`** (the chunk-20 markers): per marker
0x5215D0 writes the ids `+0x40` of its people list `+0x28` and then of its list `+0x48`, **with no counts**; then the
projectiles `+0x23CC`, then the election `+0x2554`. The loader reads that part with 0x5216E0 (called at 0x65EFD0),
which reads a count first: the original cannot read back a save whose marker holds people (an original save bug that
real play does not reach: the original saves only between weeks, and `World_cleanup_week` 0x663A00 empties list
`+0x2A8` at every week end). Here an arrest between ticks 5,826 and 5,850 made a marker with two people (an FBI leader, type 0x14,
#10221, and the arrested hood, promoted to lieutenant #10857); the port makes the same marker with the same two people.

What was wrong in the port: the parser did not read the record (fixed: `Chunk20::people`, the length taken as the
smallest that lets the rest of chunk 12 parse exactly without a present reference to id 0; 1 and 2 both fit here, 2 is
the one the port's marker confirms), the save writer does not write it (open, another lane's file, see above), and the
promoted lieutenant's record held 0 for the plan-id global (fixed, above). The first analysis below is kept for the
record.

The original's save at ticks 6,000, 6,250, .. 8,000, 12,000, .. 24,000 does not parse with the formats crate
(`save chunk 12: parsed <n> of <n + 16..24> bytes`); the port's saves parse. A byte comparison of the two unpacked
containers at ticks 6,000 and 8,000 (`TC_PORT_OUT`): every chunk has the same size except chunk 12, which is 8 bytes
longer in the original. At tick 8,000 the first differing byte is right after the most-wanted list (game `+0x1E4`,
6 ids, equal on both sides), where the chunk-12 parser reads the references of chunk 5's `t7219` list (projectiles,
game list `+0x23CC`; loader 0x7228C0: a `u32` present flag, then when it is not 0 an id that is looked up and stored
at `+0x28`). The port's `t7219` list is empty at tick 8,000; the original writes one 8-byte record there (a non-zero
flag and an id). The last 9,659 bytes of chunk 12 are equal on both sides. The original's chunk 5 has the same size as
the port's, so whether its chunk 5 carries that projectile is not known (the parser cannot get past chunk 12 to say);
if it does not, the original writes a reference record without its object and could not load its own save the same
way. `TODO(verify)`: (1) the count of game list `+0x23CC` in the emulator at ticks 5,750 and 6,000 (a `readpre`
on the list); (2) what makes the projectile (a shot between ticks 5,751 and 6,000: police or gang fire); (3) why
the port has none, or has removed it already. The seed stays equal through all 24,000 ticks, so if the port lacks a
shot, that shot draws no random number in the original either, which points to the save side (a list entry kept
after the projectile ended) rather than to a missed event; not proven.

## Commands

Original (one emulator run per save; the work folder and the project copy are outside the repo):

```
powershell -ExecutionPolicy Bypass -File tools\run_tick_oracle.ps1 -Save <save> -Ticks "1,2,3,5,10,20,50,100,200,500,1000,2000,3000,5000,8000,12000,16000,20000,24000" `
    -Tag L -Work <work> -GameDir <install> -Ghidra <ghidra 12.1.4> -Jdk21 <jdk 21> -Project <copy of the analysed project> `
    -SaveDir <folder of save copies> -Drive Q: -SeedEvery 1 [-Extra "X615e80"]
```

Port (private test `crates/sim/tests/tick_compare.rs`, untracked: `crates/sim/tests/` is git-ignored; a copy of the
week harness with the port side replaced):

```
TC_SAVEDIR=<copies> TC_SAVE=<save> TC_SEED=<loader seed hex> TC_TICKS=<same list> TC_EMU=<work>/<short>_t{k}L.bin \
TC_EMU_LOG=<work>/<short>_tick24000L.out [TC_SHOW=n TC_DUMP=<path prefix> TC_SKIP=a,b TC_IDS=1 TC_CLONE=1] \
cargo test --release -p sim --test tick_compare -- --ignored ticks --nocapture
```

## Time per run

| Run | Time |
|---|---|
| emulator, start-up (constructor, load, snapshot) | about 60 s |
| emulator, 10 ticks + 10 saves | 69-114 s in all |
| emulator, 24,000 ticks + 19 saves (city save A) | 1,175 s in all: about 0.046 s per tick |
| emulator, 24,000 ticks + 19 saves (tenth save) | 1,791 s in all: about 0.072 s per tick |
| emulator, 8,000 ticks + 12 saves (tenth save, bisection) | 622 s |
| port, 24,000 ticks, no save | 15.4 s |
| port, 24,000 ticks + 19 saves + comparisons | 265 s |

## What this does not show

Two shipped saves, a week-start state with no player orders, one week of ticks, the emulator's stubbed start-up
(imports stubbed; trig tables, router grids, sprite and head tables set up by the script as for the tick goldens),
no input and no drawing. Fields that the save does not write (e.g. the tick's unsaved bits, the C runtime state) are
not compared.

## The ticked multi-week loop (2026-11-25, tick lane)

Definition: one live player loop per side -- 24,000 `Game_tick` 0x663EF0 calls, then the weekly turn (`Week_end`
0x65FA00, the processing 0x6686C0 / 0x4F4C60 / 0x57A260, the human turn 0x6D6860 and the AI turns 0x6D6070), the
original's `Game_save` 0x65D320, then the week-end box's re-arm (`WeekEndDialog_update` 0x43DE20: `+0x944` =
`+0x16DC`, `+0x16E8` = 0), repeated. The port runs `sim::tick::run_tick` x 24,000 + `end_week` +
`run_week_processing` + `World::game_save_with(.., Some(tick state))` on the same save and seed, from the same live
state (no reload). The original's side is one `EmuWeekSaveLoop` session (`tools` oracle; per-tick `readpre #9008e4`
in week 2, checkpoint saves at 1, 16, 256, 4096, 16384, 23999 and savestates to narrow a divergence without another
full run). Both sides save at the same ticks in the comparisons below, because a save runs `Week_fix_references`
0x6635D0 inside `Game_save` and that has side effects in the original.

| Measure (city save A) | Result |
|---|---|
| week 1: save after the turn | byte-identical |
| week 1: game seed at the start / after the ticks / after `Week_end` / after the turn | equal (4 of 4) |
| week 2: game seed before every one of the 24,000 ticks | **equal, 24,000 of 24,000** |
| week 2: game seed after the 24,000 ticks / after `Week_end` / after the turn | equal (3 of 3) |
| week 2: 41 checkpoints -- 1, 16, 256, 257, 258, 260, 264, 272, 288, 320, 384, 448, 512, 640, 768, 896, 1024, 1280, 1536, 1792, 2048, 2304, 2560, 2816, 2976, 2977, 2985, 2993, 3072, 3328, 3584, 3840, 3968, 4032, 4064, 4080, 4095, 4096, 6144, 8192, 9216 | byte-identical |
| week 2: first differing checkpoint | 10240, 3 bytes in 1 field (`objects.chunk6.gang.t1f_a[].plans_b[].head.grid_28`) |
| week 2, tick 16384 | 12,012 differences in 9 fields: that plan's `grid_28` (3 bytes) and `grid_38` (12,000) |
| week 2 end (after the turn) | **0 differences in 0 fields** (2026-11-25, after the whole-head copy at `order_done` and the weekly's seen-list clear; was 24,055 / 8) |
| week 3 end (three-week session) | **0 / 0** (was 1 / 1) |
| week 4 end (four-week session) | **not measured** (2026-11-25 evening: four emulator attempts, live and reloaded, stopped before their first save -- the machine's throughput fell to 0.09-0.36 s per tick that evening; the port's side runs a re-armed week-4 reload in 21 s, seeds `a99d3e84` / `1cc05fd9`) |

The fixes this found (each with its own commit and test) are in `docs/week-diff-triage.md` "The ticked loop: cause and
fix": the slow-phase flag `+0x86F8` not cleared by `Week_end` (the port's week 2 ran its slow half on the other ticks;
before: 80,212 differences in 946 fields), the `+0x88` boss link a retired policeman kept, and the officer's current
order that `killed` dropped (with `Person::store` deriving the saved `route` from it).

Fixed (2026-11-25): the plan grids (`plans_b[].head.grid_28` / `grid_38`) and the 6 chunk-18 report bitmaps were one
missing whole-head copy at `Lieutenant_order_done` 0x495770 (`Order_copy` 0x567220 copies both grids; `order_steps2`),
and `gang+0x520` / one type-0x1F_B gangster's seen list were the weekly's seen-count clear (`HoodBase_week` 0x460300
step 1) that the port did not apply to its `+0x2C` links. Details and the probe chain are in
`docs/status/sim-tick.md` and the commit messages of `9fd9f0b` / `a0803bb`. One byte-level difference remains outside
the parsed fields: after the week-2 turn the save differs in 840 bytes of chunk 15 (the same object records, shifted).

Also measured this run: the week-boundary set's save C at tag W (24,000 ticks + `Week_end`, the "play a week" path)
is **0 differences in 0 fields**.
