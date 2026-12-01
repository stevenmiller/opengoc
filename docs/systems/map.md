# The city map (tiles, blocks, streets)

Status: **tile model decoded** (runtime layout of every saved field, the bit packing of the tile readers, checked on
all 4 saved games: every tile's own `+4/+5` equals its position); the street-kind / quarter table and the river table
are decoded from the path code and **verified** through the path finder (107 emulator runs, [pathfinding.md](pathfinding.md)).
Meanings marked `TODO(verify)` are guesses from the data. Rust: `sim::map` (`Map`, `Tile`, `Block`, `Band`; built
from a save by `Map::from_game` / `Map::from_world`, or from text by `Map::from_spec`). Test:
`crates/sim/tests/map_saves.rs`. Names: `re/names_map.csv`.

See also: save layout [save_state.md](../formats/save_state.md) (chunk 2), weekly city rules [city_week.md](city_week.md)
(building tile virtuals), vehicles and junction queues [vehicles.md](vehicles.md), walking [behaviour.md](behaviour.md).

## Coordinates

- The map is `blocks_w × blocks_h` blocks (game `+0x2C8`, `+0x2CC`; 40 × 32 in every shipped file) of 5 × 5 tiles
  (`+0x2D0`, `+0x2D4` = 200 × 160 tiles). Several functions hard-code 200 × 160 (the people path code's searches,
  the tram, [pathfinding.md](pathfinding.md)).
- A position (`Pos`, 6 bytes): tile x, y (i16) and the sub-tile position x, y (signed bytes, 0..0x5F: a tile is 96
  sub-units wide; `Pos_ctor` 0x606340 makes (−1, −1, 0x30, 0x30) = "nowhere"). Positions on a tile are often
  quarters: sub-unit / 0x30 = 0 or 1 (west / east, north / south half).
- `Map_tile_at` 0x664D50(x, y): NULL outside the map, else block `(y / 5) · blocks_w + x / 5`, tile pointer
  `(x % 5) · 5 + y % 5` of that block. The save stores a block's 25 tiles row by row (`k = 5·(y % 5) + x % 5`).
  A tile's own position bytes `+4` / `+5` are a separate copy: bug GX5 sets them wrong on a big building's inner
  tiles, so a lookup by position (`Map_tile_at`, Rust `building_attack::save_tile` / `building_window::tile_index`)
  and a read of a tile's position (its `+4` / `+5`, e.g. `Tile_set_hot_spot` 0x61F7F0, the people cleanup 0x61FD20,
  `Tile_anchor` callers on kinds 6 / 7 / 8, a puff's x / y) differ there. A linked kind-3 / 9 part's anchor `+0x6C`
  is the block's pointer `5 a + b` (`Block_read` 0x54EE90), not found through `+4` / `+5`. Run 34 AC audit:
  the project notes
- `Tile_anchor` 0x5C4610(&x, &y) (Rust `path::tile_anchor`, World: `gang_intel::tile_anchor_world`): the tile
  `Map_tile_at` gives at (x, y), by its kind (vt `+0x20`, a linked part answers its anchor's): kinds 3 / 9 a linked
  part gives its anchor's **own bytes** (an anchor leaves (x, y) as it is); kind 6 0x5C4950, kind 7 0x5C4700 (with
  `Charity_type` of the tile), kind 8 0x5C4A60 (with `Kind8_subtype`): door searches whose block and neighbour-table
  row come from the **tile's own bytes**, candidates by map position; others (x, y). Most callers pass a tile's own
  bytes (`x = tile+4; y = tile+5`: `Block_tiles_week` 0x557A40's anchor test, Attack IBusiness / Protection /
  LBusiness 0x73C3B0 / 0x73D500 / 0x73DEE0, the kind-6 / 7 / 8 controller slots), Rust `gang_intel::tile_anchor_own`;
  some a map position (0x6E0890 / 0x49C890 grid scans, `Order_buy_finish` 0x4CC8F0, `Building_street_door`). The
  virtual forward of a linked part (`+0x6C`, Rust `gang_intel::slot_anchor`) is not `Tile_anchor`: Gang_votes
  0x4BDA70, `Gang_campaign_weight` 0x4BD890, vt `+0x68` 0x61FC30 use the forward. Run 35 I emulator
  (`crates/sim/tests/run35_gx5.rs`, the project notes).
- Gang tile lists (`+0x1DC`, `+0x1FC`, `+0x21C`, `+0x23C`, `+0x25C`): tile pointers in the original, the tile's
  **map position** in Rust (`tile_controller::list_pos`; it names the same tile through `Map_tile_at`). The save
  writes each tile's own bytes (`World::tile_lists_out`, as the original's writer), the loader takes them as
  positions (as the original's `Map_tile_at`). Readers that need the tile's position read its bytes (FBI raid
  events, captive points, Consolidate Territory orders, Attack IBusiness / LBusiness places).

## Game object fields

| Offset | Meaning |
|-------:|---------|
| `+0x000` | block pointer array, row by row |
| `+0x2C8`, `+0x2CC` | blocks per row / block rows (chunk 2) |
| `+0x2D0`, `+0x2D4` | tiles per row / tile rows |
| `+0x2DC` | block column of the **elevated railway** (33 in the shipped files, where the blocks of types 0x26–0x29 run; chunk 0). `0x606640` returns the side of it (−1 west, 0 on it, 1 east), the people path code calls it but drops the result |
| `+0x2E0` | 8 tram line objects (0x44 bytes; vehicles.md): `+0x40` of lines 0–3 (= game `+0x320 + 0x44·i`) is the block column of a vertical **tram avenue**, of lines 4–7 (`+0x430 + 0x44·i`) the block row of a horizontal one (chunk 2's `per_player`; shipped maps: columns 4, 13, 26, 37, rows 4, 10, 22, 27 — the bridges are where the vertical ones cross the river) |
| `+0x7BC` | building types: the 0x14-byte records of `locations.dat` (reader 0x726890; `TODO(verify)` that the game's `+0x7B8` is the locations object): bytes `+0xA..+0xD` are the **doors** (west, south, north, east; −1 = none; the value is the sub-tile position along the wall) |
| `+0x1220` | **quarter table** (chunk 11, 376 bytes = 94 street kinds × 4): byte `4·k + 2·qx + qy` ≠ 0 when quarter (qx, qy) of a tile of street kind k is pavement people may stand on |
| `+0x1398` | **river table** (chunk 0, 40 × {u32 value, u32 step}): per block column, bit 0 = the river runs diagonally here, bits 1–7 = its block row, `step` (signed low byte) = rows it moves in this column |
| `+0x14D8`, `+0x14D9` | two rows used by the vehicle router 0x5F2F60 (`row − 5 < y < row + 5` → the slow search 0x5F6880; `TODO(verify)` what they are) |
| `+0x6F78` | **junction table**: 0x549 (1353) optional 0x20-byte objects (ctor 0x47C390, chunk 2 `slots`); junction tiles point here with `+0x30 >> 5`; vehicle queue `+0x18/+0x1C` ([vehicles.md](vehicles.md)) |

### The river

`Pos_city_side` 0x606540 (= `sim::behaviour::city_side`, `Map::side`) gives −1 north of the river, 1 south, 0 on it,
from the column's entry: plain → rows `< 5·row + 1` are north, `> 5·row + 3` south; diagonal → the band spans
`row .. row + step` and the tile column inside the block (`x % 5` = 0 or 4) decides at the ends. In the shipped
maps the river is a band of block rows 15–19 with four **bridges**: blocks of type 0x25 in the river row of a
non-diagonal column (blocks (4, 18), (13, 16), (26, 16), (37, 19)). The river tiles have street kinds 0x46, 0x47,
0x54–0x5A without the walk flag.

## Blocks (0x80 bytes, ctor 0x545890)

| Offset | Meaning |
|-------:|---------|
| `+0x00` | 25 tile pointers (`(x % 5) · 5 + y % 5`) |
| `+0x64` | block type (below) |
| `+0x68` | density / land value byte (civilian destinations: behaviour.md; land value: city_week.md) |
| `+0x69`, `+0x6A`, `+0x6E`, `+0x6F` | saved; `+0x6E` building count, `+0x6F` minimum land value (city_week.md) |
| `+0x70`, `+0x71` | block x, y |
| `+0x78` | number of map markers in the block (0x51CC80 / 0x51CE40) |

Block types the path code tests (meaning from the shipped maps, `TODO(verify)` beyond the tests): 0x14 river,
**0x22** horizontal avenue (a road with centre line, tiles of street kinds 0x36 / 0x25), **0x23** vertical avenue
(0x36 / 0x26 / 0x27), **0x24** avenue crossing, **0x25** avenue bridge over the river, 0x27 elevated railway,
0x29 railway station, 0x26 / 0x28 railway crossings. Other values (0–0x46) are ordinary building blocks.

## Tiles

Classes by kind (save chunk 2, [save_state.md](../formats/save_state.md)); the kind byte is `+7` (virtual `+0x20`).

| Kind | Class | What |
|-----:|-------|------|
| 0 | 0x710F10 (0x30 bytes) | street: pavement, road, avenue, plaza, river, railway ground |
| 0 | 0x6737A0 (0x34) | street tile that belongs to a **junction** (constructor sets `+0x2C` bit 0x10; `+0x30`) |
| 1 | 0x523FD0 (0x44) | empty lot (base class of all building kinds) |
| 2 | 0x6EC160 (0x78) | illegal business / block centre of a big building (`+0x56/+0x58` main tile) |
| 3, 9 | 0x626520 / 0x58E880 / 0x6B7540 | legal business, other buildings (multi-tile: anchor via virtual `+0x11C`) |
| 4–8, 10 | 0x6FDDB0, 0x42BCA0, 0x52C210, 0x55E740, 0x6FD6B0, 0x5A89E0 | other buildings (city_week.md) |
| 12, 13 | 0x61ED70 (0x28) | plain tiles (13 is the constructor's default) |

`Pos_is_building` 0x6064C0 = kind 1..11.

### Fields of every tile (0x61ED70)

| Offset | Saved as | Meaning |
|-------:|----------|---------|
| `+0x04`, `+0x05` | `b_4`, `b_5` | the tile's x, y (bytes; checked on every tile of the shipped saves) |
| `+0x06` | `b_6` | constructor 0xFF, `TODO(verify)` |
| `+0x07` | `kind` | kind (also chosen by the block reader from the saved kind byte) |
| `+0x08` | `b_8` | `TODO(verify)` |
| `+0x0C..+0x1E` | `path_*` (`TilePath_read` 0x726430) | `u8 n` `+0xC`, `n × u16` at `[+0x10]`, `n × u8` at `[+0x14]`, `u16 +0x18` = **building type** (index into the game `+0x7BC` records, `Building_street_door`), `u16 +0x1A`, `+0x1C`, `u8 +0x1E` (`TODO(verify)`; virtual `+0x1C` returns `this + 0xC`) |
| `+0x20`, `+0x24` | — | runtime lists (the 0x18-byte tile sub-objects of the save, people on the tile: tile slots `+0x30` / `+0x34`, behaviour.md) |

### Street tiles (kind 0)

| Offset | Saved as | Meaning |
|-------:|----------|---------|
| `+0x28` | `b_28` | bit 0 = **pavement** (people may walk: 0x606700 / 0x609060), bit 1 = **road** (vehicles: 0x607B10, and 0x606700 with mode 0). Values in the shipped maps: 0, 1, 2, 3, 10, 11, 16 — bits 3, 4 `TODO(verify)` |
| `+0x29` | `b_29` | **street kind**: index into the quarter table; 0x36 = a lane with no pavement that is not part of the walk network (avenue lanes); ≥ 0x37 never walkable by people |
| `+0x2C` | 3 bytes, `b0 | b1 << 8 | b2 << 16` (`TileKind0_read` 0x7110A0) | bits 0–3 lanes taken by vehicles' slot 0 (0x614340 / 0x614040, `tick::vehicle::slots`); **0x10 junction tile**; 0x20 destination of an owned vehicle and 0x40 destination of a vehicle (`Vehicle_set_destination` 0x618360 sets them on the new destination tile and clears them on the old one); **0x80 taken** (a vehicle stopped on it, way-point kind 2; 438 tiles in `save A`); bits 8–23 four 4-bit per-lane counts of vehicle slots on the tile (lane 4 → 8–11, 1 → 12–15, 2 → 16–19, 8 → 20–23; 0x614400 / 0x6144D0) |
| `+0x30` | u16 w (junction class only, `TileKind0B_read` 0x6738E0) | `((w & 0x7FF) << 5) | (((w >> 11) & 7) << 2) | (w >> 14)`: bits 5–15 = index into the junction table game `+0x6F78`; bits 2–4 one field from `TileKind0B_set_junction` 0x673970: the corner of the crossing 0–3, 4 inside an avenue crossing (0x611300 copies bits 2–3 into the vehicle's `+0x140`: the side it enters by); bits 0–1 only loaded / saved (no reader, run 50 d2) |

Street kinds seen in the shipped maps (quarter bytes `(0,0) (0,1) (1,0) (1,1)`; the layout meaning is from the
maps: every block is ringed by tiles of kinds 0–15 whose pavement half faces the buildings):

| Kinds | Quarters | Where |
|-------|----------|-------|
| 0 / 8 | 1 1 0 0 (west half) | east edge of a block (8: next to an avenue) |
| 1 / 9 | 0 0 1 1 (east half) | west edge |
| 2 / 10 | 1 0 1 0 (north half) | south edge |
| 3 / 11 | 0 1 0 1 (south half) | north edge |
| 4–7 / 12–15 | one quarter | block corners |
| 0x10–0x13 | three quarters | inner corners |
| 0x14, 0x29 | all four | plazas, avenue sides |
| 0x15–0x20 | one or two | other pavement shapes |
| 0x25–0x27 | none | avenue centre lines (0x25 horizontal, 0x26 / 0x27 vertical) |
| 0x36 | none | avenue lanes |
| 0x38–0x5A | none | railway, river, ground (not walkable) |

### Building tiles (kinds 1–10; `TileBuilding_read` 0x5241B0)

| Offset | Saved as | Meaning |
|-------:|----------|---------|
| `+0x28` | `bits_28` (byte → bits 0–7) | bits 0–3, bit 4 closed / for sale (`Tile_set_bit4_28` 0x5274F0), bits 5–7 |
| `+0x2C`, `+0x30` | chunk-12 references (`World::tile_links`) | controller, owner (city_week.md) |
| `+0x34`, `+0x35` | `b_34`, `b_35` | lot countdown, … |
| `+0x38` | `bits_38_a` → bits 0–2 (state, virtual `+0xC8`), `bits_38_b` & 0x7FF → bits 3–13 (flag word, virtual `+0x88`: 0x40 / 0x80 / 0x100 / 0x200 / 0x400 city_week.md), `bits_38_c` & 1 → bit 14 | |
| `+0x3C` | `b_3c` | **gang bits**: gang g's 2-bit field at bits `2g..2g+1` (`Tile_gang_bits` 0x528FB0 returns it unshifted, BUGS.md GA10; `TODO(verify)` meaning) |
| `+0x40` | `bits_40_lo` b: bit 0 = b >> 7, bit 1 = (b >> 6) & 1, bits 6–7 = b & 3; `bits_40_hi` → bits 8–23 | `TODO(verify)` |

Rust: `Tile::from_saved` does exactly this packing (`bits38`, `b3c`, `bits40`; street `flags28`, `street_kind`,
`flags2c`, `bits30`), `Tile::junction_index`, `Tile::counter`.

## Open points

- `+0x2C` bits 0–3 are the lanes taken by vehicles' slot 0 (`Vehicle_slot0_take` 0x614340 / `_release` 0x614040)
  and bits 8–23 the per-lane counts of vehicle slots (0x614400 / 0x6144D0; `tick::vehicle::slots`). `+0x06` is the
  overlay location (list `+0x828`, 0xFF none). `TODO(verify)`: bits 3/4 of a street's `+0x28`, `+0x08`,
  `+0x1A..+0x1E`.
- `TODO(verify)`: the junction table's fields (chunk 2 `Slot`: three bytes, a packed byte, four packed pairs) beyond
  the vehicle queue; kinds 0 / 1–3 / 4–6 / 7–15 of byte 0 (vehicles.md).
- `TODO(verify)`: the anchor of multi-tile buildings (virtual `+0x11C` → `+0x6C` for kinds 3/9; 0x5C4950,
  0x55EBD0 / 0x5C4700, 0x6FD860 / 0x5C4A60 for kinds 6, 7, 8) is not in `sim::map` yet.
