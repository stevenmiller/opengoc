# Save games — game-object chunks (0, 1, 2, 3, 11, 13, 16, 18, 19, 20, 21, 23, 24, 25)

Status: **layout verified** — `formats::save::game::GameState` (modules `header`, `misc`, `economy`, `city`,
`report` in `crates/formats/src/save/`) parses every one of these chunks to the last byte in all 28 shipped files
(test `save::tests::every_state_file_parses`, spot checks `save::game::tests::known_values`). Layouts were read
from the loaders' code and checked against the emulated load of `save A` (`the decoded output`).
Meanings are mostly open: fields without a known meaning are named after their offset (`g_2dc` = game `+0x2DC`,
`b_44` = byte at `+0x44` of the object) and marked `TODO(verify)`. Container and chunk list: [save.md](save.md).
Names for the functions/classes: `re/names_save_state.csv`.

Notation: `G+x` = game object (`g_game` 0x7C0024) offset x. `u8/u16/u32/i32` little-endian. `str8` =
`u8 len; char[len]` (the game appends a NUL), `str32` = `u32 len; char[len]`. `Rec6` = `u16; u16; u8; u8`
(reader `0x6062F0`).

## Two loaders, two layouts

| Files | Version (chunk 24) | Loader | |
|-------|-------------------|--------|-|
| Saved games, tutorials | `V1.0b2r291098-01(E)` | `Game_load_saved` `0x657D90` | `Layout::Saved` |
| Scenarios, multiplayer scenarios | `V1.0b1r161098-01(E)` | `Game_load` `0x450F80` | `Layout::Scenario` |

The caller (`0x7047D0`) chooses with the flag at `G+0x2EC2`; the parser chooses from the version string
(`TODO(verify)` how the flag is set for other files). `0x450F80` first re-reads the economy tables and
LastWeekReport from `Data\*.txt`, so its chunks 1 and 18 omit the strings. For the chunks here the layouts differ
only in: chunk 1 (no business/illegal-business names and phrases), chunk 18 (no phrases; `y` condition; `+0x1C`
of the report object is u16), and the reader functions used (listed per chunk). The object-list chunks (5–10, 12,
14, 15, 22) have their own differences (other helper).

Read order of `0x657D90`: 24, 25, 0, 11, 1, 2, 23, 21, 18, 20, 3, 19, 5, 22, 16, 15, 6, 7, 8, 9, 10, 13, 14, 12, 4.

## Chunk 24 — version (`header::Version`)
`str32` read into a temporary and freed unused: the version of the exe that wrote the file, with its NUL.

## Chunk 25 — settings (`header::Settings`)
```
u32[10]  -> G+0x25A8          TODO(verify): saves e.g. 0,100,100000,20,1024,2,10000,10,1,0; scenarios 0 except G+0x25B4=3
u8 flag; if flag: str32 -> new buffer, pointer G+0x86D8   scenario objective text (tutorials: "With an election in progress, …")
u8 flag; if flag: str32 -> new buffer, pointer G+0x86DC   next scenario file (tutorials: "Scenarios\Scene2.dat")
```

## Chunk 0 (`misc::Chunk0`)
```
40 × {u32 value; u32 step}  -> G+0x1398 (one 320-byte read)   TODO(verify): a 40-entry history; step is a small
                                                              signed byte (0, 1, 3, -1, -3) in a u32
u8   -> G+0x14D8      the loader also sets G+0x2D8 = G+0x14D8 / 5
u8   -> G+0x14D9
u32  -> G+0x2DC
```

## Chunk 11 (`misc::Chunk11`)
376 bytes → `G+0x1220` in one read (bytes 0/1 in the files). `TODO(verify)`.

## Chunk 1 — economy (`economy::Economy`)
The economy object at `G+0x998` (economics.txt and its companion tables, see [tables.md](tables.md) for the
record fields). Saved: `0x46E3A0` (business `0x46D6E0`) + `0x4FB600` (illegal business `0x4FAE50`).
Scenario: `0x445ED0` (business `0x445C40`) + 15 × `0x44A140` + inline profit table.
```
u32 total                 G+0x998   (171)
u32 group_counts[8]       G+0x99C
u32 group_first[8]        G+0x9BC
u8[16]                    G+0xA1C (economy +0x84)   TODO(verify)
u8[16]                    G+0xA0C (economy +0x74)   TODO(verify)
total × Business          array of 0x84-byte records (economy +0x48; the saved loader allocates a new array)
u32                       economy +0x44             TODO(verify)
u8                        economy +0x6C             TODO(verify)
u8 n; 16 × n × i16        RunningCosts      (+0x4C, rows +0x50)
u8 n; 16 × n × i16        Income Groups     (+0x54, +0x58)
u8 n; 16 × n × i16        Empty Land Cost   (+0x5C, +0x60)
u8 n; n × u8              Market Share      (+0x64, +0x68)
u8[5]                     Land Value Reductions (+0x6D)
15 × IllegalBusiness      G+0xA2C, stride 0x84
u32 rows; u32 cols        G+0x11E8, G+0x11EC
rows × cols × u32         illegal profit, in memory order (transposed against the text file)
```
Business (offsets in the record), in read order: [Saved only: `str8` name → +0x00]; u8 +0x34 Gp, +0x35 RC,
+0x36 LV Min, +0x37 LV Max, +0x38 Time; u16 +0x3A PR; u8 × 18 +0x3C..+0x4D (CT … bref, Union … Capacit, group
id); u32 × 6 +0x58 CC, CC Min, CC Max, NP, Ft Max, Set up; u8[8] +0x70, u8[8] +0x78 (not in the text file,
`TODO(verify)`); u8 × 5 +0x4E Liquor … Consumer; u8 +0x80 Mn POut, +0x81 Mx POut; u8 +0x53, +0x54 (`TODO(verify)`);
[Saved only: 5 × `str8` phrases → pointers +0x20..+0x30]. 74 bytes without the strings.

IllegalBusiness: [Saved: `str8` name +0x00]; u8 × 15 +0x41..+0x4F; u8[8] +0x56; u8[8] +0x5E; u16 +0x68 (Set up —
an int in the text file, 2 bytes here); u16 +0x6C; u8 × 5 +0x50..+0x54; [Saved: 5 × `str8` phrases +0x70..+0x80].

## Chunk 2 — city (`city::City`)
Read inline by the loaders, then the block grid (`0x54EE90` / legacy `0x444EB0`) and CART (`0x465060` →
`0x4645E0` per record / legacy inline + `0x4437A0`).
```
u32 seed                     srand() argument; the writer stores rand_peek() (systems/rng.md)
u32 G+0x86D4
u32 blocks_w   G+0x2C8       40 in all files
u32 blocks_h   G+0x2CC       32
u32 G+0x16F4; u32 G+0x16E0; u8 G+0x16D8; u8 G+0x16D9; u32 G+0x16DC; u32 G+0x944; u32 G+0x20C;
u32 G+0x16EC (the scenario loader then forces it to 1); u32 G+0x2594; u32 G+0x849C; u32 G+0x84A0; u8[16] G+0x2598
4 × {u32 G+0x320+0x44·i; u32 G+0x430+0x44·i}   a block x/y per player: TODO(verify) gang home blocks
37 × Rec6      G+0x23F0      a/b look like tile coordinates; TODO(verify)
1353 × {u32 present; if present: Slot}         pointers G+0x6F78 + 4i
blocks_h × blocks_w × Block  row by row, pointer array at G+0x00
u32 n; n × CartAttack        G+0x6F70 (same data as Data\CART.txt; 16 in all files)
```
**Slot** (0x20-byte object, ctor `0x47C390`, reader `0x47C500`, legacy `0x444AC0`; `TODO(verify)` what it is):
`u8 +0; u8 +1; u8 +2; u8 packed → +4 bits; 4 × (u8, u8) packed into +8+4i`.

**CartAttack** (0x14 bytes): `u8 c0, c1, c2, c3; c0 × 4 bytes → list +4; c1 × → +8; c2 × → +0xC; c3 × → +0x10`
(each result: id, trigger frame, miss turns, damage — see tables.md CART).

**Block** (0x80-byte object, ctor `0x545890`; the loader sets +0x70 = x, +0x71 = y):
```
u8 +0x68; u8 +0x69; u8 +0x6E; u8 +0x6F; u32 +0x64; u32 +0x6A; u8 +0x78; u32 +0x79     TODO(verify)
25 × Tile      tile k (i = k/5 outer, j = k%5 inner) → pointer slot i + 5j
```
(Block (0,0): `+0x68` = 27..132 and one of +0x69/+0x6E/+0x6F = 1..3 in the scenarios, all 0 in the saves;
`+0x79` = 0x02020202 in block (0,0) of every file — looks like 4 packed bytes. `TODO(verify)`.)

**Tile**: `u8 kind; i32 a; i32 b` (kept as 16-bit values), then the base part, then the class part. The class is
chosen from `kind` and a/b; its reader is virtual slot +0x08 (saved) / +0x74 (legacy):

| kind | condition | class ctor (size) | vtable | reader (saved / legacy) | data after the base |
|------|-----------|------------------|--------|------------------------|---------------------|
| 0 | b == 0 | 0x710F10 (0x30) | 0x782040 | 0x7110A0 / 0x450050 | u8 +0x29; u8 +0x28; 3 bytes packed into +0x2C |
| 0 | b != 0 | 0x6737A0 (0x34) | 0x780EB8 | 0x6738E0 / 0x44A700 | as above + u16 packed into +0x30 |
| 1 | | 0x523FD0 (0x44) | 0x77F710 | 0x5241B0 / 0x445480 | Building (12 bytes) |
| 2 | | 0x6EC160 (0x78) | 0x781600 | 0x6EC3C0 / 0x449FD0 | Building + Kind2 (41 bytes) |
| 3 | a == -1 | 0x626520 (0x6C) | 0x780AC0 | 0x6267B0 / 0x44AE90 | Building + Kind3 (30 bytes) |
| 3, 9 | a != -1 | 0x6B7540 (0x70) | 0x781260 | 0x6B7A10 / 0x44C930 | same as kind 3 |
| 4 | | 0x6FDDB0 (0x7C) | 0x781B58 | 0x6FDEC0 / 0x445AC0 | Building + Kind2 + u8 +0x78, +0x79, +0x7A |
| 5 | | 0x42BCA0 (0x8C) | 0x77E140 | 0x42BE60 / 0x4456F0 | Building + Kind3 + item list |
| 6 | | 0x52C210 (0x70) | 0x77F8B0 | 0x52C450 / 0x450BD0 | Building + u16 +0x64, +0x66, +0x68; u32 +0x6C; item list |
| 7 | | 0x55E740 (0x50) | 0x77FAC8 | 0x55E810 / 0x445A70 | Building + u32 +0x44, +0x48, +0x4C |
| 8 | | 0x6FD6B0 (0x48) | 0x781A10 | 0x6FD790 / 0x44C940 | Building + u8 +0x44 |
| 9 | a == -1 | 0x58E880 (0x70) | 0x77FF68 | 0x58E970 / 0x444310 | Building + Kind3 + u32 +0x6C |
| 10 | | 0x5A89E0 (0x48) | 0x7801B0 | 0x5A8AA0 / 0x44FCC0 | Building |
| 12, 13 | | 0x61ED70 (0x28) | 0x780890 | 0x61F530 / 0x44C270 | nothing (base only) |
| 11, > 13 | | — | | | the loader fails |

All classes derive from `0x61ED70` (tile base); kinds 1–10 from `0x523FD0` ("Building" part). Counts in
`save A`: kind 0 24 494, 1 689, 2 28, 3 2105, 6 117, 7 27, 8 147, 9 3984, 10 345, 12 63, 13 1 (kinds 4 and
5 do not occur in any shipped file). `TODO(verify)` what each kind is (kind 0 with a = -1 is most of the map:
streets / empty ground?).

Base part (`0x61F530` / `0x44C270`):
```
u8 +7; u8 +4; u8 +5; u8 +6
u32 n; n × TileSub (13 bytes)     0x18-byte objects, ctor 0x712580, vtable 0x7815A8, reader virtual +0x14 = 0x7126D0
                                   (legacy +0x20 = 0x44CB70, same bytes): u8 +0xE; u8 +0x10; u8 +0xF; u16 +0xC; u8 +0x11;
                                   u8 +0xA kind; Rec6 at +4 (i16 tile x, i16 tile y, u8 +8, u8 +9). Each is attached
                                   to the tile at (x, y) via 0x664D50 unless x/y = -1 or kind = 0x0F. TODO(verify)
                                   Order (run 34 AA, emulator-verified): the tile reader puts each sub at the HEAD of
                                   its list +0x20 (slot +0x30) and sets its x / y to the tile's +4 / +5; the writer
                                   0x61F690 writes the list's entries of type < 4 head first. So the subs come back
                                   reversed on every load and are written in that order: a load + save reverses the
                                   file order (sim: `World::after_game_load`; `TileBase::subs` = list order).
u8 +8
0x726430 (legacy 0x449E40): u8 n; n × u16; n × u8 (GlobalAlloc buffers +4, +8); u16 +0xC; u16 +0xE; u16 +0x10; u8 +0x12
```
Building part (`0x5241B0` / `0x445480`), 12 bytes: `u8` → +0x28 bit fields (0–3, 4, 5–7); `u8 +0x34`; `u8 +0x35`;
`u16` → +0x40 bits 8–23 (one nibble each); `u8` → +0x38 bits 0–2; `u16` → +0x38 bits 3–13; `u16` → +0x38 bit 14;
`u8 +0x3C`; `u8` → +0x40 bits 0, 1, 6–7. (Bit placement from the decompiler; `TODO(verify)`.)

Kind2 (`0x6EC3C0` / `0x449FD0`): `u8 +0x54; u8 +0x44; u16 +0x46; u32 +0x48; u32 +0x4C; u32 +0x50; Rec6 +0x56;
u8 +0x5C; u8 +0x5D; u16 +0x5E; u8 +0x60; u16 +0x62, +0x64, +0x66, +0x68, +0x6A, +0x6C, +0x74; u32 +0x70`.

Kind3 (`0x6267B0` / `0x44AE90`): `u8 +0x44; u16 +0x4E; u16 +0x54; u8 +0x50; u8 +0x51; u16 +0x56; u8 +0x52;
u16 +0x58, +0x5A, +0x5C, +0x5E; u8 +0x4C; u32 +0x48; u16 +0x64, +0x66, +0x68; u32 +0x60`.

Item list (kinds 5, 6): `u32 n; n × {u8 type; type 12: 0x164-byte object (ctor 0x605EB0), type 13: 0x168-byte
object (ctor 0x5FA0D0), each read by its virtual +0x14 (legacy +0x20); other types: nothing}`. Type-13 objects
are also linked into a list in the tile. All lists are empty in the shipped files; the parser rejects types 12
and 13 (`TODO(verify)` their layout — same classes as in chunk 15).

## Chunk 23 (`misc::Chunk23`, reader `0x4BBD30`, this = G+0x2554)
`u8 G+0x2554; u8 G+0x2555; u8 packed (bit 7 → G+0x2558, bits 0–6 → G+0x255C); u8[24] G+0x2578`. `TODO(verify)`
(non-zero only in two saves).

## Chunk 21 (`misc::parse_chunk21`, `0x5A62A0`; elements `0x5A5DB0` / legacy `0x444050`)
`u8 n → G+0x6F40`; array of n 8-byte objects at `G+0x6F6C`; each `u8 +0; u8 m; m × 8 bytes`. n = 0 in all files.

## Chunk 18 — last-week report (`report::LastWeekReport`)
Object `g_last_week_report` 0x7C0038 (0x44C bytes, ctor 0x4372C0; a new one per load). Saved: `0x437740`, entries
`0x4367F0`, report object `0x566C60`. Scenario: `0x443350`, `0x442C00`, `0x4499D0`.
```
[Saved: 13 × str32 phrases -> pointers +0x3F4]   the we-failed line … the lost-hoods line
u32 count
if count != 0: u32 x; if (Saved: x < count | Scenario: x != count): u32 y  (else y = 0x16)
count × Entry          0x24-byte objects; entries with kind == y are also linked into the list at +0x444
u32 n; n × u8[8]       list at +0x00 (0x43D960)
u32 +0x320; u32 +0x324; u8[0x300] +0x20
```
Entry: `u32 kind → +4; u32 → +0`, then by kind (`d`, `e` = bytes at entry +0xD, +0xE):

| kind | data |
|------|------|
| 0, 7 | ReportObject; u32; u32 n; n × 8 bytes; d; e |
| 1, 14 | d; e |
| 2 | u32 flag; [ReportObject]; u32; d; e |
| 3 | u32 → +8; d; e |
| 4 | ReportObject; d; e |
| 6 | 0x20-byte object (ctor 0x5A48F0): u8, u8 packed into +0; u8 +1..+5; u32 +8; 6 bytes packed into +0xC; d; e; u32 flag; [3 × str8] |
| 8 | u8 → +8; d; e |
| 9 | u32 |
| 10, 11, 19, 20, 21 | nothing |
| 12 | u8; u32 |
| 13 | d; e; u8 |
| 15–18 | u8 |
| 5, > 21 | the loader fails |

The scenario files have no entries (count 0), so the scenario-layout differences of entries (ReportObject `+0x1C` as
u16) come from the code only. In the files with entries `x == count`, so `y` is never stored.

ReportObject (0x4C bytes, ctor 0x566900; `TODO(verify)` what it is): `u8, u8` (packed into +8); `u16 +0; u16 +2;
u16 → global 0x79D59C; u16 +4; u8 +0xC; u8 +0xD; u32 +0x1C (u16 in the scenario layout); u8 +0x20; u8 +0x45;
u8 +0x44; u8 +0xE; 2 × {u32 firsts; u32 lasts; u32 n; u8[n]} (reader 0x4120B0, same as chunk 4); Rec6 +0x10;
Rec6 +0x46`.

## Chunk 20 (`misc::parse_chunk20`)
`u32 n; n × {u8 kind; object}` → list `G+0x2A8` (the arrest / body markers, `sim::tick::arrest_marker`). Kind = the
object's byte `+0x24` (the marker mode: 0, 1 street order, 3 body marker; 1 seen in saves the original wrote while a
street order ran); the loader (below) makes kind 1 a 0x94-byte 0x521F90, 2 a
0x68-byte 0x5231B0, any other a 0x68-byte 0x5212C0. `Game_save` 0x65D320 calls the base writer 0x521530 directly for
every kind: the spot iterator (0x60BFA0: `i16 +0, i16 +2, u8 +4, u8 +5, u32 +8, +0xC, +0x10, +0x14`), `u32 +0x1C`
(done), `u32 +0x20` (serial), `u32` global 0x79D000 (the serial counter, the same in every entry); 35 bytes per
entry, the people list is not saved. n = 0 in all shipped files (the list is emptied at every week end, the original
saves between weeks). **Emulator-verified** (runs 76 b, 78 c): `Game_save` after tick 24000 of the busy week writes 16 entries in each of the
three variants (variant 0: 11 arrest + 5 body; FNV-64 of the chunk 0xcc05139af14dcfe1, variant 1 0x44cdb67712843b48,
variant 2 see `MARKERS`), byte-equal to the port's `World::game_save_with` with the running tick state
(`run34_busy_week::busy_report_entries_match_the_original`, `MARKERS`).
**Loader** (run 78 c, decompile of `Game_load_saved` 0x657D90 at 0x658880): per entry the kind byte only picks the
class: 0 and 3 a 0x68-byte `ArrestMarker_ctor` 0x5212C0 (mode `+0x24` = 0), 1 a 0x94-byte 0x521F90 (street order, mode
1), 2 a 0x68-byte 0x5231B0 (mode 2), any other kind aborts the load; then 0x521580 reads spot (0x60C030), `+0x1C`,
`+0x20` and sets the counter 0x79D000. The mode is **not** read, so a saved body marker (kind 3) comes back as an
arrest marker (mode 0). The object is appended to the game list `+0x2A8` unless already in it, and the list's cursor
`+0x2B0` / flag `+0x2C4` are set once on the first entry. The port's `Markers::from_saved` does this (kinds 1 / 2 as
plain markers with that mode; their own tick is not ported for a loaded one).

### Loading a save with markers

The original saves only between weeks, when the list is empty: in six games with street orders given up to the end of
the week the saves at the week's end and in the organiser held no marker, and 17 following weeks matched in both games.
So for this check (30 December 2026) the original's own save routine was called inside a week. The original then loaded
each file and played the next week. The rows differ only in the markers' people in chunk 12:

| Markers' people | 36 saves, street order running | 34 saves, arrest or body markers |
|---|---|---|
| ids without counts, as 0x5215D0 writes them | none loads | none loads |
| left out | none loads | none loads |
| two counts of 0 per marker (switch GZ3) | all load; 6 play the week, 29 crash, 1 hangs | all load; 32 play the week, 2 crash |
| counts and ids | the same | all load; 26 play the week, 8 hang |

- Of 40 such saves without a marker 38 load and play the week. Two crash while loading (0x664DCA).
- The reader 0x5216E0 takes a count and its ids for each of a marker's two lists, also for a marker without people.
- **A loaded street order cannot be compared.** A person's `+0x68`, the link to the marker, is never saved (0x5D2560).
  `Hood1C_tick` still reads through it for a hood with a street order (0x4C4E09, 0x4C4F87): all 29 crashes. The port
  loads all 36 files as the original wrote them and plays the week.
- The two crashes on the right (0x5631B2) also come with the markers taken out of the file, so they have another cause.
- The port wrote the same 34 arrest and body saves byte for byte without GZ3. With it the original loads them as above.

## Chunk 3 (`misc::BlockMaps`)
Four byte maps of `blocks_w × blocks_h` (one byte per block, row by row) into the buffers at `G+0x988`, `G+0x98C`,
`G+0x990`, `G+0x994` (allocated by the loader if missing). `TODO(verify)` meaning (one per gang?).

## Chunk 19 (`misc::parse_chunk19`)
Three lists, each `u32 n; n × object`, written by `Game_save` (inline at 0x65D7xx) from the counts `G+0xB0` /
`G+0x90` / `G+0x170` and the lists in order, appended by the loader 0x657D90 (scenario loader: legacy readers
0x4463D0 / 0x446550 / 0x44FE20, same bytes). Empty in all shipped files. Run 34 X; **emulator-verified** (run 34 X2:
`Game_save`'s bytes after a bomb equal `write_chunk19`'s, 8 markers / 270 effects / 7646 bytes; the loader reads
them and a type-7 entry back and writes the same 7660 bytes; `crates/sim/tests/run34_chunk19.rs`).
1. Map markers `G+0xA4` (`misc::SavedMarker`; `operator new(0x24)` + ctor 0x51CC50, reader 0x51CE90, writer
   0x51D010): `i32 +0` / `+4` (script per side), `u32` serial (global 0x79CF80: the writer stores the current value,
   every read sets it, so after a load it is the last marker's; `Game_ctor` sets 0), `i32 +8` (step), `+0x14`,
   `+0x1C`, `u8 +0x20`; then for the tile pointers `+0xC`, `+0x10`, `+0x18`: `u32` present (1 / 0; the reader tests
   non-zero) and, if present, the tile's `u8 x, u8 y` (`Map_tile_at` on load). `sim::map_markers::Markers`.
2. Effect entities `G+0x84` (`misc::SavedEffect`; pool 0x51DAF0, ctor 0x51D8F0, vtable 0x77F670: save `+0x10`
   0x51D9D0, load `+0x14` 0x51DA40): the 13-byte entity record (`Entity_load` 0x7126D0 also puts it on its tile's
   list), `u32 +0x18`, `+0x1C` (offsets), `+0x24` (serial), `u8 +0x20` (side), `+0x28`.
3. Type-7 animations `G+0x164` (`objects::chunks::Type07`: entity record + `u8 +0x18`; vtable 0x77E3F8: save
   0x43E1D0, load 0x43E200). The ctor 0x43E100 draws one game random number (`+0x11 = rand() % 3`): the loader's
   draw count grows by one per entry (emulator: one draw, `sim::load_draws`). They are the bullet-impact puffs:
   made by `Tile_impact_puff` 0x6201F0 after a shot that missed or only wounded, ticked by slow-half step B2 and
   deleted one slow tick after their animation ends (run 34 AA, `sim::puffs`; kept in `game.chunk19.t07`, emptied by
   `World_cleanup_week`).

## Chunk 16 (`misc::parse_chunk16`, `0x485C40`; legacy 0x4845D0)
`u32 n; n × {u8 +0, +1, +2, +3, +8; u32 +4}` (12-byte objects, defaults 0xFF / -1 / 0, added by 0x45D870).
Empty in all files.

## Chunk 13 — street names (`misc::StreetNames`)
`blocks_w + 1` × `str8` → pointers `G+0x156C` (vertical streets, "… AVE" / "… RD", from `Data\Street.ver`), then
`blocks_h + 1` × `str8` → `G+0x14E8` (horizontal streets, "… ST", from `Data\Street.hor`); used by `0x654AD0`.

## How to re-check
```
cargo test -p formats save::          # every_state_file_parses + known_values
python -I tools/savemap.py the decoded output 2 > chunk2.txt      # field map of the emulated load
```
