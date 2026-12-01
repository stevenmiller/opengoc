# Path finding

Status: the **people path finder** `Path_plan` 0x564060 is **decoded and verified**: Rust `sim::path`, 107 emulator
runs on four maps (two fabricated grids, two regions cut from a real saved map, one with the river and a bridge) match
in result, goals and number of random draws (`path::tests::path_finder_matches_the_original`, cases
`crates/sim/src/path_maps/cases.txt`, original results `the recorded output` made by `tools/mapcase.py` + `an analysis script`).
On the real maps (`crates/sim/tests/map_saves.rs`) about 91 % of random paths are planned, and every planned path
chains from start to end. **Vehicles** (section 2): `Vehicle_add_stop` 0x5F6410 and the spiral of the stop-spot
search 0x6161E0 are implemented and verified (4 + 24 emulator runs, same test); 0x613350 / 0x6138A0 (no random
numbers) and the road router 0x5F2F60 are read at outline level only.
Map model: [map.md](map.md). Names: `re/names_map.csv`.

## 1. People: `Path_plan` 0x564060

`this` = the order's goal list (`+0x54` of the order, [behaviour.md](behaviour.md): `+4` count, `+8` head = walked
first, `+0xC` tail, goals linked by `+0x20` next / `+0x24` prev; `+0x10` a flag of the planner). Arguments
`(from, to, run, look)`. Called from ~75 places (orders, hoods, police, civilians).

The result is a list of **walk goals** (goal kind 2): `+8/+9` direction (one of them 0), `+0xA` destination `Pos`,
`+0x10` = `run` (action: walk / run), `+0x11` = `look` (only on the goals of the main search), `+4` = 1 on the short
legs to / from a moved start or end. Every function below **pushes goals at the front** of the list, and the planner
plans backwards (the last leg first), so the list ends up in walking order. Goals made before a failure stay in the
list. All arithmetic on tile coordinates is 16-bit.

### 1.1 Top level 0x564060

```
if from.tile == to.tile: return Path_straight(from, to, run, 0)
F = from; T = to
if F is a building (kind 1..11): ok = street_door(F) or street_door(anchor(F))      -- no door: Tile_anchor, 2nd try
elif F is not on pavement (0x606450): snap_to_street(F, towards to); F moved
same for T (towards from)            -- note: ok is overwritten by T's door result (BUGS.md GM2)
if neither is a building and one was moved and |dx|, |dy| < 0x1E0 sub-units (5 tiles) and the whole rectangle
   from..to is street tiles of street kind <= 0x36 (0x60C3C0):
    Path_straight(from, to, run, 0); return ok
if T != to: Path_straight(T, to, run, 1)
Path_walk(F, T, run, look, 1)
if F != from: Path_straight(from, F, run, 1)
return ok & (results)
```

On pavement (0x606450) = a street tile whose quarter under the sub-tile position is pavement (quarter table, map.md).

### 1.2 Helpers that move a position

- **Street door** `Building_street_door` 0x6071E0 (`sim::path::street_door`): a block centre tile (x % 5 = y % 5 = 2)
  first moves to its main tile (kind 2: `+0x56/+0x58`) or one tile west; then `dir = rand() & 3` and the four
  sides from there (0 west, 1 south, 2 north, 3 east; `dir = (dir + 1) & 3`): a door byte (building type record
  `+0xA + dir`) ≠ −1 whose neighbour is a pavement street tile (`+0x28` bit 0, any pavement quarter) wins. Found:
  the sub-tile position along the step gets `0x5C − rand() % 12` (stepping west / north) or `rand() % 12 + 4`
  (east / south), the other one the door byte; the position steps onto the street. 1 draw, 2 with a door. Kind-1
  lots first run a search 0x60AD60 (not decoded, `TODO(verify)`); the anchor of multi-tile buildings
  (`Tile_anchor` 0x5C4610 for kinds 3, 6–9) is not modelled.
- **Pavement quarter** 0x607E80 (`pavement_sub`): on a pavement street tile whose current quarter is not pavement
  (or a sub-tile coordinate outside 0..0x5F), the first pavement quarter in the order (0,0), (0,1), (1,0), (1,1)
  gets `x = 48·qx + 0x12 + rand() % 12`, then `y = 48·qy + 0x12 + rand() % 12`; no pavement quarter at all:
  `0x2A + rand() % 12` both. 0 or 2 draws.
- **On the network** 0x609060 (`on_network`): street tile, `+0x28` bit 0, street kind ≠ 0x36, any pavement quarter.
- **Spiral** 0x608B00 (`spiral_to_street`): rings r = 0, 1, … around the tile: (0, +r), (0, −r), (+r, 0), (−r, 0),
  then for i = 1..r−1: (+i, +r), (+i, −r), (−i, +r), (−i, −r), (+r, +i), (+r, −i), (−r, +i), (−r, −i), then the
  corners (+r, +r), (+r, −r), (−r, +r), (−r, −r). The first tile on the network wins (sub-tile (0x30, 0x30) through
  the pavement quarter). Stops without result once the ring is outside 200 × 160 on all four sides.
- **Scan** 0x608090(dx, dy): the first network tile in a straight line (inside 200 × 160), keeping the sub-tile
  position (through the pavement quarter); none → spiral.
- **Snap to street** 0x608140 (`snap_to_street`, this = the position, argument = the other end): `sx`, `sy` = signs
  of the sub-unit distance to the other end. Not a street tile → spiral. By street kind:

  | Street kind | Rule |
  |-------------|------|
  | 0, 8, 0x24 | sx = 1 → scan east, else pavement quarter |
  | 1, 9, 0x21 | sx = −1 → scan west, else pavement quarter |
  | 2, 10, 0x22 | sy = 1 → scan south, else pavement quarter |
  | 3, 11, 0x23 | sy = −1 → scan north, else pavement quarter |
  | 4, 12 | sx = 1 → east; sy = −1 → north; else pavement quarter |
  | 5, 13 | sx = −1 → west; sy = −1 → north; else pavement quarter |
  | 6, 14 | sx = −1 → west; sy = 1 → south; else pavement quarter |
  | 7, 15 | sx = 1 → east; sy = 1 → south; else pavement quarter |
  | 0x10–0x14 | pavement quarter |
  | 0x25–0x27, 0x2A–0x36 | by the block type: 0x22 / 0x29 → scan (0, sy or 1); 0x23 → (sx or 1, 0); 0x24 → (sx or 1, sy or 1); 0x25 → (sx or 1, 0); else spiral |
  | others (0x15–0x20, 0x28, 0x29, 0x37+) | spiral |

### 1.3 `Path_straight` 0x565120(from, to, run, flag)

`dx`, `dy` = sub-unit distances (`(to − from)·96 + to.sub − from.sub`). Which axis first:

- `to` is a building: y first when |dy| > |dx|;
- `to` on pavement, `from` not: by the block type of `from`: 0x22 / 0x29 → y first, 0x23 / 0x25 → x first, else
  the default; `from` on pavement, `to` not: the opposite (0x22 / 0x29 → x first, 0x23 / 0x25 → y first);
- default: y first when |dy| ≤ |dx| (the shorter axis first).

y first: push (if dx ≠ 0) the x walk to `to`, then (if dy ≠ 0) the y walk to `(from.x, to.y, from.sx, to.sy)`.
x first: push the y walk to `to`, then the x walk to `(to.x, from.y, to.sx, from.sy)`. No random numbers; returns 1.

### 1.4 `Path_walk` 0x5642C0(from, to, run, look, mode)

Same tile → `Path_straight(from, to, run, 1)`. Different river sides (both non-zero, `Pos_city_side`) →
`Path_bridge` 0x5643A0; none → 0; else `Path_walk(bridge, to)` and `Path_walk(from, bridge)` (recursive).
Otherwise `Path_river_leg` 0x563DB0.

**`Path_bridge` 0x5643A0**: from `from`'s block column towards `to` (direction 1 when equal), then from `from`'s column
the other way: the first column (inside the map) whose river entry is not diagonal and whose block in the river row
has type 0x25. Point: x = 5c when the bridge is east of / at `from`'s column, else 5c + 4; y = 5·row + 2; sub-tile
(0x30, 0x30) through the pavement quarter.

**`Path_river_leg` 0x563DB0**: over the block columns between `from` and `to`, the river's rows (`row`, and
`row + step` of diagonal columns) give `top = 5·min`, `bot = 5·max + 5` (min starts at 0x27, max at 0). If
`top ≤ from.y ≤ bot` (the start is level with the river): `side` = side of `from`, else of `to`, else 1; search
column by column (`from.x + off`, `off += sign(to.x − from.x)`) the tiles `y = (side = 1 ? bot : top) + side·(5 + k)`,
k = 0, 1, … until a missing tile (next column) or a walkable one (mode 1) — that point (sub-tile through the
pavement quarter; its sub-tile starts at −1, so 2 draws) becomes a stop: `Path_leg(point, to)`,
`Path_leg(from, point)`. Else one `Path_leg(from, to)`. Returns 1 whatever the legs return. When `from.x == to.x`
and that column has no walkable tile there, the column never changes: endless loop (BUGS.md GM1).

### 1.5 The search `Path_leg` 0x564850(from, to, run, look, mode)

A backward "walk along the street until you can turn towards the start" search. Walkable (0x606700): a street tile
of street kind < 0x37 with `+0x28` bit 0 (mode 0 also accepts bit 1; the people planner always passes 1).

```
list.+0x10 (U) = side(to) == 0 or side(from) == 0
g = new walk goal, g.pos = to; sx, sy = signs of to − from (tiles)
if side(to) == 0 and side(from) != 0: g.dy = −side(from); PY = 0; PX = sx
elif sx != 0: if tile(to.x − sx, to.y) is a pavement street tile (kind 0, +0x28 bit 0):
                  g.dx = sx; PX = 0; PY = sy
              else: g.dy = sy or 1; PY = 0; PX = sx
else:         if tile(to.x, to.y − sy) is a pavement street tile: g.dy = sy; PX = 0; PY = 0
              else: g.dx = 1; PX = 0; PY = sy
loop:                                   (steps counts every step and every goal)
    if list.count > 300 or ++steps > 100000: return 0
    cur = g; cur.run = run; cur.look = look; last1 = last2 = none; p = cur.pos
    repeat:                              walk back along −cur.dir
        p −= cur.dir; ++steps
        if p.tile == from.tile: found → break
        if not walkable(p): blocked → break
        if (U or side(p) != 0) and walkable(p − (PX, PY)):          an opening towards the start
            last2 = last1; last1 = p; turn_sub(last1, cur)            (0x607D90, 1 draw)
            d = (p − from) along cur's axis; if sign(d) is neither 0 nor cur's direction: bend → break
    found: push cur; Path_straight(from, cur.pos, run, 0); return 1
    n = new goal
    bend:                push cur; n.pos = last2 if set else last1      (turn at the opening before the one that overshot)
    blocked, last1 set:  push cur; n.pos = last1                        (turn at the last opening)
    blocked, no opening: n.pos = cur.pos, cur is dropped; turn the other way at random:
        cur along y: n.dx = (PX = 0 ? ±1 : ±PX) by rand() even → +, odd → −; n.dy = 0; PX = 0; PY = sy (old)
        cur along x: n.dy likewise from PY; n.dx = 0; PY = 0; PX = sx (old)
    otherwise:  sx, sy = signs of n.pos − from; the new goal walks along the other axis:
        cur along y: n.dx = sx, or rand() odd → 1 / even → −1 when sx = 0; PX = 0; PY = sy
        cur along x: n.dy = sy, or the same coin; PY = 0; PX = sx
    g = n
```

`turn_sub` 0x607D90: walking along x, the x sub-tile becomes `0x12 + rand() % 12` if the west quarter at this y half is
pavement, else `0x42 + rand() % 12`; walking along y the same for y and the north quarter.

**Random draws**, in order: one per opening seen, one per coin (dead end, or no direction left), two per pavement
quarter fix, one or two per street door. **Limits**: 300 goals in the list (counted with what earlier legs pushed),
100 000 steps; both return 0 with the goals so far left in the list. On the real maps ~9 % of random paths hit the
goal limit (the search follows walls the long way round); `sim::path::{MAX_GOALS, MAX_STEPS}`.

## 2. Vehicles (outline; [vehicles.md](vehicles.md))

A vehicle's route is a **way-point queue** (`+0x114` count, `+0x118` head, `+0x11C` tail; 0x18-byte nodes from the
pool 0x7A5920: `+0` kind, `+2` `Pos`, `+8` u16 / bytes `+8`, `+9`, `+0xA` dx, `+0xB` dy, `+0x10` next, `+0x14` prev).
Kinds: 0 drive straight along x (`+0xA`) or y (`+0xB`), 1 drive to a point (`+8` = maneuver: 2, 4, 5, 10, 11 …),
2 stop on the tile and take it (`+8` wait ticks, `+9`), 3 stop, 4 like 0 (tram / delivery loop).

- **`Vehicle_add_stop` 0x5F6410**(pos, wait, b9, cur): when `cur` and `pos` share exactly one tile coordinate, a
  kind-1 way-point to `pos` with `+8` = 4; then always a kind-1 way-point to `pos` with `+8` = 2 and a kind-2 one
  with `+8` = wait, `+9` = b9, appended at the tail. No random numbers. Rust `sim::path::add_stop` (verified). Its caller (`Vehicle_move` 0x6121F0)
  passes `wait = (rand() & 0x7F) + 0x40` for ownerless vehicles.
- **`Vehicle_drive_straight` 0x613350**(d, pos): the first way-point's axis (`+0xA` x, else `+0xB` y): the
  remaining sub-unit distance to it; if more than `d` and the sign matches, move `d` (heading `+0x4A` = n/4, 3n/4,
  0 or n/2 of the template's facing count) and return 0; else arrive (drop the way-point, clear `+0x54` bit 1, and
  set / clear bit 1 of the next kind-0 way-point's `+9` from whether tile slot 1 is free: `+0x2C` 0x80 without
  lanes), return the rest of `d` (−1 when exactly used up). No random numbers.
- **`Vehicle_drive_script` 0x6138A0**(d, pos) with 0x6137D0: a maneuver from `VehicleScript.vs` (game `+0x2590`,
  [vehscript.md](../formats/vehscript.md)) step by step (0x613B60 per step), turning `+0x4A` by each step's delta;
  at the end the lane offset of the sub-tile position is set (0x18 / 0x48, or 0x0C / 0x54 with `+0x158` bit 7).
  No random numbers.
- **`Vehicle_find_stop` 0x6161E0**(pos, out, flag, …): where to stop near a destination. First follows the
  queue's kind-0 way-points tile by tile looking for a free kerb tile (street kinds 0–3 / 8–11 whose `+0x2C` has
  none of 0xE0 and whose neighbour on the kerb side is free too, at least 5 tiles from the map edge); else a
  spiral search from the vehicle's tile: the first direction from the heading (`+0x4A` vs the template's facing
  count; unknown heading: by the tile's street kind, or **random**: `rand() & 1` picks the axis, `rand() & 1` the
  sign), then a square spiral (run length growing every second turn), up to 10 000 tiles; a free kerb tile (as
  above, not a junction tile 0x10) wins and gets the lane sub-tile position (0x48 / 0x18 by street kind).
  Rust `sim::path::find_stop_spiral` (the spiral, verified; the way-point part that walks and trims the queue is
  `TODO(verify)`).
- **The road router `Vehicle_route` 0x5F2F60**(this = way-point queue; from, to, …) — what
  `Vehicle_set_destination` 0x618360 uses: on the same river side either 0x5F6880 (when either end is within 5 rows
  of game `+0x14D8 .. +0x14D9`) or `Vehicle_route_main` 0x5F4E70; on different sides `Vehicle_route_bridge` 0x5F26D0
  (the nearest tram avenue column — the bridges carry them — searched outwards from `from`'s block column) and
  0x5F6880 twice; then 0x5F3560 and 0x5F31E0 post-process the way-points and the last way-point's sub-tile position
  is set to the lane of its tile's street kind (0x48 / 0x18). 0x618360 then marks the destination tile (`+0x2C` |=
  0x40, owned vehicles 0x60) and clears the old one. **Not decoded in full** (~1800 lines of pseudo-C,
  `TODO(verify)`); what is known:
  - 0x5F4E70 works **forwards**: straight kind-0 way-points appended at the tail, each run until
    `Vehicle_at_dest` 0x5F5BE0 (same tile, or the neighbouring kerb tile of the same road — kinds 0/8 ↔ 1/9,
    2/10 ↔ 3/11 — away from the tram avenues) or until a probe `Vehicle_probe` 0x5F46C0(dx, dy) finds a turn
    (it walks the road in a direction reading the street kinds of the lane: kerb kinds 0–15 / dead ends 0x10–0x13
    / avenue lanes 0x25, 0x26, 0x36, 0x37) or `Vehicle_blocked` 0x5F4CB0 (no road bit, or a dead end 0x10–0x13 in
    the direction of travel) stops it; limit 10 000 steps; no random numbers.
  - `Vehicle_near_river` 0x5F4DC0: the tile is within the river rows of its column (widened by one tile when a
    horizontal tram avenue runs right next to it).
  - Tram avenues: game `+0x2E0` holds 8 line objects of 0x44 bytes (the tram queues, vehicles.md); `+0x40` of lines
    0–3 = the block column of a vertical avenue (game `+0x320 + 0x44·i`), of lines 4–7 = the block row of a
    horizontal one (`+0x430 + 0x44·i`); shipped maps: columns 4, 13, 26, 37 and rows 4, 10, 22, 27.
  - **Random numbers**: only the post-pass 0x5F3560, one `rand() & 1` per way-point on the inner tiles of a tram
    avenue (lane sub-tile 0x18 or 0x48).
- Random destinations: 0x606AF0 (a random building with a road door 0x60C0D0 and lane spot 0x607B10; `rand() % 10`
  picks a density threshold, then `rand() % (5w − 10) + 5`, `rand() % (5h − 10) + 5` per try, at least 10 tiles
  away, same river side unless the threshold roll was 1; a dense block accepts with `rand() & 0xFF` < density).

## 3. Rust

`sim::path`: `plan` (0x564060), `walk` (0x5642C0), `river_leg` (0x563DB0, `None` instead of the endless loop),
`bridge` (0x5643A0), `leg` (0x564850), `straight` (0x565120), `street_door` (0x6071E0), `snap_to_street`
(0x608140), `spiral_to_street` (0x608B00), `pavement_sub` (0x607E80), `on_network` (0x609060), `walkable`
(0x606700); `GoalList` / `Goal`; vehicles: `add_stop` (0x5F6410), `find_stop_spiral` (0x6161E0 without
straight way-points), `kerb_lane`, `Waypoint`. Maps: `sim::map::Map` (`set_doors` from `locations.dat`).

## Open points

- `TODO(verify)`: street doors of kind-1 lots (0x60AD60) and of multi-tile buildings (anchors).
- `TODO(verify)`: the whole vehicle router 0x5F2F60 (outlined above), the way-point part of `Vehicle_find_stop`
  0x6161E0, `Vehicle_drive_straight` 0x613350 / `Vehicle_drive_script` 0x6138A0 in Rust.
- `TODO(verify)`: what the callers do with a 0 result and the partial goal list.

## The 300-goal cap and lists that already hold goals (helper pathcap, 2026-10-28)

`Path_leg` 0x564850 stops when the list's `+4` count passes 300, and that count includes the goals that were in
the list before `Path_plan` 0x564060 started. ECX at all 73 `Path_plan` call sites (`an analysis script
0x564060`): every caller plans into the list it then walks — the person's `+0x54`, a tail goal's own list, or a list
just planned into by the previous call (0x462B10, 0x74A090, 0x460000 area: two plans in a row, the second counts the
first's goals). Only `Goal_fix_from_prev` 0x562990 plans into a new list. Rust: `sim::tick::people::plan_path` (all
people callers) and `goal_rebase::plan_to_first_walk` set `GoalList::extra` = the queue's length; `goal_rebase`'s
`fix_goal` uses 0. Note `GoalList_push` 0x563080 sets the count to 1 when the head is NULL (so a fake count needs a
head node). Emulator cases `*_pre*` in `crates/sim/src/path_maps/cases.txt` (`tools/mapcase.py ... pre=N`).

