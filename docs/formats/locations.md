# `locations.dat` and `Damage.dat` (street view)

Status: **structure verified** — loaders `0x727660` (locations.dat) and `0x727450` (Damage.dat) were run in the
emulator (`the analysis runner`) and both files are
consumed to the last byte by `formats::locations`. Field meanings below come from the code that reads them (the
port's users are named; run 50 h / h2 collected them from the code docs). All integers little-endian.

## locations.dat

```
u32 n;  u32 table[n]                          n = 14
u16 n;  n x Location {                        0x34-byte objects
    Grid grid[4]                              (0x712290 each)
    u8   flag                                 object +0x30
}
u16 n;  n x Record {                          0x726890, 0x14-byte objects
    u8 len; u8 bytes[len]; u16 a; u32 b; u16 c; u16 d; u8 e
}
u8  n;  n x { u8 k; u16[k]; u8 k; u16[k]; u8 k; u16[k] }      0x18-byte objects
u32 n;  n x 32 bytes
u32 n;  n x 32 bytes
u32 n;  n x 32 bytes
u16 w0, w1, w2, w3
u32 n;  u16[n]
u32 n;  u16[n]
u32 n;  u16[n]
```

`Grid` (staggered isometric layout): `u32 rows; u32 cols;` then for each row `r`: `cols - 1` u32 values if `r` is
even, `cols` if odd. The game computes the byte size as `((-1 - rows) / 2 + rows * cols) * 4` with C (truncating)
division, which is the same thing. The values are indices into `locations.tyl` (3103 32 x 32 pieces): the street
view draws a location by putting these pieces (`game::street_draw::draw_location`).

The whole file is one object at game `+0x7B8` (loader 0x727660). Field meanings:

| Field (`formats::locations`) | Game field | Meaning (reader) |
|---|---|---|
| `table` (14 u32) | `+0x78` count / `+0x7C` | first record index of each building category: record = `table[cat] + type` (`Look_generate` 0x726C40, `Look_set_record` 0x726610; `sim::new_business`, `sim::building_construct`) |
| `locations[i].grids[0..4]` | `+0x7DC` | grid 0 = the normal view, grid 1 = the flipped view, grids 2 / 3 = the ground level of a building tile (kind 1..10) with `+0x38` bit 14 in state 1 (damaged) / 2 (burning) (`StreetDraw_tile` 0x5C7430; `game::street_draw::draw_tile`) |
| `locations[i].flag` | object `+0x30` | the Rooftop view's roof sprite of a building whose top level is this location (`game::rooftop`, `roof_of`) |
| `records[r]` (0x14 bytes) | `+0x7BC`, count i16 `+0x7B8` | building look record (0x726890): `bytes` = the piece sequences to choose from (`+0` count, `+4` bytes), `a` = the ground piece (`+8`), `b` = four signed door bytes (`+0xA..+0xD`, `sim::map::Map::set_doors`), `c` / `d` / `e` not read by any ported code (`TODO(verify)`) |
| `sequences[s]` (0x18 bytes) | `+0x0C` | piece sequence of a look: middle pieces (one per floor), "extra" pieces (a sequence with any makes mode 1 add one piece and a second top), top pieces (`sim::new_business::LookSequence`) |
| `blocks[0..3]` (32-byte rows) | `+0x7F8` / `+0x800` / `+0x808`, counts `+0x7F4` / `+0x7FC` / `+0x804` | rubble looks A / B / C: 16 location words per row, column = 4-bit neighbour mask (8 north, 4 east, 2 west, 1 south neighbour building with a piece at that level). `Tile_damage_look` 0x528170 gives a destroyed tile (state 3) one random row per level below the top: A for level 0, C for level n − 2 when the top level's byte has bit 0, else B; top level = first word of A (one level) or B (`sim::damage_looks`, emulator golden `run34_chunk19`, save scan `rubble_saves`) |
| `words[0..4]` | `+0x80C..+0x812` | special locations: 0..2 drawn on the levels with the tile's mask bit set (level 0 / middle levels / the level under the top); 3 (`+0x812`) drawn behind a building drawn with its state grid (`game::street_draw`) |
| `lists[0]` | `+0x814` count / `+0x818` | colour list 1 of `Look_generate` (entry 0 never chosen); its first word is also the cut-away piece `+0xE` of a destroyed tile (0x528170) |
| `lists[1]` | `+0x81C` / `+0x820` | colour list 2 of `Look_generate` |
| `lists[2]` | `+0x828` | tile-overlay locations, indexed by tile byte `+6` (0x5C35D0 case 7; the Rooftop view draws the roof of that location, `game::rooftop` `rail`) |

## Damage.dat

```
u32 n;  n x DamageSet {                       0x728400, 0xC-byte objects
    u16 m;  m x Part { u8 k; u32 a[k]; u16 b[k]; u16 c[k]; u8 flag }    0x7282D0
    u16 value
}
u8  n;  n x OverlayBank {                     0x728580
    u8 q;  q x { i16 w, h, x, y, frame_w, frame_h; u32 extra; u8 pixels[w*h] }
}
```

The overlay sprites use the same header fields as `.spr` entries (see spr.md) but stored inline.

Meanings (`sim::map_markers`): the sets are the map-marker scripts (game `+0x7E8`, 0xC bytes each: step count `+0`,
steps `+4`); a `Part` is one script step (0x14 bytes: `a` = the overlay banks of its effects, `b` / `c` = their x / y
offsets, `flag` = refresh the block's damaged-building looks, 0x5560B0). `value` is not read by any ported code
(`TODO(verify)`). The overlay banks are game `+0x7F0` (8 bytes per bank, frame count `+0`): the fire / smoke frames
of the effects (`Effect04_tick` 0x51DAB0, drawn by 0x5C8F80).
