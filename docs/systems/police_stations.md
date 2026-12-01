# Police_allocate_stations 0x574DF0 (decoded spec; ported: `police_week::allocate_stations`, golden `goldens_week::allocate_stations_golden`)

Weekly, police object `this` (game `+0x29C`), called from the police weekly after
`Police_business_guards` 0x575330 and before the patrols 0x575F40 (`Police_week` 0x56D5E0 decomp l.918-920; run 21: Rust
runs it there through `patrols_week_hooks`).

## Steps

1. `0x606340` (once, unknown: TODO(verify), probably a map/grid prepare). Map size `w5 = 0x664E10()*5`,
   `h5 = 0x664E20()*5`.
2. For x in 0..w5 (outer), y in 0..h5 (inner): tile `0x664D50(x, y)`; skip if none.
   - kind (vt `+0x20`) 3: record `r = game+0x9BC + (byte) vt+0x12C()` (business type, `k3.b_44`);
   - kind 8: `r = game+0x9D4 + (byte) 0x6FD860()` (sub-type `b_44`);
   - other kinds: skip.
3. Only the building's anchor tile: `Tile_anchor` 0x5C4610(x, y) must return (x, y).
4. `count = (game+0x9E0)[r].+0x80` (byte) = economy record **`pout[0]` "Mn POut"** (`formats::save::economy`).
   `pos = (x as i16, y as i16, local_24 = 0?)` (6-byte position; `local_24` not set in this function:
   TODO(verify) — uninitialised stack word).
5. `0x6071E0` (unknown, per building: TODO(verify)).
6. Repeat `count` times, stopping when the pool `+0x1B8` (`type11` in the world) is empty:
   - unlink the **first** pool policeman (node recycled into the pool's free-node list `+0x1CC/+0x1D0`, trimmed
     to 2 when over 5 — allocator only, no game effect);
   - the first one of this building: `new Investigator12` (0x742380, 0xCC bytes), `Detective_from_policeman`
     0x748A60(policeman); its route `+0x54` deleted (virtual `+0`(1)), `OrderList_clear` 0x569230, policeman
     deleted (virtual `+8`), detective appended to list **`+0x198`** (`type12.4`, `PtrList_add_unique` 0x435B60);
     then an order `ReportObject_ctor` 0x566900(0,1) with kind byte `+0xC = 0x1E`, position `+0x10 = pos`,
     flag `+8 |= 1`, given via 0x745860 and the temporary freed (0x566A50);
   - the next ones: appended to the detective's squad `+0x98` (0x45CC70) with `+0x88` = detective (the
     policeman object itself joins; it is not copied).
7. If a detective was made: his virtual `+4`(&pos) (placement; `Civilian_set_pos`-like: draws TODO(verify)),
   0x5D7E30(&pos) on him, then 0x5D7E30(&pos) on every squad member (list `+0x98`, iterator `+0xA0/+0xA4/+0xB4`).

## Port plan (same shapes as `police_week::sweep_squads`)

- Building walk: reuse `police_week::buildings`-style loop (kind 3 with `a == -1`, kind-8 anchors via
  `population_week::Kind8Anchors`); record `e.businesses[group_first[0 or 6] + sub]`, count `r.pout[0]`.
- Detective from policeman: as `sweep_squads` (T11 -> T12 in place, routes cleared, `+0x88` cleared), moved to
  `DETECTIVE_LISTS[4]`; members moved with `+0x88` link; order kind 0x1E at (x, y) and the position not modelled.
- Golden needed before hook-up: EmuCall on 0x574DF0 with `save A` state to count draws of virtual `+4`,
  0x5D7E30, 0x606340, 0x6071E0, and the number of squads (sum of `pout[0]` over station anchors, capped by pool).
