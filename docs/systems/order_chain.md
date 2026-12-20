# Bribe / intimidate of a resident, witnesses, schedule cleanup (`sim::tick::order_chain`)

Helper "ordchain" (session 7). Rust: `crates/sim/src/tick/order_chain.rs`, wired in `tick::order_business`
(bribe 0x4D0060, intimidate 0x4D1200 and their acts) and `order_run::schedule_cleanup` (0x494D50).

## The meeting (class-0x10 target of bribe 17 / intimidate 19)

Both steps have the same class-0x10 branch (code-read 0x4D0060 / 0x4D1200, disassembly for the hidden `this`):

- **Phase 0** (squad ready): the gangster's old marker `+0x68` loses him (slot `+4` 0x5219D0); a new arrest marker
  (`ArrestMarker_ctor` 0x5212C0, appended to game list `+0x2A8`) becomes his `+0x68`; `ArrestMarker_place` 0x5214F0
  at the target's position `+4` (spot position, free-spot search 0x608B00, serial = global 0x79D000++); then
  **0x5DD870(marker, gangster)** on the target: his old marker loses him and is marked done (0x521E00), `+0x68` =
  marker, he joins its people list (slot `+8`), takes the marker's next spot (`Spot_next` 0x60BAB0 on the marker's
  iterator `+4`), his goals are cleared (0x564F50), his order's phase bits are cleared (`& 0xFFFF83FF`), a watch goal
  (0x565790(0, 12000, gangster)) and in front of it the run there (`Path_plan` 0x564060(pos, spot, 1, 0)), slot
  `+0x80`. Then the gangster's slot `+0x100` (0x4DD3A0: himself and every member of `+0x114`) = **0x462B10(marker
  spot, 0, 0, 0)**: an order object if none (0x568670), the next spot, `Path_plan(spot -> own pos)` and in front of
  it `Path_plan(own pos -> spot)` (walk there and back; no watch goal since the target argument is 0), slot `+0x80`.
  Phase 1.
- **Phase 1** (squad ready, else stop-wait): if the marker is not done (`+0x1C`), the target exists and lives
  (`+0x24 & 0x38000000` clear): when the target has an order and his head goal is a watch goal (kind 12, i.e. he
  arrived), the act runs (bribe 0x4DD6A0 / intimidate 0x4DE030): bribe failure → speech without draws + report
  0x481290, success → speech with `rand() % 3`, phase 4; intimidate → speech with `rand() & 3` and `rand() % 3`
  (2 draws) either way, phase 4 on success; then flag bit 0 (done). In every case the gangster and each member get
  a watch goal 0x565790(0, 0xA6, target) at the front (no slot `+0x80`). Otherwise (marker done / target gone):
  speech with `rand() & 1`, bribe also reports, next order.

## Witnesses in the acts

- `+0x64` bit 16 of a person = witness of some crime event (set by 0x723AC0, cleared by 0x723BB0).
- **Bribe 0x4DD6A0**, class 0x10: no witness → hostility × 80 %, fear × 110 % (as officials); witness → the event
  holding him (police object game `+0x29C` list `+0xF8` 0x579470, else FBI object `+0x2A0` list `+0x138` 0x4F8620)
  loses him (0x723BB0) if `0x724D50(g)`: one of its perpetrators (`+0x10`, count `+0xC`) has `+0x84 & 0x1F == g`.
- **Intimidate 0x4DE030**, class 0x10: no witness → fear +10; witness → the lookups get **the gangster** (`PUSH EDI`
  at 0x4DE287 / 0x4DE29D, EDI = `this`) instead of the witness (ESI), so the event is normally not found and
  nothing happens (BUGS.md GO5; `PeopleOptions::fix_go5` looks up the witness). Success either way.
- `CrimeEvent_remove_witness` 0x723BB0: first matching slot removed (later slots move up, memcpy of the fixed
  6-slot array), count −1, evidence `+0x24` += evidence / −5, person `+0x64` bit 16 cleared, then 0x5DDD50 clears
  bits 13–15.
- **Verified** (EmuCall `-Proj 5`, fabricated objects): 0x723BB0 3 cases, 0x724D50 4 cases, 0x579470 3 cases,
  0x4F8620 1 case (`order_chain::tests::witness_chain_matches_the_original`).

## Extort / intimidate owner call

`Tile_set_owner` 0x526570 is called as `+0xB4(gang, x)` (extort 0x4DD9C0: x = gangster `+0xC0`; intimidate: 0).
The function ends `RET 8` but never reads `[ESP+0x24]`: the second argument is unused.

## `Lieutenant_schedule_cleanup` 0x494D50 (whole function)

`this` = the lieutenant (ECX kept at `[EBP-0x10]`; the decompiler calls it `local_14` and wrongly drops the
re-placement loop 0x4954D7..0x4956DB as unreachable because it does not see 0x4A1AC0 fill the local list).

1. Slots (0x18 bytes): person alive (`+0x24 & 0x38000000` clear) and arrested (`+0x84 & 0x80`) → `+0x280` = 1,
   slot emptied. Person dead / replaced → `Game_object_by_id(+0x40)` into the slot; if that one is dead or arrested
   too: a 0x1D leaves his gangster's (`+0xBC`) `+0x114` list, goes on the graveyard list game `+0x1C4` (0x45C670,
   add-unique), `+0x17A` = 1, slot emptied. Live slots are counted.
2. Plans of `+0x258`: invalid (0x567490) → removed from every hourly entry, unlinked (0x4A1DC0), deleted.
3. Only if fewer slots are live than exist: none live → the schedule is freed (count 0). Else a second plan pass:
   invalid → as 2; valid and not started (`+0x54` = 0) → all its hourly entries cleared; if it had any: manpower
   `+0x11` > live → if crime.txt minimum (`+0x16FC + type × 0x20`) > live it is left out, else `+0x11` = live; it
   joins a local list (0x4A1AC0). Started, `+0x50` = 0 and no live slot has it as current plan `+8` → its entries
   cleared, `+0x50` = 1.
4. New array of the live slots in order (person, `+8`, `+0xC`, `+0xE` position, `+0x14`, hours copied); the
   local list sorted by 0x4A1FB0 with comparator **0x493AE0** (more men first, then more hours `+0x5C`, then the
   smaller `+0x64`); then for each hour h, each slot s whose entry h is empty: the first list plan with
   `s + men <= slots` is written to slots s..s+men−1, hours h..h+`+0x5C`−1 (without checking those entries); an hour
   past the last undoes it (entries equal to the plan cleared) and the next plan is tried; a placed plan leaves the
   list. Stops when the list is empty.

Rust: person pass + plan pass in `order_run::schedule_cleanup` (sets `World::lieutenant_week_flags` and returns `(+0x17A, +0x280)`; on the model's plan list
`+0x200`, which stands for the `+0x258` copies), steps 3–4 in `order_chain::cleanup_rest` (pure; unit tests).
`TODO(verify)`: an emulator golden of the whole function (needs the operator_new'd slot array and list nodes);
slots made by `order_run::start_week` without a person now trigger the compaction on the first reschedule.

## Goldens, the `+0x258` copies, the gangsters' message stack 

- **Verified** (EmuCall `-Proj 5`, fabricated lieutenant, slot array, plan list; `tools/cleanupcases.py`,
  `a simulator test`): 0x494D50 from the arrested / empty slots on (manpower cut, crime minimum,
  dropped `+0x50`, compaction, sorted re-placement with random pivots, "no live slot" → count 0): 17 cases (7 of
  them with sorts), all match `order_chain::cleanup_rest` incl. the rand seed. Not covered: the dead-person branch
  (`Game_object_by_id`, a 0x1D leaving `+0x114`) and invalid plans (vtable delete).
- **Comparator 0x493AE0** is fastcall: ECX = the pivot's list node, EDX = the other node (`+0` = the plan), one
  unused stack argument (`RET 4`); `+0x11` compared unsigned, `+0x5C` / `+0x64` signed. 10 cases match
  `cmp_cleanup` (EmuCall now takes `X<REG>:<hex>` register arguments and `R[ptr]+off` reads).
- **`+0x258` vs `+0x200`**: 0x48FF60 deletes the old `+0x258` copies, then for every plan of `+0x200`: type 5 is
  handed on at once (0x4C8BB0); every other plan gets a new 0x74-byte copy (vtable 0x77EA04, base ctor 0x566900, head
  copied by `Order_copy` 0x567220, `+0x50` and `+0x58..+0x6C` copied, `+0x54` = 0, `+0x70` = 1) appended to `+0x258`; a plan
  without flag bit 0x200 (`+0xC`) then leaves `+0x200`. So the cleanup's deletion of an invalid plan and its
  manpower cut `+0x11` / `+0x50` touch only the week's copy: a repeating plan (bit 0x200) keeps its original
  manpower in `+0x200` for the next week. The Rust model runs the week on `plans_a` (`+0x200`) itself, so a cut or
  a deleted repeating plan carries over (`TODO(verify)` / port difference; `plans_b` is loaded from saves but not
  used by the schedule: a mid-week save's slot entries name `+0x258` copies).
- **Gangsters' message stack `+0x158`** (0x1C / 0x1F): header {head, count}, 8-byte nodes {record, next};
  `0x4C9A20` = slot `+0x60(from, code)`: not to himself, only alive → a new 8-byte record (from, code) pushed on
  the front (0x514AF0). `Gangster_deliver_queue` 0x4C99D0 = slot `+0x58`: alive at the start → pop the front
  (0x514AB0, so the newest first) and call slot `+0x5C(from, code)`, free, until empty (no alive re-check).
  Other users: `Gangster_week` 0x4C3AA0, 0x4C3900 and 0x4E05D0 free the list (PtrList_free 0x401D9D); 0x4D8190
  frees it and copies another gangster's (0x514950); 0x4D9E10 calls 0x514990 on it; 0x4DB5E0 runs
  PtrList_drop_dead (0x514B80) on it: the record's `from` (+0) is checked (dead → record freed, replaced → the
  successor by id, no alive check); not a bug (run 11, EmuCall golden, `fix_refs_people::gangster_msgs_week_fix`). Rust: `Markers::gangster_msgs` (not
  saved), filled by `squad_enter::post_message`, emptied by `messages::deliver_pending`; the weekly free and the
  copies are not modelled.

## The week copies drive the schedule 

- The port difference above is fixed: `plans::world::make_week_copies` does 0x48FF60's copy loop (old `plans_b`
  and its links dropped; every `plans_a` plan but type 5 copied with the same id `+0x68`, `+0x54` = 0, links
  `plans_b.head` / `+0x58` / `+0x6C` copied; plans without `+0xC & 0x200` leave `plans_a`). `order_run::start_week`
  and `start_plans` call it first; the check layout (`+0x70` = 1 on the copies), `start_plan`, `reschedule`,
  `schedule_cleanup` (invalid → `remove_week_copy`, the cut), `Lieutenant_order_done` (walks `+0x258` only) and
  the AI arming danger (`gang_ai_arm`, the slot hours) use `plans_b`.
- Saves: `+0x258` is in the 0x1F record (`Type1F::plans_b`) and its refs are 2 × `Opt` per plan (`+0x58`, `+0x6C`;
  no head reference, 0x499070 / 0x430470), so `plans_b.head` is a model link that a save drops; a copy loaded from a
  save has no target, as in the original (run 50 c3 emulator case `ld`: after `Game_load` of an emulated mid-week
  save every `+0x258` copy's `+0x1C` / `+0x58` is 0, kinds 6 / 9 / 2 too).
- Bit 0x200 (`plans::flag::REPEAT`, the card's `+0x2DB7` record) is the repeat bit of the week start: run 50 c3
  decompile, `Order_from_card` 0x5B8DC0 sets it from `+0x2DB7` only, and `Org_jobcard_open` 0x5B1D70 enables
  `+0x2DB7` only on Collect protection / Guard business / Patrol (classes 4 / 8 / 9); bit 4 (`+0x2DB6`) only on
  Smash up / Torch / Bomb. Bit 4 (`plans::flag::PRIVATE`) selects private action
  inside the building rather than the public street action (`order_steps3::attack_step`,
  0x4D3290 / 0x4D3AB0 / 0x4D2950). See the [card records](ui.md#job-card-overlay-run-25-piece-j).
  The other lieutenants' money in the check (`view`) is read from `+0x200` as
  `Lieutenant_check_plans` 0x4917D0 does; the week start (0x48FF60, schedule 0x493230) has no money test. Type 5
  (0x4C9820) is dropped.
- Test: `crates/sim/tests/plan_week_copies.rs` (cut only on the copy, `+0x200` keeps 3 men; save round trip of
  both lists; a second week start re-copies the repeating plan with its original manpower).
- Gangsters' message stack `+0x158`: `crates/sim/tests/gangster_msgs.rs` posts two raid messages (code 0x16, one
  to himself is dropped) and delivers them: newest first (F.B.I. raid from the hood logged before the police raid),
  the stack is emptied (code-read semantics; no emulator golden).
