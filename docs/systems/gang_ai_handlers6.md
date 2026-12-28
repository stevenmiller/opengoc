# Goal tree: Set Up Illegal, Buy Legal (helper aihandlers6, 2026-10-28)

Rust: `sim::gang_ai_handlers6` (`crates/sim/src/gang_ai_handlers6.rs`). Tests: `crates/sim/tests/gang_ai_handlers6.rs`.
Names: `re/names_aihandlers6.csv`. Pattern as [gang_ai_handlers5.md](gang_ai_handlers5.md).

Golden: `python -I tools/handlers6case.py [proj]` (EmuCases; 19 Set Up Illegal + 11 Buy Legal cases, **30/30 equal**,
test `handlers6_golden`). The real handlers run with ECX = a fabricated node on a fabricated mini map: block array
game `+0` (4 blocks wide, `Map_width_blocks` 0x664E10 stubbed), land byte block `+0x68`; tile objects whose vtable
gives `+0x12C` business type, `+0xE0` price, `+0xD4(mode, type)` = 1000 mode + type + base (small x86 routines
written over the unused Rob candidates 0x6911E0); legal records game `+0x9E0`, illegal records game `+0xA2C`,
suitability game `+0x25F8`; `IllegalProfit_lookup` 0x4FB880 replaced by a table read. Set Up Illegal: the place
lists 0x6923E0 / 0x692AE0 are replaced by code that hands back fabricated place records, the filter 0x692140 is
stubbed (records keep their kinds); the type sort, place sort, comparators and 0x6934A0 are the real code. Buy
Legal: 0x68FDD0 / 0x68FAD0 stubbed, 0x68FF20 hands back a fabricated list, real `List_sort` + 0x6906B0. The Expand
Territory child: ctor stubbed, its expand 0x6773F0 stubbed to the case's result, add-child / dtor logged.

The three list sorts used here (0x6993C0 types, 0x698210 places, 0x698A30 legal types) draw exactly as
`List_sort` 0x4FA550 (`succession::list_sort`): one `rand() % n` per partition of 2 or more.

## Comparators

- **LegalType_cmp** 0x6906E0(a, b) (this = node; via 0x6906B0 on business objects' vt `+0x12C`, via 0x690670 /
  0x690690 on 1-byte type records): church 0x8B first; then demand / supply (`+0x58 / +0x64`, as doubles) ≥ 1.0
  first; then types whose suitability row (`+0x25F8 + 15 t`, 15 bytes) has a non-zero byte first; then the higher
  group `+0x34` (minus the drive `+0x4B5` when share `+0x70 + 2 g` != 0) first; equal groups give 1 (never 0).
  `TODO(verify)`: supply 0 (inf / NaN) is not checked against the x87 compare.
- **IllegalType_cmp** 0x693370: `IllegalProfit_lookup` ≥ 1 first, then group `+0x41` (minus drive when share
  `+0x56 + 2 g` != 0) higher first; ties 1.
- **Place_cmp_kind** 0x6904A0 (node `+0x08` = the illegal type): kind higher first; kinds 1 / 4 tie on
  `suit[chosen tile's business][type]`, higher first; other ties 0.

## Set Up Illegal (6, 0x6937D0) — verified (place lists fabricated)

1. Types 0, 2..9 (records `+0xA2C + 0x84 i`, i < 10, index 1 skipped) sorted by IllegalType_cmp (draws).
2. Pass 1: places 0x6923E0; pass 2 (only reached when pass 1 planned nothing): places 0x692AE0. A pass with no
   places is skipped. The same place list is used for every type; for each type in order: filter 0x692140(type)
   (raises kinds, kept between types), **node `+0x08` = the type** (left there), places sorted (draws), then the
   places in order; the first whose price is ≤ the budget (`+0x518`) is planned and charged:

| kind | pass 1 | pass 2 |
|---|---|---|
| 1 | buy premises (6) at the chosen tile, price vt `+0xE0` | same |
| 2 | buy (6) at the chosen tile, `site_cost(land of the chosen tile)` | same, but land of the **place** tile |
| 3 | set up (9, `+0x4C` = 3, `+0x4D` = 0x6934A0) at the chosen tile, price vt `+0xD4(3, that type)` | same |
| 4 | convert (9, `+0x4C` = 2, `+0x4D` = type, `+0x4E/+0x50` = chosen tile) at the place tile, price place tile vt `+0xD4(2, type)` | buy (6) at the place tile, `site_cost(land of the place tile)` |

   `site_cost(land) = (land + 15) × record 150 +0x6C / 15`, land = block `+0x68 >> 4`. Kinds 1–3 and pass-2 kind 4:
   `+0x44` = 0, result 1 (planned again next turn); pass-1 kind 4: `+0x44` = 1, result 2. Kinds 0 / > 4 are skipped
   and do not count as seen.
3. A place of kind 1–4 was seen but none was affordable → 0. None seen → Expand Territory child (14, i16 `+0x08` =
   4, no "already in the tree" test): 0 → deleted, 0; else kept (also on 2), `+0x44` = 1, result 1.

**0x6934A0** (type, chosen tile): the legal types t < 150 with Size `+0x40` == 1 and `suit[t][type]` != 0, sorted by
LegalType_cmp (draws), the first with `+0x6C × (land + 15) / 15` ≤ budget; none affordable → **the last one tried**;
no type at all → **150** (the order then names type 150 and the price is vt `+0xD4(3, 150)`; `TODO(verify)` what the
set-up step does with it).

## Buy Legal (3, 0x6958E0) — verified (helpers stubbed)

0x68FDD0 → 0. Without 0x68FAD0: Expand Territory child (14, `+0x08` = 4): 0 → deleted, 0; else kept. Then 0x68FF20,
sorted by LegalType_cmp of the business types (draws); the first with price vt `+0xE0` **strictly below** the budget
is charged: without the child a buy premises order (6) at it and result **2** with `+0x44` untouched; with the child
no order, `+0x44` = 1, result 1. None (or an empty list) → 0 (a kept child goes away with the node).

## Candidate helpers (disassembly / decompile, not emulated)

- **0x68FDD0** (fastcall node): for the blocks set in the gang's grid `+0x54C`, the inner 3 × 3 tiles (slots 6..8,
  11..13, 16..18; slot = 5 (x % 5) + y % 5) of kind 3 (vt `+0x20`): `ours` = vt `+0x58(gang)` != 0; result `total >> 1
  < ours`.
- **0x68FAD0** / **0x68FF20** (same scan): blocks (x outer, y inner) in `+0x54C`; for each, the blocks (x + dx, y + dy),
  dx, dy in −2..2 (dx outer), with **0 < x + dx < w and 0 < y + dy < h** (row / column 0 never looked at —
  `TODO(verify)` / bug candidate) not yet visited (local BitGrid, each block once); in each, slots x % 5 = 1..3 (outer),
  **y % 5 = 0..3**: kind 3, vt `+0x58(g)` == 0 for g = 0, 1, 2, 3 (in that order, stopping early), then
  `Pos_street_tile_near` 0x609F40 (gang index; draws) on the tile's position. 0x68FAD0 returns 1 at the first such
  tile; 0x68FF20 appends each (pointer-dedupe) to the list.
- **0x6923E0** (pass 1 places): blocks row by row (y outer), the centre tile (slot 12) of kind 1 that is ours
  (vt `+0x58(gang)`) → place {tile, kind 0, chosen 0}. **0x692AE0** (pass 2): not read.
- **0x692140** (filter, type): per place, the 8 ring tiles of its block (x % 5, y % 5 in 1..3, not the centre):
  kind 1: street spot (draws) and ours and kind < 3 → 3; kind 3 with a street spot (draws): `suit[biz][type]` == 0 →
  on sale (vt `+0xDC`) and kind < 2 → 2; else ours and kind < 4 → 4; else nobody's (`+0x58(0..3)` all 0) and kind == 0
  → 1. The chosen tile is the one that raised the kind.

## World / save

**Wired into `WorldHandlers`** (helper aih6b, 2026-10-28): `WorldHandlers::buy_legal_node` / `set_up_illegal_node`
(`gang_ai_handlers6.rs`, section "World") run the handlers on the World through a wrapper (`Six`) that implements
`SetUpWorld` / `BuyLegalWorld` (allowance = gang `+0x518`, orders through `GangPlan_new_order` 0x6751F0 with
manpower from `crime.txt` and bonus = node `+0x40`; a set-up order's `+0x4C / +0x4D / +0x4E` go to
`WorldHandlers::h6` / `TreeTurn::h6`, since `AiOrder` has no such fields). Test file
`crates/sim/tests/gang_ai_handlers6_world.rs` (gangs 1..3 on `save A`).

### Block layout (checked)

A block's pointer slot `s` (block `+0x00..+0x60`) is the tile at in-block (x, y) = (`s / 5`, `s % 5`): the saved
file order is `k = 5 y + x` and the loader stores tile `k` at slot `k / 5 + 5 (k % 5)` (save_state.md). Confirmed by
0x68FAD0, which loops slot `5 a + b` (a = 1..3 outer, b = 0..3 inner) and passes position (5 bx + a, 5 by + b) to
0x609F40 (disassembly 0x68FC4A..0x68FCA5: `+0x20 += a`, `+0x1E += b`).

### Scans (decompile + disassembly; whole handlers checked by the EmuWeek run below)

- **0x68FDD0** `owns_most_legal_scan`: our blocks (`+0x54C`, x outer, y inner), slots 6..8, 11..13, 16..18 (in-block
  x 1..3 outer, y 1..3 inner): kind 3 (vt `+0x20`) counted, `+0x58(us)` counted as ours; `total >> 1 < ours`.
- **0x68FAD0 / 0x68FF20** `free_legal_scan`: our blocks x outer, y inner; neighbour blocks dx outer, dy inner in
  −2..2 with `0 < x + dx < w`, `0 < y + dy < h` (**GA17**: row / column 0 never looked at), each block once (local
  BitGrid); tiles in-block x 1..3 outer, **y 0..3** inner; kind 3, `+0x58(g)` == 0 for g = 0..3, then
  `Pos_street_tile_near` 0x609F40(gang `+0xF8`) at the tile (draws). 0x68FAD0 returns 1 at the first, 0x68FF20
  appends each (pointer dedupe; never a duplicate).
- **0x6923E0** `places_pass1`: blocks **y outer**, x inner; centre (block `+0x30`) of kind 1 with `+0x58(us)` →
  place {tile, kind 0, chosen 0}. The new record is compared by pointer with the list (never equal).
- **0x692AE0** `places_pass2` (thiscall node, read this run): our blocks x outer, y inner; neighbour blocks as
  0x68FAD0 (GA17, each once); centre of kind 1 that is closed (vt `+0xDC` = `Building_is_closed` 0x527520, bit 4 of
  `+0x28`: on sale) → place. No draws.
- **0x692140** `filter_places_scan`(places, type): per place, its block's ring (in-block x 1..3 outer, y 1..3 inner,
  not (2, 2)); the position handed to 0x609F40 is the tile's own `+4/+5`. Kind 1: street (draws) && `+0x58(us)` &&
  kind < 3 → 3. Kind 3: street (draws), then `suit[vt +0x12C][type]` == 0 → closed && kind < 2 → 2; else
  `+0x58(us)` → kind < 4 → 4; else `+0x58(0..3)` all 0 && kind == 0 → 1. A raised kind sets the chosen tile; the
  scan goes on (a later tile can raise it again).

Tile virtuals (VtDump of the 11 tile vtables): `+0x58` = `Tile_controlled_by_gang` 0x61FBE0, `+0xD4` = 0x5271C0,
`+0xDC` = `Building_is_closed` 0x527520 for every class; the linked-part class 0x781260 forwards `+0x20`, `+0x58`,
`+0xD4`, `+0xDC`, `+0xE0`, `+0x12C` to its anchor (`+0x6C`). On the World the anchor is taken as the tile at in-block
offset (saved `a`, `b`) of the same block (`WorldScan::anchor`; e.g. (16, 121) `a` 2 `b` 1 → (17, 121), same path
words); its kind / controller / closed bit / business type answer, and 0x609F40 at the part's position sees the
anchor's tile view (building type, flags). Needed for the golden (without it 0x68FAD0 drew twice instead of once).
`TODO(verify)` the meaning of `a` / `b` beyond this match; `tile_value` (`+0xE0`) does not follow it yet.

### Golden: EmuWeek on save A (2026-10-28)

`EmuWeek <install> <save> 6958e0 Ng200 An Dn F6937d0:N200 F6958e0:N204 F6937d0:N204 F6958e0:N208 F6937d0:N208
X7c4708:1:4 q C5c1d80 O<log>` (zeroed nodes, `+0x14` = the gang's tree; ~1 h+). Test `handlers6_world_golden`
(`crates/sim/tests/gang_ai_handlers6_world.rs`): draws per call and the seed after each call equal the emulator's
for gang 1 Buy Legal (1389: 1 in 0x68FAD0, 694 in 0x68FF20, the rest the candidate sort; allowance −491, nothing
bought), gang 1 Set Up Illegal (5363), gang 2 Buy Legal (2626, buys (172, 151)) and gang 2 Set Up Illegal (1036,
buys (181, 131)). Gang 3 (no territory: Expand / Extort children) was still running when this was written; the
orders / results of the emulator's console print were not compared yet (`TODO(verify)`).

### Set-up price, vt `+0xD4(mode, type)` = 0x5271C0

`l` = the tile's block land byte `+0x68`, `band = l >> 4`; `F` = 0x5294D0, `G` = 0x529680 (both take a land byte and
use its band; `F` multiplies and divides by 100 three times in 64 bits: no effect):

| mode | price |
|---|---|
| 2 (convert to illegal `t`) | t 2 / 8: `(band·5 + 75)·200 / 15 + 2000`; else `((F(a) − G(a))·4 − G(l) + F(l))·3 >> 2`, `F(b) = income[b>>4][R+0x41]·game+0xA04 / 100 + R+0x4C`, `G(b) = cost[b>>4][R+0x4D] + R+0x49`, `a = (R+0x44 + R+0x45) >> 1` (R = illegal record t) |
| 3 (new legal `t` on our lot) | `((F(a) − G(a))·2 − G(l) + F(l))·9 >> 2`, `F(b) = income[b>>4][r+0x34] + r+0x44`, `G(b) = cost[b>>4][r+0x45] + byte game+0xA75+0x84·t`, `a = (r+0x36 + r+0x37) >> 1` (r = legal record t) |
| 6 | `((band·5 + 75)·400 / 15·3 + 6000) >> 2` (no `+0xE0`) |
| 7 | `record(t + game+0x9D0 byte)+0x6C · (band + 15) / 15` (no `+0xE0`) |
| 9 | as 3 with record game `+0x9D8` and factor 12 (`·0xC >> 2`) |
| other | −1 |

Modes 2 / 3 / 9 return `max(p, vt +0xE0(0xF))`. Ported: modes 2 and 3 (`setup_price`). **Mode 3's `G` adds the byte
`+0x49` of the *illegal* record `t`** (game `+0xA2C + 0x84 t + 0x49`; the legal cost formula uses the legal record's
`+0x42`): a copy of mode 2's code; for `t` ≥ 15 the address is past the illegal records, in other game fields (`illegal_b49`, run 36 b): `t` = 40..49 read `graphicsctions.txt` (game `+0x1E9C..+0x23C7`; emulator save A week 9: type 47 reads 0xFF, price 5658 not 7380); run 36 b2 maps every `t` = 15..154 to the field it hits (quarter / river tables, a personality, the player rank 0xFF, `crime.txt` records with heap string pointers at `t` = 30, 31, 38, 39, actions, position padding 0x30, the price table, `Business Suspicion.txt` up to `t` = 70, then 0), checked against an emulator dump of game `+0x11E8..+0x5A2C` (`run35_chain::illegal_b49_dump`); only the street-name heap pointers `t` = 21 / 22 are not reproduced (0). Counted as bug GA29 in docs/BUGS.md.

### GA29 and the rival's allowance

The earlier check above applies to that memory layout. In original mode the port approximates the address bytes for types 30, 31, 38 and 39. The original can read a different byte in another session. The default GA29 fix uses the running cost of the legal business in both modes 3 and 9.

In [#277](https://github.com/stevenmiller/opengoc-private/issues/277), two campaigns from the same save first differed at the start of replay weeks 16 and 22. At each point a trace showed one call to 0x5271C0, in mode 3 for type 30. Its extra cost came from the second byte of a name pointer. The land price was below both quotes. Substituting the observed byte in the calculation accounted for the entire difference in the rival's allowance. The comparison still records a failure in each case, even though all commands and ticks ran to the end of week 24.

The installed-scenario test in `crates/game/tests/legal_quotes.rs` uses synthetic income and cost bands. It changes the selected shop's running cost and checks both quotes with GA29 on and off. It makes no assumption about a particular address.

### Save A facts

- Record 150 is "Empty Land" with set-up `+0x6C` = 0, so `site_cost` is always **0**: kind-2 places (buy an empty
  lot, or a closed business no illegal type can use) are free. 171 legal records (150 = Empty Land, 151 = Residential).
- All kind-1 tiles are block centres: the filter's kind-1 branch (ring tiles) never fires here, so kind 3 places do
  not occur; pass 1 (empty lots we control) is empty for gangs 1..3.

### Type 150 (no legal type fits)

0x6934A0 returns 150 when no Size-1 legal type has a non-zero suitability for the illegal type; on save A every
illegal type but 1 (never tried) has candidates, so it is not reached there. The order then carries `+0x4D` = 150 and
the price is vt `+0xD4(3, 150)` = record 150 (Empty Land: group / LV / costs of that record). `Order_setup_step`
0x4CCEF0 (order_steps4.md) only checks the arrival (kind-1 tile) and never reads `+0x4D`; where the business is
finally created from the order (and what type 150 does there) is still `TODO(verify)`.

## Open

- Where a set-up order (9) becomes a business, and what `+0x4D` = 150 does there.
- Linked parts: `tile_value` does not follow the anchor; the `a` / `b` anchor reading is inferred.
- Gang 3 calls and the emulator's order / result print of the golden run.
- EmuCall goldens of the single scans on fabricated maps (only the whole handlers are checked, see below).
