# Goods ledgers at the week start (week-processing step 8)

Status: **verified** (emulator golden, run 35 N6): `tools/ledgercase.py`, test `crates/sim/tests/run35_ledgers.rs` on
save A, save D and save C (each gang alone and all four in turn, plus synthetic stock writes on save A
that reach the counterfeit and proportional passes): seed (draw-exact), every ledger value and delivery count, every
delivery with its vehicle (id, position, speeds, `+0x54` / `+0x60`, stop, drive plan kind, way-points) and the stocks
of the gang lists' buildings. Rust: `sim::goods_ledger` (`week_ledgers`, `ledger_step`), run by
`sim::week` at the end of step 7 when `WeekOptions::goods_ledgers` is on (the game turns it on).

Step 8 of `WeekProcess_update` 0x7669D0 calls, for gangs 0..3 in turn, `GoodsLedger_reset` 0x41FA10 (ledger
`+0x20..+0x84` = 0, `+0x88` = the gang) then `GoodsLedger_recalc_capacity` 0x41A1D0 on the gang's ledger (game
`+0x84A4 + 0x8C g`, [goods.md](goods.md)). These are the only callers of 0x41A1D0 / 0x41FA80 / 0x618A20. Bug GU1
(BUGS.md): each call tests gang 0's slot, not the gang's own.

## 0x41A1D0

"Qualifies" (`0x41FB70`): flag word vt `+0x88` bit 0x100 (open), state vt `+0xC8` = 0, controller vt `+0xA8` set
and its type `+0xA` not 0x1E. Lists of the gang: `+0x1FC` kind-2 (illegal, type `+0x54`), `+0x1DC` legal
(type `+0x44`), `+0x23C` stores (kind 6). Records: illegal = game `+0xA2C + 0x84 type` (flags `+0x50..+0x54` liquor,
stolen, counterfeit, supplier, consumer; capacity `+0x4F`), legal = `[+0x9E0] + 0x84 type` (flags `+0x4E..+0x50`,
capacity `+0x4C`), store capacity = legal record of type `[+0x9C8]`, `+0x4C`. Stocks in hundredths: kind 2 `+0x68`
liquor, `+0x6A` stolen, `+0x6C` counterfeit, `+0x74` goods sent this week; legal and stores `+0x64`, `+0x66`, `+0x68`.

1. `+0x74` = 0 on every kind-2 building of `+0x1FC`.
2. Ledger: `+0x20` = Σ type-8 (distillery) liquor crates rounded up (0x6ED9D0), `+0x24` = Σ store liquor crates
   rounded up (0x52CB30), `+0x28` = Σ type-0x0C (speakeasy) liquor room (`Business_liquor_space` 0x40945D: liquor
   and consumer flags, cap × 10 − crates(liquor) − [stolen] crates(stolen)), `+0x34` = Σ type-2 counterfeit
   (0x6EE030, hundredths), `+0x38` = Σ store counterfeit (0x52CE80), `+0x3C` = `Goods_capacity_counterfeit` 0x41A860.
   Every sum is over qualifying buildings.
3. **0x41AC70** liquor to the speakeasies: supply = `+0x24 + +0x20`, room = `+0x28`; nothing if either is 0. With
   supply < room each speakeasy's room becomes `room_i × supply / room`, +1 for the first `room % supply` of them
   (proportional); else the room. Sources first the distilleries (whole crates, 0x6EDA10), then the stores (0x52CB50).
   Moves by truck (`GoodsLedger_add_deliveries` 0x41DB30, good 0, flag 0) and `-=` on the source (0x6EDC40: stock
   −100 n, `+0x74` +100 n; stores 0x52CC80) and on `+0x20` / `+0x24` and `+0x28`.
4. **0x41BEA0** counterfeit (hundredths, at once, no trucks): supply = `+0x38 + +0x34`, room = `+0x3C`. Sources the
   printers (type 2) then the stores; destinations the kind-2 list (0x6EE0F0: counterfeit and consumer flags,
   cap × 100 − stock; no type test) then the legal list (0x628BD0). Proportional as 3 (supply < room), except that
   the first legal room of each pass is the plain room. Quirks: without a printer the stores serve the legal list
   only; the stores' pass restarts the legal list; assigned values (rather than sums) keep the previous value over
   a building that does not qualify. Counters `+0x3C` and `+0x34` / `+0x38`.
5. `+0x2C` = Σ store stolen goods (0x52CD00), `+0x30` = `Goods_capacity_stolen` 0x41A640.
6. **0x41B8A0** stolen goods from the stores to the legal list (0x628910 room; at once): `+0x30`, `+0x2C`. (When
   `+0x30 > +0x2C` it divides them and does not use the result.)
7. **0x41A980** the distilleries' remaining whole crates to the stores (`Store_liquor_space` 0x52CB90), by truck:
   `+0x20`.
8. **0x41D4F0** (only if `+0x34` ≠ 0) the printers' whole counterfeit crates (0x6EDFF0) to the stores
   (`Store_counterfeit_space` 0x52CEA0; a negative space ends it), by truck (good 2): `+0x34 −= 100 n`, `+0x38 += 100 n`.
9. **`GoodsLedger_dispatch` 0x41FA80**: every delivery of the ledger gets `Vehicle_dispatch` 0x618A20(from x, from y,
   to x, to y, flags bit 2) on its vehicle (below).

Each move (3, 4, 6, 7, 8) is the same two-cursor walk: a cursor reads its building's value when it reaches it (the
stocks the earlier moves left); the smaller value `n` moves, it is taken from both values, and the cursor whose
value reached 0 goes on to the next building with a non-zero value (the destination also when both ran out); it ends
when either list runs out.

## Vehicle_dispatch 0x618A20

1. A vehicle off the map (`+4` = (−1, −1), e.g. a new `Truck0C_ctor` truck) is placed near `from` by vt `+0x30`
   (truck 0x605FE0: `Vehicle_place_new` 0x610F50, then `+0x49` = `+0x50` = 3 and the facing); else a stop near
   `from` (`Vehicle_find_stop` 0x6161E0, avenue stop) → `+0x12C` and vt `+0x34` (truck 0x606100, the weekly reset:
   it stands at that stop).
2. Drive plan `[+0x13C]` kind = 4.
3. A stop near `to` → `+0x12C`; that tile's `+0x2C` gets 0x40, or 0x60 for an owned vehicle (`+0x54` bit 2).
4. Flag (export deliveries): a kind-2 way-point at `to` (sub-tile 0x30, 0x30) at the front of the queue.
5. `+0x60` bit 7 cleared.

`TODO(verify)`: the bytes `+9..+0xC` of the export way-point (`Waypoint_ctor`; the saves have no export delivery at
step 8); a linked kind-3 part in the legal list (its virtual slots go to the anchor).
