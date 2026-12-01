# New legal business on a lot (and its random owner)

Status: **decoded and verified** (emulator oracle, golden tests). Rust: `sim::new_business`. Names:
`re/names_weekly_leftovers.csv`. Called by `Lot_build` 0x54FA60 ([lot_build.md](lot_build.md)) as
`Business_setup(t, 2, 2)` on a new kind-3 tile (0x626520, vtable 0x780AC0).

## RNG order of `Business_setup` 0x6268D0 (`this` = kind-3 tile; args record `t`, floors, mode)

| # | Draws | Where | Sets |
|---|-------|-------|------|
| 1 | 0–9 | `Look_generate` 0x726C40 (game `+0x7B8`) on the tile's look (virtual `+0x1C`), category 3, index `t` | the street-view look |
| 2 | 18, only when the tile has **no controller** (`+0x2C`) | `Actor_init` 0x5A2CD0 = virtual `+0x0C` of a new Actor (0x5A1580, type 0x0F, vtable 0x780118) | the independent owner |
| 3 | 1 | `rand() % 81 + 10` | `u8 +0x52` (start percent); bank `i32 +0x48` = record `i32 +0x68` × it / 100 |
| 4 | 1 | `rand() % 41 + 80` | `u8 +0x4C` (efficiency: the multiplier in `LegalBusiness_income`, [business_week.md](business_week.md)) |

Before the draws (no RNG): `+0x44` = t; countdown (virtual `+0xBC`) = 0; virtual `+0xB4(0, 0)` (0x526570,
owner none); state (`+0xC4`) = 0; virtual `+0xCC(0)` (bits 0–2 of `+0x38`); flag word |= 0x100; record `t`
`i32 +0x64` (supply) += 0x40; virtual `+0x138` (0x626D20) with record `i16 +0x3A`. The owner becomes the controller
through virtual `+0xAC` = `Tile_set_controller` 0x525710 (no RNG; gives the owner the tile position `+0x3E/+0x3F`,
`+4/+6`) and is appended (unique) to list game `+0x27C` (count `+0x288`). After the draws `u16 +0x64`, `+0x66`,
`+0x68` and `i32 +0x60` are zeroed. Returns 1.

So with `Lot_build`'s arguments a new business draws **2–29** numbers: e.g. 7 (look) + 18 (owner) + 2 = 27 for a
record with a valid look in mode 0, 1 + 18 + 2 = 21 when `category_start[3] + t` is past the look records (only the
mode draw). That matches the 21 draws of the earlier unstubbed `Lot_build` run, whose fake game had no look table.
With the real `locations.dat` loaded (first trace) a record-0 business drew 7 + 18 + 2.

## `Look_generate` 0x726C40 (`this` = game `+0x7B8`; args look, category, index, floors, mode, copy-from)

The tables are `locations.dat` ([../formats/locations.md](../formats/locations.md), loader 0x727660): object `+0x78`
/ `+0x7C` = the u32 `table` (first record per category), `+0` / `+4` = the 0x14-byte records (`u8` count + byte
list of sequence indices, `u16 +8` base piece), `+0x0C` = the 0x18-byte sequences (three u8-counted u16 lists:
middle, extra, top), `+0x5C/+0x60` and `+0x64/+0x68` = the first two u16 lists (colours).

```
if mode == 2: mode = rand() & 1
r = (table && category < n ? table[category] : 0) + index
if r < 0 or r >= records or look == null: return                      (look unchanged)
look+0x0C = r
look+0x0E = colours0[1 + rand() % (len0 - 1)];  look+0x10 = colours1[1 + rand() % (len1 - 1)]
(old piece arrays freed)
rec = records[r]
if rec has no sequences: pieces = [rec.base], offsets = [0]; return
s = seq[rec.seqs[rand() % rec.count]]
if copy-from is null or copy-from.n < floors + 2:
    pieces = [rec.base] + floors x s.mid[rand() % |mid|]
    if mode != 0 and s.extra not empty:
        pieces += s.extra[rand() % |extra|]
        s2 = seq[rec.seqs[rand() % rec.count]];  pieces += s2.top[rand() % |top|]
        offsets = 0, 2, 4, ..., 2(n-2), 2n-3
    else:
        pieces += s.top[rand() % |top|];  offsets = 0, 2, ..., 2(n-1)
```
Look layout: `u8 +0` n, `+4` u16 pieces (GlobalAlloc), `+8` u8 offsets, `i16 +0x0C` record, `u16 +0x0E`/`+0x10`.
`TODO(verify)`: the copy-from branch (a template look: middle pieces copied, top copied or one draw) — not used by
`Business_setup`; meanings of pieces/offsets for the renderer. A colour list with < 2 entries or an empty chosen
list would divide by zero in the original.

## `Actor_init` 0x5A2CD0 (Actor virtual `+0x0C`)

Constants (Constants.txt): hostility base/range 0x9028EC/0x902B48 (20/130), fear base/range 0x9028F8/0x902864
(−20/100), squeal base 0x90277C (125).
```
+0x44 = rand() & 0xFF
for g in 0..3:
    +0x18+g = (u8)(hb + rand() % hr)                           (virtual +0x68 = 0x5A2C50, no clamp)
    +0x1C+g = clamp(+0x18+g + rand() % fr + fb, 0, 255)        (0x5A42E0)
    +0x20+g = (u8)(+0x18+g - +0x1C+g + squeal + (in_area(g) ? 0 : 20))   (virtual +0x78 = 0x5A4520)
+0x40 = game+0x16F4 (person id), game+0x16F4 += 1
bit 0 of +0x28 (sex) = (rand() even)
bits 1-4 of +0x28 (kind) = KIND[rand() % 29]   (0,0,8,8,9,9,10,10,11,11,12,12,13,13,2,2,2,7,7,6,6,5,5,4,4,4,3,3,1)
(+0x3C, +0x3D) = Face_pick(kind, sex)          (0x58DD20, this = game +0x1210: 2 draws)
body list = g_people(0x7C0018)+0x1C [kind] . (sex ? +8/+0xC : +0/+4);  b = list[rand() % count] & 0x3F
c = *(g_people+0x24 [b] +0x10)   (part counts)
+0x24 bits 0-5 = b; 6-7 = rand() % c+0x10; 8-10 = rand() % c+0x0C; 11 = rand() % c+0x08; 12-14 = rand() % c+0x14;
bits 15-19 cleared
```
`in_area(g)` = 0x6096B0(g): a bit of gang g's grid at game `+0x1FC + 4g` — `TODO(verify)` what grid and which
position (the owner has none yet when it is initialised; with null grids it is false → +20).
Virtual `+0x68` and 0x5A42E0 also call 0x664E10 / 0x555C10 (a block recount; no RNG).

**`Face_pick` 0x58DD20** (really the **name** picker: `+0x3C/+0x3D` = first name / surname, "kind" = Names.dat group, "body" = Heads.dat portrait face — [world.md](world.md) "Runtime tables built from the data files"; `this` = game `+0x1210`, `+4` → records of 0x38 bytes per kind: `i32 +0x0C`/`+0x10`
columns for sex 0/1, `+0x14` rows, bit grids `+0x18` (sex 0) / `+0x28` (sex 1)):
`x = rand() % cols; y = rand() % rows;` while the grid bit (x, y) is set: x += 1, wrapping to the next row (and
the last row to row 0); after more than rows × cols steps the grid is cleared (0x411F40 clears `w*h >> 3` bytes
only). Then the bit is set. Faces are thus unique per kind and sex until all are used.

## Verification

`an analysis script` (new: EmuCall oracle mode plus a log of every game/CRT `rand` with its call
chain, `P` pre-calls such as constructors, `X` writes after them, `Q` pointer reads), project copy `-Proj 3`.
- 0x726C40 on fabricated tables (6 records, 3 sequences, 2 colour lists): 8 runs (modes 0/1/2, extra branch,
  record without sequences, out of range) → `golden_look`.
- 0x5A2CD0 on an Actor from its constructor, fabricated face slots / body tables, 5 runs (incl. face probing with a
  full grid → clear) → `golden_owner`.
- 0x6268D0 whole on a tile from 0x626520 with all of the above: 6 runs (with/without controller, valid / out-of-range
  look, negative bank truncation) → `golden_setup`.
