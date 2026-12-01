# Goal tree: Rob Business (helper aihandlers5, 2026-10-28)

Rust: `sim::gang_ai_handlers5` (`crates/sim/src/gang_ai_handlers5.rs`). Tests: `crates/sim/tests/gang_ai_handlers5.rs`.
Names: `re/names_aihandlers5.csv`. Pattern as [gang_ai_handlers4.md](gang_ai_handlers4.md).

Golden: `python -I tools/handlers5case.py [proj]` (EmuCases; the real handler 0x691F10 called directly with ECX = a
fabricated node; the candidate function 0x6911E0 is **overwritten with code** that hands back a fabricated list of
business objects (vt `+0x12C` = a 4-byte routine `mov al,[ecx+0x10]; ret` written over the never-run handler 20 at
0x6918B0), the real `List_sort` 0x4FA550 / comparator 0x6917D0 / removal 0x4A87E0 run; `Gang_size` 0x6D8B80 and
`Tile_gang_bits` 0x528FB0 stubbed, 0x6751F0 replaced by a bump allocator, the append 0x4B9D60 stubbed; 8 cases with
draws). Test `handlers5_rob_golden`.

## Rob Business (12, 0x691F10) - verified (candidate list fabricated)

1. Candidates: 0x6911E0 (thiscall, ECX = node, arg = local list; `TODO(verify)` its filter, see gang_ai.md "Rob
   Business").
2. `List_sort` with 0x6917D0: profit group (economics record `+0x34` of the business type vt `+0x12C`), **highest
   first**; draws as `succession::list_sort` (none for fewer than 2 entries). The sort runs before the empty test.
3. Empty -> **0** (`+0x44` untouched, no draws).
4. `Gang_size / 2` (C division) times: `rand() % n` (`% 100` when n >= 100) picks a candidate, which is removed;
   raid order (21) at its `+0x04/+0x05`, manpower `+0x15` = `Tile_gang_bits` + 2 (ECX = the picked candidate's tile, the list value just taken:
   0x6920DE `MOV ECX,[EBP-0x10]`; run 49 c3, disassembly — the port used the HQ tile before),
   appended unless present (0x4B9D60). One raid with one candidate still draws (`rand() % 1`). Bug GA5: more raids
   than candidates -> `rand() % 0` (crash; `fix_ga5` stops).
5. `+0x44` = 1, result **2** (also with `Gang_size` < 2: no raid, no draw after the sort).

## World input / save

Wired since aihandlers7: the candidate list 0x6911E0 is ported (`sim::gang_ai_handlers7`, emulator golden; bug
GA16 makes it empty on real maps, so node 12 returns 0 on `save A`), see
[gang_ai_handlers7.md](gang_ai_handlers7.md).

## Open

- 0x6911E0 candidates (needed to wire 12 into the World).
- 59 Stop Winner (0x73F0F0, 724 lines: election mode game `+0x25A8` 1 / 2, intel-list raids 28 / bombs 25,
  block orders 18 / 12, patrols 0x675A30, a 29 child unless in the subtree or the target's intel counts are covered),
  39 Recruit Lawyer (0x676D60: as 53 with type 0x1B, a cost test vs `+0x4F0/+0x4F4/+0x4FC/+0x514`, a Gain Money
  child, the grid over business type 'F' and kind-8 tiles, presence slot `+0x49`), 53 Recruit Accountant, 41
  Assets, 6 Set Up Illegal, 3 Buy Legal, 29 Obtain Info: all ported since (lane-ai audit 2026-11-29; the dispatch
  is `gang_ai_turn::WorldHandlers`).
