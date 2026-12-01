# Squad entering a building, tile alarm, sidestep 

Rust: `sim::tick::squad_enter` (`enter`, `alarm_tile`, `post_message`, `sound_burst`), wired into
`order_business`, `order_steps`, `order_steps2`, `order_fight`; the sound bursts live in `World::sound_bursts`
and are ticked in the slow half (B3). Status: code-read from the disassembly; the sound burst ctor is verified
(4 EmuCall cases, `squad_enter::tests::sound_burst_golden`); the fight itself is not emulated (needs a whole map).

## `Squad_enter_building` 0x665A90 (map method; `this` = the map, args leader, order position `+0x14`)

Called in the phase after the arrival of every order that goes into a building (extort, collect, bribe,
intimidate, buy, assault / kill of a civilian, assault of a person in a building on my tile).

```
tile = map tile at pos (null when off the map: the original would crash)
g = leader +0x84 & 0x1F
if g != 0xF and tile.slot+0x58(g) (the tile's controller is a hood of gang g): return
spots = [pos]; base = 0x69
if tile.slot+0x20 (kind) == 2: spots += [tile +0x56]; base = (+0x54 == 10) ? 0x7D : 0x73
violent = order type in {0x14, 0x15, 0x18, 0x19, 0x1A, 0x1B, 0x1C}   (only when the leader has an order)
attackers (List_add_unique 0x45C670): the leader (only with an order; no alive check), then every living
  hood of +0x114; best = max stealth +0xB0 of them (the leader's only with an order)
base -= best - 0x20
thr = len(spots)                 (stack slot reused as the hostility threshold below)
defenders (List_add_unique 0x434660), for each spot, the tile list +0x20 head to tail:
  0x11 / 0x13: violent, alive, no partner +0x88
  0x12 / 0x14: violent: himself if alive, every alive member (+0x98 / +0x94)
  0x1C / 0x1F of another gang: hostile = gang +0x74 null ? attitude(g) > 200
                                : thr = by stance gang[+0x4BB + g]: 0 240, 1 200, 2 (bit (leader x/5, y/5) of
                                  gang +0x54C) ? 50 : 200, 3 50, 4 0, other: unchanged; attitude(g) > thr
        violent or hostile: himself if alive, every alive hood of +0x114
  0x1D of another gang: hostile only with a gang (same thresholds); violent or hostile: himself if alive
rounds = 0
while both lists have someone:
  rounds++; a = first attacker, d = first defender
  att = a +0xB3 (firearms); def = police 0x11..0x14 +0x71, hoods +0xB3, others 0
  m = base * def / 100 + att (at least 1)
  rand() % m < att: d leaves the list, d.slot+0x30 (die), the defender list drops everybody not alive
                    (life state 3: the object with the same id +0x40 is re-added when it is an alive hood)
  else:             a leaves (List_remove 0x4A1740), a.slot+0x30, the attacker list is swept the same way
rounds > 0: new 0x1C-byte SoundBurst 0x672540(rounds, pos) appended to game list +0x184 (0x671AF0)
```
`SoundBurst` ctor 0x672540(count, pos): `+4` count, `+0`, `+8`, `+0xC` 0, `+0x10` = `(rand() & 3)·8 + 8`,
`+0x14` = `x·0x60 + (char) sub-x`, `+0x18` = `y·0x60 + (char) sub-y` (one draw).

Rust notes / `TODO(verify)`: officers die through `tick::officer_die` (officer_die.md);
the life-state-3 re-add is a counted stub; stance values above 4 keep the stale threshold (as the original).

## `Person_alarm_tile` 0x5DD420 (person slot `+0x8C(x, y, code, flags, mode)`, all hood classes)

The order steps call `+0x8C(order x, order y, 0xB, 3, 0)` when the squad lines up at the target.
- tile kind (slot `+0x20`) 1..11 and `flags & 1`: every object on the tile of class > 0x0F, then the tile's
  controller (slot `+0xA8`), get slot `+0x60(me, code)` (mode 0) or slot `+0x5C` (mode ≠ 0);
- kind 0 (street) and `flags & 2`: every object on the tile except me: class ≥ 0x10 → `+0x60`; cars 0x0C / 0x0D →
  each passenger (list `+0x28`) of class > 0x10.

Slot `+0x60` (post a message): 0x5A40C0 for most classes (not to himself, only alive: `+0x48` = sender,
`+0x4C` = code; delivered later by slot `+0x58`), detectives 0x745E30 / FBI leaders 0x5833C0 (their message
stack), gangsters / lieutenants 0x4C9A20 (8-byte node pushed on `+0x158`; not saved; modelled: `Markers::gangster_msgs`, see order_chain.md).

## Sidestep from officers (`Order_assault_step` 0x4D6060 / `Order_kill_step` 0x4D6E40, phase 1)

When 0x4C6A10 sees officers: (sound draw for the human gang), `GoalList_push_stop(0, n)` with **n = 0xA6 for
the assault, 0xA0 for the kill**, a copy of my position goes through 0x608B00 (`path::spiral_to_street`), then
`Path_plan` 0x564060(my position, that spot, run 1, 0) on the goal list, slot `+0x80`, phase 0, slot `+0xC8`
(copy the order to the squad).

## Emulator golden of 0x665A90 

`python -I tools/sqentercase.py spec <file>` writes an EmuMap spec (run `the analysis runner <analysis script>
<install> <file>`), `... cases <output>` prints `crates/sim/tests/squad_enter_cases/cases.txt`;
`a simulator test` runs every case through `squad_enter::enter_core` (the body of `enter`, generic over
the `EnterView` trait; the World implements it in `squad_enter.rs`) on fake objects. 127 cases, all equal: draw
count, seed after, every person's life state, sound burst on +0x184.

Fake memory: 1 x 1 block of building tiles (mapcase image = `this`), fight tile kind 10 (vtable 0x7801B0) or kind 2
(0x781600, +0x54 type, +0x56 second spot, also off the map); persons with a fake vtable whose slot +0x30 is a few
written x86 bytes (`OR [ECX+0x24], state`), so deaths are real life bits; `Game_object_by_id` 0x664E30 stubbed.
Covered: controller of the leader's gang (no draw) / of another gang, police 0x11 / 0x13 with and without partner
and dead, detectives 0x12 (+0x98) / FBI 0x14 (+0x94) with members, non-violent order 0x10 and no order (leader not
an attacker, his stealth not counted), stances 0..4 x territory bit x attitude at the thresholds (128, 178, 200,
201, 240, 241), gangless 0x1C / 0x1F (> 200) and 0x1D (never), fear lowering the attitude, same gang skipped,
kind-2 base 0x73 / 0x7D and the second spot, dead hoods, 40 random mixes.

Verified details:
- The loser leaves his list before the sweep, so a loser who dies into life state 3 is **not** replaced; only
  other members of the loser's list that are in state 3 at the sweep are dropped and their id lookup re-added
  (appended, List_add_unique, only an alive 0x1C / 0x1D / 0x1F; a police replacement is not). Cases `chain_*` (the
  die code also turns a third person into state 3). Rust: `sweep` models it; the World's `replacement` is still a
  counted stub (`TODO(verify)` how a replaced person is found by id in the port).
- The hostility threshold shares a stack slot with the spot count (1 or 2) and is never reset between persons:
  a stance > 4 keeps the previous hood's value (not reached with the data).
