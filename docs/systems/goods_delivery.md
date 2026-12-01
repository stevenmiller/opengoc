# Delivery vehicles of the goods ledger (export order parts)

Status: **verified** with the emulator oracle (`tools/run9_assets_cases.py fbd0 | fd70`, 40 + 48 cases, test
`crates/sim/tests/goods_delivery.rs`; per-good updates `tools/run9_export2_cases.py upd`, 96 cases, test
`crates/sim/tests/run9_export2.rs`). Rust: `sim::goods_delivery`. Run 9 helpers "assets", "export2".

A gang's goods ledger (game `+0x84A4 + 0x8C·g`, [goods.md](goods.md)) keeps a list of deliveries: 12-byte list nodes
`{item, next, prev}`, item = `{vehicle +0, u32 flags +4, u8 amount +8, from +9/+0xA, to +0xB/+0xC}` (the World's
`GangSlot::deliveries`). Flags: `& 3` good (0 liquor, 1 stolen, 2 counterfeit, 3 none), bit 2 = second counter,
bit 0x10 = arrived.

## `GoodsLedger_delivery_at` 0x41FBD0 (thiscall ledger, (tile, out))

Walks every item; an item matches when its `from` bytes equal the tile's `+4` / `+5`. While the result is still 0
the matching item's vehicle becomes the result and `to` is written to `out` as two `u16` (so a matching item whose
vehicle is null does not count, and the next match writes `out` again). Once a vehicle is found, every later
matching item's vehicle gets `Vehicle_pop_waypoint` 0x618C50 (its first way-point dropped).

The export order (31, `Order_export_step` 0x4CB340) calls it in phase 1 on a kind-6 tile with `out` = the order's
target `+0x14`: the gangster then drives the delivery vehicle (`+0x154`, its `+0x54 |= 4`, slot `+0xE8`) to the
delivery's other end. **Original bug candidate:** with no delivery vehicle at the tile the result is 0 and the
step writes `[0 + 0x54]` (crash, **GD1** in BUGS.md). The Rust export step fails the order there.

## `GoodsLedger_unload` 0x41FD70 (thiscall ledger, (car))

1. For every item whose vehicle is `car`, the arrival step shared with `GoodsLedger_tick_deliveries` 0x41DFA0:
   first way-point (`WaypointQueue_nth(0)` on `+0x114`) missing or not kind 3 → the vehicle's vt `+0x38`; kind 3 →
   `+0x4F` = 0 and `GoodsDelivery_count` 0x41E140:
   - 0 (the good's update 0x41F3D0 / 0x41F5D0 / 0x41F7D0 returned 0, item just got 0x10) → queue cleared, `from` /
     `to` swapped, `Vehicle_find_stop` 0x6161E0 near the old `from` (sub-tile 0x30, 0x30, mode 1) → `+0x12C..+0x131`;
   - non-zero → a truck (0x0C) or car (0x0D) is released: drive plan byte `[+0x13C]` = 0, queue cleared, 0x618BF0
     (passengers of types 0x12, 0x14, 0x1A, 0x1B, 0x1C, 0x1E, 0x1F get vt `+0x5C(0, 6)`), item vehicle = 0, appended
     (unique) to game list `+0x23C` (trucks) / `+0x25C` (cars). Other vehicle types stay.
2. Result: the first item (in order) whose vehicle has the car's game id `+0x80` → `vehicle != car`; none →
   `car != 0`. So the export succeeds when the car was released (speech 0x15, phase 3); otherwise sound + report.

Export phase 2 first clears the car's `+0x54` bit 2 and pops its first way-point (0x618C50), so 0x41FD70 looks at
the second one.

`GoodsDelivery_count` 0x41E140 (thiscall ledger, item): 1 when the item has no vehicle or good 3; arrived → amount
added to `+0x64 + 4k` (flag 4) or `+0x40 + 4k`, 1; else the good's update; 0 → item `|= 0x10`, 0; else 1.

## Per-good update 0x41F3D0 / 0x41F5D0 / 0x41F7D0

Status: **verified** (emulator, `tools/run9_export2_cases.py upd`, 96 cases, test `run9_export2_goods_update`).
Rust `goods_delivery::goods_update` (pure) / `goods_update_world`. Thiscall ledger, (item); the three functions
are the same code for liquor / stolen / counterfeit. The tile is `Map_tile_at` 0x664D50(item `+0xB`, `+0xC`).

| Tile kind (vt `+0x20`) | Result |
|---|---|
| 1 | 0 (the item gets `0x10`, the vehicle turns back) |
| 2 / 3 / 6 | the building must be open (vt `+0x88` & 0x100), state vt `+0xC8` = 0 and have a controller vt `+0xA8` whose type `+0x0A` is not 0x1E, else 0. Normal item (flag bit 2 clear): ledger `+0x58 / +0x5C / +0x60` += 100 × amount and the stock adder, 1. Flag-4 item: ledger `+0x7C / +0x80 / +0x84` (the quantities `GoodsWeek` sells) += 100 × amount, 1 |
| 8 | 1 (a flag-4 item also adds to `+0x7C..`) |
| other | 1, nothing changes |

Stock adders (thiscall tile, (amount); `stock = i16(amount × 100) + stock`):

| Good | kind 2 (illegal record (game `+0xA2C`)[`+0x54`] flag) | kind 3 (legal record (game `+0x9E0`)[`+0x44`] flag) | kind 6 (always) |
|---|---|---|---|
| liquor | 0x6EDBC0: `+0x50` → `i16 +0x68` | 0x6286C0: `+0x4E` → `+0x64` | 0x52CC40 `+0x64` |
| stolen | 0x6EDEB0: `+0x51` → `+0x6A` | 0x628990: `+0x4F` → `+0x66` | 0x52CDC0 `+0x66` |
| counterfeit | 0x6EE140: `+0x52` → `+0x6C` | 0x628C10: `+0x50` → `+0x68` | 0x52CF20 `+0x68` |

A record flag of 0 only skips the stock: the ledger counter still grows and the result is 1.

World mapping: kind 2 / 4 stock `Kind2::w_62[3 + good]`, record `economy.illegal[b_54].b_50[good]`; kinds 3 / 5 /
9 `Kind3::w_64[good]`, record `economy.businesses[b_44].b_4e[good]`; kind 6 `w_64[good]`; flags `bits_38_b`, state
`bits_38_a`, controller = tile link `+0x2C` (its entity kind); ledger counters in `GangSlot::stats`
(`(off − 0x20) / 4`). `TODO(verify)`: a linked kind-3 / 9 part (class 0x6B7540) forwards its slots to the anchor
`+0x6C`, not in the World (the part's own fields are used); `to` off the map reads NULL in the original (1 here).

## On the World (`export_take_vehicle`, `export_unload`, `tick_deliveries`)

Handles are `ObjId + 1`.
- Export phase 1 (`export_take_vehicle`): no delivery vehicle at the docks → the original crashes (**GD1**,
  BUGS.md); Rust fails the order (sound, done, report).
- Export phase 2 (`export_unload(w, gi, car, map, anims)`): the per-good updates are the real ones
  (`goods_update_world`); a turn-back clears the queue and runs `Vehicle_find_stop` 0x6161E0 (`vehicle_route::
  find_stop` on the people tick's map; the queue is empty, so the spiral; avenue stop 1) from
  `(old from, 0x30, 0x30)`, a found stop goes to the saved `pos` (= `+0x12C`, `TODO(verify)` as in
  `tick::vehicle_run`); a release collects 0x618BF0's passengers (`car_riders::getting_out`), and the export step
  sends them code 6 (`tick::messages`, the gangster himself through his ticked copy) after the walk
  (`TODO(verify)`: the original sends inside the walk). The other vehicles' vt `+0x38` (run 9 helper run9_drive):
  `PeopleDrive` — the drive runs on a copy of the people tick's map (queued `World::tile_marks` applied) with the
  World's drive kit (`tick::vehicle_run::DriveKit`: maneuvers, tan table, slot turn bits, lent by `run_tick`
  around the people pass), and its tile-flag changes are queued as tile marks for the end of the tick
  (`TODO(verify)`: people ticked later in the same tick see the old flags; the original changes the map at once).
- Tick step A5 (`tick_deliveries(w, st, gi)`, `GoodsLedger_tick_deliveries` 0x41DFA0): `delivery_step` on every
  item with a live vehicle; vt `+0x38` = `tick::run::vehicle_tick`; a released vehicle's passengers get code 6
  right away (`car_riders::deliver_out` from the release, as 0x618BF0 inside 0x41DFA0; run 50 d, was: end of tick).
- The gangster's drive slot `+0xE8` (phase 1 drives the delivery vehicle to the order target) is
  `Gangster_drive` 0x4C5940 = `tick::gangster_drive::drive` (run 9, emulator golden; orders.md "Gangster_drive").
- `+0x4F` is taken as the saved byte `f_48[7]` (`TODO(verify)`). A released item is dropped from
  `GangSlot::deliveries` (the World cannot hold an item without vehicle; `GoodsWeek` counts nothing for such an
  item; `TODO(verify)` the saved item count). `+0x54` goes through the packed save byte (`vehicle_run::pack_54`).
- `GoodsWeek` (`week.rs` `goods_week`) still counts deliveries under way as not updated: it can call
  `goods_update_world` for them (step 1 of goods.md) — left to the weekly helper (shared file).

## New deliveries: the export plan (0x41D830 / 0x41D930 / 0x41DA30 → 0x41DB30)

Where deliveries come from (run 23h; before, the World never made any, so the shipped saves never ticked one):
the lieutenant's week start 0x48FF60, in the real run's walk over the plan copies (0x4907CE): a plan of type 0x1F
(export) with men `+0x11` != 0 whose tile (`+0x14` / `+0x16`) exists calls, on the ledger of the lieutenant's gang
(`+0x84 & 0x1F`), `0x41D830` (liquor), `0x41D930` (stolen), `0x41DA30` (counterfeit) with (tile, 0):
- crates = tile stock word `+0x64 + 2 good` / 100 (non-virtual getters 0x52CB50 / 0x52CCE0 / 0x52CE60);
- destination: the nearer (squared distance from the tile's `+4/+5`) of game `+0x24C2/+0x24C4` (station,
  `recs_23f0[35]`) and `+0x24C8/+0x24CA` (docks, `recs_23f0[36]`); docks when not farther; a tie adds
  `Game_rand() & 1` (0x712500, one game draw) to the docks' distance; x = −1 means missing (station missing → docks, docks missing → station);
- stock −= 100 × crates (0x52CC80 / 0x52CE00 / 0x52CF60);
- `0x41DB30(tile, dest tile, good, crates, 1)`: nothing below 1 crate; `n = (crates + 31) >> 5` trucks, each
  `crates / n` and the first `crates % n` one more; trucks are the heads of the free trucks `+0x23C` (taken off the
  list, nothing else changed), then new `Truck0C_ctor` 0x605EB0 trucks; item `{truck, flags good | 4, crates,
  from = tile +4/+5, to = dest +4/+5}` appended (0x421B00).
- New truck (run 24f): `Truck0C_ctor` 0x605EB0 = `Vehicle_ctor` 0x60FCA0 (one draw: `rand() & 0xF` → `+0x54`
  bits 3–6) + one draw `rand() & 3` → sprite 8 / 0x10 / 0x11 / 0x12; nothing else: no list, no placement
  (position and `+0x12C` = (−1, −1, 0x30, 0x30)), no drive plan, no way-points, id `+0x80` = 0. Ticked by 0x41DFA0
  it never moves and draws nothing (it never arrives: the delivery stays for good).

The walk order (run 24f): 0x48FF60 sorts the copies `+0x258` with 0x4A1FB0 (comparator 0x4088D2 → 0x493D10: plan id
`+0x68`, larger first; random pivots), then `Lieutenant_route_start` 0x499820 and `Lieutenant_expand_plans`
0x493D40, copies the list and walks it (0x4907CE): per plan men == 0 or too many bombs end the walk, then the export
above, then type 5 / the order time. These are the first steps of the check as `plans::check_layout` models them
(the same sort, route start and expansion), so the export runs inside that walk:
`plans::check_layout_with(.., export)` calls it for each type-0x1F plan the walk reaches (after the manpower /
money / bomb checks, before the order time, with the walk's random numbers), `plans::world::check_lieutenant_layout`
passes `goods_delivery::export_plan` on an `ExportCtx` (city, free trucks, the gang's ledger) and adds the new
trucks after the walk (`finish_new_trucks`). `TODO(verify)`: 0x48FF60's walk has no money (−7) / kill-manpower
(−12) checks, the check's walk has them; plans that fail them stop the Rust walk earlier.

Rust: `goods_delivery::{export_destination, export_loads, export_plan, export_deliveries, new_truck}`.
Goldens: crates/sim/tests/run23_aileft.rs `export_golden` (run 23) and `export_ticks_golden` (run 24f:
the deliveries ticked by 0x41DFA0, tools/r24_exportticks.py, the project notes).

## Oracle set-up

`fbd0`: ledger list at 0x20200000 with fabricated items, tile `+4/+5`, 0x618C50 patched to `ret`, logged with ECX.
`fd70`: as above plus vehicles (vtable with `+0x38` → `ret` in dead code 0x6918B0, `+0xA` type, `+0x80` id,
way-point queue `+0x114` with two nodes, `+0x13C` plan byte, `+0x28` passengers with vt `+0x5C` → `ret 8` at
0x6918B4); real `GoodsDelivery_count`, `WaypointQueue_nth/_clear`, 0x618BF0, the list appends 0x422100 / 0x421E00;
stubbed per-good updates (result `upd`) and `Vehicle_find_stop` (result `stop`).
