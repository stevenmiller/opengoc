# Goal tree: Bribe, Hit Boss, Attack Accounts (helper aihandlers3, 2026-10-28)

Rust: `sim::gang_ai_handlers3` (`crates/sim/src/gang_ai_handlers3.rs`), wired into `WorldHandlers`
(`crates/sim/src/gang_ai_turn.rs`; extra output `TreeTurn::h3`). Tests: `crates/sim/tests/gang_ai_handlers3.rs`.
Names: `re/names_aihandlers3.csv`. Pattern as [gang_ai_handlers2.md](gang_ai_handlers2.md).

Golden: `python -I tools/handlers3case.py [proj]` (EmuCases; the handler runs through `GangTreeNode_expand`
0x6773F0, children 1 / 39 / 57 stubbed; the price vt `+0x64`, the lawyer job functions, the tile lookup with its
vt `+0x20` / `+0x90` and `GangPlan_new_order` 0x6751F0 stubbed; 37 cases, no draws). Test `handlers3_golden`.

## Bribe (36, 0x4B3970) — verified

Node `+0x08` = person (Rust: `ObjId` index tag, 0 = null). Null → **0**. Type `+0x0A` not 0x11, 0x12, 0x15, 0x16,
0x20, 0x21 → `+0x44` = 1, 2.

- No lawyer (`+0x48C`): unless Recruit Lawyer is in the tree (presence byte 39, tree `+0x33`) a Recruit Lawyer (39)
  child is expanded.
- Lawyer: price = vt `+0x64`(our index `+0xF8`); **price < allowance** `+0x518` (signed; equal → Gain Money) →
  allowance −= price; a 0x4C-byte `ReportObject` with type 0x29 and `+0x18` = person is handed to the lawyer's job
  list (0x760A70, ECX = lawyer), checked (0x760880: time sum over the jobs vs game `+0x86E8`; type 0x29 fails when
  cash `+0x514` < job `+0x20`, which Bribe never sets), withdrawn (0x760BF0) on a negative check; the temporary
  object is freed. The check's outcome changes nothing here (the allowance stays spent). Else a Gain Money (1) child
  with `+0x08` = price (emulator golden run 26 H, `run25_bribe`: gang 1 on 0x1168 gives child 913, 1328 draws; gang 2
  on 0x10B6 gives child 868, 1979 draws; both result 1).
- Child step: 1 → kept (0x677A80), `+0x44` = 1, result 1; **2 → deleted, `+0x44` = 0, result 1**; 0 → deleted.
- Everything else ends with `+0x44` = 1, result 2.

Prices (vt `+0x64`): detective 0x12 = 0x74AA20 (event of the detective `Police_event_of_detective` 0x579770:
first event of police `+0xF8` whose `+0x2C` is him; with gang g's people: `(att + event +0x24) ×
POLICE_CASE_BRIBE_MULTIPLIER / 0x1FE + POLICE_CASE_BRIBE_BASE`, else `att × POLICE_BRIBE_MULTIPLIER / 255 +
POLICE_BRIBE_BASE`); police chief (actor part `+0x48`, vtable 0x77FC20) = 0x579820 (`att ×
POLICE_CHIEF_BRIBE_MULTIPLIER / 255 + POLICE_CHIEF_BRIBE_BASE`). Run 25: all six prices are the same vt `+0x64`(g) as
the lawyer's bribe order (`sim::tick::lawyer_orders::bribe_price`, shared): policeman 0x11 = 0x51B290 (`att ×
POLICE_BRIBE_MULTIPLIER / 255 + POLICE_BRIBE_BASE`), judge 0x15 = 0x487220 and attorney 0x16 = 0x4FBF20 (the first
police event, else FBI event, with him as judge `+0x30` / attorney `+0x34`; when it has gang g's people `(sentence ×
0x11 + att + event +0x24) × {JUDGE,ATTORNEY}_CASE_BRIBE_MULTIPLIER / 0x2FD + ..._CASE_BRIBE_BASE`, sentence = game
byte `+0x1705 + 0x20 × crime type`; else `att × ..._BRIBE_MULTIPLIER / 255 + ..._BRIBE_BASE`), mayor 0x20 = 0x4C3250
(`att × MAYOR_BRIBE_MULTIPLIER / 255 + MAYOR_BRIBE_BASE`). Verified against EmuWeek (`crates/sim/tests/run25_bribe.rs`:
detective-typed 0x1AB5, judges / attorneys plain and with a police event of the gang (case prices), the mayor 0x10A6;
the 0x11 price 0x51B290 itself only through the run 22 lawyer golden); no Bribe stays unported. Note: EmuWeek needs
`C72aed0` (Constants_load) or every price is 0. `TODO(verify)`: the lawyer's job list `+0xF0` is not modelled; offered bribes are
listed in `TreeTurn::h3.lawyer_bribes`.

## Hit Boss (60, 0x740100) — verified

`+0x44` / `+0x46` untouched. Target `Game_gang_by_index`(t) null or `+0x24 & 0x38000000` → **2** (no order).
Stance `+0x4BB + t` not 3 / 4, or the target's HQ tile (0x664D50 at `+0x2D0/+0x2D2`) missing, not kind 2 (vt
`+0x20`) or not known to us (vt `+0x90`(index) = tile `+0x28` bit g) → 0. Else a kill order (26): `+0x20` = the
target gang, manpower 4, place = HQ `+0x2D0` (6 bytes) → 2. The handler then appends the order to the planning
list unless it is already there (`TODO(verify)` that 0x6751F0 already appends it, as `new_order` assumes; the golden
stubs 0x6751F0).

## Attack Accounts (58, 0x73ED70) — verified

Only when the target gang object exists (**dead gangs included**, unlike 60) and the FBI object (game `+0x2A0`):
an Attack LBusiness (57) child (`+0x08` = t; no in-tree test): 1 → kept, `+0x44` = 1; 2 → deleted, `+0x44` = 1;
0 → deleted. Then with the target's accountant (`+0x488`) a kill order (26, crime.txt manpower) at his position
`+0x04` with `+0x20` = him, `+0x44` = 1. End: children → `+0x44` = 1, 1; else 2 when `+0x44`, else 0.

## Save check (`handlers3_on_save`, save A)

Gang 1: no lawyer bribes (no detective on its events); Attack Enemy → 60 (no order: HQ not known / stance), 58: kill
order at the accountant of the target. Gang 2 has a lawyer: the 16 Bribe children of Court Cases each offer a bribe
order (allowance 61358 → 19). Still unported on this save: 6 Set Up Illegal, 12 Rob Business, 30 Recruit (node),
41 Assets, 50 (running election), 55 Attack IBusiness, 57 Attack LBusiness, 59 Stop Winner.

## Open

- All of these are ported since (lane-ai audit 2026-11-29): 55 / 57 / 59 (`gang_ai_handlers4::attack_business`,
  `gang_ai_handlers9::stop_winner_world`), 41 Assets (`gang_ai_handlers9::assets_world`), 6 Set Up Illegal
  (`gang_ai_handlers6::set_up_illegal_node`), 12 Rob Business (`gang_ai_handlers7::rob_business_world`), 53 Recruit
  Accountant (reading in gang_ai_handlers2.md), 3 Buy Legal (`gang_ai_handlers6::buy_legal_node`), 39 Recruit Lawyer
  (`gang_ai_handlers8::recruit_lawyer`).
