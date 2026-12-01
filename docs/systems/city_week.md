# City map: end-of-week rules

Status: **partly decoded**. Rust: `sim::city_week`. The map is `blocks_w × blocks_h` (40 × 32) blocks of 5 × 5
tiles (game `+0x00` = block pointer array, row by row; block `+0x00..+0x60` = its 25 tile pointers). Tiles are the
classes of save chunk 2 ([save_state.md](../formats/save_state.md)); a multi-tile building has one **anchor** tile,
the other tiles are "linked" to it (`Tile_anchor` 0x5C4610 maps any tile position to its anchor; for kinds 3/9
virtual `+0x11C` returns the anchor of a linked part, 0 for an anchor).

## Tile virtuals used here (vtables of the kind classes)

| Slot | Meaning | Field |
|-----:|---------|-------|
| `+0x20` | kind | byte `+0x07` |
| `+0x88` / `+0x8C` | flag word get/set | bits 3..13 of `+0x38` (`(v >> 3) & 0x7FF`) |
| `+0xA8` / `+0xAC` | controller (gang, or hood of type 0x1C whose gang is `+0x74`) | `+0x2C` |
| `+0xB0` / `+0xB4` | owner (gang) | `+0x30` |
| `+0xB8` / `+0xBC` | lot countdown / byte | `+0x34` |
| `+0xC8` | state 0..7 (3 = `TODO`) | bits 0..2 of `+0x38` |
| `+0x10C` | weekly update of a legal business (kinds 3/9, arg = block land value; 0x626DC0, `TODO`) | |
| `+0x11C` | anchor of a linked part (kinds 3/9 only) | `+0x6C` |
| `+0x12C` | business type (kinds 3/9) | byte `+0x44` |
| `+0x160` | `i32 +0x48` (kinds 3/9) | |
| `+0xE8` | sale value (`TODO`) | |

Kinds (counts in `save A`): 1 = empty lot (689), 2 = illegal business (28; its type is byte `+0x54`, 15 =
none), 3 = legal business (2105), 6..10 = other buildings (`TODO(verify)` which), 0 = street/ground, 12/13 = base
tiles. Flag bits: 0x80 = destroyed (`TODO(verify)`), 0x100/0x40 see below, 0x200 = for sale.

## `Block_week` 0x5511A0 (`this` = block; `Week_end` calls it for every block in pointer-array order, i.e. row by row)

```
open[k] (k = 5*x + y in the block, pointer order: column by column) = tile is a kind-3/9 anchor, or kind 2, or kind 1
        except the centre (k 12)
for open kind-1 tiles with countdown != 0: countdown -= 1
for open tiles, in pointer order (x outer, y inner; "row" below is the decompile's outer index, i.e. x):
  kind 1, countdown 0, no controller:                    -- an empty lot gets a new building
      g = 0x550830(row, col)                              (economics group for this spot, TODO)
      repeat: t = 0x54F6B0(g)                             (random business of the group; uses rand, TODO)
          while record[t].Size(+0x40) == 3 and spot != (1,1):
              stop at spots (3,1), (3,3), (1,3), or after 100 tries (then t = "empty lot" record =
              group_counts[0] + group_counts[1])          -- size-3 (2x2) buildings only fit at those spots
      if t != that record: 0x550A70(row, col) (clear), 0x54FA60(row, col, t) (build);
          recompute open[] (now every kind-1 tile counts, the centre too)
  kind 2: Illegal_business_week(tile, block land value +0x68)          (0x6EC580, below)
  kind 3: if tile.virtual+0x10C(land value) and tile.+0x48 < 0 and record[first[0] + type].NP(+0x64) != 0:
              0x550A70(row, col)            -- dead code: the economics loader zeroes NP, so never taken
  kind 9: same with record first[7]
n = number of kind-3/9 anchors in the block
if n != block+0x6E and block+0x6E != 0:
    block+0x68 = (byte)(block+0x68 * n / block+0x6E); if < block+0x6F: = block+0x6F; block+0x6E = n
```
So the land value follows the number of buildings (a block that lost half its businesses loses half its land
value, down to the minimum `+0x6F`). The stored byte wraps above 255, and a block whose stored count is 0 is
never rescaled again (both as in the original). `open_tiles`, `lot_countdown`, `count_buildings`,
`rescale_land_value`.

`Illegal_business_week` 0x6EC580 (kind-2 tile): unless type == 15: income `+0x64` and costs `+0x66` are computed
(0x6ED5C0(land value, 0), 0x6ED7A0(land value), `TODO`); `profit = i16 income − costs` → `+0x46`, `+0x5E`; trend
byte `+0x5D` −1 on a loss (≥ 0), +1 on a gain (≤ 16); profit credited to the controller: hood (0x1C) `+0x134`,
gang (0x1E) `+0x4F4` (**illegal income**) and cash `+0x514`. `illegal_week_profit`.

## `Block_clear_destroyed` 0x557A40 (`this` = block)

For every anchor tile of the block with kind 1..10 whose flag word has bit 0x80: `0x557AF0(tile)` (4.4 KB:
removes the building from its gang's property lists (`+0x1FC` etc.) and rebuilds the spot — `TODO` details).

## `City_property_flags_week` 0x6654C0 (`this` = game)

For every tile position of the map (**y outer, x inner**; run 22 correction) that is its own anchor, kind 1..10 (kind 3
only anchors): flag bit 0x40 = NOT bit 0x100; if bit 0x200 is set: `Gang_sell_property` 0x6D8E60(seller, tile) with
seller = the controller (vt `+0xA8`) when it is a gang object (0x1E), else the controller's `+0x74` (no NULL test: a
flagged tile without a controller would crash, `TODO(verify)`; `sim::tile_sale::property_flags_week`):
if the tile's virtual `+0x58(gang index)` allows it, cash `+0x514` and `+0x4F8` += value (virtual `+0xE8`) and the
building leaves the gang's lists (so `+0x4F8` is **income from sales**). `property_flags_week`.

## `Business_tally_week` 0x669390 (`this` = game)

Zeroes the per-gang counters, then for every anchor tile: economics record `r` from the kind
(`tally_record`: kind 1 → `first[2]`, 2/4 → total + illegal type, 3/5 → `first[0]` + business type, 6 →
`first[3]`, 7 → `first[5]` + 0x55EBD0(), 8 → `first[6]` + 0x6FD860(), 9 → `first[7]`; `first` = game
`+0x9BC`, total = `+0x998`); for each gang g: owner == g → record `+0x78 + 2g` (u16) += 1 and game `+0xA0C + 4g`
+= 1; controller (hood → its gang) == g → record `+0x70 + 2g` += 1 and `+0xA1C + 4g` += 1. Illegal records
(`r ≥ total`) use `+0x5E`/`+0x56` of the illegal table (`+0xA2C`, stride 0x84). These are the record fields marked
"not in the text file" in tables.md / save_state.md (`u8[8] +0x70, +0x78`; illegal `u8[8] +0x56, +0x5E`): 4 × u16
per-gang counts. `tally`. Kind 7's `Charity_type` 0x55EBD0 is the tile's dword `+0x44`, kind 8's 0x6FD860 its byte
`+0x44`. Golden (run 32 H): the function run in the emulator on save A (`a simulator test`):
all 171 legal + 15 illegal records and the totals equal. Also run at the end of `Game_new_city` (after 0x6608E0,
which the Rust new city does not run yet). The legend window reads these counts (ui.md "Map legend": `+0x78` =
All, `+0x70` = Owned).

## `Court_staff_top_up` 0x663080 (`this` = game)

Creates `g_const_judges − game[+0xF0]` new type-0x15 objects (0x486F90, then their virtual `+0xC`), appended to
list `+0xE4` (with duplicate check; resets the list iterator if none), and `g_const_attorneys − game[+0x110]` type
0x16 objects (0x4FBC70) appended to list `+0x104`. Nobody is removed. `staff_to_create`.
Note: the election takes its civilian candidates from list `+0xE4` (type 0x15).

**Verified** against the original (EmuCall oracle): `0x5511A0` on a fabricated block (land value 100/8/30 →
125/10, 50/20/30 → 30/10, lot countdown 5 → 4 except the centre lot) and `0x6EC580` (500/200/3 → 300/4, gang
`+0x4F4` 1000 → 1300, cash 50 → 350; 100/250/0 → −150/0, 850, −100) equal `sim::city_week` (tests
`block_golden`, `illegal_profit`).
