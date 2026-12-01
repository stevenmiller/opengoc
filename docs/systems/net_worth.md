# Net worth, territory distance, weekly history

Status: **decoded; net worth checked against the saved history rows, territory distance emulator-verified**.
Rust: `crates/sim/src/net_worth.rs`, `crates/sim/src/territory.rs`, wired in `crates/sim/src/week.rs`
(`net_worth`, `history_row`, `history_week`, `ai_power`). Names: `re/names_net_worth.csv`.
Tests: `net_worth::tests::values`, `territory::tests::distance_golden`, `week_saves.rs`
(`history_vs_saved_rows`, `pair_history_and_power`).

## `Gang_net_worth` 0x6DD2A0 (`this` = gang)

```
v = cash +0x514
for tile in list +0x1DC (kinds 3/9), +0x23C (kind 6), +0x25C (kind 7):  v += tile.vt[+0xE0](gang byte +0xF8)
for tile in list +0x1FC (kind 2):                                       v += 0x6ED5A0(tile) = land price
for lieutenant in list +0xFC (NOT +0x11C):
    v += Σ weapons(+0x184..+0x198)          v += Σ vehicle(+0x220 list)
v += Σ weapons(gang +0x32C..+0x340)         v += Σ vehicle(gang +0x19C list)
v += vehicle(accountant +0x488 → +0xAC)     v += vehicle(lawyer +0x48C → +0xEC)
```

The kind-3/9 list `+0x21C` is not counted (`TODO(verify)` what it holds; the same kinds as `+0x1DC`). The
argument of `+0xE0` (the gang number) is not used by any of the tile classes.

Prices: u16 game `+0x2542 + 2k` = 3000, 2000, 750, 750, 100, 500 (weapons), 3000 (car model 0, `+0x254E`), 3000
(truck, `+0x2550`), 5000 (car model 1, `+0x2552`) — the game constructor's defaults (`TODO(verify)` that nothing
changes them). **weapons**: the six counters are paired with prices `[0, 4, 3, 2, 1, 5]`, each `count × price / 2`
(C division). **vehicle**: type byte `+0x0A` 12 (truck) or 13 (car, model byte `+0x164` 0 / 1) → `price >> 1`,
anything else 0.

### Tile values (virtual `+0xE0`)

| Class (vtable) | Function | Value |
|----------------|----------|-------|
| kinds 1, 8, 10 (0x77F710, 0x781A10, 0x7801B0) | 0x527530 | **land price** = Empty Land Cost (game `+0x9F8`)[block land value `+0x68` >> 4][0] × 6 / 5 |
| kind 2 (0x781600) | 0x6ED570 | land price |
| kind 3 / kind 9 anchors (0x780AC0, 0x77FF68) | 0x626CA0 | state 3 → land price; else E = 0x627DE0, `E` if closed, else `E × 6 / 5` |
| linked kind-3/9 part (0x781260) | 0x6B77C0 | the anchor's (`+0x6C`) value — no linked part is in any gang list of the saves; not resolved in Rust (counted in `NetWorthParts::linked_parts`, `TODO(verify)`) |
| kind 6 (0x77F8B0) | 0x52C8D0 | `b = (band·5 + 75)·400 / 15`; closed: `(3b + 6000) >> 2`, else `b + 2000` |
| kind 7 (0x77FAC8) | 0x55EBF0 | `u = (band·4 + 60)·125`; closed: `(3·(u/15) + 1500) >> 2`, else `u/15 + 500` |

band = block land value `>> 4`; closed = virtual `+0xDC` 0x527520 = bit 4 of `+0x28` (taken from the saved byte
`bits_28`, `TODO(verify)` as in week.rs). State = `+0x38 & 7`.

**0x627DE0** (earning value of a legal business): with `L' = (record +0x36 + record +0x37) >> 1` (the middle of the
type's land-value range) it runs `LegalBusiness_income(L', force = 1)` and `LegalBusiness_costs(L')`
(business_week.md) and puts the old income `+0x5C` / costs `+0x5E` back:

```
E = (old +0x56 + 2 × (i16)(income − costs)) × 3
floor = type +0x44 == 9 ? 8 × land price : record +0x40 (size) × land price
return max(E, floor)
side effect: +0x56 = old +0x5C − old +0x5E
```

The side effect is reproduced (`net_worth::legal_tile_value`); it is idempotent, so calling the net worth several
times a week (history, AI power) changes nothing more.

### Check against the saves

The saves are written right after a week end, so the newest history row (save chunk 18, report `+0x20`) was
computed from the same state. Recomputed from each loaded save, the net worth of the computer gangs 1 and 2 equals
the saved row in all four saved games (e.g. `save A`: 17 175 and 159 286), and so do blocks, hoods, the
`+0x9C` average and suspicion. The human gang 0 matches in three saves (`save A`: 562 645 vs saved 562 995,
and its `+0x9C` average is off by 1 in two saves — `TODO(verify)`, probably something the player did after the week
end). No tile of an unexpected kind is in any list.

## `BitGrid_distance` 0x413810 (`this` = own grid, arg = other grid) — **emulator-verified, GN1**

```
if BitGrid_overlaps(a, b) (0x412640): return 0
A = border(a), B = border(b)                 (0x413430: clear cells whose 3×3 neighbourhood is all set)
best = -1
for x in 0..a.w: for y in 0..a.h: if A[x,y]:
    Spiral_walk(cx = b.w/2, cy = b.h/2, b.w, b.h, cb)        (0x60AD60)
return best
cb(qx, qy) (0x4139A0):  dx = |x − qx|, dy = |y − qy|
    if best != -1 and best < dx and best < dy: stop this walk
    if B[qx, qy] and (max(dx, dy) < best or best == -1): best = max(dx, dy)
```

`BitGrid_overlaps`: false if any dimension is 0; same size → any common byte bit; otherwise the wider grid is walked
and cells are mapped by `x · w_small / w_large`, `y · h_small / h_large`.

`Spiral_walk` 0x60AD60 (fastcall cx, cy; stack w, h, callback, 3 context words): the centre, then for r = 1, 2, …
while the ring touches the w × h area: `(cx, cy±r)`, `(cx±r, cy)`, for k in 1..r the eight cells
`(cx+k, cy+r), (cx+k, cy−r), (cx−k, cy+r), (cx−k, cy−r), (cx+r, cy+k), (cx+r, cy−k), (cx−r, cy+k), (cx−r, cy−k)`,
then the four corners `(+r,+r), (+r,−r), (−r,+r), (−r,−r)`; stops when the callback returns 0. (Also used by the
witness scan 0x4DBD10.)

**GN1** (docs/BUGS.md): the walk is centred on the other grid's centre, not on the border cell, and stops early, so
the result is not the shortest distance. `distance(.., fix_gn1 = true)` returns the true minimum Chebyshev distance
between the borders.

Verification: EmuCall (`-Proj 5`), grid a at 0x20000000 (data +0x100), b at 0x20010000: 7 cases (10 × 8 and
40 × 32 grids: touching 0, separate 5 / 11 / 10 / 13, empty −1) all equal `territory::distance` (test
`distance_golden`; case 6 gives 13 where the true minimum is 5).

## `History_week` 0x43B370 and `Gang_avg_9c` 0x43B990

See weekly_report.md for the row layout. Wired in `week::history_week`: the history is read from save chunk 18
(`block_20`, `v_320`, `v_324`), one week is pushed (`weekly_report::History::push_week`) and written back.
Per gang: net worth, blocks with presence byte `+0x6A + g`, `+0x528` − advisors present, `Gang_avg_9c`, gang
`+0x834` (**not saved: taken as 0**, `TODO(verify)`; saved rows hold 0..6), suspicion.
A gang whose life state (`+0x24` bits 27–29) is 2 (`& 0x38000000 == 0x10000000`) has its column (by `+0xF8`)
cleared in all eight weeks — gang 3 of every save has state 2 and an all-zero column.

`Gang_avg_9c`: average (C division; the sum when there is nobody) of byte `+0x9C` over the gang's hoods
`+0x13C`, `+0x15C`, every lieutenant of `+0xFC` and `+0x11C` (himself, his `+0x1A0`, `+0x1E0`, his gangsters
`+0x1C0` and their `+0x114` hoods) and the gang's gangsters `+0x1BC` (not their hoods). Boss and advisors not counted.

Save pair `save A` → `save B` with the full week: the seven older history weeks after the shift equal the
next save's; the new row differs only where play changed things (cash, hoods).

## Open TODOs

- Linked kind-3/9 parts in `+0x1DC` (anchor `+0x6C` not modelled); the list `+0x21C`.
- Gang `+0x834` in the history; the 350 / ±1 differences of the human gang.
- `Gang_week_update`'s record `+0x4DC` (max with the net worth) is still not wired (gang_week.md).
