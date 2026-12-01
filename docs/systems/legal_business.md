# Profit, market and security numbers of the building window

Status: profit of kinds 1 / 6 / 7 **verified** (EmuCall oracle), market of kind 2/4 and security from the decoded code
(security: unit test only). Rust: `sim::legal_business`, used by `sim::building_window::fields` (window text, see
[building_window.md](building_window.md)). Oracle driver: `tools/legalbiz_cases.py` (`-Proj 7`, game dir `the install`).

## Virtual `+0x108` (profit of a tile; the window's `+0x164`)

Resolved through the tile vtables (thunks followed): kinds 3 / 9 (0x77E140 …) 0x628D40 = `i16 +0x58` (saved weekly
profit), kind 2 / 4 (0x781600, 0x781B58) 0x6EE4E0 = `i16 +0x5E`, kinds 1 / 8 / 10 (0x77F710, 0x7801B0, 0x781A10)
0x529480, kind 6 (0x77F8B0) 0x52D6F0, kind 7 (0x77FAC8) 0x55F540. The weekly turn credits the same value to the
controller (0x52D330 for kind 1: gang `+0x514` cash and `+0x4F0`; 0x55F270 for kind 7: `+0x514`).

**band** = bits 2..5 of tile `+0x40` (getter 0x5294C0, setter 0x5294A0, called from the weekly tile updates
0x52D330 / 0x55F270 / 0x52C820 / 0x55E8B0 with the block's land value `+0x68 >> 4`). The save does not keep these
bits (ctor 0x523FD0 clears them, the reader 0x5241B0 does not write them): after a load the band is 0 until the first
week end, also in the window. Run 50 d4: Rust keeps it in bits 2..5 of `bits_40_lo` (`legal_business::tile_band` /
`set_band`, set by the generic path 0x527640 too; the save writer masks them out; test `run50d4_band`).

| Kinds | Value (`i16`) |
|-------|---------------|
| 1, 8, 10 (0x529480) | `-cost[band][7]` (cost table game `+0x9E8` = `Economy::running_costs`) |
| 6 (0x52D6F0) | `-cost[band][6]` |
| 7 (0x55F540) | 0 when the tile has neither controller nor owner; else `-((cost[band][R1 +0x45] + (state == 0 ? R2 +0x42 : 0)) * pct / 100)` |

Kind 7 details: `R1` = record game `+0x9E0`[game `+0x9D0` + type `+0x44`] (`+0x9D0` = `group_first[5]`), `R2` =
record [type] **without** the base (quirk of the original: the extra cost and the shares are read from the wrong
record, like the illegal costs in business_week.md); `pct` = 100 unless the controller is a hood 0x1C or gang 0x1E:
then `percent(R2 i16 +0x70 + 2 (ctrl +0x84 & 0x1F))` (`business_week::percent_of`). `state` = `+0x38 & 7`.
C division truncates toward zero.

Golden cases (oracle, `tools/legalbiz_cases.py`; values in the unit test `sim::legal_business::tests::golden`).

## Market of kind 2 / 4 (window `+0x158`)

Virtual 0x4FB880 on the type `+0x54`: cell `[u8 R+0x42 * rows + min(i32 R+0x6C >> 6, rows - 1)]` of the illegal
profit table (see business_week.md); the window compares it with the Slumped / Poor / Stable / Good / Booming
thresholds 70 / 91 / 110 / 130. `TODO(verify)`: the counter `R+0x6C` is an `i32` in memory, the save keeps 16 bits.
Rust: `legal_business::market_illegal`.

## Security (window `+0x160`, virtual `+0xE4` 0x524720)

Gang `G`: owner `+0x30` set → owner `+0xF8`; else controller type 0x1C..0x1F → `+0x84 & 0x1F`; else 0xF. Count the
tile's people list (`+0x20`): types 0x11 / 0x12 (police) and 0x13 / 0x14 (FBI) when `G == 0xF`; types 0x1C..0x1F
when `+0x84 & 0x1F == G`; capped at 15. Rust: `legal_business::security` / `security_gang`. `TODO(verify)`: a gang
object as owner has `+0xF8` = its slot (taken as `owner_gang`); no emulator run (needs the people list objects).

## Weekly turn

`sim::week::legal_tile` (kinds 3/9) and `illegal_tile` (kind 2) already use `business_week::{legal_income, legal_costs,
illegal_income, illegal_costs}`; the window reads the stored results (`+0x58` / `+0x5E`), so both agree.

### Weekly update of kinds 6 / 7 (0x52D330 / 0x55F270), `sim::legal_week`

Not called from `Block_week`: `Block_clear_destroyed` 0x557A40 (`Week_end` step 15) calls the tile virtual `+0x18` of
every anchor tile (`Tile_anchor` 0x5C4610 equal to the tile's own position) and then removes shut-down buildings
(flag 0x80). Slot `+0x18`: kind 6 (vtable 0x77F8B0) 0x52D330, kind 7 (0x77FAC8) 0x55F270, kind 2/4 0x6ED000, kind 3
0x6272B0 (0x627454: construction), kinds 1 / 8 0x527640, kind 10 0x6FD880. With a controller that is a hood (0x1C) or
gang (0x1E) (gang = the gang itself, or the hood's gang `+0x74`):

1. a controller whose life state (`+0x24 & 0x38000000`) is 2 or 3 is removed first (`Tile_set_controller(null)`);
2. band (`+0x40` bits 2..5) = block land value `>> 4`;
3. profit `p` = virtual `+0x108` as `i16`; **kind 6**: gang cash `+0x514` += p and legal income `+0x4F0` += p (always,
   also during construction); **kind 7**: gang cash += p only when the construction countdown is 0;
4. countdown byte `+0x35` != 0: first week (`+0x40` bit 0 clear) kind 6 moves its counters `+0x64 / +0x66 / +0x68`
   into the gang's statistics (game `+0x84F0 / 4 / 8 + 0x8C g` = ledger `+0x4C / +0x50 / +0x54`) and sets bit 0
   (0x558D00 `Tile_building_redraw_on`: on the building's tiles (same rules as 0x558EC0) vt `+0x1C` and 0x7265D0(shut) (vt `+0x1C` is `Tile_look` 0x61F7B0 in every tile class, thunk 0x407996: it returns the look `this + 0xC`, the `this` of 0x7265D0; the argument is ignored, nothing else happens; run 35 L4 from the vtables in the exe): look `+0x12` = 1, or one bit per look piece when the state is 3; no draws; run 35 L3 decompile, matching the shipped saves: every tile with a running countdown has `+0x12` = 1, the one shut one 0x1F with 5 pieces); while the works bit (`+0x40` bit 1) is set: `part = cost / countdown` (cost = `+0x6C`
   of kind 6, `+0x4C` of kind 7) is added to gang `+0x504` (`+0x508` when the state `+0x38 & 7` is 4), taken from
   cash, taken off the cost, countdown - 1; at 0: bit 0 cleared (0x558EC0 redraw), state 0, `+0x38` bit 14 cleared,
   flag 0x100 set;
5. flag word: 0x40 = NOT 0x100, 0x400 cleared (kind 6 / 7 repeat `City_property_flags_week`).

Any other controller (civilian types, 0x18-like objects: all 11 controlled kind-7 tiles of `save A`, and the
neutral ones) takes the generic path 0x527640, **not reproduced** (`TODO(verify)`: owner message `0x5A2BB0(-5)`,
`+0x35` countdown, `Gang_sell_property` for flag 0x200). Anchor test replaced by "has a controller"
(`TODO(verify)`: door-tile search 0x5C4950 / 0x5C4700 with 0x60A510). Kind 1 lots do nothing in slot `+0x18` for
cash (their `+0x108` is only displayed).

Verification: `tools/legalweek_cases.py` (EmuCall on a fabricated block with the real tile vtables; 7 cases: kind 6 /
7, gang / hood, open / closed, construction with state 1 / 2 / 4) = test `kinds_6_7_match_oracle`; save test
`week25_cash_changes_as_the_original_would` (`save A`: two hood-run kind-6 tiles cost gang 0 a total of 480 per
week). The construction start / end branches that call 0x558D00 / 0x558EC0 were not run in the emulator (graphics).
Original quirk of 0x55F540 (record `[type]` instead of `[+0x9D0 + type]` for the extra cost and shares): reproduced,
`WeekOptions::fix_k7_record` fixes it.

### Generic slot +0x18 path 0x527640 (helper legalweek2, from the disassembly; not oracle-run)

Used by kinds 1 / 8 (vtables 0x77F710 / 0x7801B0, directly), kind 10 (0x6FD880 -> 0x527640; its `+0x44 == 4` branch is not
ported), kind 7 / 6 / 3 when the controller is not a hood / gang (0x55F270 / 0x52D330 / 0x6272B0 call it first). In order:
band; people cleanup 0x61FD20 (not ported); controller `c` (`+0xA8`, for kind 7 / 10 delegated to the anchor tile):
dead (life state 2 / 3) -> `+0xAC(0)`; else owner `o` (`+0xB0` = tile `+0x30`) present, `c` type outside 0x1A..0x1F and flag
word bits 0x1 / 0x8 clear -> `Actor_change_fear(c, o gang slot, -5)` (0x5A2BB0, saturates at 0; real saves: every such fear is 0
already); `c` is a gang (0x1E) -> cash and legal income += virtual `+0x108` (kinds 1 / 8 / 10: -cost[band][7]; a hood controller
gets nothing). Then state (`+0x38 & 7`) 3 on a tile that is not kind 8 -> virtual `+0xF0` (= `+0xAC(0)`; kinds 3 / 7 first
remove the tile from the hood's list +0x1DC / +0x25C) and flag 0x80 (shut down, removed by 0x557A40). Countdown `+0x35` != 0
(no payment here): bit 0 set, `-1`, at 0 bit 0 cleared, state 0, `+0x38` bit 14 cleared. Flags: 0x40 = NOT 0x100, 0x400
cleared; 0x200 and a **hood** controller -> `Gang_sell_property(hood gang, tile)` (kind 3's own slot 0x6272B0 sells for any
controller; not ported, counted in `sales_pending`).

Kind 3 slot 0x6272B0 with a hood / gang controller: no profit credit (kind 3's profit is credited by `Block_week`); the
construction of kind 6 with cost `+0x60` (`k3.v_60`) and counters `+0x64 / +0x66 / +0x68`; with another controller: the generic
path, then (controller and owner present) hostility of the controller towards the owner gang changes by the block byte
`+0x79 + g`: 0 -> -16, 1 -> -8, 3 -> +2, 4 -> +10 (`TODO(verify)`: deltas read from the decompiler's argument list; the callee is
virtual `+0x6C` = Actor_change_hostility).

Rust: `legal_week::generic` / `attitude` (`LegalWeek` counters). save A: 2154 generic runs, 1350 owner messages, 2
gang-controlled lot tiles (kind 1 / 8 / 10: -120 each into gang cash and legal income), 73 hostility changes (kind 3), no
shutdown, no sale. Tests: `legal_week_generic.rs`, `a simulator test` (counts the lot credit). Open: Oracle run of the
generic path (the helper's emulator call was denied by the permission system); kind 9 / 5 slot +0x18; kind-10 state 4 branch;
anchor test for uncontrolled kind 6 / 7 / 8 / 10 tiles (only kind 1 and kind 3 anchors run uncontrolled).

Update (econ3): kinds 5 / 9 slot +0x18, kind 8 (not 10) 0x6FD880, `Gang_sell_property`, people cleanup 0x61FD20 and the construction cost / weeks are in [econ3.md](econ3.md).
