# Behaviour of people and hoods (per tick)

Status: **structure decoded**; the civilian walking / idling rules, the stop and walk goals, the destination
picker and the lieutenant's hour are **verified** in the emulator (EmuTrace oracle; Rust `sim::behaviour`, golden
tests). The order handlers of gangsters, the lieutenant's scheduler and the police / FBI behaviour are read from
the code at outline level. Where these methods are called from: [tick.md](tick.md), [object_update.md](object_update.md)
(the vtable slot `+0x4C` of each class). Orders: [orders.md](orders.md); hoods: [hoods.md](hoods.md); shooting and
melee: [combat.md](combat.md). Names: `re/names_behaviour.csv`.

## 1. The model: orders and goals

Every person can carry one **order** (`+0x54`, the 0x70-byte object the save calls a "route", orders.md) and a
hood also a **queue** of orders (`+0x88`). An order is carried out through a list of **goals**: small 0x28-byte
records the person executes one at a time (debug panel 0x719F90: "Walk Goal", "Stop Goal", …).

Order object, parts used by the behaviour code (head fields: orders.md):

| Offset | Meaning |
|--------|---------|
| `+0x0C` | flags; bits 10–14 = phase of the order's own state machine; bit 0 = done; bit 4 = run; bit 5 = a lieutenant's (plan) order; bit 6 = cancelled; bit 7 = "gathering" part of a plan order; bit 8 = block order (go to the block first); bit 15 = the lieutenant was told it is done |
| `+0x10` | order type (crime.txt index; civilians use 0, hoods also 4 = stand and 0x10 = return to base) |
| `+0x14` | target position (`Pos`) |
| `+0x1C` | target object |
| `+0x50` | 1 = goals planned (`Order_plan` 0x568870 ran) |
| `+0x54` | goal list (vtable 0x77FC10): `+0x58` count (i16), `+0x5C` head, `+0x60` tail |
| `+0x68`, `+0x6C` | next / previous in an order queue |

Goal record (`Goal_ctor` 0x5614D0, vtable 0x77FC0C, from a pool of 1023 at a time, free list 0x79D598): `+4` flags,
`+5` kind, `+8..+0x1F` per kind, `+0x20` next, `+0x24` previous (`sim::behaviour::GoalKind`):

| Kind | Name | Fields |
|------|------|--------|
| 1 | Stop | `+8` i16 timer, `+0xA` mode: 0 = count down by the game speed, 1 = until something sets the timer to 1 |
| 2 | Walk | `+8`, `+9` direction (−1/0/1 each), `+0xA` destination `Pos`, `+0x10` action (walk / run), `+0x11` look-around flag |
| 3 | Shoot | `+8` target, `+0xC` phase 0 split up, 1 get the gun out, 2 face the target, 3 shoot, 4 move to the target, 5 put the gun away |
| 4 | Die | (death animation) |
| 5 | Flee | `+8` the scary object, `+0xC`/`+0xD` direction, `+0xE` still fleeing |
| 6 | Tail | `+8` target, `+0xC` own sub-goal list, `+0x10` position, `+0x18` flags (bit 6: target in sight), `+0x1C` phase |
| 7 | Scan | `+8`, `+9` what to look for (passed to slot `+0xBC`) |
| 8 | Throw | `+8` target position, `+0xE` thrown, `+0xF` projectile kind, `+0x10` its byte |
| 9 | Fire | the person is burning: `+0xC`/`+0xD` direction |
| 10 | Vehicle | `+8` vehicle, `+0xC` phase 1 getting in, 2 travelling, 3 getting out, `+0x10` position, `+0x16` seat |
| 11 | Move to target | `+8` target, `+0xC`/`+0xD` step, `+0xE` run, `+0xF` steps left (going straight to the target) |
| 12 | Watch | `+8` i16 timer, `+0xA` mode (hoods: 0 = timer, else until released), `+0xC` the watched object |
| 13 | Close combat | `+8` opponent, `+0xC` phase, `+0xE` timer, `+0x10` flags (bit 1 step back, 3–7 facing, 8 hit, 9 knock-down, 10–13 health, 14–15 stance) |
| 14 | Act | `+8` sub-kind 0–7, `+9` ticks, `+0xA` repeats (short animation sequences) |
| 15 | (hoods) | `+8` i16 counter, `+0xC` object to face (`TODO(verify)`: getting up?) |

Goal fields as the save stores them (step loader 0x562020): kind 3 position at `+0xE`, kinds 6 and 10 at `+0x10`,
kind 8 at `+8`; the references pass (0x562490) restores the pointer at `+8` (kinds 3, 5, 6, 10, 11, 13) or `+0xC`
(12, 15). Rust: `tick::people::goal_from_step` / `step_from_goal`.

Helpers: `GoalList_head` 0x563190, `GoalList_pop` 0x563150, `GoalList_clear` 0x5631B0, `GoalList_push_stop`
0x565C30 (a new stop goal **at the head**: mode 0 with a timer, mode 1 with timer 0), `GoalList_push` 0x563080 (pushes at the **head**; it was called `GoalList_append`), `GoalList_remove` 0x5630C0,
`Path_plan` 0x564060 (path-finding into walk goals, decoded: [pathfinding.md](pathfinding.md)), `Order_plan` 0x568870 (first goals by order
type: 0 path to `+0x14`, 3 goals towards the target object, 4 one stop goal mode 1, 0x17 nothing, 0x1A / 0x1D a
tail goal on the target; other types plan nothing — their step function does it; `sim::behaviour::order_plan_kind`).

Two virtual methods drive the switch between goals:
- slot **`+0x80`** = "start the head goal": `Person_start_goal` 0x5D7110 (hoods: 0x6F65C0, special cases for the
  shoot goal, then the same). It first draws **`rand() & 7`** (0 → clear bit 7 of `+0x64`) whenever the person
  has an order, then sets the action byte `+0x11` and the animation `+0x59` (`Sprite_anim_index` 0x48A750 from the
  body set `+0x58`) for the goal kind: stop → stand; walk → the goal's action; shoot → by phase; die → `rand() % 8`
  of 0x17, 0x18, 0x19, 0x1A, 0x1C, 0x1D, 0x1E, 0x1F (body set 12: always 0x17; `sim::behaviour::death_action`); burn
  → 0x0B; close combat → by phase with more draws (`rand() & 7` / `& 0xF` step counts; gangsters with a free hand:
  `rand() & 1` picks body set 4 or 5).
- slot **`+0x84`** = "no goal and nothing planned": civilians `Civilian_new_walk` 0x5D25A0, gangsters /
  lieutenants `Gangster_idle` 0x4D7C70 (creates / resets the order, slot `+0x80`).
  **Run 77 a: only `Civilian_new_walk` ever runs.** The only person call sites of slot `+0x84` are
  `Civilian_behave` (residents, class byte 0x10 only) and `Hood_tick` 0x6F6227 (no goal, has an order, life state
  0, `+0x74` = `+0xBC` = `+0xC0` = 0, and a member of the game list `+0x64`). That list only ever holds 0x1D hoods
  (filled by the loaders as `Hood` objects and by `Population_week` with `Hood_from_record` → `Hood_ctor`), and the
  0x1D slot is `Civilian_new_walk`. So `Gangster_idle` (0x1C / 0x1F), `Detective_idle` 0x748070 (0x12) and
  0x5850A0 (0x14) are dead code; the port's `tick::people::hood_tick` → `new_walk` covers the reachable hood path. Evidence: the call-site and object-type constraints above.

Action byte `+0x11` (debug panel): 0 walk, 1 run, 2 stand, 3 flee, 4 smoke, 5 look, 6 get out, 7 use, … ;
0x13 / 0x14 special stand animations, 0x17–0x1F dying.

## 2. Who runs what (slot `+0x4C`)

| Class | Method | Structure |
|-------|--------|-----------|
| civilians 0x10, 0x15, 0x16, mayor | `Civilian_tick` 0x5D26C0 → `Civilian_behave` 0x5D2740 | goal engine (section 3); residents (0x10) also the idle machine (section 4) |
| group member 0x19 | `Person19_tick` 0x702B40 | own little routine, else `Civilian_tick` (section 7) |
| plain hood 0x1D | `Hood_tick` 0x6F22D0 | goal engine for hoods (section 5); a hood for hire (`+0x84 & 0x1F = 0xF`) standing behaves like a civilian |
| gangster 0x1C | `Hood1C_tick` 0x4C3DD0 | orders (section 6), else `Hood_tick` |
| lieutenant 0x1F | `Hood1F_tick` 0x496DF0 | schedule, then `Hood1C_tick` when he leads a group himself, then his people (section 8) |
| accountant 0x1A, lawyer 0x1B | `Hood1A_tick` 0x4BF5D0, `Hood1B_tick` 0x75E0E0 | like 0x1C with their own order handlers (section 6) |
| police 0x11 / 0x12, FBI 0x13 / 0x14 | 0x516A70, 0x743CE0, 0x425A90, 0x5815C0 | survey only (section 9) |

## 3. The goal engine of civilians (`Civilian_behave` 0x5D2740)

Per slow tick (every second game tick), for a person not killed:

1. Count down the four "seen" bytes `+0x5C..+0x5F` (each by 1, not below 0).
2. A resident (type 0x10) without an order gets a new order object (type 0).
3. **No goal** (head of the goal list is empty): residents run the idle machine (section 4); every other civilian
   class: nothing here (its own tick method handles it).
4. Otherwise `+0x44` += 1 and every 16th call (`+0x44 & 0xF == 0`) slot `+0xA0` and slot `+0x58`
   (`Actor_deliver_pending`); then the head goal by kind:
   Slot `+0xA0` of the plain classes is 0x5DD790: when his marker `+0x68` (the scene around a body or an arrest) is
   done (`+0x1C`), `+0x68` = 0 and his goals are cleared; he stays on the marker's own list. No draws.
   Police and FBI squad members have empty slots here (0x51B280 and 0x429870); their leaders handle markers separately.

**Stop (1)** — verified (`sim::behaviour::stop_goal_tick`). Only when the animation frame `+0x0F` is 0: the goal is
over when (mode 0 and timer < 1) or (mode 1 and timer == 1) → `Person_stop_finished` 0x5E0670 (drop the goal,
standing animation, slot `+0x80`); otherwise `Person_idle_anim` 0x5E0560 re-chooses the idle action
(`stop_idle_action`): body set 8: action 6 → 7, else `rand() & 7` (0: keep) → 7, or 8 if it was 7; variant
`+0x60` = 0: `r = rand() & 0x3F`: r = 0 → smoke (object id `+0x40 & 3 == 0`) or look, r < 10 → look, else stand;
variant 3: stand if `+0x64` bit 0, else get out and body set 8; other variants: `rand() & 0x3F == 0` → look, else stand. Then
mode 0: `timer −= speed` (not below 0); the frame advances by the speed, wrapping at the frame count.

**Walk (2)** — verified for a walk inside one tile (`walk_step`, `walk_move`). Bit 0 of `+0x64` ("just
started") sets the action / animation first. Arrived (position = destination, 0x606400) → drop the goal, slot
`+0x80`. Otherwise (unless the goal's look-around flag fires every 64 ticks, 0x5DCDF0): standing (action 2) only
animates; else the step = per-frame step of the animation × speed, and **`rand() & 0x1F == 0` adds
`rand() % 3 − 1`** (always 1 or 2 draws per walking tick). The sub-tile coordinates move by direction × step,
carry into the tile (0x60 sub-units per tile, `Pos_carry` 0x609A00) and an axis that overshoots is set to the
destination. Same tile: when the person crosses into another quarter of the tile, the tile's kind (`+0x6C`, set on
entering a tile) and the game table `+0x1220` (4 bytes per street kind: which quarters are pavement, [map.md](map.md))
decide: kinds 0–15 with a door side push a short stop goal (`0x565C30(0, 0x10)`, bit 0 of `+0x64`) and enter
(0x5DC8C0) or step aside (0x5DDB80); on a special quarter of kinds < 0x15 or 0x29 the end of the tick calls
0x5DDDC0. New tile: leave the old tile (tile slot `+0x34`), join the new (slot `+0x30`); on a road (tile kind 0)
`+0x6C` = the road kind and residents may board a tram (`+0x64` bits 8–10, 0x5DD9D0 / 0x5DD910 `TODO(verify)`);
kinds 0x36 / 0x25 / 0x26 switch to the goal's run action. Then the position is stored and the frame advances.

**Other kinds** in this method: 5 flee, 11 move to target, 12 watch, 13 close combat, 14 act — section 11
(verified); 4 die, 9 burn, 10 vehicle — not decoded yet. The shoot (3), tail (6), scan (7), throw (8) and 15
goals of hoods / police are run by their own classes (section 11).

## 4. Residents' day: the idle machine — verified

A resident (type 0x10) whose goal list is empty looks at the phase of its order (type 0; another type → slot
`+0x84`). `sim::behaviour::resident_idle_step`:

| Phase | Draws | Then |
|-------|-------|------|
| 0 | — | slot `+0x84` = `Civilian_new_walk` 0x5D25A0 |
| 1 (arrived) | `rand() & 7` | 0 → phase 2 (stays outside); else `Pos_building_enterable` 0x609CF0 (below; fails → slot `+0x84`): path **into** the building (0x568870 to the order target), phase 2, slot `+0x80` |
| 2 | `rand() % 32` | push a stop goal of `16 + r` ticks, phase 0, slot `+0x80` |
| 3 | — | `Place_building`, phase 0, slot `+4` (placed at the building) |

`Civilian_new_walk` 0x5D25A0: clear the goals, **`Pos_random_destination` 0x606840**, order phase 1, run flag
(bit 4) when **`rand() & 0x3F == 0`** (`walks_run`), target = the building's street door, path (0x568870); no path
→ slot `+0x30`; then 0x563670 (merges straight walk goals) and slot `+0x80`.

**`Pos_random_destination` 0x606840** — verified (10 emulator runs; `sim::behaviour::pick_destination`):
1. `rand() % 10` → density threshold: 0 → 10, 1 → 30 and may cross to the other side of the city, 2 / 3 → 140,
   4 → 110, 5 → 90, 6 → 70, 7 → 50, 8 → 30, 9 → 20 (a fall-through switch).
2. Loop (attempt counter a byte): stop when ≥ 100 attempts **and** a tile was found. Draw `x = rand() % (w × 5)`,
   `y = rand() % (h × 5)` (map size in blocks, game `+0x2C8` / `+0x2CC`). The tile must exist, have kind 2..11
   (slot `+0x20`), none of flags `0x4C0` (slot `+0x88`), slot `+0xC8` = 0 and a street door; unless crossing is
   allowed, `Pos_city_side` 0x606540 (−1 / 0 / 1 from the column table game `+0x1398`) of the tile and of the
   walker must not be different non-zero sides. A good tile becomes the result (sub-tile 0x30, 0x30); if the
   block's byte `+0x68` (game `+0` block table) is above the threshold, **`rand() & 0xFF` < that byte** accepts it
   at once; otherwise the search goes on and the last good tile is kept.
3. No good tile anywhere → endless loop (BUGS.md GB1).

**`Pos_building_enterable` 0x609CF0** — verified (7 runs on a one-block map with real tile vtables;
`building_enterable`): the tile must have kind 1..10, flags (slot `+0x88`) without `0x480` and slot `+0xC8` = 0; on
the block's centre tile (`x % 5 = y % 5 = 2`) the kind must be 2 and its main tile `+0x56/+0x58` is checked
instead. Then **`rand() % 4`** picks the first side (0 west, 1 south, 2 north, 3 east); for each side in turn whose
door byte (game `+0x7BC` building-type table, 0x14 bytes per type, `+10 + side`; type = tile `+0x18`) is not −1,
the neighbouring tile must be a street (kind 0) with bit 0 of `+0x28` and a street kind (`+0x29`) whose 4 bytes at
game `+0x1220 + kind × 4` are not all 0. Nothing is stored.

**`Pos_city_side` 0x606540** — verified (14 runs; `city_side`): column record game `+0x1398 + (x / 5) × 8` = flags
(bit 0 slanted, bits 1–7 first block row b) and a signed slant c at `+4`. Plain: −1 when `y < 5b + 1`, 1 when
`y > 5b + 3`, else 0. Slanted, c ≥ 0: −1 when `y < 5b + 1`, 1 when `y > 5(b + c) + 3`, else by `x % 5`: 0 → 1,
4 → −1, else 0; c < 0: −1 when `y < 5(b + c) + 1`, 1 when `y > 5b + 3`, else 0 → −1, 4 → 1, else 0. `TODO(verify)`
which map feature the bands are (river, railway, a main road?).

So a resident walks from building to building, mostly to busy blocks, sometimes waits outside (1/8), stands
16–47 ticks, and repeats.

## 5. Plain hoods (`Hood_tick` 0x6F22D0)

Frames wrap like `Civilian_tick`. Killed → nothing. No order: dying (life state 1) → 0x5DB7A0, else the common
tail of the method (`TODO(verify)`, label 0x6F6268). An order without goals: not alive → 0x5DB7A0; alive and
without an owner → a hood in the game's hiring list `+0x64` gets slot `+0x84`, then `HoodBase_tick`
(object_update.md); with an owner (gang `+0x74`, gangster `+0xBC` or lieutenant `+0xC0`) → a stop goal in mode 1,
order type 4 ("stand": waiting for orders), slot `+0x80`. With a goal, by kind:
- **1 stop**: a hood for hire → `Civilian_tick` (behaves like a civilian). Otherwise `+0x44` += 1; every 32nd
  slot `+0x48` and a look-around (`0x6F6B10`: spiral of tiles up to 9 around him, 0x6F69A0 per tile; a walk goal:
  `0x6F6BE0` along its direction); every 64th `0x6F76B0(0)` (find an enemy in sight) → message (slot `+0x5C` of
  the leader for a 0x1D, else his own); every 16th (+8) slot `+0x58`; then `HoodBase_tick` while the goal is
  still the head.
- **2 walk**: the same look-around every 32 ticks (offset 16), slot `+0x138` every `20 / speed` ticks, then
  `HoodBase_tick`; if he changed tile, slot `+0x88(1, 1, 9, 0)`.
- **3 shoot**: re-targets every 8 ticks (`0x6F76B0`, `Game_object_by_id` for dead targets), phases as in
  combat.md (`Hood_shoot` 0x6F7490).
- **4 die**: the dying animation; at its end crime reports (0x480530, 0x438480, 0x43AB60) and the linked actors'
  slot `+0x94`.
- 6 tail, 7 scan, 8 throw, 12 watch, 13 close combat, 15: section 11; 10 vehicle (getting in / out, 0x615360 / 0x615240 / 0x615140): not decoded.

### Noticing enemies — verified

**Seen list.** Every actor has four slots `+0x2C..+0x38` with a 2-bit count in bits 5–6 of `+0x28` (the same
list `Actor_drop_dead_links` 0x5A3F10 cleans and the save stores). `Hood_look_around` 0x6F6B10 walks a square
spiral around the hood — own tile, then per ring r = 1..9 the left / right columns interleaved from the top,
then the top / bottom rows without corners (`look_around_order`, code-read) — (`Hood_look_ahead` 0x6F6BE0 instead
looks along a walk goal's direction);
`Hood_look_at_tile` 0x6F69A0 passes every person on a street tile (kind 0) — and the passengers of the vehicles
0x0C / 0x0D there — to **`Hood_add_seen` 0x6F66E0**: only for a hood in a gang, an alive person not linked yet
(slot `+0x40`) in line of sight (`Pos_line_of_sight` 0x609200, 1/8-tile cells):
1. if he is shooting at a hood of another gang than ours (slot `+0xB4`, `Person_shooting_at_gang` 0x5DE530) →
   crime witness 0x480700;
2. shooting at our gang → added;
3. not a gang hood (types below 0x1C, 0x1E, above 0x1F): added only with the debug switch game `+0x23EC`;
4. a hood (0x1C / 0x1D / 0x1F) of another gang: debug switch → added; else only if his `+0x84` bit `8 + g` is set
   for our gang g (`HoodBase_marked_for_gang` 0x461600, `TODO(verify)` what sets it), **`rand() % 63 +
   intelligence (+0x80) > his stealth (+0xB0)`** (`spots_enemy_hood`) → if our gang had not seen him yet this week
   (`+0x5C + g`): witness 0x481000 and message 0x4386E0 (local player: a CRT-random sound); added.
"Added" = slot `count` = him, count + 1 **mod 4**, his slot `+0x98(g)` ("gang g can see me").
**Bug GB2**: the "list full" test of 0x6F69A0 / 0x6F6B10 is `(+0x28 & 0x60) < 0x80`, always true for a 2-bit
field, so the spiral always runs to ring 9 and the count wraps: a 4th person sets the count to 0 (all forgotten; the
4th is written to `+0x38` but not counted), a 5th overwrites slot 0 (`seen_list_add`, option `fix_gb2`). Verified:
count 3 + one spotted hood → count 0, `+0x38` = him.

**`Hood_find_enemy` 0x6F76B0** (every 64 ticks while standing; the shoot goal every 8): with a given target the
list is first replaced by the target's group (a gangster and his hoods, a police / FBI squad) and those people get
crime-witness reports; then slot `+0x48` (drop dead links) and a look around. Of the seen people, an **enemy** is
(`is_enemy`): one shooting at our gang, or a gang hood (0x1A..0x1F) of gang h with `v = Actor_attitude(h) −
(loyalty +0x9C >> 3) + 16` (attitude = `(hostility − fear + 256) >> 1` towards gang h) and our gang's stance
towards h (gang `+0x4BB + h`, gang_ai.md): cease fire (2): v > 50 when he stands in our territory (gang bit grid at
his block), v > 200 elsewhere; aggression (3): v > 50; war (4): always; alliance / peace: never. The result is the
nearest alive enemy with |dx| + |dy| < 10 tiles (first on ties; `nearest_enemy`). A standing hood that finds one
sends himself (or a 0x1D his gangster) the message slot `+0x5C(enemy, 0)` — the start of a fight.

## 6. Gangsters: carrying out orders (`Hood1C_tick` 0x4C3DD0)

Frames wrap; alive (or burning, state 4) only. Running a business (`+0x150` bit 0) → only slots `+0x48`, `+0x58`.
Every 32 ticks slot `+0xA0`; every 64 (offset 16) 0x6F9680 and slot `+0x54` of his hoods `+0x114`.

**No current order** (not arrested): by the mode bits 2–3 of `+0x150` (orders.md):
- 0 normal: **`Gangster_next_order` 0x4C5D70** — this is how a hood takes the next order: it clears `+0x150`
  bit 4, sets bit 1 of `+0xB8` on himself and on each hood of `+0x114`; for the order that ends: if it was a plan order (bit 5) not in the
  gathering part, in a gang, with bit 1 and `0x568380` → crime report 0x481860(type); if he has a lieutenant and
  (not gathering or bit 15) → `Lieutenant_order_done` 0x495770; for types 1, 2, 6–10, 12, 14, 15, 17–21,
  23–28, 31 slot `+0x88(5, 3, 0x14, 1)` (`order_end_speech`); delete it. Then **pop the first order of the queue
  `+0x88`** (`OrderQueue_pop` 0x5691A0) as the current one; a plan order (bit 5, not 7, in a gang, bit 1) starts
  a crime event (0x481670); slot `+0xC8` (`Gangster_copy_order_to_squad` 0x4D7B90: every live hood of `+0x114`
  gets a copy and starts it) and slot `+0x80`. If the queue was empty and he is not at home: an order **return to
  base** (0x10) to his home tile `+0x3E/+0x3F` (no gang) or to the gang's HQ (0x6E1350); one already in a
  lieutenant's group (`+0xB8` bit 0) instead asks the lieutenant to reschedule (`+0x179` = 1).
- 1 in-week order: 0x4DC340, mode 2, an order type 0 with flags 0xB0 to the meeting place (0x60BAB0) for him and
  each of his hoods (a stop goal mode 1 first).
- 2 going to a meeting: mode 3, the meeting's slot `+0xC(this)`, an order type 4 (stand), slots `+0xC8`, `+0x80`.
- 3 at a meeting: order type 4.
A gangster at a meeting (mode 3) whose meeting has ended (`+0x68` → `+0x1C` set): every queued order is taken
off the queue, marked cancelled (bit 6) and handed to 0x568FE0 (`TODO(verify)` which list), the current order's
goals are cleared and it becomes return to base (0x10) to the HQ; mode 0, `+0x68` = 0.

**Current order without goals**: its **step function** by type (`sim::behaviour::order_step_handler`):

| Type | Handler | Type | Handler | Type | Handler |
|------|---------|------|---------|------|---------|
| 0 goto | 0x4CB870 (target x = −1: order deleted) | 13 lie low | 0x4CEB50 | 23 ambush | 0x4D2840 |
| 1 guard business | 0x4CBD00 | 14 patrol | 0x4CEF70 | 24 assault | 0x4D6060 |
| 2 own business | 0x4CC070 | 15 recruit | 0x4CF0A0 (hoods.md) | 25 bomb | 0x4D2950 |
| 6 buy premises | 0x4CC470 | 16 return to base | 0x4CED60 | 26 kill | 0x4D6E40 |
| 7 collect protection | 0x4CD730 | 17 bribe | 0x4D0060 | 27 smash up | 0x4D3290 |
| 8 donate | 0x4CE040 | 18 extort | 0x4D0B10 | 28 torch | 0x4D3AB0 |
| 9 set up business | 0x4CCEF0 | 19 intimidate | 0x4D1200 | 29 tail | 0x4D4460 |
| 12 explore | 0x4CE760 | 20 kidnap | 0x4D45B0 | 30 wait | 0x4CB0C0 |
| | | 21 raid | 0x4D2250 | 31 export | 0x4CB340 |

Types 3, 4, 5, 10, 11, 22 and ≥ 32 have no handler: `Gangster_next_order` at once.

The handlers share one pattern (read for goto, return to base, wait; recruit in hoods.md):
- done bit 0 set → `Gangster_next_order` (a plan order first becomes **wait** (0x1E) for the rest of its slot —
  phase 0, bit 15 after telling the lieutenant (0x495770); a gathering order with bit 7 becomes stand (4) after a
  `0x20`-tick stop goal);
- phase 0: when the squad is ready (slot `+0xD0`, `Gangster_squad_ready` 0x4C5F70: every hood waits in a stop goal
  of mode 1) set off: `Gangster_walk_to_target` 0x4C5810 (path; a target more than 0x708 sub-units = 18.75 tiles
  away and a car available → slot `+0xE8`, drive), phase 1; else push a stop goal mode 1 and wait;
- phase 1 (arrived): do the action (goto / return: stand, `Gangster_walk_squad` 0x4C56E0 lines the squad up, slot
  `+0x8C(x, y, 0xB, 3, 0)`), phase 2;
- phase 2: when the squad is ready, done (bit 0).
Block orders (bit 8) first pick the block (0x4C67A0) and walk around the HQ / block (0x60B470 / 0x60B2D0 / 0x60B1B0).

The **wait** order (0x1E) 0x4CB0C0: phase 0 picks a free spot near him (0x60BE40 / 0x609060 / 0x60BAB0), walks
there with his hoods, phase 1; phase 1: without bit 15 a stop goal of 12000 ticks (the whole week), with bit 15 a
32-tick stop, `+0x179` of the lieutenant = 1 (reschedule) and the queue cleared.

**Current order with goals**: goal kinds 1 (a stop goal of mode 1 is released — timer = 1 — when the squad is ready,
unless the order is "stand"), 6, 7 (scan: every `32 / speed` ticks slot `+0x48` + 0x6F6E20; a target of type > 0x0F
found by slot `+0xBC` becomes the order's target, the goal ends), 10 (getting into the car with his hoods, 0x615360 /
0x615240 / 0x6152B0) are handled here; everything else goes to `Hood_tick` (section 5).

Accountant (0x1A, `Hood1A_tick`) and lawyer (0x1B, `Hood1B_tick`) work the same way with their own handlers:
accountant 0 goto, 4 stand, 13 lie low, 16 return, 36 audit (0x4C0780) — the rest → 0x4C00A0 (next order); lawyer
0, 4, 13, 16, 38 employ police (0x75FFF0), 39 go straight (0x761CC0), 40 run for office (0x4BCCC0 / 0x4BC040,
0x439470), 41 bribe officials (0x75F940), 42 go back to crime (0x439740), 43 drop out of running
(`Election_withdraw`, 0x439650) — the rest → 0x75EEA0. Both drive their own car (vehicle goal).

## 7. Group members (`Person19_tick` 0x702B40) — RNG part verified

A 0x19 belongs to a group 0x23 (its leader `+0x70`; the group's spot at leader `+0xCC`); its own spot is `+0x74`
(x, y, sub-x `+0x78`, sub-y `+0x79`). The body set `+0x58` is forced to 6 every tick. Killed → nothing.
- No goal: path to the group's spot (`Path_plan`), order `+0x14` = that spot, slot `+0x80`.
- Head goal = a stop goal in mode 1 (order type set to 4): its timer counts the member's **moves**:
  - 1: if `+0x7A` bit 0 (set after each finished "use") → toggle it, order type 0x10, path to the group's spot,
    slot `+0x80`; else clear the goals and the counter (next tick: back to the spot);
  - 0: **`(rand() & 6) + 8`** moves (`group_moves`), then as below;
  - odd: a step to another place on its spot: copy `+0x74`, street-door adjustment (`Pos_is_building` →
    `Building_street_door`, else 0x609060 / 0x608B00), then sub-x = **`rand() % 6 × 16 + 8`** until it differs from
    `+0x78` and from his current sub-x, the same for sub-y (`group_spot`), 0x607E80, path (0x565120), slot `+0x80`,
    count − 1;
  - even: action 7 ("use"): play its sound (0x6AC6D0, `+0x7B` += 1 when played) and animate; at the end stand,
    count − 1, `+0x7A` bit 0 set; action 5 ("look"): animate, then action 7; otherwise 0x5D7FA0 (face the spot) and
    action 5.
- Any other goal: `Civilian_tick`.
So group members shuffle around a spot in 8–14 steps, looking and "using" in between. `TODO(verify)` what the 0x23
groups are in the game (bar patrons? street crowds?).

## 8. Lieutenants: the hourly schedule (`Hood1F_tick` 0x496DF0)

```
+0x244 = (time - week_start) / (0x7C4754 * 60)       (unsigned; 24 "hours" per week)    — verified
if +0x179: Lieutenant_reschedule 0x496310; +0x179 = 0
+0x178 = 1                                            (he is ticking)
if alive or burning:
    if +0xC0 == self (he leads a group himself): Hood1C_tick
    else if (+0xC0)->+0x178: Hood_tick                TODO(verify) when +0xC0 is another lieutenant
slot +0x4C of every hood of his squad +0x1A0          (removal-safe walk)
slot +0x4C of every gangster of +0x1C0 (their +0xC0 = him)
slot +0x4C of every schedule person that is a plain hood (0x1D) without a gangster (+0xBC = 0)
+0x178 = 0
```

`+0x244` is only written (and saved); no simulation code reads it (`InsnGrep`: writers 0x496E20, 0x48E265; the
loader / saver). The schedule does **not** advance by the clock: the 24 hourly entries per slot only order the
plans; a group moves on when its order is finished.

Schedule (`+0x248`, `+0x240` slots of 0x18 bytes, save `Type1FSlot`): `[0]` person, `[1]` → 24 plan pointers (one
per hour), `[2]` current plan, byte `[3]` state (0 free, 1 gathering, 2 waiting, 3 busy), `+0xE` a position,
`[5]` the group's position object.

- **`Lieutenant_schedule_cleanup` 0x494D50**: arrested slot persons → `+0x280` = 1, slot emptied; dead ones are
  looked up by id and dropped (taken out of their gangster's `+0x114`, `+0x17A` = 1); plans of `+0x258` that are no
  longer valid (0x567490) are removed from every hourly entry and deleted; a planned order that is not running is
  cut to the remaining manpower (not below the crime.txt minimum) or loses its hourly entries; the slots are
  compacted.
- **`Lieutenant_reschedule` 0x496310**: cleanup, then for each slot its current plan = the first non-empty hourly
  entry; slots with the same plan and state form a group (0x18-byte entries chained into lists). Per group:
  no plan → if anyone is away from the HQ (gang `+0x2D0`), the group leader (`Lieutenant_form_squad` 0x495C00)
  gets a **return to base** order (0x4C8BB0), else state 3; a plan in state 0 with fewer people than its manpower
  `+0x11` → a **gathering** order to the plan's place (0x5674D0, street door; flags 0x80A0) and state 1; enough
  people → the plan's order (0x567220) goes to the leader, state 3, plan `+0x54` = 1; state 2 with the full
  manpower → the same, the leader's current order is dropped first.
- **`Lieutenant_form_squad` 0x495C00**: leader = the first person, preferring a 0x1F over a 0x1C over a 0x1D; a
  plain hood leader is promoted to a gangster (new 0x1C, copied by 0x4D9C20, taken out of the squad `+0x1A0`, his
  orders cleared); the others become plain hoods (a 0x1C is turned back into a 0x1D, 0x6F8B60) in the leader's
  `+0x114` with `+0xBC` = leader; leader `+0x154` = the group's position object.
- **`Lieutenant_order_done` 0x495770** (from `Gangster_next_order` and the goto handler): collect protection (7) /
  extort (18) takings `+0x134` of the gangster → lieutenant `+0x180` and gang `+0x838`, raid (21) → gang `+0x83C`;
  cleanup; the matching plan of `+0x258` (id `+6` = order `+2`) gets the order's target; a finished plan order
  (bit 5, not 7) is removed from every hourly entry (so the group's next entry becomes current) and the slots of
  the gangster and his hoods go to state 0; a finished gathering order (bit 7) puts them in state 2 (or 0 when
  cancelled, bit 6). Then `+0x179` = 1: the next tick reschedules.
- **`Gangster_take_plan_order` 0x4C8BB0** (by the order head's type): a copy of the order appended to the leader's
  queue (`OrderQueue_append` 0x568FE0) — picked up by `Gangster_next_order`.

## 9. Police and FBI (survey)

`Person11_tick` 0x516A70 (policeman, 10 KB) and `Person13_tick` 0x425A90 (FBI agent, 7 KB) have the same structure
as `Hood_tick` (goal kinds; their own shooting 0x516860 / 0x425880, combat.md) plus their own orders (escort
prisoner 32 — debug states not-planned, moving-to-prisoner, waiting-for-car, "Walking to police
station" —, investigate 33, remove body 34, escort to court 35). `Person12_tick` 0x743CE0 / `Person14_tick`
0x5815C0 run them and then their squad (`+0x98` / `+0x94`) and car. `TODO`: decode.

## 11. Goal kinds 5–8 and 11–15 (`sim::tick::goals`) — verified

**Goal start** (`Person_start_goal` 0x5D7110, all kinds; the decompiler drops the `break`s of its switch): with an
order `rand() & 7 == 0` clears `+0x64` bit 7; then by kind: stop / watch → stand and `Person_face_goal`; walk →
the goal's action (run on street kinds 0x36 / 0x25 / 0x26, `+0x64` bit 1); shoot → action by phase; die → death
action; flee → action 3; tail → the action of its sub-list's walk goal; scan → stand, frame 0; throw → action 0xB;
fire → body set 12, run; move to target → action `+0xE`, face the target; close combat → phase 7 with a target:
run, body set by class, else stand; act → sub-kind start (below); 15 → action 6, face `+0xC`; others → stand,
frame 0. At the end the facings are folded into the animation's direction count and the frame into its frame
count. Hoods (`Hood_start_goal` 0x6F65C0): a shoot goal without a gun (weapon `+0xC4` not 1, 2, 3, 9, 10) is
dropped; no goal → nothing (no draw).

Helpers (verified): `Pos_angle_to` 0x60A970 (angle byte, 0 = north, 0x40 = east, by a binary search on the
n = 256 sine row 0x8FCE7C → 0x8FF19C), `Angle_vec_x` / `_y` 0x60AC10 / 0x60AC50 (`±sin·len >> 16`),
`Person_face` 0x5D7FA0 (16 directions from the table game `+0x969`, or 8 directions `+0x94C` / `+0x955` when the
animation has 8; the bytes `+0x948..+0x979` are constants set by the game constructor), `Person_face_goal`
0x5D7A50; `Pos_line_of_sight` 0x609200 (Bresenham over 1/8-tile cells; code-read).

| Kind | Rule |
|------|------|
| 5 flee | frame wraps to 0; `+0x64` bit 17 while fleeing; ends when `+0xE` = 0 or more than 10 tiles (0x3C0) from the scary object; else 4 sub-units straight away from it; blocked (next tile off the map, not street, or street kind ≥ 0x37) → a running path to `Flee_destination` 0x5D6EF0 (first street tile up to 30 tiles ahead, rows −5..5; then `Pos_jitter` 0x60B470(7): a random point within 7 tiles, nearest street; else `Pos_random_street` 0x606760) and `+0xE` = 0 |
| 11 move to target | no steps left: within 2 (running 4) sub-units → put on the target, done; no line of sight → dropped; else a leg: step vector of length 2 / 4, 15 steps or fewer when they would overshoot, face the target. Steps left: −speed, move step × speed, frame advance |
| 12 watch | civilians: timer < 1 → done (frame 0, held object `+0x68` released); at frame 0 face the object and `rand() % 100`: 0 → smoke (id & 3 = 0) / look, < 10 → look, else stand; timer −= speed. Hoods: counter + 1, look-around every 32, slot `+0x58` every 16; mode 0 → as civilians; else lasts until the timer is set to 1 from outside |
| 13 close combat | counter + 1 (twice per tick with the method's head); opponent dying / dead / replaced → done; opponent not fighting him → forget, phase 7. Phases: 0 `Melee_attack` 0x465330 + message 0xD; 1 wind-up timer → 2 (message 0x11); 2 end of the blow: miss vs a civilian / actor → end (0x13 + slot 0xF8) unless knocked down; miss vs others → phase 3 (0x12); hit with health < 1 → end (0x13, slot 0xB8); else attack again (step back 0x466240 with bit 1); 4 the opponent's fall; 5 lying (ends when health < 1); 7 run to the opponent (meet within 11 sub-units: a civilian lets the opponent attack first — his phase 6, the other's 0 — anyone else attacks first); 8 → 1 |
| 14 act | start: frame 0, `+0x64` bit 7; sub-kind 0 action 0x1C, 1 0x11 (then 0x13 / 0x14), 2 0x21 → 0x22 (wait) → 0x23, 3 look at a spot outside the block (body set 8: actions 6 → 7 → 10, repeated), 4 0x24 → 0x25 → 0x26, 5 look, 6 smoke (repeated), 7 stand / 0x27→0x2B→0x29 / 0x28→0x2C→0x2A with a random pick (`rand % 3`) per repeat; timers `+9` = `rand & 7` + 8 or `rand & 0xF` + 0x10, repeats `+0xA` = `rand & 3` + 8 (3), `rand & 3` + 4 (5), `rand & 7` + 4 (6, 7). End: goal dropped, slot `+0x80`, bit 7 set |
| 6 tail (hoods) | look-around when `counter % 12 == 0`, then `Hood_tail_tick` 0x5DE7D0: a dead target is looked up again by id; every `32 / speed` ticks (offset 16) gain / lose sight (slot `+0xBC(0x10, 0)` / slot `+0x44`) → message 2 / 5 to the leader; then `Tail_follow` 0x5E0160: the next goal of its own list is pushed on the person's list, started and run for one tick through the person's own tick method (`+0x64` bit 19 clear meanwhile), then put back (the own tick is the class's slot `+0x4C`: `Hood1C_tick` for gangsters, `Hood1F_tick` for lieutenants, run 34 AE). Gangsters: `Gangster_tail_tick` 0x5DE910 (0x5DE990 / 0x5DF4C0 by order type) — not decoded |
| 7 scan (hoods) | look-around every `32 / speed` ticks, slot `+0x58` every 16; the target test runs when `counter + 16 % (32 / speed) == 0` — **bug GS1** (precedence: only counter 0 at speeds 2 and 4, and the counter does not advance during a scan); a found person (class ≥ 0x10) ends the goal (gangster: the order's target `+0x1C`; plain hood: message 2 to his gangster) |
| 8 throw (hoods) | frame += speed; at frame ≥ 8 thrown once (`+0xC5` + 1; a projectile only when the target is more than 0x1E sub-units away); done at the end of the animation |
| 15 (hoods) | animation once, counter up to 0x20, action 10 once more, done |

Verified with `tools/goalcases.py` + EmuMap (`-Proj 4`; fake game with the facing bytes and one animation, the
sine row written from `sim::trig`, the real `Person_start_goal`, stubbed tiles / virtual calls): 20 angles, 14
vector pairs, 40 facings, 63 `Civilian_behave` runs (move to target, watch, flee, all act starts and sub-kind
ticks, close combat running / meeting / timers) → `tick::goals` tests. Code-read only: tail, scan, throw, 15, the
`Hood_tick` wrappers.

## 12. Walk quarter rules and lieutenants (session 3, `sim::tick::walk_rules`)

- **Kerb wait** 0x5DC8C0: a walker about to cross waits on the lane counters of the tile `+0x2C`.
- **Step aside** 0x5DDB80: a blocked walker steps to the side.
- **Idle acts** 0x5DDDC0: the idle actions of a stopped person.
- **Stop-object search** 0x5DD9D0: 3 draws; finds nothing in the saves (the tile `+0x24` objects are chunk-20
  ones). 163 emulator cases on real map images (`tools/walkcases.py`, `tick/walk_maps/`).
- **Goal smoothing** 0x563670 after a new walk: tick.md, `tick/goal_list.rs`.
- **Lieutenant tick** (`Hood1F_tick` 0x496DF0): the schedule-slot hoods, the gangsters' `+0xC0` and `Hood_tick` of
  the members run while their leader ticks; alive = not killed (`tick/people.rs`). Squad tick of gangsters via
  `+0x64` bit 19.

## 10. Random numbers per slow tick (known so far)

| Who | Draws |
|-----|-------|
| resident without goal | phase 1: 1 (+1 in 0x609CF0 when not staying outside and the building qualifies); phase 2: 1; phase 0: the destination (1 + 2 per attempt + 1 per dense block tried) + 1 (run) |
| any person, slot `+0x80` with an order | 1 (`rand() & 7`), + 1 for a die goal (death animation) |
| stop goal, frame 0 | 1 (idle action; none for actions 0x13 / 0x14 and body set 8 with action 6) |
| hood look-around | 1 per marked enemy-gang hood in sight (spotting) |
| walking (action ≠ stand) | 1, or 2 when the first `& 0x1F` is 0 |
| group member 0x19 | 1 when its move count is set; per step ≥ 1 for x and ≥ 1 for y (while the value repeats) |

## 13. Looking around, fighting and dying on the world (session 4, `sim::tick::hood_goals`)

**Tile entity lists** (`World::tile_people`, `world/tile_people.rs`): every tile keeps a singly linked list at
`+0x20` through the entity's `+0x14`; slot `+0x30` (0x61EEA0) puts an entity at the head unless listed, `+0x34`
(0x61EEF0) unlinks it. `Entity_load` 0x7126D0 attaches each loaded entity (position on the map, type `+0x0A` !=
0x0F) in load order, so after a load a tile lists its entities in reverse load order; moves leave / join
(`Entity_set_pos` 0x7125C0 and the inlined moves). Rust: built after the load, synced when a person is stored and
once per tick for every other mover. A killed person leaves the list for the tile's **body list** `+0x24` (slot
`+0x38` 0x61F1B0, head insertion; 0x61F200 unlinks, slot `+0x3C` 0x61F290 empties it into game list `+0x24`); the
body list is not saved; `Entity_load` ignores the life state, but `Civilian_load` 0x5D20C0 (every person class but
the gang boss 0x1E) ends with a life-state-2 person leaving `+0x20` for the body list again (run 50 e2, emulator:
a killed lieutenant still in his gang's `+0xFC` list; chunk-15 objects are then taken off the map entirely).
Projectiles (type 5) are listed too. Session 4 "tickgoals2".

**Looking** (code-read): `Hood_look_at_tile` 0x6F69A0 (street tiles only; type >= 0x10 directly, the passengers
`+0x28` of trucks / cars), `Hood_look_around` 0x6F6B10 (`look_around_order`), `Hood_look_ahead` 0x6F6BE0 (walk
goals: `hood_goals::look_ahead_order`, straight 5 + 4 x 8 tiles, diagonal 4 + 6 x 8), the look by head goal (none /
1 / 3 / 6 / 7 around, 2 ahead, others nothing). `Hood_add_seen` 0x6F66E0: the line of sight gates everything
(checked in the disassembly; the decompiler shows the opposite). The hoods' "already linked" slot `+0x40`
(0x6F6AC0) only holds while the person's seen byte for the gang is 0 - **bug GB4**: people the gang saw lately are
added again and again. Slot `+0x98(g)` / `+0x94(g)` ("gang g sees / lost me"): people set `+0x5C + g` = 0xA6;
hoods (0x462720 / 0x462620) also count gang `+0x520` +- 1 and `+0x524` +- 1 when standing in that gang's area
(`+0x98` = g). `Actor_prune_seen` passes the slot tag of `+0x51`, never set for hoods (**GB3**: gang 0 is
un-counted).

**`Hood_find_enemy` 0x6F76B0** on the world (`find_enemy`): with a given person the list is dropped (each told
`+0x94`) and refilled with his group (gangster + hoods `+0x114`, detective / leader + squad, else himself) as far
as slot `+0x44` can see them (0x6F6660: alive, < 10 tiles, line of sight; 0x1A / 0x1B and gangsters running a
business 0x5A4000: < 4 tiles); its crime-witness branch tests the seen byte just set to 0xA6 and never runs. Then
prune, look, judge (`is_enemy`, `nearest_enemy`, verified earlier). `Hood_tick` stop / walk goals call it every 64
ticks; an enemy -> the message slot `+0x5C(enemy, 0)` (still a stub: the message handlers are not ported).

**Shoot goal** (kind 3 of `Hood_tick`, `shoot_tick`): seen bytes down, counter + 1; no target -> find one (phases
0-2 stay, 3/4 -> aim, 5 -> draw, other phases end the goal); every 8 ticks a dead target is re-targeted and an
unseen one replaced by `find_enemy(him)`; no target: phases 1-3 -> holster, 5 stays, else the goal ends. Phases:
0 start (out of sight -> target 0; a plain hood within 0x10 of his gangster steps away from him at `speed*4`, when
that spot is pavement; else draw (1) when `Hood_can_shoot` 0x6F97A0, approach (4) otherwise); 1 draw animation ->
2; 2 turn (`Person_turn_towards` 0x5D7BE0) -> 3; 3 fire (alarm slot `+0x88(10, 3)` every 16, the shot counter
`+0xC5` on the sound frame, a shot (`Hood_shoot`) each time the animation wraps: down -> kill report and attitude
(stubs), the target's slot `+0x30`, a new target around him -> aim / holster; missed -> aim while
`keeps_shooting`, else approach); 4 approach at `speed*4` (not walkable -> re-target; same one -> goal over),
`+0xD` counts down while in reach, at 0 draw (body 0 / 7) or aim; 5 holster -> approach if a target remains, else
stand (body 7 / 0) and the goal ends (plan to the next walk 0x565E40, slot `+0x80`). **`Hood_set_shoot_phase`
0x6F63F0 verified** (36 emulator runs, `tools/tickgoalcases.py`).

**Dying.** Slot `+0x30`: `Hood_die` 0x6F84B0 (0x1D: game list `+0x2EC4`; lieutenant `+0x17A` when he was in a
squad; the weapon leaves the lieutenant's / gang's stocks; his seen list told and emptied; messages 0x15 / 5 to
his gangster; `HoodBase_die` 0x4633F0 `+0xA4` = 0) then `Person_die` 0x5DB940 (life 0 or 4 only; held object
released; an order if none; fall direction from the head goal - walk `+8/+9`, flee `+0xC/+0xD`, else two
`rand() % 3 - 1` (a rider leaves the car's passengers first) -, its facing byte, `(rand() % 3 + facing + 7) & 7`
-> (dx, dy), on a street tile of kinds 0-7 one more draw turns a fall into the kerb away; alarm slot `+0x88(5, 2,
0x15)`; life state 1; goals replaced by a die goal; order target cleared; slot `+0x80` (2 more draws).
**Verified** (60 runs). `Person_begin_dying` 0x5DB7A0 (a dying person without goals): direction from his facing,
1 draw, die goal pushed, slot `+0x80` - **verified** (8 runs).

Past the map's edge the person leaves the tile's list without changing position. This applies to gang members
(0x6F304C), civilians (0x5D3338), police officers (0x51773C) and federal agents (0x42671C).
**Die goal** (kind 4): frame += speed, the body slides by the animation step x speed along (dx, dy); at the last
frame the first time he lies down (`fall_facing`, action 0xD, `+0xA` = 1), the second time (or when burning) he is
killed: reports (stubs), seen list told and emptied, life state 2, out of the gang / gangster / lieutenant lists
and the game's hood lists into the game list `+0x24`, off the tile (corpse flag / tile body list: stubs), goals and
queue cleared, `+0x74 +0x78 +0xBC +0xC0` = 0. The tile: flag byte `+0x08` |= 2 (slots `+0x28` / `+0x2C`
0x61F7E0 / 0x61F7F0; saved in chunk 2; the setter also counts the block's runtime `+0x76`), off `+0x20`, onto
the body list (`World::lay_body`). Civilians the same (`+0x28` &= ~0x60, report 0x43AB60 unless burning), and
they leave game lists `+0x124`, `+0x04`, `+0xE4`, `+0x104`, `+0x144` and join `+0x24` (0x5D3EA7..0x5D45CC; the
burning branch does the same with `+0x24` before `+0x04`) — before session 4 "tickgoals2" Rust dropped them from
every list, so a killed civilian was missing from the next save. Then a body marker 0x5212C0 (a 0x68-byte object,
vtable 0x77F6B0, at `+0x68`, game list `+0x2A8`; still a stub). `Hood_die` puts a 0x1D on game list `+0x2EC4`
(not saved, freed by `Week_end`); the slow half's B17 ticks only those of its hoods whose owner does not list
them any more — a dying hood is still listed until killed, and killed ones are dropped — so the list is not kept
in Rust (`TODO(verify)` a case where it ticks someone).

**Fire.** Slot `+0x90` (0x5DC080, `set_on_fire`): life state 4, a fire goal (kind 9) running in a random
direction (`rand() % 3 - 1` twice) or, inside a building, towards its street door from a random spot; counter
`+0xE` = `rand() % 100`. The fire goal runs while `+0xE` < 100 (+ speed per tick); leaving the street -> die; at
100 -> die.

**Vehicle goal** (kind 10) in `Hood_tick`: phase 1 (get in): when the door part `+0x16` of the car is open
(0x615360: part ≥ the car's part count `+0x18`, or the part's frame `+0x1C[part]` one before the end of its
animation) → phase 2 and `Entity_unlink_from_map` 0x712810 (off the tile and its body list), else ask for the door
(0x615240: `+0x20[part]` = 1); phase 3 (get out): door open → his position = the door position (0x615140: car
position + the part's offset from the sprite table `+0x940`, normalised) through slot `+4`, the goal ends; else
ask for the door. Phase 2 rides (look every 32, a plain hood at his gangster's car `+0x154`), other phases drop
the goal. The part arrays are runtime state animated by the vehicle tick (vehicles.md); not modelled yet
(counted).

**Tail goal** (kind 6, plain hoods): `Hood_tail_tick` 0x5DE7D0 / `Tail_follow` 0x5E0160 (section 11); without
the "in sight" bit the target is searched with slot `+0xBC(0x10, 0, target)`; found → the bit set and the leader
told (message 2, stub). Gangsters' tail (0x5DE910 → 0x5DE990 / 0x5DF4C0 by slot `+0xE4`, ~460 lines each) open.

**Search** (slot `+0xBC` of 0x1C / 0x1D / 0x1F, `Hood_search` 0x6F7230, `hood_goals::search`): the wanted
person when he is in the seen list; else `Hood_search_tile` 0x6F6EB0 on the own tile and the rings 1..9 (look
around order). On a street tile the wanted person is met directly or as a passenger of a truck / car; he must be
alive, not "linked" and in the line of sight; 0x1A / 0x1B / 0x1E found (reported when unseen by the gang), 0x1C /
0x1D / 0x1F one draw `rand() % 63 + intelligence > stealth`, then found — on foot only while his seen byte for
the gang is 0 (**GB6**), in a car always; others found. The first two arguments are unused: the scan goal's
`+0xBC(+8, +9, 0)` searches for nobody and never finds (**GB5**). **Verified** (192 emulator runs of 0x6F6EB0:
layouts alone / behind another / in a car / not there, all classes, life, sight, seen byte; `search_matches_the_original`).
Civilians, 0x19, 0x1A, 0x1B: 0x5E0210 (returns 0); officers 0x51A550 / 0x428AE0 (patrols.md).

**Projectiles**: [combat.md](combat.md) "Projectiles", Rust `tick::projectile` (the `Type7219` objects of list
`+0x23CC`, saved in chunk 5).

## Rust

`sim::behaviour`: `GoalKind`, `action`, `lieutenant_hour`, `advance_frame`, `pick_destination` (+ trait
`DestinationMap`, `destination_threshold`), `resident_idle_step`, `walks_run`, `stop_goal_tick`,
`stop_idle_action`, `walk_step`, `walk_move`, `city_side`, `building_enterable` (+ trait `StreetMap`), `start_goal_clears_flag`, `death_action`, `order_end_speech`,
`order_step_handler`, `order_plan_kind`, `order_end`, `order_start_crime`, `group_moves`, `group_spot`, `spots_enemy_hood`, `seen_list_add`, `SeenPerson`,
`is_enemy`, `nearest_enemy`, `look_around_order`. `sim::tick::goals`: goal kinds 5–8, 11–15, the goal start,
facing / angle helpers, line of sight (section 11). `sim::tick::people`: the class tick methods on the World
(tick.md "run_tick"); `sim::tick::order_steps`: orders.md "Step functions".

Verified with EmuTrace (`-Proj 4`, fabricated objects, fake vtables whose slots point at stubbed thunks):
- 0x606840: fake game (map size, block table with one density), `Map_tile_at` → one fake tile (kind 5, flags 0),
  street door and city side stubbed; 10 runs (seeds, map sizes 2×9 … 8×8, densities 0–255; 4, 16 and 201 draws)
  → `destination_matches_the_original`.
- 0x5D2740 on a resident with an empty goal list, phases 0, 1, 2 (6 runs; 0x609CF0 stubbed to "no street") and
  with a stop goal (4 runs: modes 0 / 1, timers 0–10, speeds 1–3) and a walk goal in one tile (4 runs, two with the
  jitter, one overshooting) → `resident_idle_matches_the_original`, `stop_goal_matches_the_original`,
  `walk_matches_the_original`.
- 0x609CF0 on a one-block map built from real tile classes (vtables 0x780AC0, 0x781600, 0x782040; 7 runs:
  door sides, street flags, street kinds, busy building, centre tile) → `building_enterable_matches_the_original`;
  0x606540 (14 runs) → `city_side_matches_the_original`.
- 0x5E0560 directly (10 runs: body set 8, variants 0 / 1 / 3, action 0x13) → `idle_anim_matches_the_original`;
  0x5D7110 on a die goal (4 runs, body sets 0, 3, 5, 12) → `die_start_matches_the_original`.
- 0x4C5D70 (3 runs: queue of 2, of 1, empty; current order types 7, 13, 30): the queue's head becomes the current
  order (FIFO), the queue shrinks, `+0x150` bit 4 cleared, `+0xB8` bit 1 set (`order_end`, `order_start_crime`
  are code-read).
- 0x702B40 with a mode-1 stop goal (5 runs: count 0, odd counts with repeated values) → `group_member_matches_the_original`.
- 0x6F66E0 (5 runs: stealth / intelligence / marked bit; 1 run with a full list → GB2) → `spotting_matches_the_original`;
  0x6F76B0 with a prepared seen list (11 runs: stances 1–4, territory, loyalty, dead and distant people; the look
  around and the bit grid stubbed) → `enemy_choice_matches_the_original`.
- 0x496DF0 on a dead lieutenant (5 runs incl. a time before the week start) → `lieutenant_hour_matches_the_original`.

## Open questions

- `TODO(verify)`: tram boarding (`+0x64` bits 8–10). (`Path_plan` 0x564060 and the quarter table: pathfinding.md, map.md.)
- The vehicle goal's door phases; the gangster tail goal (0x5DE990 / 0x5DF4C0); the hoods' slot `+0xBC` search 0x6F7230;
  `Melee_attack` 0x465330; how the message slot `+0x5C` turns a found enemy into a shoot / close combat goal; what
  sets `+0x84` bits 8–11 (marked for gang g).
- Each order handler beyond goto / return / wait / recruit; the gathering / meeting flow (0x4DC340, 0x60BAB0).
- The lieutenant's `+0x258` plans vs `+0x200` (orders.md) and how the planner fills the hourly entries (0x48FD00).
- Police / FBI behaviour (section 9).
