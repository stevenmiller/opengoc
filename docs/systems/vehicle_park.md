# Vehicle_park 0x615730 

Rust: `sim::vehicle_route::park` (pure, on a `ParkVehicle` and a `Map`), World glue
`sim::tick::officer_die::park_car`. Tests: `crates/sim/tests/vehicle_park.rs` (golden
`tests/route_cases/park_cases.txt` → `the recorded output`, made by `tools/routecase.py` func `park`). Names:
`re/names_vpark.csv`.

Vtable slot `+0x40` of the car (0x780560) and of the vehicle base (0x780780), fastcall `ECX` = vehicle. Caller
in the port: a squad boss (detective 0x7450F0 / FBI leader 0x582820) dies riding without a living member
(0x618D40 → slot `+0x40`), crime_reports.md.

Decoded from the disassembly (0x615730..0x6158FF; the decompiler output drops `ECX` = `+0x114` of
`WaypointQueue_nth` and merges the three clears of the old destination):

1. `+0x60 &= ~0x40`.
2. Queue `+0x114` empty, or its head is a stop way-point (kind 2): return. (crime_reports.md said "unless the head
   is a stop": an empty queue returns as well.)
3. Tile `+0x124` set: `+0x158` bit 0 cleared for street kinds (`+0x29`) 0–3, 8–11, 0x36, set for all others
   (switch, index table 0x615934, jumps 0x615924).
4. `+0x158 & 3`, `+0x54` bit 1, or a head way-point that is not straight (kind ≠ 0): `+0x158 |= 1` unless bit 1 is
   set; return.
5. `Vehicle_find_stop` 0x6161E0(`+4`, &out, &flag, 1) (its `dest` = the vehicle's own position). 0: return.
6. flag 0 (the spiral, not the way-point walk): `Vehicle_set_destination` 0x618360(`+4`, &out),
   `Vehicle_find_stop`(`+4`, &out, &flag, 0) (result ignored); flag still 0: 0x618360 again to that `out`, go to 8.
7. (flag 1) Tile at the old `+0x12C`: `+0x2C &= ~0x80`, `~0x40`, `~0x20`; `+0x12C` = out; its tile: `&= ~0x80`,
   `|= 0x40`, and `|= 0x20` when `+0x54` bit 2 (owned). (`Map_tile_at`, no street-kind test.)
8. Queue empty: `Vehicle_add_stop` 0x5F6410(`+0x12C`, 0, 0, &out), `+0x4F` = 6.
9. `+0x158 |= 2`.

Random numbers: only those of the spiral (on an avenue tile 0x36 the direction is random: 2 draws) and of the
router in 0x618360. Every case seen draws 0 except the avenue ones.

**Verified** (EmuRoute, 19 cases on the week25 map, 0x6145C0 stubbed): along-route stops (the queues of the
`dwe_*` routes), owned / not owned marks, the early returns (empty queue, head kind 2, `+0x158` bit 1,
`+0x54` bit 1, head kind 1, non-kerb tiles), the spiral + router + second walk (`pk_s*`), avenue tiles with 2 draws
(`pk_a*`): `+0x60`, `+0x158`, `+0x12C`, `+0x4F`, the `+0x2C` of the old and new destination tiles, the queue, the
draw count.

Not modelled (`TODO(verify)`): the tile-slot calls 0x614040 / 0x6145C0 inside 0x618360 (counted stub
"Vehicle_park 0x615730: tile slots …"; 0x6145C0 may draw random numbers); `+0x124` is taken as the tile at `+4`.
A park left for later (`+0x158` bit 0) is also answered when the week's end puts the car back at its place:
`Vehicle_place_at` 0x614E10 calls vt `+4` `Vehicle_set_pos` 0x615E80, whose end (0x615FAE..0x616077) runs `+0x60` bit 6
(`Vehicle_go_to_plan` 0x617090) and then the park, with the way-point queue the cut-short drive left. Only after that does
the tail of 0x614E10 clear the request bits (`vehicle_week::requests_on_set_pos`). Measured with caller chains of every
draw in a recorded campaign, week 22 end: 0x614D52 <- 0x61884E, below the park's two `Vehicle_set_destination` calls
(0x615813, 0x61583C) <- 0x615FDC <- 0x614F50.
In the people tick the map is read-only: `park_car` runs the park on a copy and queues the marks in
`World::tile_marks` (applied at the end of the tick).
