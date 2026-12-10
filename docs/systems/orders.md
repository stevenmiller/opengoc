# Orders

Status: **structure decoded, partly checked against the saves**; the scheduling of a lieutenant's week and most
order behaviours are outlined only. Rust: `sim::orders` (`crates/sim/src/orders.rs`); save test
`orders_in_saves` in `crates/sim/tests/hoods_saves.rs`. Hoods themselves: [hoods.md](hoods.md).

## Order types

An order's type is an index into `crime.txt` (61 records at game `+0x16F8 + 0x20 × type`, formats/tables.md):
the record gives the order time (`+0x00`, 12000 = all week), manpower / max manpower, suspicion, sentence,
investigation, risks, AI priority and the in-game name (the crime string, printed by 0x561450). Rust:
`orders::OrderType` (names from the file's `# type` column).

| # | Type | # | Type | # | Type |
|---|------|---|------|---|------|
| 0 | goto | 15 | recruit | 30 | wait |
| 1 | guard business | 16 | return to base | 31 | export |
| 2 | own business | 17 | bribe | 32 | escort prisoner |
| 3 | kill (type) | 18 | extort | 33 | investigate |
| 4 | stand | 19 | intimidate | 34 | remove body |
| 5 | adjust protection | 20 | kidnap | 35 | escort to court |
| 6 | buy premises | 21 | raid | 36 | audit |
| 7 | collect protection | 22 | spy | 37 | evade tax |
| 8 | donate | 23 | ambush | 38 | employ police |
| 9 | set up business | 24 | assault | 39 | go straight |
| 10 | set up meeting | 25 | bomb | 40 | run for office |
| 11 | rendezvous with spy | 26 | kill | 41 | bribe officials |
| 12 | explore | 27 | smash up | 42 | go back to crime |
| 13 | lie low | 28 | torch | 43 | drop out of running |
| 14 | patrol | 29 | tail | 44–60 | run an illegal business (antiques … fencing) |

Police, FBI and court staff use the same order objects (escort, investigate, remove body …).

## The order object

An order is the 0x70-byte object the save calls a **route** (ctor 0x568670, vtable 0x77FC14, loader 0x566C60):
an order head followed by the list of **goals** (save "steps": stand, walk, shoot, die, flee, tail, scan, throw,
fire, vehicle, close combat … — debug panel 0x719F90) that the person executes to carry it out.

| Offset | Meaning | Source |
|--------|---------|--------|
| `+0x04`, `+0x06` | `i16` `TODO(verify)` | |
| `+0x08` | `i16` timer: ticks left at the current place; reloaded from `crime.txt` order time, lowered by the byte game `+0x16D8` per tick | recruit 0x4CF0A0 |
| `+0x0C` | flag word, below | |
| `+0x10` | order type | 0x4CF0A0, 0x4BEF30, 0x48E140, debug |
| `+0x11` | manpower (number of hoods) | 0x48E140, 0x4917D0 |
| `+0x12` | `u8` `TODO(verify)` | |
| `+0x14` | target position (`Pos`: x, y, sub-tile bytes) | debug "at %d %d" |
| `+0x1C` | target object (pointer; saved as id) | 0x568E80, debug |
| `+0x20` | counter (recruit: people found; buy premises / donate / set up business / bribe: money committed) | 0x4CF0A0, 0x4917D0 |
| `+0x28`, `+0x38` | bit grids (blocks still to work, `TODO(verify)` which) | |
| `+0x4A` | second position `TODO(verify)` | |
| `+0x58` | number of goals | debug "%i Goals" |

Flag word `+0x0C` (`orders::OrderFlags`; the save stores it as two bytes whose bits 0x566C60 puts back in the
order 4, 0, 1, 2, 5, 3, 6, 7 / 8, 9, 10–14, 15):

| Bits | Meaning |
|------|---------|
| 0 | set with phase 5 when the order cannot be done (recruit: no path); `TODO(verify)` "ended" |
| 5 | report the result in the weekly report (0x6D9CA0 → report 0x437DC0, gang 0x6DE6D0) |
| 8 | `TODO(verify)` (the recruit order waits in phase 1 while it is set) |
| 10–14 | phase. Recruit order: 0 choose a block / building (0x4D8950) and set off; 1 walking (on arrival check the building: kinds 1–10, not held by another gang's boss or gangster; else mark the block done and back to 0); 2 arrived → 3; 3 recruit (hoods.md) → 4; 4 wait for the timer, then mark the block done (0x411EC0) and back to 0; 5 failed |

Phases seen in the shipped saves (test `orders_in_saves`): current orders mostly in phase 0 or 1 (goto 849 ×
phase 0), extort up to phase 3, buy premises in phase 4; every stored type is < 61.

## Where orders are kept

| Holder | Field | Contents |
|--------|-------|----------|
| any person | `+0x54` | the order being carried out (the current order) |
| hood (all classes) | `+0x88` | queued orders (route list; `+0x04` head, next `+0x68`, prev `+0x6C`, count `+0x0C`) |
| accountant 0x1A | `+0xFC` | his **finished** orders (queued ones are in `+0x88`; `sim::tick::accountant_orders`) |
| lieutenant 0x1F | `+0x200` | the **plans**: the orders the player / AI gave him for the week (0x74-byte objects, vtable 0x77EA04: order head at `+4`, `+0x50..+0x68` six `u32`, `+0x58` a person, `+0x6C` assigned schedule slot) |
| lieutenant 0x1F | `+0x258` | the **week copies** of the plans (0x48FF60, every plan but type 5; the schedule, the cleanup 0x494D50 and `Lieutenant_order_done` work on them; saved without a head reference); see order_chain.md "plancopies" |
| lieutenant 0x1F | `+0x248` (count `+0x240`) | schedule: per group of hoods, 24 hourly entries (order per hour), a person, a byte and a position (`Type1FSlot`) |
| hood | `+0x84` bits 12–16 | "selected for in-week order" |
| gangster/lieutenant | `+0x150` bits 2–3 | 0 normal order, 1 in-week order, 2 going to a meeting, 3 at a meeting |

In the shipped saves the plans are all in phase 0 (`plan_a`: own business, buy premises, collect protection, set
up business, explore, recruit, extort); no `+0x258` plan is present.

## Giving orders: the plan check (`Lieutenant_check_plans` 0x4917D0) — code-read

Called by the lieutenant week; result stored in `+0x174`. It totals the lieutenant's manpower
(`+0x184 + +0x188 + +0x18C + +0x190 + +0x194`), zeroes `+0x19C`, `+0x27C`, and adds up the money of the other
lieutenants' plans of types 6, 8, 9, 17 (buy premises, donate, set up business, bribe: `+0x20`). Then for each
own plan (sorted, 0x4A1F30 / 0x4A1FB0):

| Check | Fails with |
|-------|-----------|
| money of plans 6 / 8 / 9 / 17 so far (`+0x27C`) > gang cash `+0x514` | −7 |
| ambush / kill (23 / 26), human gang only: manpower `+0x11` > the lieutenant's manpower | −12 |
| bomb (25): `+0x19C + 1` > `+0x198` | −6 |
| a plan with manpower `+0x11` = 0 | −2 |
| travel / work time (0x499C90 → 0x5679E0 from the lieutenant's position `+0x250`) negative | that value |
| time > the week (game `+0x86E8`) | −1 |
| plan grouping 0x48FD00 fails | −4 |

Plans that pass are grouped into schedule slots (0x58-byte groups with the largest manpower of their plans) and
the hourly times are spread over the week (`game[+0x86E8] × t / total`). Ported in `sim::plans::check`; golden test
`a simulator test` (tools/plancases.py, 23 check + 7 shrink emulator cases, all match). Note for emulator oracles: the original's
`__ftol` 0x76B32C sets the x87 rounding to chop, but the p-code FISTP rounds to nearest — `Pos_distance` 0x60ACF0
came out 1 too high in 10 cases until EmuCases got its `ftol` option (truncate ST0 before the FISTP). `TODO(verify)` the details of the
schedule and of how a hood picks up its order each hour (the per-tick update of 0x1C/0x1F, vtable `+0x38`, is
decoded with the tick simulation).

## Shrinking an area order (`Lieutenant_shrink_area` 0x492E80) — emulator-verified

When a new area order (collect protection 7, explore 12, recruit 15, extort 18, intimidate 19) fails the check with
−1 / −2, the job card (0x5B9C00, network 0x682450) runs 0x492E80 on the plan to find how much of the area would
fit, puts that area on the card for the player, and still takes the plan back (0x48FAE0, answer 0x5BBEE0 with the
code: −10 = a smaller area fits, −2 = none). `sim::plans::shrink_area`:

- cells are blocks; `n` blocks are kept with `BitGrid_keep_near` 0x413A50 around the lieutenant's block
  (`+0x250` / 5, as the last check left it): repeatedly the bounding-box edge (0x4131B0) farthest from that block
  loses its first cell;
- binary search: lo = 0, hi = blocks, m = hi / 2; each try keeps `m` blocks (of the full set after a pass, of the
  last try after a failure) and runs the full plan check; failure → hi = m, pass → lo = m; then m = 0 → one block,
  else m, m − 1, … until a try passes. The area is left at the last try;
- tile areas (15, 18, 19) are searched as blocks and turned back into tiles with 0x412BE0 (growing: all 25 tiles
  of a kept block) and'ed (0x412320) with the original tiles.

Golden: 7 `shrink` cases in plan_cases (collect, tile areas, a second plan, an expanded 2-man plan). `TODO(verify)`:
a 2-man recruit tile area (expansion + shrink) ran > 25 min in the emulator
without finishing, and an explore case crashed the harness (call through a null vtable) — not compared.

The AI (0x6D46B2) calls it on its job's order head instead of the plan (the plan has a deep copy, 0x567220), so the
searches change nothing the check sees (bug GO3, code-read).

## The week end — code-read

- **Every hood** (`HoodBase_week` 0x460300) deletes its current order `+0x54` and its queued orders `+0x88`:
  orders do not carry over to the next week. The accountant (0x4BEF30) first reports his orders
  (`0x6D9CA0(order, result, hood)`, only orders with flag bit 5): queued goto (0) / lie low (13) → 1, queued
  audit (36) → 1 in phase 3 else 0, other queued types not at all; the current order → 1 if it is an audit in
  phase 3, else 2 (`TODO(verify)` what 0 / 1 / 2 mean in the report).
- **Lieutenant plans persist** from week to week. 0x48E140 drops a plan when its person `+0x58` has died
  (looked up by id) and, for block orders — collect protection (7), patrol (14), extort (18), and recruit (15) /
  intimidate (19) without a target object — when its block grid is empty or its manpower `+0x11` exceeds the
  squad (`+0x1A0` count) + 1 (`orders::plan_kept`). Then, while the plan check returns a negative value and
  plans remain, the **last** plan is dropped.
- The gangsters that carried out the orders return to plain hoods (hoods.md, "Week end").
- `Gang_week_update` (gang_week.md) frees the gang's own order lists and the paths `+0x17C`.

## Step functions (per tick) — `sim::tick::order_steps`

A gangster (0x1C) with a current order and an empty goal list runs the order type's step function from
`Hood1C_tick` 0x4C3DD0 (table in behaviour.md section 6). Player-orderable kinds with handlers are dispatched in Rust;
reserved kinds 3, 4, 5, 10, 11, 22 and 32+ go through `Gangster_next_order` 0x4C5D70, not a missing action. They share
one frame (read from the code; the
decompiler loses many `return`s, so the flow below follows the disassembly pattern `TODO(verify)` in the emulator):

- flag bit 0 (done) → `Gangster_next_order` 0x4C5D70 (plan orders: become wait 0x1E, see `order_done`);
- phase 0: `Gangster_squad_ready` 0x4C5F70 (slot `+0xD0`: every squad hood with an order other than 4 waits in a
  mode-1 stop goal, or a tail goal whose head is one, or an idle watch / close-combat goal) — not ready → push a
  mode-1 stop goal and wait; ready → the target (building → `Pos_street_spot`), `Gangster_walk_to_target`
  0x4C5810 (car `+0x154` and `Detective_go`'s drive test, `patrol::point::drives`: target > 0x708 sub-units
  from the car unless a building near him, or across the river → slot `+0xE8` drive, `Gangster_drive` below; else
  a path, slot `+0xC8` copies the order to the squad, slot `+0x80`), phase 1;
- phase 1: ready → `Gangster_walk_squad` 0x4C56E0(−1) (every squad hood paths to the target), slot
  `+0x8C(x, y, 0xB, 3, 0)`, phase 2 (or done, by 0x609F40 `TODO(verify)`);
- phase 2: ready → done.

| Type | Function | Rust | Outline |
|------|----------|------|---------|
| 0 goto | 0x4CB870 | yes | Walks to its target; bit-8 flee/stand orders use the original block-walk helper. |
| 13 lie low | 0x4CEB50 | yes | Return-to-base code without the `+0x84` bit-23 spread. |
| 16 return to base | 0x4CED60 | yes | At the target tile phase 2 completes at once; `+0x84` bit 23 uses 0x60B040(25). |
| 30 wait | 0x4CB0C0 | yes | Nearby spot, then a stop (full order time or the short bit-15 wait); lieutenant `+0x179`, queue handling. |
| 14 patrol, 23 ambush | 0x4CEF70, 0x4D2840 | yes | Area point selection, squad walking / driving, wait order and crime report are wired. |
| 29 tail | 0x4D4460 | yes | Tail-goal phases, follow / lost-sight state and squad copy are wired (`tick::tail`). |
| 1 guard, 2 own business, 6 buy premises, 8 donate, 9 set up business | 0x4CBD00, 0x4CC070, 0x4CC470, 0x4CE040, 0x4CCEF0 | yes | Step handlers are wired; building actions and reports are in `tick::order_steps2/3/4`, `order_business` and `order_report`. |
| 7 collect protection, 18 extort | 0x4CD730, 0x4D0B10 | yes | Area pick, building visits, action and report paths are wired (`tick::order_business`, `order_report`). |
| 12 explore | 0x4CE760 | yes | Emulator golden `run24_explore`; see `tick/order_explore.rs`. |
| 17 bribe, 19 intimidate, 20 kidnap, 24 assault, 26 kill | 0x4D0060, 0x4D1200, 0x4D45B0, 0x4D6060, 0x4D6E40 | yes | Step handlers are wired (`tick::order_business`, `order_fight`, `order_steps4`). Some secondary report / message effects remain partial. |
| 21 raid, 25 bomb, 27 smash up, 28 torch | 0x4D2250, 0x4D2950, 0x4D3290, 0x4D3AB0 | yes | Step handlers and building attacks are wired (`tick::order_steps3`, `building_attack`). |
| 31 export | 0x4CB340 | yes | Goods ledger, vehicle dispatch, unloading and drive integration are wired (`goods_delivery`, `tick::order_steps4`). |
| 15 recruit | 0x4CF0A0 | yes | See `tick::order_steps4::recruit_step` and `hoods.md`. |

Without a current order (mode 0; the mode bits of `+0x150` are not saved): `Gangster_next_order` pops the queue
`+0x88`; an empty queue sends him back to base (order 0x10 to his home tile or the gang's HQ spot 0x6E1350 —
in Rust the gang's `+0x2D0`), unless `+0x84` bit 7, or (in a lieutenant's group) asks for a reschedule.

## Accountant / lawyer orders — code-read, ported (`sim::tick::accountant_orders`)

Lists (from the disassembly, the decompiler loses `ECX`): the accountant's orders are **queued in `+0x88`** like
a gangster's; a finished current order is **appended to `+0xFC`** (`OrderQueue_append` 0x568FE0, goals deleted) —
`+0xFC` is the record of done orders that the week end reports (0x4BEF30 → 0x6D9CA0), not a second queue.

- `Hood1A_tick` 0x4BF5D0 (order part): life state other than 0 / 4 → `HoodBase_tick`; no order →
  `Accountant_next_order`, then (in a gang, away from his home tile `+0x3E/+0x3F`, not `+0x84` bit 7) a return
  order 0x10 to his home tile; with goals: car goal (kind 10) stub, else `HoodBase_tick`; without goals: goto
  (x = −1 → deleted) / lie low / return: phase 0 → phase 1 + `Accountant_go` 0x4BFE00 (return with `+0x84` bit 23:
  0x60B040(25) first), phase 1 → done, done → next order; audit → 0x4C0780; any other type → next order.
- `Accountant_give_order` 0x4C0390 (`this` = accountant, order head, out "duplicate"): duplicate = an equal order
  (`OrderHead_equal` 0x5671B0: `+0x20`, place `+0x14`, target `+0x1C`, `+0x24`, type, grid `+0x28`) is queued
  already (it is queued again anyway); sets flag bit 5 on the given head; goto (0) as given; lie low (13) to the
  gang's `+0x2D6` place; return (16) to the HQ `+0x2D0`; audit (36): timer `+0x08` = `crime.txt` time; other types
  refused (0). A copy (0x568810) is appended to `+0x88` and `+0x10C` = the week length.
- `Accountant_next_order` 0x4C00A0: reports the finished plan order (bits 5 + 1, `+0x84 & 0x1F` ≠ 0xF, and
  `Order_far_enough` 0x568380 — a per-type phase threshold, `accountant_orders::far_enough`: 0x481860), appends it to `+0xFC`,
  pops `+0x88` (0x5691A0), starts a crime event for a plan order (0x481670), slot `+0x80`.
- Audit step 0x4C0780 (disassembly, run 30): phase 0 — target `+0x1C` must be a lieutenant / gangster (`+0xA` =
  0x1F / 0x1C), else done; the order's place is reset (`Pos_ctor` 0x606340: (−1, −1, 0x30, 0x30)) and set to his
  home tile (`+0x3E`, `+0x3F`), phase 1; a building place (`Pos_is_building` 0x6064C0: tile virtual `+0x20` in
  1..=11) goes through `Pos_street_spot` 0x607530(gang) for the trip; `Accountant_go` 0x4BFE00; the place
  (home, 0x30 / 0x30) is put back. Phase 1 — `Pos_street_tile_near` 0x609F40(place, gang `+0x84 & 0x1F`) fails →
  done; passes → `Path_straight` 0x565120(his position, place, run bit 4, 1) into the order's goal list, slot
  `+0x80`, phase 2. Phase 2 — the tile at the place (`Map_tile_at` 0x664D50, virtual `+0x20`, a linked part
  answers its anchor's kind) must be of kind 3, 9 or 2, else done; phase 3, `+0xF4` = the target; for the local
  gang (`g_game +0x210`) speech 0xE "Books". Phase 3 — timer `+8` −= game speed `+0x16D8` until ≤ 0, then done.
  Done in phase 3 → stop goal (0x565C30(1, 0)) and slot `+0x80` — again each time the goals run out, so a finished
  audit stays the current order (until a new order / the week end); otherwise 0x4C00A0.
- Rust (`tick::accountant_orders::audit_step`): emulator golden `a simulator test` (124 cases
  on save A, `tools/auditcase.py`, all equal: phases 0–3, done bits, seeds, goals, `+0xF4`);
  `audit_order_saves::running_audit_sets_target`: a given Audit order sets `+0xF4` after 365 ticks. `Accountant_go`
  now applies the native car-distance / river gate (`point::drives`) and, when selected, builds the door walk and vehicle
  goal through the shared `Lawyer_drive` builder. Stubs remain in vehicle drive-plan execution and the crime report / event.
- `Accountant_clear_orders` 0x4C0E00 (`accountant_orders::clear_orders`; the Audit card's Edit Order, 0x5BA630):
  `OrderList_clear` of `+0x88`, the current order `+0x54` deleted, `OrderList_clear` of `+0xFC`, `+0x10C` = 0.
- Lawyer (`Hood1B_tick` 0x75E0E0): return / lie-low (0, 13, 16), employ police (38; 0x75FFF0), go straight
  (39; 0x761CC0), run for office (40), bribe officials (41; 0x75F940), go back to crime (42), and drop out (43)
  are dispatched in `tick::lawyer_orders`. A successful attorney-case bribe reveals witnesses / jurors by setting their
  one-based case-gang marker (0x7250F0 / 0x5DDCD0 / 0x5A4870; `lawyer_orders.md`).

## Open questions

- `TODO(verify)`: `+0x04`, `+0x06`, `+0x12`, `+0x24`, `+0x48`, `+0x49` of the order head; bit 0 / bit 8 / bit 15
  meanings; the second plan list `+0x258`; the six `u32` of a plan; how the player's planner screen fills
  `+0x200` (UI); the AI's order choice (the no-orders-allocated log line at 0x6D46B2).
- Which order types are block-based vs location-based for the order-time constants (Constants lines
  162–164: 140 / 1500 / 96 ticks) — not yet traced.

## `Gangster_drive` 0x4C5940 (slot `+0xE8` of 0x1C / 0x1F) — verified (run 9, helper run9_drive)

Rust `tick::gangster_drive::drive(p, w, r, place)`. Callers: `Gangster_walk_to_target` 0x4C5810 (order target),
the patrol step 0x4CEF70 (with a car always, no distance test), the export step 0x4CB340 phase 1 (the delivery
vehicle just made his car `+0x154`) and `Tail_walk_to` 0x5E03A0 (car and more than 10 tiles). The same code as
`Detective_drive` 0x744B60 with car `+0x154`, squad `+0x114` and the place as an argument:

- `Person_in_car` 0x5DDD60 (slot `+0xA4`): his car (slot `+0xE4` `Gangster_car` 0x4E23F0 = `+0x154`) goes to the
  place, `Vehicle_go_to` 0x617010 (`police_car::send_car`);
- else he, then each hood of `+0x114` in list order (no life test; a hood without an order gets `Order_ctor`):
  goals cleared, a vehicle goal (kind 10, phase 1, `+8` = the LEADER's car, `+0x10` = place, `+0x16` =
  `Vehicle_pick_door` 0x615410 for the LEADER's position — the cursor `+0x24` moves on for every person), pushed;
  the walk to that door (0x615140) planned in front (`Path_plan` 0x564060, run 0, look 0); the goal before the
  vehicle goal gets bit 0 of `+4`; slot `+0x80`.

Boarding / riding / getting out are the vehicle goals of `Hood1C_tick` (`hood_goals::gangster_vehicle_tick`) and
`Hood_tick` (`hood_vehicle_tick`); `gangster_drive_saves` runs the whole trip on save A (a squad of two
hoods, a car of the lieutenant's list `+0x220` marked owned). Golden: `tools/drivecases.py`,
`a simulator test` (EmuSteps on the loaded save; the sprite table is not loaded in the
emulator, so both sides run with door offsets 0). The other classes' slot `+0xE8` is 0x5E0350 (a path to the
place, no car). Open: slot `+0xEC` `Gangster_leave_car` 0x4E2400 (`Person_leave_car_goal` 0x5E0780, the car's vt
`+0x40`) is still only counted in `tick::tail`; detectives / FBI leaders in a tail goal (`Tail_walk_to` with a
car) still hit a stub for their `+0xE8`.
