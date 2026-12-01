# Weekly turn, part B (calls 14–26 of `Week_end` 0x65FA00)

One line per function, in call order. "this" from the disassembly of `Week_end` (the decompiler drops it).
Names: `re/names_weekly_B.csv`. All are game state (none is UI/sound only).

| # | Address | Name | this / when | Purpose | Status |
|--:|---------|------|-------------|---------|--------|
| 14 | `0x5511A0` | `Block_week` | each block, row by row | lot countdown, new buildings on empty lots (rand), illegal/legal business weekly profit, land value follows the building count | rescale + countdown + illegal profit **verified**, Rust `sim::city_week`; lot building (0x550830/0x54F6B0/0x54FA60) and legal business (0x626DC0) `TODO` — [city_week.md](city_week.md) |
| 15 | `0x6654C0` | `City_property_flags_week` | game | flag 0x40 = NOT 0x100 on every building; flag 0x200 → building sold (cash, `+0x4F8`) | decoded, `property_flags_week`; sale value `TODO` — [city_week.md](city_week.md) |
| 16 | `0x46C4B0` | `IsHumanGang` | players 0x7C0014 | byte `+0x5FC + gang` | trivial, done |
| 17 | `0x6D1410` | `Gang_succession` | human gangs that are out (and later AI gangs) | successor / breakaway gangs from a beaten gang's hoods | qualification **verified**, split arithmetic in `sim::gang_split`; gang creation outlined — [gang_split.md](gang_split.md) |
| 18 | `0x6E0890` | `Gang_rebuild_property_lists` | each gang | rebuilds the gang's building lists from the map (below) | decoded (doc only) |
| 19 | `0x557A40` | `Block_clear_destroyed` | each block | destroyed buildings (flag 0x80) → 0x557AF0 | outlined — [city_week.md](city_week.md) |
| 20 | `0x660B70` | `Objects_week` | game | weekly update / removal of people, type 0x24, type 0x23, hoods (below) | decoded (doc only) |
| 21 | `0x663080` | `Court_staff_top_up` | game | type 0x15 / 0x16 people up to the Constants.txt counts | decoded, `staff_to_create` — [city_week.md](city_week.md) |
| 22 | `0x4BD310` | `Election_week` | game `+0x2554` | mayor election week, shares, winner | shares **verified**, `sim::election`; gang vote helpers `TODO` — [election.md](election.md) |
| 23 | `0x484CF0` | `Court_cases_week` | game `+0x6F20` | trial progress, opens/closes court cases | open/close decoded, `sim::court_week`; trial/verdict outlined; **G2 lead** — [court_week.md](court_week.md) |
| 24 | `0x6CFB30` | `Gang_week_update` | each gang, after its virtual `+0x54` | people upkeep, suspicion/hostility decay, tax and cash, records | finance **verified**, `sim::gang_week`; list upkeep outlined — [gang_week.md](gang_week.md) |
| 25 | `0x4F5860` | `FbiSuspicion_week` | FBI object, per gang (only if game `+0x2A0`) | FBI suspicion | done earlier — [police_fbi.md](police_fbi.md) |
| 26 | `0x669390` | `Business_tally_week` | game | per-gang counts of owned / run buildings per economics record | decoded, `sim::city_week::tally` — [city_week.md](city_week.md) |

Between 22 and 23 `Week_end` calls the virtual `+0x50` of game `+0x2A4` (mayor), `+0x29C` (police) and
`+0x54`/`+0x50` of `+0x2A0` (FBI) — not part of this table.

## `Gang_rebuild_property_lists` 0x6E0890 (`this` = gang)

Empties the gang's lists `+0x1DC`, `+0x1FC`, `+0x23C`, `+0x25C` (not `+0x21C`), then scans the tile map
**x = 0..199 outer, y = 0..159 inner** (hard-coded 200 × 160) and, for every tile that is its own anchor, with
controller `c` (virtual `+0xA8`; "ours" = `c` is this gang, or a type-0x1C hood whose `+0x74` is this gang), state
(virtual `+0xC8`) != 3, flag 0x80 clear and countdown byte `+0x34` == 0, appends it (no duplicates) to:

| Kind | Condition | List |
|------|-----------|------|
| 2 (illegal business) | ours | `+0x1FC` |
| 3, 9 | ours | `+0x1DC` |
| 3, 9 | controller is someone else (not 0x1C/0x1E), owner (virtual `+0xB0`) is this gang, state **== 0** | `+0x21C` (never emptied here) |
| 6 | ours | `+0x23C` |
| 7 | ours | `+0x25C` |

The list order (map order) matters for later weekly steps that walk these lists (e.g. `+0x1FC` in 0x6CFB30).

## `Objects_week` 0x660B70 (`this` = game)

Walks, in list order: people list `+0x04` (types 0x10/0x18), list `+0x144` (type 0x24), list `+0x44` (type 0x23),
hood list `+0x64`. For each object: state field (`+0x24 & 0x38000000`) == 0x10000000 (state 2, dead) → removed from
the list (0x523E30 / 0x6716B0 / 0x4A1740); otherwise its weekly virtual `+0x50`. Type 0x23 objects always get
`+0x50`, and are then removed together with their followers (list `+0x7C`, each removed and deleted) unless the
tile at their position (`+0x3E`, `+0x3F`) is a kind-3 building whose business type (virtual `+0x12C`) is 139
(0x8B) — `TODO(verify)` that this is the church (type 0x23 = religious leader, 0x19 = followers).

## Not done / open

- `0x626DC0` (legal business weekly update, virtual `+0x10C`), `0x6ED5C0` / `0x6ED7A0` (illegal income/costs),
  lot building 0x550830 / 0x54F6B0 / 0x550A70 / 0x54FA60, `0x557AF0`, gang list upkeep in 0x6CFB30, `0x75DA90`
  (lawyer's weekly cost), `0x6DD2A0`, 0x4BDA70 (gang votes), the trial/verdict 0x485030 / 0x484670, the creation of
  successor gangs in 0x6D1410.
- Meanings of gang `+0x4F0..+0x518`: `+0x4F4` = illegal income (credited by 0x6EC580), `+0x4F8` = income from
  property sales (0x6D8E60), `+0x514` cash; `+0x4F0` probably legal income; `+0x4FC..+0x508` expenses `TODO`.
