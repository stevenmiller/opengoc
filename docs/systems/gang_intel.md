# Gang intel records on rival gangs (helper intel, 2026-10-28)

Rust: `sim::gang_intel` (`crates/sim/src/gang_intel.rs`). Names: `re/names_intel.csv`. Tests:
`crates/sim/tests/gang_intel.rs` (`intel_update_golden`, `intel_on_saves`). Oracle: `python -I tools/intelcase.py
[proj]` (EmuCases; `INTEL_SPEC=<file>` / `INTEL_OUT=<file>` split the run), golden
`crates/sim/tests/job_cases/intel_update.txt`.

## Where they live

Gang object (0x1E, 0x844 bytes) `+0x5A4 + 0x94 g`, g = 0..3: four 0x94-byte records built by
`eh_vector_constructor_iterator` in the gang constructor 0x6CAB20 (record ctor 0x404F5C).

| Offset | Field |
|--------|-------|
| `+0x00` | attack node for g (54..57), written weekly by `GangIntel_income_type` 0x6DF4C0 (`gang_ai_goals::income_type`) |
| `+0x04` | BitGrid (data, w, h, bytes): blocks where we know a building of g, widened by one block |
| `+0x14` | list: g's illegal businesses (kind 2 tiles controlled by g) |
| `+0x34` | list: g's legal businesses (kind 3 / 9 anchors controlled by g) |
| `+0x54` | list: g's people marked for us |
| `+0x74` | list: kind 3 / 9 anchors **owned** (`+0x30`) by g but not controlled by g |

Each list is 0x20 bytes: head `+0`, tail `+4`, iterator `+8`, count `+0xC`, a free-node pool `+0x10..+0x18`
(head, tail, count), iterator-valid flag `+0x1C`.

**Not saved.** `Gang_load` 0x6CCD60 reads nothing in `+0x5A4..+0x7F4` (its three BitGrids are `+0x53C`, `+0x54C`,
`+0x56C`; `+0x55C` and `+0x57C` are not saved either), and the chunk-12 reference pass of the gang has no list there.
After loading a game the records are empty until the gang's next AI turn. The only writer of the grid and lists is
`GangIntel_update` (one caller); `+0x00` is written by 0x6DF4C0. So nothing is added to the save format; the World
rebuilds them where the original does.

## GangIntel_update 0x6DEED0 — verified

thiscall (ECX = record; our index `+0xF8`, g). Called by `Gang_ai_turn` 0x6D6070 (step 5, after power assessment
and diplomacy, before dissolving the lieutenants, hiring and planning) for every g but our own index — our own
record stays empty for ever. Only computer gangs run it (the human turn does not).

1. Lists `+0x34`, `+0x14`, `+0x74`, `+0x54` emptied (nodes freed); grid `+0x04` cleared.
2. Blocks row by row (y outer, x inner); the block tile pointers `+0x18 + 0x14 i + 4 j`, i, j = 0..2, i.e. in-block
   x offset 1..3 (outer), y offset 1..3 (inner) (block slot = x · 5 + y, as `tools/handlers7info.py`). A tile counts
   when kind (vt `+0x20`, signed byte) is 1..10 and we know it (vt `+0x90(our index)` `Tile_gang_knows`). Then
   - controlled by g (vt `+0x58(g)` `Tile_controlled_by_gang` 0x61FBE0: controller `+0x2C` of type 0x1C..0x1F with
     `+0x84 & 0x1F` == g): block bit set; kind 2 → list `+0x14`; kind 3 / 9 with vt `+0x11C` == 0 (not a linked
     part) → list `+0x34`;
     The controller is virtual `+0xA8`: a kind-6 / 7 / 8 part asks its anchor (0x52D030 / 0x55ED70 / 0x6FDAD0), while
     its owner (`+0xB0` 0x526560) and known bits (`+0x90` 0x5256A0) are its own. So a gang that knows only a side part
     of an apartment house still counts its block for the gang controlling the anchor.
   - else owned by g (vt `+0x60(g)` `Tile_owned_by_gang` 0x61FCA0: owner `+0x30` non-null with byte `+0xF8` == g):
     block bit set; kind 3 / 9 with vt `+0x11C` == 0 → list `+0x74`.

   The appends (0x434C60 / 0x434F60) skip a pointer already listed. Linked parts (class 0x781260) forward
   `+0x20`, `+0x58`, `+0x60`, `+0x90` to their anchor `+0x6C` and answer `+0x11C` with it (never listed).
3. A local 40 × 32 grid = copy of `+0x04`; every set block (x outer, y inner) sets its 3 × 3 neighbourhood in `+0x04`
   (`BitGrid_set` ignores cells outside).
4. When `Game_gang_by_index(g)` is not null: 0x6D93B0 (`Gang_list_people`: the accountant `+0x488`, the lawyer
   `+0x48C`, the hoods `+0x13C` / `+0x15C`, the gangsters `+0x1BC`, then per lieutenant of `+0xFC` / `+0x11C` the
   lieutenant and his `+0x1A0`, `+0x1E0` and `+0x1C0` (each gangster followed by his `+0x114` squad), add-unique
   0x434960) fills `+0x54` with g's people, then those with `HoodBase_marked_for_gang(our index)` (0x461600: bit
   `8 + index` of `+0x84`) = 0 are unlinked again in place. Ported: `gang_intel::people_of` (the walk is
   `tick::captive::gang_people`), stored as `IntelRecord::people`, filled by `intel_update_world` (test
   `gang_intel::tests::people_list_is_the_marked_part_of_the_gangs_walk`).
   **No shipped code reads it**: the exe's only `0x5A4` record-address sites are the ctor 0x6CAB20,
   `Gang_week_update` 0x6CFB30 (writer 0x6DF4C0), `Gang_ai_turn` 0x6D6070 (writer 0x6DEED0) and Attack Enemy 0x73A3D0
   (which reads `+0x00`); Attack People 28 0x73B3A0, the only handler that scores enemy people, calls 0x6D93B0 into a
   local list of its own instead, and no code creates node 28 (docs/systems/gang_ai.md "dead handlers").

No draws. Golden: 8 cases on a fabricated 8 × 6 block map (empty, a mixed set of kinds / controllers / owners /
known bits / linked parts / border tiles, map edges, list order, per-gang known bits, three random maps), all equal.

World (`WorldIntel`): kind, `a`, `b` from the saved tile; a linked part (kind 3 / 9, `a != -1`) answers as the tile
at in-block (`a`, `b`) (`TODO(verify)`, as `gang_ai_handlers6::WorldScan`); known = bit of the building's
`bits_28`; controller from the tile link `+0x2C` (0x1C..0x1F: `+0x84 & 0x1F`, a gang object: its slot); owner from
`+0x30`: a gang object answers its `gang_index`, any other object nobody (`TODO(verify)`: the original compares that
object's byte `+0xF8`). Grids 40 × 32 (`TODO(verify)` the record ctor's size; the emulator test passes the map's).

On `save A` the records are full: e.g. gang 1 knows 5 illegal and 6 legal businesses of gang 0 (the player)
and hundreds of buildings it owns (controllers there are type 0x0F people), 492 blocks; gang 3's records are
empty.

## Where the World runs it

`gang_ai_turn::tree_turn` calls `intel_update_world(w, gi)` before the tree walk and keeps the four records in
`WorldHandlers::h3.intel` (`gang_ai_handlers3::Extra::intel`). Between step 5 and the planning the original
changes no tile, so this is the same state. A test that builds `WorldHandlers` itself gets empty records (as
before).

Readers wired:
- **Obtain Info (29)**: intel grid of t = `h3.intel[t & 0xF]` (t ≥ 4: none — `TODO(verify)`: the original reads
  past the four records, into the names at `+0x7F4` and beyond the object). With cells: the mean-cell branch (no
  draws), **bug GA22**: the block mean is divided by 5 again (search starts near the map's top-left), fix option
  `InfoInput::fix_ga22`. The TODO(verify) of gang_ai_handlers7.md is settled: the grid holds blocks.
- **Stop Winner (59)**: lists `+0x34` / `+0x14` (positions) and `BitGrid_count` of the grid; the torch / bomb
  orders at the listed businesses, block orders (18: the grid scaled to 200 × 160 tiles, 12: the block grid) through
  `gang_ai_handlers7::block_orders_world` (the explore machinery of Obtain Info, manpower 1). Patrol orders
  (0x675A30) are ported too (`gang_ai_patrol::patrol_orders`, see below); the "no order" note is this run's state.

Also wired (see below): Attack IBusiness / LBusiness (55 / 57) and Attack Protection (56). Attack Enemy's `+0x00`
is the record's saved copy (`World::gang_intel_node`, written weekly by 0x6DF4C0 through
`gang_week_update::intel_week`, read by `gang_ai_handlers2::attack_enemy_input`; the older note that it was taken
from `income_type` directly is stale), and the people list `+0x54` is built as `IntelRecord::people` (step 4 above;
nothing in the exe reads it).

## Readers 55 / 56 / 57 (helper intel2, 2026-10-28)

Rust: `gang_intel::biz_intel_world`, `WorldIntel::uncontrolled_anchors` / `gang_ctrl`, `tile_anchor_39`;
`gang_ai_handlers4::{attack_business, attack_protection, attack_protection_world}`; wiring in
`gang_ai_turn::WorldHandlers` (55 / 57 `attack_business`, 56 `attack_protection_world`). Names:
`re/names_intel2.csv`. Tests: `crates/sim/tests/gang_ai_handlers4.rs` (`handlers4_on_save`,
`handlers4_strategy4_code_read`, `protection_code_read`).

**Attack IBusiness / LBusiness (55 / 57)** now get `h3.intel[t].illegal` / `.legal` as `BizIntel`:
- the business: position, `Tile_anchor` (kinds 3 / 9: a linked part gives the in-block (`a`, `b`) tile,
  `TODO(verify)` as `WorldIntel`), controller = tile link `+0x2C` of the anchor (**linked parts forward vt `+0xA8`
  to the anchor**: 0x6B7880 `mov ecx,[ecx+0x6C]; jmp [vt+0xA8]`), the kill order's place = the controller's home
  bytes `+0x3E/+0x3F` (`Actor::f_3e/f_3f`), its `ObjId` index in `h3.targets`;
- 55 only: the tile at the kind-2 record's `+0x56/+0x58` (`Kind2::rec_56`) when its kind (vt `+0x20`, forwarded by
  0x6B79A0 for a linked part) is 3.
- Strategy 2 (explore) becomes block orders 12 over a map-sized block grid (57's code passes `Map_width_blocks`
  twice to 0x4124E0, i.e. a w × w grid: harmless, no cell beyond the map is set).
- **Strategy 4 ported** (code-read): blocks of the listed businesses (do-while, stops once the shared order counter
  is ≥ 27), all inner 3 × 3 tiles of those blocks (x outer, y inner; the grid walk 0..w, 0..h) of kind 3 / 9, no
  linked part (vt `+0x11C` = 0), vt `+0x68` = 0xF (no gang controls it) in one list; up to 27 times (own counter;
  the shared one is not raised) `rand() % n` picks and removes one: 55 bomb (25) / 57 torch (28), order flags
  `+0x10 |= 4` (`TODO(verify)` the meaning; dropped on the World).
- `save A`: gang 1's 55 against gang 0 lists 5 illegal businesses (3 with a linked kind-3 front) and raids
  8 places + explores 5 blocks; its 57 (War: strategies 4 then 3) torches 18 picked buildings then raids the 6
  legal businesses; gang 2's 57 kills 3 controllers. 55 / 57 are no longer unported there.

**Attack Protection (56, 0x73D500)** — code-read, wired. Target t = `+0x08`; passes 2 at War, else 1; first pass
`attack_strategies(Protection)` (GA4), second = first − 1 (0 → 1).
- 0: copy of the intel grid `+0x04`; while it has cells: order 27 / 28 / 25 by our temper `+0x4BA` (0 / 1 / 2;
  another value reuses a stale order pointer, `TODO(verify)`; no order here) at a random cell (0x414140, one draw),
  blocks within ±5 cleared (0x413090), the cell × 5 (block → tile), snapped by 0x60DCC0
  (`gang_ai_handlers9::snap_uncontrolled`). Case 0 does **not** set `+0x44`.
- 1: up to 27 times while list `+0x74` is not empty: `rand() % n` picks an entry, **removes it from the record**
  (the node list's free-node pool, `+0x10..+0x18`), raid (21) at its `Tile_anchor`. The World writes the shortened
  list back to `h3.intel[t]`.
- 2: patrols 0x675A30 over the intel grid (node `+0x40` − 1 around it): ported (`gang_ai_patrol::patrol_orders_opt`,
  priority − 1, manpower 2).
- 3: block orders 18 on the intel grid scaled to 200 × 160 (0x4124E0 / 0x412BE0 / 0x6753B0).
- Then, unless the own subtree has a 29 (0x677970), when `BitGrid_count(intel grid)` < `BitGrid_count(target
  +0x54C)` / 3 (disassembly 0x73DD32..0x73DD6C; target = `Game_gang_by_index(t)`, kept at EBP−0x54): an Obtain
  Info child (`+0x08` = t | 0x40), handled as in 55 / 57. Result: children → 1; else 2 when `+0x44`, else 0.
- Not met on `save A` (Attack Enemy picks 55 / 57 there).

`TODO(verify)` / open: emulator goldens for 55 / 57 strategies 0–4 with a non-empty list and for 56 (EmuCases with
a fabricated record; order blocks from 0x6751F0 need distinct memory, see gang_ai_handlers4.md "Open"); vt `+0x68`
of a linked part (taken as its anchor's); a controller without the actor part gives no kill order (the original
reads its bytes `+0x3E/+0x3F` anyway); the 0x60DCC0 snap of 56 uses Racket Upkeep's World closures.
