# Random set-up of new people (civilians)

Status: **decoded; verified in the emulator** except the door search 0x6071E0 (map-dependent, decoded only).
Rust: `sim::person` (uses `sim::new_business::{actor_init, body_draw, face_pick}`). Names:
`re/names_weekly_leftovers.csv`. Used by the weekly civilian top-up ([population.md](population.md): `new
Civilian` 0x5D1D20 + virtual `+0x0C`) and by the illegal-person init 0x460640 (hoods, gang bosses —
[gang_split.md](gang_split.md)).

## `Civilian_init` 0x5D1FB0 (Civilian vtable 0x7803C0 `+0x0C`)

| Step | Draws | Sets |
|------|-------|------|
| `Person_init` 0x4A4380 = `Actor_init` 0x5A2CD0 ([new_business.md](new_business.md)) + (if `+0x54` null) a new 0x70-byte object 0x568670 (no RNG) | 18 | id `+0x40`, sex/kind `+0x28`, face `+0x3C/+0x3D`, body, provisional per-gang bytes |
| facing | 1 | `u8 +0x60 = rand() & 3` |
| `Body_reroll` 0x666CC0 (this = game) | 6 (7 for person types 0x11, 0x12) | body bits 0–14 of `+0x24` again, sprite `i16 +0x0C` |
| | | `+0x0C = +0x0C − (+0x0C % 4) + facing`; `+0x0E = +0x0F = 0` |
| home: `Place_random(9)` 0x606FF0 on `+4` | ≥ 3 | `+0x3E/+0x3F` = low bytes of the kind-9 tile found |
| position: `Place_building` 0x606DC0 on `+4` | ≥ 3 | `+4` = (x, y, 0x30, 0x30); then virtual `+4` (0x5D1E50, no RNG: `+0x6C` = the street tile's `+0x29`, 0x29 on other tiles, 0x36 off the map) |
| per gang g = 0..3 | 2 each | `+0x5C+g = 0`; hostility `+0x18+g = (u8)(CIVILIAN_HOSTILITY_BASE + rand() % _RANGE)` (0x9027C8 20 / 0x9027E0 130); fear `+0x1C+g = clamp(hostility + rand() % CIVILIAN_FEAR_RANGE + CIVILIAN_FEAR_BASE)` (0x902774 100 / 0x9028A0 −20); attitude `+0x20+g` = virtual `+0x78` (0x5DD730) = `(u8)(hostility − fear − 76 + (in_area(g) ? 0 : 20))` |

`in_area(g)` (0x6096B0, `this` = the position): gang g (game `+0x1FC + 4g`) exists and bit (x / 5, y / 5) (C
division) of its territory grid `+0x54C` is set.

### `Body_reroll` 0x666CC0

The five body draws of `Actor_init` (body from `g_people +0x1C [kind]`, list by sex; four parts), then the sprite:
`set = (game +0x930)[ i16 (g_people +0x24)[body] +0x14 ]` (16-byte entries, two u16 lists), `+0x0C = set.list0[rand() %
n0] << 2`; person types 0x11 / 0x12 draw again: `+0x0C = set.list1[rand() % n1] << 2`.

### Placement `Place_random` 0x606FF0(kind) and `Place_building` 0x606DC0 (`this` = a 6-byte position)

```
threshold = [10, 160, 160, 130, 110, 90, 70, 50, 30, 20][rand() % 10]
tries = 0 (u8); found = false
loop:
    if tries >= 100 and found: return
    x = rand() % (game+0x2C8 * 5); y = rand() % (game+0x2CC * 5)          (map size in blocks)
    tile = Map_tile_at(x, y)
    match: 0x606FF0 kind == arg; 0x606DC0 kind in 1..11 and kind != 1
    if match and Building_street_door(copy of (x, y)) (0x6071E0):
        lv = block(x / 5, y / 5) +0x68
        if threshold < lv and (rand() & 0xFF) < lv: done
        position = (x, y, 0x30, 0x30); found = true
    tries += 1
until done
```
The first candidate passing the land-value test wins; after 100 tries the last candidate. Without any candidate the
original loops for ever (`tries` is a byte); `sim::person::place_random` gives up after 100 000 tries.

### `Building_street_door` 0x6071E0 (decoded, `TODO(verify)` in the emulator)

On a tile of kind 1..10 (kind 1 first runs the path search 0x60AD60 — not reachable from the placements): a centre
tile (x % 5 == 2, y % 5 == 2) is moved (kind 2: to its `+0x56/+0x58`; else x − 1) and anchored (0x5C4610); the door
bytes are the tile look's record (game `+0x7BC`, record `look +0x0C`, bytes `+0x0A..+0x0D`, −1 = none).
`dir = rand() & 3`; for 4 directions from `dir` (0 west (−1, 0), 1 south (0, 1), 2 north (0, −1), 3 east (1, 0)),
a door byte ≠ −1 whose neighbour tile is kind 0 with flag `+0x28` bit 0 and one of the bytes game
`+0x1220 + 4 * neighbour +0x29 .. +3` set is a door. Found: one more draw for the sub-tile byte along the door
axis (`92 − rand() % 12` going negative, `rand() % 12 + 4` positive), the door byte goes to the other sub-tile
byte, the position steps onto the street. So 1 draw, or 2 when a door is found.

## `HoodBase_init` 0x460640 (base init of hoods 0x1A/0x1B/0x1D and of the gang object 0x1E)

[hoods.md](hoods.md) lists the steps; the RNG order (verified):

| Step | Draws |
|------|-------|
| `Civilian_init` 0x5D1FB0 (above) | 18 + 1 + 6/7 + placements + 8 |
| sex: `+0x28` bit 0 = `rand() % 10 < 1` | 1 |
| `Body_reroll` 0x666CC0 with the new sex (sprite `<< 2`, facing **not** added again) | 6/7 |
| per gang: hostility `(u8)(ILLEGALPERSON_HOSTILITY_BASE + rand() % _RANGE)` via virtual `+0x68` (gang 0x6DF6C0: at least 0x6A), fear `clamp(ILLEGALPERSON_FEAR_BASE + rand() % _RANGE)` (not relative to hostility), attitude = virtual `+0x78` clamped (gang 0x6DA1B0: 0) | 2 each |
| clears `+0x0E`, `+0x10`, `+0x0F`; a second face `Face_pick` (new sex) | 2 (+probing, no draws) |
| `+0x70 = rand() % (game +0x1210 +0x0C)` (0x58DD00); `+0x7C = 0`; `+0x84` bits 6, 7, 8–11 cleared | 1 |
| loyalty `+0x9C = (u8)(LOYALTY_BASE + rand() % LOYALTY_RANGE)` (byte add, wraps); `+0x9A`, `+0x9D`, `+0x7E` = 0 | 1 |
| `+0x80 = rand() & 0xFF` | 1 |

`sim::person::hoodbase_init` (class virtuals passed in).

## Verification

EmuTrace (`-Proj 3`): 0x5D1FB0 on a Civilian from 0x5D1D20, the `golden_owner` tables, sprite sets, two blocks with
chosen land values; `Map_tile_at` stubbed to one kind-9 tile (a 0x626520 tile with byte `+7` = 9) and 0x6071E0
stubbed to "found" — 4 runs (incl. person type 0x11 and other civilian constants; 41–435 draws) → `sim::person`
test `golden_civilian`. 0x460640 on the same Civilian (civilian virtuals), 3 runs (other constants, byte wrap of
the loyalty, type 0x12) → `golden_hoodbase`.
