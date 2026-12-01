# Save games, scenarios, tutorials — container

Status: container **verified** on all 28 files (`formats::chunks`). Chunk contents: being mapped by running the
real loader for saved games, **`0x657D90`**, in the emulator (`an analysis script`) on
`save A`; analysis with `tools/savemap.py` (field map) and `tools/objchunk.py` (object lists). With the game
object constructed first (`C650ee0`), the loader **returns success and consumes all chunks exactly** (chunk 4's
first part is skipped in the emulator because the name pool is loaded at start-up, not by the constructor; its
layout was read from the code and checked on all files). (`0x450F80` is a
second loader used on another path; the writer is `0x65D320`.)

Notation: `G+x` = field at offset x of the game object (global pointer `0x7C0024`); `S` = read into a temporary of
the loader (counts, flags, ids that are converted); `A<site>+x` = field x of an object allocated at code address
<site> (identifies the class).

Files: `Saved Games/<name>.<slot>` (the extension is a slot number such as `.01`, `.011`),
`Scenarios/Scene1..10.dat`, `Multiplayer Scenarios/Scene1..10.dat`, `Tutorials/Tutorial1..4.dat`.

1. Unpack the file with Huffman + RLE (`pack.md`).
2. The result is a chunk container (reader `0x5F1450`, writer TODO):

```
u32 count                         always 25 so far
count x {
    u8  id
    u32 flags                     0 in saves and scenarios, 1 in tutorials; never read (the game writes 0: Container_create_chunk 0x5F1050)
    u32 size
    u8  data[size]
}
(junk from the Huffman padding may follow; ignored)
```

The game accesses chunks by id (`select 0x5F1020`, then sequential `read(ptr, n)` `0x5F11C0`, `write` `0x5F1220`).
Ids present: 0–16, 18–25 (no 17). File order: 25, 24, 23, 22, 21, 20, 19, 16, 15, 14 … 0, 18.

Read order of the loader: 24, 25, 0, 11, 1, 2, 23, 21, 18, 20, 3, 19, 5, 22, 16, 15, 6, 7, 8, 9, 10, 13, 14, 12, then 4
(from the emulator log; chunk 4 assumed last).

**Two layouts**: the shipped scenarios are read by the older loader `0x450F80`, saves and tutorials by `0x657D90`;
the version string in chunk 24 tells them apart (`formats::save::header::Layout`, see save_state.md).

| Id | Size in save A | Scene1.dat | Contents (first mapping) |
|----|---------------------|-----------:|-------------------------|
| 25 | 42 | 42 | **settings**: 10 × u32 → G+0x25A8, then two optional `u8 flag; u32 len; text` (scenario objective → G+0x86D8, next scenario file → G+0x86DC; only in the tutorials). `formats::save::header`, exact on all 28 files (details: [save_state.md](save_state.md)) |
| 24 | 24 | 24 | **version**: `u32 len; text` (`V1.0b2r291098-01(E)` in saves/tutorials, `V1.0b1r161098-01(E)` in scenarios), read and discarded. `formats::save::header`, exact on all 28 files (details: [save_state.md](save_state.md)) |
| 23 | 27 | 27 | u8 → G+0x2554, u8 → G+0x2555, u8 packed (bit 7 → G+0x2558, bits 0–6 → G+0x255C), 24 bytes → G+0x2578. `formats::save::misc`, exact on all 28 files (details: [save_state.md](save_state.md)) |
| 22 | 3412 | 3488 | **people**: `List<type 0x15>`, `List<type 0x16>`. `formats::save::objects`, exact on all 28 files ([save_objects.md](save_objects.md)) |
| 21 | 1 | 1 | u8 n → G+0x6F40, n × {u8; u8 m; m × 8 bytes} (n = 0 everywhere). `formats::save::misc`, exact on all 28 files (details: [save_state.md](save_state.md)) |
| 20 | 4 | 4 | u32 n + n × {u8 kind; object} → list G+0x2A8 (n = 0 everywhere; objects not decoded). `formats::save::misc`, exact on all 28 files (details: [save_state.md](save_state.md)) |
| 19 | 12 | 12 | three lists `u32 n; n × object` → G+0xA4, G+0x84, G+0x164 (all empty everywhere; objects not decoded). `formats::save::misc`, exact on all 28 files (details: [save_state.md](save_state.md)) |
| 16 | 4 | 4 | u32 n + n × 9-byte records (empty everywhere). `formats::save::misc`, exact on all 28 files (details: [save_state.md](save_state.md)) |
| 15 | 338 789 | 706 925 | **map objects**: `u32 n` × (`u8 type` + object of that class, 27 classes), then `List<6 strings + u32>`. `formats::save::objects`, exact on all 28 files ([save_objects.md](save_objects.md)) |
| 14 | 31 522 | 31 520 | **buildings**: 0x4D template bytes → G+0x24E6, type 0x09, `List` of types 0x08, 0x0C, 0x0D. `formats::save::objects`, exact on all 28 files ([save_objects.md](save_objects.md)) |
| 13 | 805 | 808 | **street names**: (blocks_w + 1) × `{u8 len; text}` → G+0x156C (Street.ver), then (blocks_h + 1) → G+0x14E8 (Street.hor). `formats::save::misc`, exact on all 28 files (details: [save_state.md](save_state.md)) |
| 12 | 212 885 | 203 700 | **references** between objects: each object's ids of other objects, in the order of the game's in-memory lists (`0x65EBC0`; scenarios `0x432780`). `formats::save::refs`, exact on all 28 files ([save_objects.md](save_objects.md#chunk-12-references)) |
| 11 | 376 | 376 | 376 bytes → G+0x1220. `formats::save::misc`, exact on all 28 files (details: [save_state.md](save_state.md)) |
| 10 | 128 231 | 110 052 | optional type 0x22 (FBI?) and type 0x21 (police?). `formats::save::objects`, exact on all 28 files ([save_objects.md](save_objects.md)) |
| 9 | 5576 | 9811 | **gang 3** + its statistics (+ u32 option flags in saved games). `formats::save::objects`, exact ([save_objects.md](save_objects.md)) |
| 8 | 23 158 | 10 187 | **gang 2** (boss object type 0x1E with all its hoods and buildings) + statistics. `formats::save::objects`, exact ([save_objects.md](save_objects.md)) |
| 7 | 19 748 | 9606 | **gang 1** + statistics. `formats::save::objects`, exact ([save_objects.md](save_objects.md)) |
| 6 | 50 425 | 10 143 | u8 → G+0x505, u32 → G+0x214, 4 bytes, then **gang 0** + statistics. `formats::save::objects`, exact ([save_objects.md](save_objects.md)) |
| 5 | 386 431 | 354 105 | **population**: residents (types 0x10/0x18), type 0x24, junctions, type 0x23, hoods, hood lists, actors, optional type 0x20. `formats::save::objects`, exact on all 28 files ([save_objects.md](save_objects.md)) |
| 4 | 75 754 | 75 754 | **used name combinations**: per Names.dat group (15) two records `{u32 firsts; u32 lasts; u32 n; u8 bits[n]}` (n = firsts×lasts/8), then 40 bytes (count = game +0x25E0). `formats::save::names_used`, exact on all 28 files |
| 3 | 5120 | 5120 | four byte maps, one byte per block (blocks_w × blocks_h each) → buffers G+0x988..0x994 (meaning TODO). `formats::save::misc`, exact on all 28 files (details: [save_state.md](save_state.md)) |
| 2 | 1 599 006 | 1 505 917 | **city**: `rand_peek()` seed (systems/rng.md), game fields, 1353 optional records, the 40 × 32 block grid (25 typed tiles per block), CART table. `formats::save::city`, exact on all 28 files (details: [save_state.md](save_state.md)) |
| 1 | 35 340 | 15 556 | **economy** (G+0x998): business types, cost tables, market share, illegal businesses, illegal profit; scenarios omit the names/phrases. `formats::save::economy`, exact on all 28 files (details: [save_state.md](save_state.md)) |
| 0 | 326 | 326 | 40 × {u32, u32} → G+0x1398, u8 → G+0x14D8, u8 → G+0x14D9, u32 → G+0x2DC. `formats::save::misc`, exact on all 28 files (details: [save_state.md](save_state.md)) |
| 18 | 336 026 | 784 | **last-week report** (0x7C0038): 13 phrases (saves only), typed report entries, 8-byte pairs, 0x308 bytes. `formats::save::report`, exact on all 28 files (details: [save_state.md](save_state.md)) |
