# Goal tree: PoliceChief, Court Cases, Attack Enemy (helper aihandlers2, 2026-10-28)

Rust: `sim::gang_ai_handlers2` (`crates/sim/src/gang_ai_handlers2.rs`), wired into `WorldHandlers`
(`crates/sim/src/gang_ai_turn.rs`). Tests: `crates/sim/tests/gang_ai_handlers2.rs`. Names: `re/names_aihandlers2.csv`.
Pattern as [gang_ai_officials.md](gang_ai_officials.md); overview in [gang_ai.md](gang_ai.md).

Golden: `python -I tools/handlers2case.py [proj]` (EmuCases; the handler under test runs through
`GangTreeNode_expand` 0x6773F0, every child handler stubbed to a fixed result; 32 cases, no draws). Test
`handlers2_golden`.

Node data that is a pointer in the original is a tag in Rust: Bribe `+0x08` = the person's `ObjId` index (police
chief: the police object), A Case `+0x0C` = the court case's list index. `TODO(verify)` how saved nodes with such
pointers map (the refs pass resolves Bribe `+0x08` / A Case `+0x0C` on load).

## PoliceChief (38, 0x4B1FB0) — verified

Not re-run. A Bribe (36) child with `+0x08` = police object (game `+0x29C`) `+0x48` (0 without a police object),
expanded at once: 1 → kept (0x677A80), `+0x44` = 1, result 1; 2 → deleted, `+0x44` = 1, result 2; 0 → deleted and a
Donate (37) child (data 0) tried the same way; both 0 → 0. No "already in the tree" test.

## Court Cases (34, 0x4B2E90) — verified (verdict stubbed)

Not re-run and **never sets `+0x44`**, so while kept it runs again on every walk (each time adding Bribe children).

1. The police list `+0x158` (investigating detectives, World `type12.2`): for each detective whose event `+0xC0`
   has one of our people (`CrimeEvent_has_gang` 0x724D50 with ECX = the event, our gang index `+0xF8`): a Bribe (36)
   child with `+0x08` = the detective; kept on 1, deleted on 0 / 2. No in-tree test.
2. The court cases (game `+0x6F20`, iterators 0x485B40 / 0x485B60 / 0x485BA0, event 0x485BD0): each case with
   `+8` = 0 (not handled), state `+0` ≠ 3, and **verdict 0x485B10 → `Court_verdict` 0x484670 == 2** (run again on
   every walk: draws, judge picked and stored): importance = `case_importance` over our people among the event's
   perpetrators (the last one wins; another type of ours → **return 0** at once). Fewer than 20 children: A Case (40,
   `+0x08` = importance, `+0x0C` = case) expanded; on 1 kept and case `+8` = 1, else deleted. 20 children: the first
   A Case child with `+0x08` < importance is replaced when the new A Case returns 1 (the old one is deleted after the
   new one was made, so presence byte 40 ends cleared) and the case is marked.
3. Result 2 without children, else 1.

Rust: `court_cases` over the trait `CourtWorld` (implemented by `WorldHandlers`: `bribe_targets`, `case_view`,
`court_week::case_verdict` / `set_case_handled`). Gangster (0x1C) / hood (0x1D) importance uses vt `+0x10C`
= `Hood_skill_average` 0x6F95C0 (`TODO(verify)` that 0x1C does not override it; not in the goldens: the fake
persons have no vtable). `court_week::case_verdict` is the per-case verdict of `court_cases_week` (`TODO(verify)`
against an emulator run with a real case; the shipped saves have no court case).

## Attack Enemy (26, 0x73A3D0) — verified

`+0x46` = 1, `+0x44` = 0 every run; target t = byte `+0x08`. Stance `+0x4BB + t` 0 or 1, `Game_gang_by_index`
0x666AC0(t) null (t ≥ 4 included) or its `+0x24 & 0x38000000` set: every child's dtor runs, `+0x44` = 1, `+0x46` = 0,
result 2. **Original bug candidate**: the dtor 0x674840 does not unlink, and Attack Enemy neither clears `+0x45` nor
the pointers (emulator: count and freed pointers kept), so when the parent then deletes the node the children's
dtors run a second time on freed memory (`TODO(verify)` in the running game; Rust simply drops them). Else the
children 60, the intel type (gang `+0x5A4 + 0x94 t`), 58, 59, each unless the subtree has one, with byte `+0x08` = t,
kept on 1 and deleted on 0 / 2. Result 1 with children, else 0. Intel type 0 makes a type-0 node (no handler, 0).

World input: `TODO(verify)` the intel record `+0x5A4` is not in the World; its type is taken as `income_type(0, 0,
illegal + legal income of the target)` (the weekly protection / robbery counters `+0x838` / `+0x83C` are runtime only).

## Save check (`handlers2_on_save`, save A)

Gang 1: no detective to bribe, no court case; the walk runs 34 (nothing to do: done, 2) and Attack Enemy (children 60,
55, 58, 59, unported, all kept). Gang 2: 16 detectives investigate events with its people → 16 Bribe (36) children. No court
case on the save. Still unported on this save after this step: 6 Set Up Illegal, 41 Assets, 30 Recruit (node), 12
Rob Business, 36 Bribe, 60 / 55 / 58 / 59 (attack nodes), 50 (running election).

## Open

- Ported since (the "open" list of the day): Assets (41) `gang_ai_handlers9::assets_world`, Set Up Illegal
  (6) `gang_ai_handlers6::set_up_illegal_node`, Rob Business (12) `gang_ai_handlers7::rob_business_world`,
  Buy Legal (3) `gang_ai_handlers6::buy_legal_node` (lane-ai audit 2026-11-29).
- Recruit Accountant (53, 0x6768D0), read, ported in `gang_ai_handlers8::recruit_accountant`: with an accountant
  (`+0x488`) → 0. Else the first candidate
  (`+0x27C`) of type 0x1A: with a gang (`+0x74`) he leaves it (`Gang_remove_member` 0x6D87A0; life bits
  `0x18000000` → he is taken out of game list `+0x24` and the bits cleared), hired (0x6D8D10), allowance `+0x518`
  −= i16 `+0x7E`, `+0x488` = him, result 2. No candidate: tree byte `+0x4A` set → `+0x44` = 1, 2; else `+0x4A` = 1,
  a 200 × 160 grid over all map blocks' 3 × 3 inner tiles: kind 3 (vt `+0x20`) with business type (vt `+0x12C`) 0 or
  'C', its own anchor (0x5C4610), a street tile near (0x609F40, draws) → cell set; node priority `+0x40` −= 6; any
  cell → block orders 15 (0x6753B0), `+0x44` = 1, 2; else 0.
- The A Case child (40) is ported (`gang_ai_turn::a_case`). Bribe (36) is ported (`gang_ai_handlers3`),
  Donate (37) since run 38 C (`gang_ai_donate`).
