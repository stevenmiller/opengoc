# Economy

Status: **started** (weekly city-capacity drift decoded and verified). Tables: [tables.md](../formats/tables.md)
(`economics.txt`), save layout: [save_state.md](../formats/save_state.md) chunk 1. Economy object = game `+0x998`.

## Weekly city-capacity drift (`Economy_week_drift` 0x46EE80)

Called once per week from `Week_end` 0x65FA00 (`this` = game `+0x998`), after the dead objects of the week have
been removed and before the per-block step `0x5511A0`. Read from the disassembly.

For each code slot `s` in **0 (commercial), 1 (industrial), 3 (warehouse — file id 4), 7 (interactive
residential)**, in that order, and each record `i` in `first[s] .. first[s] + count[s]` (`first` = economy
`+0x24 + 4s`, `count` = `+0x04 + 4s`; records = 0x84-byte array at `+0x48`):

```
step  = (((rec+0x5C CC Min + rec+0x60 CC Max) >> 1) + 99) / 100      int32, SAR, C division (truncates)
d     = (int8)(rand() % 101 - 50)                                     game rand 0x712500, one call per record
last  = (int8)(rec+0x53 trend + d)          -> stored in rec+0x54
if last < 0:  rec+0x58 CC += step;  trend -= 1                       (int8 wraps)
elif last > 0: rec+0x58 CC -= step; trend += 1
(last == 0: nothing)
```

- Slots 2 (empty land), 4 (residential), 5 (charity), 6 (municipal) never drift.
- CC (`+0x58`, the city-capacity value, how many businesses of this type the city supports — `TODO(verify)` how it is
  used) is **not clamped** to CC Min..CC Max: Min/Max only set the step (1 % of the middle, rounded up).
- The momentum `trend` (`+0x53`) is pushed further in the direction it already points (a negative `last` makes
  it more negative), so CC keeps moving one way for many weeks; only the 8-bit wrap-around of `trend` at
  −128/127 turns it round. Reproduced as coded (`TODO(verify)` whether this is intended: the effect is a slow,
  long-period oscillation of the capacity).
- `+0x53` / `+0x54` are not in `economics.txt` (0 in a new game) and are saved in chunk 1 (the two bytes after
  Mx POut).
- The `ECX` values 0x12D..0x130 loaded before each `rand` call are ignored by `rand` (leftover caller ids).

Rust: `sim::economy::{capacity_step, weekly_capacity_drift, weekly_drift_all}`.

**Verified** against the original: `0x46EE80` run in the emulator (EmuCall oracle, `this` set by a jump hook
on its thunk `0x4052DB`) on six fabricated records covering positive/negative/zero steps, trend overflow at
127 and −128 and a skipped slot, seed 12345: every trend, last value, capacity and the final RNG seed equal the
Rust function (test `economy::tests::matches_the_original`).
