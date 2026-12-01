# Remaining `Entity_unlink_from_map` 0x712810 callers (helper run8misc, code-read only)

Context: tail_phase1.md has the table of all 38 call sites. This run only read the two group / vehicle callers;
nothing is ported or wired yet (`TODO(verify)` everything below).

## `Group23_regroup_home` 0x6EFA50 (fastcall, ECX = the type-0x23 group leader)
Reached only through the thunk 0x407F22, which is a **vtable entry** (data xref 0x781754; which class / slot index:
`TODO(verify)`, probably the 0x23 vtable). Steps:
1. 0x702710 on the leader (seen in tail_phase1.md as the follower init; `TODO(verify)` what it resets),
   `Entity_unlink_from_map` on the leader;
2. virtual `+4` (move to a position) with the home position `+0xCC` (6 bytes); `+0x3E` / `+0x3F` = home x / y
   (low bytes);
3. while the member count `+0x88` < 8: `operator_new(0x7C)` + `Person19_ctor`, virtual `+0xC` (init), unlink from
   the map, virtual `+4` to `+0xCC`, `+0x3E/+0x3F` = home x / y, owner `+0x70` = the leader, appended to the
   leader's members list (0x45E470 on `&member`; the list must be the one counted by `+0x88`).
No random draws in the function itself (0x702710 / the ctor not checked). Rust: `objects_week::t23_week` is
0x6F0320 and refuses to create followers ("false when followers would be created"); this function is the creator,
so porting it needs a new 0x19 object in the World (Person19 record, `child_list("members")`).

## 0x618CD0 (fastcall, ECX = a vehicle)
Thunk 0x407667, referenced from 7 vtables (0x77EAA8, 0x77F860, 0x780568, 0x780730, 0x780788, 0x780938,
0x7821F8: the vehicle classes; slot index `TODO(verify)`). When `*g_game != 0`: unlink from the map,
`Vehicle_slot0_release`, `Vehicle_slots_count_down`, then on the tile at the vehicle's `+0x12C / +0x12E` the
tile word `+0x2C` loses bits 0x40, 0x80 and 0x20 (the three stores all start from the old value, so only the last
one counts: `+0x2C &= ~0xE0`), then 0x7127B0 (`TODO(verify)`: probably the "remove" counterpart of the link
0x712810). Looks like the vehicle's "leave the world" virtual (destruction / parking away).

## Effects
`Game_tick` B2 (finished type-7 effects of list `+0x164`) and `Effect04_tick` 0x51DAB0 unlink their objects; the
World has no runtime effect objects (the step rule `tick::effect_step` is verified on its own), so nothing to wire.

## Custody
Not looked at in this run.

## Helper run8regroup (2026-10-28): ported
- **Slots.** 0x6EFA50 is slot `+0x0C` (init) of the Type23 vtable 0x781748; 0x702710 is slot `+0x0C` of the
  Person19 vtable 0x781E58 (`Person19_init`; the "0x702710 on the leader" above is the same init). 0x618CD0 is slot
  `+8` ("remove from the world") of all 7 vehicle vtables (bases 0x77EAA0, 0x77F858, 0x780560, 0x780728, 0x780780,
  0x780930, 0x7821F0 — the listed addresses are base + 8). Callers of the Type23 `+0x0C` slot: not found
  (`TODO(verify)`: the group's creation, probably new-city / scenario set-up).
- **`Person19_init` 0x702710** (`sim::regroup::person19_init`): `Civilian_init` 0x5D1FB0 (type 0x19); `+0x28 &= ~1`
  (sex 0); `Name_pick` = face pick with sex 0; `Body_reroll` (sex 0, 6 draws); per gang g: hostility via virtual
  `+0x68` (low byte) then fear via 0x5A42E0, by `GangIsAi(g)` and the difficulty byte game `+0x25BD`:
  AI or > 3: `(r&31)+0x76` / `(r&63)+0x56`; 0: `+0x46` / `+100`; 1 and 3: `+0x78` / `+0x56`; 2: `+0xB4` (byte) /
  `+0x28`; attitude = virtual `+0x78` 0x7029B0 = byte `(in area ? 0 : 20) − fear + hostility + REPORTER_SQUEAL_BASE`
  (0x902800), the area test at the position `Civilian_init` placed him; `+0x58` = 6.
- **Golden**: `tools/regroupcases.py` (EmuCall on 0x6EFA50, `Civilian_init` / face / body / set_pos / unlink /
  territory stubbed), 10 cases, `a simulator test`: rand seed after (gang loops of the leader and
  every new member), member count 8, leader and last member bytes, owner `+0x70`, type 0x19, vtable — all equal.
- **Wired**: `objects_week::t23_week` (0x6F0320) now deletes dead followers and creates the missing ones with
  `regroup::fill_members` (the same member loop); `regroup::regroup_home` is the whole 0x6EFA50 (no caller yet).
  `TODO(verify)`: the Person19 constructor defaults (copied from a follower / the first civilian), the packed actor
  bytes, `Civilian_set_pos` taken as a plain position copy, no draws in 0x6702B0 / virtual `+8` of a dead follower.
- **0x618CD0**: the tile part is `tick::vehicle::slots::leave_world` (slot 0 release, count down, destination
  `+0x12C/+0x12E` `+0x2C &= ~0xE0`); code-read only, **not wired**: every Rust vehicle deletion is
  `World::remove_object` without the slot state (police_week, resources::sell_vehicle, succession::gang_end,
  week deliveries). 0x7127B0 = tile virtual `+0x34`, `Tile_remove_body`, `List_append_unique` (list `TODO(verify)`).
- **Custody**: located, not ported. Police list `+0xB8` / FBI `+0xF8`, weekly step in 0x56D5E0 / 0x4F4340 before
  the events (crime_events.md "Arrest and custody"; rule `crime_events::custody_keeps` exists); weekly_stubs.md
  #17 is a stub because custody is not saved (Type21 has no such list) and arrests (`Hood_arrest` 0x6F8F90,
  `Detective_arrest_at_tile` 0x748C20) are not modelled in the World.
