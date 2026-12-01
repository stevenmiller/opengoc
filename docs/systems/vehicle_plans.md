# Vehicle drive plans 2 / 3, cruise destination and step-10 goldens, tram boarding 0x5DD910

Helper notes (session 7, topic `vehplan`; names in `re/names_vehplan.csv`).

## Drive plan object `+0x13C` (0x14 bytes, ctor 0x5F7AC0, load `DrivePlan_load` 0x5F7BD0)

`+0` kind, `+4` target object, `+8` position (Rec6), `+0x10` bit field (bits 0-2, 3-5, 6, 7, 8, 9, 10-15). The save
keeps the kind and, for kind 2 only, the position and the bit field (two bytes); **the target `+4` is never saved**
(the ctor sets it to 0). Every plan constructor in the exe writes kind 0 (vehicle ctor 0x610F50, 0x610430 on load,
0x617090 when none); the tram tick writes 4. An instruction search for byte stores of 2 / 3 (immediate or from a
register) through a plan pointer found **no writer of kinds 2 or 3**, and the shipped save `save A` has only
kind 0 (`VEH_DEBUG=1 cargo test -p sim --test vehicles_drive`). So the two branches of `Vehicle_move` are dead
code; Rust keeps the stub `Vehicle_move drive plan 2 / 3 (follow)` and does nothing.

What the dead branches would do (empty way-point queue):
- **2** `0x6177A0`(this = vehicle, target = plan `+4`): target class 8–0x0E is used as is, classes 0x10–0x24
  (people) via their vtable `+0xE4` (their vehicle), others: nothing. If the target exists, `0x617650`(target)
  (`Pos_line_of_sight` to it, its first way-point is a kind-0 one and the target lies ahead
  along its dx / dy) and the target's first way-point is kind 0 → the vehicle's vtable `+0x40` (owned callback).
  Before the move loop, a kind-2 plan with `+0x10` bit 8 clears it and, when 0x609200(target pos) is 0, clears
  bit 7.
- **3** (target = a vehicle): no first way-point or a first way-point of kind ≠ 0 → stride 0; else from = own tile,
  to = the target's position, both with the lane sub-tile of their road kind (street kind 0/8 → sx 0x48, 1/9 →
  sx 0x18, 2/10 → sy 0x48, 3/11 → sy 0x18; own direction (dx, dy) = (0, 1), (0, −1), (−1, 0), (1, 0)),
  `Vehicle_route` 0x5F2F60(from, to, 0, dir); when the route ends elsewhere than the target's tile a kind-1
  way-point (`+8` = 4, `+9` = 0) at the end is pushed; then the target's whole queue is copied behind (0x5F7E30).
  A loaded kind-2 / 3 plan would read through the NULL target (crash) — `TODO(verify)` never seen.

## `Pos_random_vehicle_destination` 0x606AF0 — verified

40 emulator cases (`tools/mapcase.py` func `vdest`, map `path_maps/town4.txt`, block densities per case, from =
a position or NULL, 8 seeds; up to 348 draws a case) match `path::random_vehicle_destination` (result and draw
count): test `a simulator test`, data `crates/sim/src/path_maps/vdest_{cases,golden}.txt`.
`mapcase.py` can now run without `-ExecutionPolicy Bypass`: `MAPCASE_SPEC=<file>` writes the EmuMap spec, run
`the analysis runner` yourself, `MAPCASE_OUT=<file>` parses its output.

## `Vehicle_tick` 0x611300 step 10 (road ahead) — verified (60 cases)

`tools/step10case.py` (gen / spec / parse; EmuRoute) builds a vehicle from each slot-golden case on `week25` (its
12 tile slots as 0x6145C0 left them, tile `+0x2C` after it, the way-points), with random kind (car / truck /
tram), template speeds, game speed, `+0x48/+0x49/+0x50/+0x4F`, `+0x54`, `+0x158`, extra lane / taken bits on slot
1's tile, positions near the tile edge; `Vehicle_move` cut off (jump 0x612126 → 0x61212F). Test
`a simulator test` runs `tick_road` + `vehicle_slots_run::step10`: stride, speeds, sub-tile,
`+0x54`, `+0x140`, the queue and the draws match in all 60 (22 stop at the edge, 12 go through the junction walk
with an ordinary slot 0 and a junction slot 1). Not covered: the vehicle is queued (`+0x140` bit 6) with
`+0x128` = −1, so `Junction_enter` / requeue are not reached here (they have their own golden); the kind-1
way-point push of 0x611F37 (slot 1 taken and crossing the edge) did not occur — `TODO(verify)`.

## `0x5DD910` tram / stop boarding of a walking civilian (not ported: unreachable)

`(this = civilian, obj, arg2)`, `RET 8`; reached from the walk goal through `Walk_find_stop_object` 0x5DD9D0,
which only finds chunk-20 objects (none in the shipped files), so Rust keeps the stub `tram boarding 0x5DD910`:
1. return when civilian `+0x68` is set; `+0x68` = obj; obj vtable `+8`(civilian) (register the passenger);
2. spot = `Pos_spiral_spot` 0x60BAB0(obj `+4`) (a pavement spot near the object; 2 draws, not ported);
3. the order's goal list (`order +0x54`) is cleared, order `+0xC` &= ~0x7C00;
4. `rand()`: push a watch goal (`GoalList_push_watch` 0x565790(0, (r & 0x7F) + 0x7F, arg2));
5. `rand()`: `Path_plan` 0x564060(list, civilian `+4`, spot, run = `(r & 7) == 0`, 0) — the walk is planned in
   front of the watch goal;
6. civilian vtable `+0x80`.
Draws: 2 + the spot's 2 + those of `Path_plan`.
