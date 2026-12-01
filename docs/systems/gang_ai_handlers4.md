# Goal tree: Attack IBusiness, Attack LBusiness (helper aihandlers4, 2026-10-28)

Rust: `sim::gang_ai_handlers4` (`crates/sim/src/gang_ai_handlers4.rs`), wired into `WorldHandlers`
(`crates/sim/src/gang_ai_turn.rs`, `attack_business`). Tests: `crates/sim/tests/gang_ai_handlers4.rs`.
Names: `re/names_aihandlers4.csv`. Pattern as [gang_ai_handlers3.md](gang_ai_handlers3.md).

Golden: `python -I tools/handlers4case.py [proj]` (EmuCases; the handler runs through `GangTreeNode_expand`
0x6773F0, the Obtain Info child 29 (0x6761B0) stubbed; empty intel lists; 14 cases, no draws). Test
`handlers4_golden`.

## Attack IBusiness (55, 0x73C3B0) / Attack LBusiness (57, 0x73DEE0) - verified with empty intel lists

Not re-run. Target t = byte `+0x08`. Intel list of the target's businesses: 55 illegal, gang `+0x5B8 + 0x94 t`
(count `+0x5C4`), 57 legal, `+0x5D8` (count `+0x5E4`). With a non-empty list: `attack_strategies` (GA4 draws), one
pass, two at War; each pass sets `+0x44` = 1. The order counter is **shared by both passes** and tested after each
business (do-while: the first business of a pass is always taken):

| strategy | 55 | 57 | limit |
|---|---|---|---|
| 0 | torch (28) the business and its linked kind-3 tile (`+0x56/+0x58`, 0x664D50, vt `+0x20` = 3) | torch the business | 27 |
| 1 | kill (26) the controller vt `+0xA8` (at `+0x3E/+0x3F`, `+0x20` = him) of the business and of the linked tile | the business only | 18 |
| 2 | explore: block orders 12 (0x6753B0) over the blocks (x / 5, y / 5) | same | - |
| 3 | raid (21) the business and the anchor (0x5C4610) of the linked tile | raid the anchor of the business | 27 |
| 4 | bomb (25) random uncontrolled kind-3/9 anchors of those blocks | **torch (28)** | 27 |

Then, **unless the node's own subtree has an Obtain Info (29)** (`GangTreeNode_find` 0x677970 - the tree presence
byte does not stop it, emulator) and the list has fewer than 3 entries, an Obtain Info child (`+0x08` = t | 0x40):
1 -> kept, `+0x44` = 1; 2 -> `+0x44` = 1, deleted; 0 -> deleted. End: children -> `+0x44` = 1, result 1; else 2 when
`+0x44`, else 0.

Strategies 0-4 are all ported and emulator-checked with non-empty intel lists (28 / 28 cases, `tools/electcase.py
biz`, test `attack_business_golden`): the older note "strategies 0-3 code-read only, strategy 4 not ported" is stale.
The 55 strategy-0 orders go through a pointer-dedupe append that never matches (new order each time).

## World input

Since run 8 (helper intel2) the lists come from `h3.intel[t]` (`gang_intel::biz_intel_world`) and strategy 4 is
ported; Attack Protection (56) lives here too. See [gang_intel.md](gang_intel.md) "Readers 55 / 56 / 57".

## Save check (`handlers4_on_save`, save A)

Gangs 1 and 2: 55 and 57 run (under Attack Enemy), each adds a kept Obtain Info child. Still unported on this save:
6 Set Up Illegal, 12 Rob Business, 29 Obtain Info, 30 Recruit (node), 41 Assets, 50 (running election), 59 Stop
Winner.

## Open

- 59 Stop Winner, 41 Assets, 6 Set Up Illegal, 12 Rob Business, 39 Recruit Lawyer, 53 Recruit Accountant, 3 Buy
  Legal, 29 Obtain Info: all ported since (lane-ai audit 2026-11-29; the dispatch is `gang_ai_turn::WorldHandlers`).
- Emulator goldens of 55 / 57 strategies 0-3 with a fake intel list (needs distinct order blocks from 0x6751F0: e.g.
  overwrite its entry in the emulator with a bump allocator `mov eax,[c]; add [c],0x58; mov dl,[esp+4];
  mov [eax+0x14],dl; ret 4`).
