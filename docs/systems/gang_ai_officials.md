# Goal tree: Officials, FBI, Buy Vehicles, Elections (helper aihandlers, 2026-10-28)

Rust: `sim::gang_ai_officials` (`crates/sim/src/gang_ai_officials.rs`), wired into `WorldHandlers`
(`crates/sim/src/gang_ai_turn.rs`). Tests: `crates/sim/tests/gang_ai_officials.rs`. Names: `re/names_aihandlers.csv`.
Pattern as [gang_ai_extort.md](gang_ai_extort.md); overview in [gang_ai.md](gang_ai.md).

## Officials (31, 0x4B10F0) — verified

`+0x44` = 0, `+0x46` = 1 (re-run every turn). With a police object (game `+0x29C`): v[g] = `Actor_hostility`
0x5A2AB0(g) − `Actor_fear` 0x5A42B0(g) of the **police object's own actor part at `+0x48`** (not a separate chief
person; World: `lists.t21` → `ObjData::actor()`), g = 0..3; PoliceChief (38) when
`officials_wants_police_chief(v, gang +0xF8, temper +0x4BA)`. Then Court Cases (34) unconditionally, then FBI (32)
with a police object (again `+0x29C`, not the FBI object). Each only when the subtree has none (0x677970).

The child step differs from the usual one: the child is deleted only when its expand returns **2**; on 0 and 1 it is
kept (0x677A80). So a failing child stays and makes the next walk drop all of Officials' children, after which
Officials (re-run) makes them again. Always returns 1.

## FBI (32, 0x4B1D50) — verified

When the FBI object (game `+0x2A0`) exists and its `+0x190 + 4 × gang` (signed) is > 0: one new child, Recruit
Accountant (53) without an accountant (gang `+0x488`), else Buy Legal (3). Kept on 1, deleted on 0 / 2; 1 and 2
count as "acted". Then: no children → **2** when acted, else **0**; with children `+0x44` = 1 and 1. Not re-run.
Consequence: with zero suspicion (both AI gangs on `save A`) FBI returns 0 every walk, so Officials' children
are rebuilt every turn (the counters / ids churn).

## Buy Vehicles (46, 0x4B79B0) — verified

Only when gang `+0x58C` (the planning wanted a car) is set, else 0. Prices game `+0x254E` (model 0, 3000) and
`+0x2552` (model 1, 5000). Allowance `+0x518` ≥ 5000 → `rand() & 1`: 0 → model 0 for 3000, 1 → model 1 for 5000;
else ≥ 3000 → model 0, no draw. The price is taken from `+0x518` and from the cash `+0x514` (cash may go negative).
The car: `Car0D_ctor` 0x5FA0D0 + `Car0D_set_model` 0x5FA220 + `Vehicle_place_at` (vtable `+0x3C`) at the HQ
`+0x2D0`, flag `+0x54 |= 4`; **every branch** adds it to the gang's vehicles `+0x19C` (the drawn branches through
0x42C4B0 with ECX = gang + 0x19C, the cheap one inlined) — resolves the earlier `TODO(verify)`. Result 2.
Not affordable: a Gain Money (1) child with `+0x08` = the dearer price, kept on any result but 0 (`+0x44` = 1,
result 1), else 0. Rust: `buy_vehicles_world` + `police_car::new_gang_car` (new `new_car` variant without
destination).

**OpenGOC choice GRCARS (off by default).** With the rule on, an AI gang's bought car is placed at a spot chosen
by turns instead of the HQ: the HQ, then the gang's other kind-2 tiles (`+0x1FC`) and legal businesses
(`+0x1DC`), each position once; spot = (cars in `+0x19C`) modulo (spots). No extra draw; the placement still looks
for a free stop near the spot. Start cars and cars already owned are unchanged. Rust `spread_car_spot`; saved in
record 0x34 (bit 2).

Verified: tools/buyvehiclecase.py (EmuCases; car constructor, set_model, place and Gain Money stubbed), 11 cases
(not wanted, both draws, cheap only / exact, Gain Money 1 / 2 / 0, negative budget): result, `+0x44`, draws, model,
allowance, cash, child (test `buy_vehicle_golden`). `TODO(verify)`: the price table is not in the World
(constructor defaults), the car's own draws (constructor 1, placement) come from the shared `new_car`.

## Elections (50, 0x6AFA90) — partly ported

Body is a `do { … } while (true)` loop: `+0x46` = 1, `+0x44` = 0, cost = `Gang_campaign_land_value` 0x6DD210 /
`DAT_00902814`. The byte tested at game `+0x2555` is the **election week** (election object `+0x2554`, `+0x01`),
not the candidate count (gang_ai.md's `election_may_enter` calls it "candidates ≤ 3": it is "week ≤ 3").

- week 0 (no race): `+0x4CB` = 0; result 2 without children, else 1. **Ported** (`elections_no_race`).
- running (`+0x4CB`): allowance −= cost; not leading (0x4BCCC0 vs leader 0x4BCC50): leader a gang (person type
  0x1E) → stance War towards it (`+0x4BB + idx` = 4, 0x6DDE60) and Attack Enemy (26, `+0x08` = idx) unless in the
  subtree; else Bribe (36, `+0x08` = leader, `+0x44` = 1 when kept); then Donate (37) unless in the subtree.
- not running: blocks < `DAT_00902894`, week > 3 or cash ≤ cost → only the War / Attack Enemy part on a gang
  leader; no lawyer → Recruit Lawyer (39) unless one is in the tree (tree `+0x33` = presence byte `+0x0C + 39`); else enter 0x4BC040, and when not leading with
  votes ≤ 4/5 of the leader's: withdraw 0x4BC0A0, `+0x4CB` = 0; else `+0x4CB` = 1, allowance −= cost and the
  loop runs again — **the first week pays the cost twice** (once here, once in the running branch).

Not ported: the running branches need the candidate slots (election `+0x0C..+0x20`), which chunk 23 does not
save; `save A` has an election in week 6, so Elections stays in `unported` there (`TODO(verify)` how the slots
are rebuilt after loading).

## Save check (`officials_fbi_on_save`, save A)

Both AI gangs: police hostility − fear `[71, 95, 184, 187]`, FBI suspicion 0, gang 1 without accountant, gang 2 with
one. The tree turn runs 31 / 32 / 46 on the World; still unported there: 34 Court Cases, 6 Set Up Illegal, 41 Assets,
30 Recruit (node), 12, 26 Attack Enemy, 50 Elections (running election).

## Open

Assets (41, 0x4B3C50), Set Up Illegal (6, 0x6937D0), Attack Enemy (26, 0x73A3D0), the running Elections branches,
and the children met now that Officials runs: Court Cases (34), PoliceChief (38), Recruit Accountant (53), Buy
Legal (3).
