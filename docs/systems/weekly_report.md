# Weekly statistics: heat map, power shares, most wanted, history

Rust: `sim::weekly_report`. Called from `Week_end` 0x65FA00 (order in weekly_turn_C.md).

## Block heat map (start of `Week_end`)
Every block's byte `+0x74` is set to 0 and the maximum of its i16 `+0x76` taken (starting at 0, rows then
columns). If the maximum is non-zero, `+0x74 = +0x76 × 255 / max` (C `idiv`, stored as a byte; negative values
give wrapped bytes). Read from the disassembly at 0x65FAB2..0x65FB72. `TODO(verify)` what `+0x76` measures (it is
not cleared here).

## `PowerShare_week` 0x6608E0 (`this` = game) — **verified**
For each gang `i` (game `+0x1FC + 4i`) that exists and is not out (`+0x24 & 0x38000000 == 0`):
```
power = (cash < 20 000 000 ? cash / 1000 : 20 000)       cash = gang +0x514, C division (toward zero)
      + people (0x6D8B80: 1 + advisors +0x488/+0x48C + counts +0x108, +0x148, +0x168, +0x128, +0x1C8 + list sums)
      + bits(+0x54C) / 3                                  0x4125C0: popcount of a BitGrid (table 0x79AC60)
total = Σ power (i64); if total ≤ 0: total = 1
share[i] = power × 100 / total (i64, truncating)  → game +0x2598 + 4i (u32, low half); other gangs 0
```
The maximum share is computed but not used (dead code). `+0x2598` is saved in chunk 2 (`u8[16]`).

Verified: emulator runs with three sets of four gangs (game at 0x30000000) gave [20, 0, 0, 79],
[100, 0, −400, 100], [49, 0, 0, 49] = `power_shares` (test `power_shares_golden`).

## `MostWanted_week` 0x5C4C20 (`this` = game)
Clears the 6 slots game `+0x1E4` and the count `+0x2EE4` (also cleared by `Week_end` itself), then offers
(`0x5C52E0`) every person of the gangs: per gang 0..3 the advisors `+0x488`, `+0x48C`, the boss, then for each
lieutenant in `+0xFC`: the lieutenant, his hoods (`+0x1A0`), his `+0x1C0` list and their `+0x114` lists
(gangs 0, 1 inline, gang 2 through the iterator 0x5CD470/0x5CD490, gang 3 through 0x5C4E20 — `TODO(verify)` all
visit the same people), then every member of game list `+0x64`. Offer rule: suspicion `s` = i16 `+0x7C`, only if
`s > 9` and `+0x84 & 0x80 == 0`; insert before the first entry with a lower suspicion (ties: the earlier stays
first); when full (6) only if the last one is lower (it drops out). Finally every listed person gets bits
`0x100|0x200|0x400|0x800` in `+0x84` (0x4615A0 for gangs 0–3: known to every gang, `TODO(verify)`).

## `History_week` 0x43B370 (`this` = `g_last_week_report` 0x7C0038)
8 weeks × 4 gangs × 6 i32 at `+0x20` (row `0x60` per week, `0x18` per gang), count `+0x320`:
- slot = count; if count == 8: move weeks 1..7 down (memcpy 0x2A0 bytes) and use slot 7.
- per gang (null → zeros): `+0x00` net worth (0x6DD2A0), `+0x04` blocks with byte `+0x6A + gang` set,
  `+0x08` hoods = gang `+0x528` − 1 per advisor present, `+0x0C` average of byte `+0x9C` over the gang's people
  (0x43B990), `+0x10` gang `+0x834`, `+0x14` suspicion (`+0x7C`).
- `+0x324`, if still 0: number of blocks with i32 `+0x64` in 1..18.
- count += 1 up to 8.
- A gang whose flags `+0x24 & 0x38000000 == 0x10000000` has its column (by gang byte `+0xF8`) cleared in all 8
  weeks.

The game-end checks read the newest row (game_end.md). Read from the decompiler; `TODO(verify)` in the emulator.
