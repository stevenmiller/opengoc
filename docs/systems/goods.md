# Weekly goods delivery and sale (`GoodsWeek` 0x41E260)

Status: **decoded** from the disassembly; the sale income is **verified** against the original (EmuCall oracle);
the delivery passes are reproduced from the code (`TODO(verify)` with real buildings in the emulator).
Rust: `sim::goods`.

At the start of the next week (week-processing step 8) the ledgers are reset and recounted and goods are moved
between the gang's buildings: [goods_ledger.md](goods_ledger.md) (run 35 N6, emulator-checked).

Called by `Week_end` 0x65FA00 four times, `this` = the goods ledger of gang `i` at game `+0x84A4 + 0x8C·i`
(the gang's `GangStats`, saved in chunks 6–9, start at ledger `+0x20`; `+0x88` = the gang object).

## Ledger fields (offsets in the ledger)

| Offset | Meaning |
|-------:|---------|
| `+0x00` | list of deliveries (12-byte list nodes `{item, next, prev}`, count `+0x0C`); item = `{object, u32 flags, u8 amount}` |
| `+0x40, +0x44, +0x48` | pending goods of this week: liquor, stolen goods, counterfeit ("first" counters) |
| `+0x64, +0x68, +0x6C` | the same for deliveries with flag bit 2 ("second" counters, `TODO(verify)` meaning) |
| `+0x4C, +0x50, +0x54` / `+0x70, +0x74, +0x78` | backlog: what could not be stored, accumulated week by week |
| `+0x58, +0x5C, +0x60` | 100 × amount of deliveries stored in a building (the per-good updates 0x41F3D0 / 0x41F5D0 / 0x41F7D0, goods_delivery.md) |
| `+0x7C, +0x80, +0x84` | quantities sold this week: 100 × amount of flag-4 deliveries that reached an open building of kind 2 / 3 / 6 or a kind-8 tile (the same updates, goods_delivery.md) |
| `+0x88` | the gang |

Goods kinds 0/1/2 match the business-table columns Liquor, Stolen, C.feit (tables.md, economy `+0x4E..`).

## Order of work

1. **Deliveries** (`0x41E140` per item, in list order): kind = `flags & 3`. If `flags & 0x10` (arrived): add the
   amount byte to the second counter if `flags & 4`, else to the first. Otherwise the item's own update
   (`0x41F3D0` / `0x41F5D0` / `0x41F7D0` for kinds 0/1/2) runs; if it returns 0 the item gets `0x10` and
   `0x41E140` is called a second time (so it is counted now).
2. **Liquor**: demand `a = +0x40 + +0x64`. Capacity `S` = sum over the gang's list `+0x1FC` of the free space
   `0x6EDAB0` of every qualifying building with business type byte `+0x54 == 0x0C`. If `a == 0` or `S == 0`
   nothing happens (not even the overflow pass). Else a pass over `+0x1FC` (proportional if `a < S`, else fill),
   adds by `0x6EDBC0` (stock `+0x68 += 100·amount`); then, if something is left, an overflow fill pass over the
   gang's list `+0x23C` (free space `0x52CB90`, add `0x52CC40`).
3. **Stolen goods**: demand `+0x44 + +0x68`, capacity `0x41A640` (sum over `+0x1FC` buildings with business types
   1, 4, 6, 7, 9, 11, 12, 14 via `0x6EDE30`, plus `+0x1DC` buildings via `0x628910`) — but the pass visits only
   list `+0x1DC` (`0x6288A0` / `0x628990`); overflow over `+0x23C` (`0x52CD20` / `0x52CDC0`).
4. **Counterfeit**: demand `+0x48 + +0x6C`, capacity `0x41A860`; passes over `+0x1FC` (`0x6EE090` / `0x6EE140`)
   then `+0x1DC` (`0x628B80` / `0x628C10`) sharing one bonus counter; overflow over `+0x23C` (`0x52CEA0` /
   `0x52CF20`).
5. Free the delivery list (each item's object via its vtable `+8`).
6. Pending first/second counters are added to the backlog counters (`+0x4C += +0x40`, … `+0x78 += +0x6C`).
   They are not cleared here.
7. **Sale**: `income = (q0/100)·p(q0) + (q1/50)·p(q1) + (q2/10)·p(q2)` with `q = +0x7C, +0x80, +0x84`, C integer
   division and the price ladder `p(q)`:

   | q | ≤ 700 | ≤ 1500 | ≤ 2300 | ≤ 3100 | ≤ 3900 | ≤ 4700 | ≤ 5500 | more |
   |---|---:|---:|---:|---:|---:|---:|---:|---:|
   | p | 90 | 85 | 80 | 75 | 70 | 65 | 60 | 50 |

   Gang `+0x4F8` (weekly income) and `+0x514` (cash) both grow by `income` (i32).

"Qualifying" building (every pass): vtable `+0x88` has bit `0x100`, vtable `+0xC8` returns 0, vtable `+0xA8`
(owner) is non-null and its type byte `+0x0A` is not 0x1E (a gang boss).

## Passes (exact control flow)

All passes share one register (`EDI` in the original, `carry` in `sim::goods::run_pass`), starting at 0 when the
function is entered and never reset between goods or lists:

- **Proportional** (`a < S`): `bonus = div(S, a).rem` (CRT `div` 0x76A760 with **S first** — a quirk: it is not
  the shortfall of the rounding). Per building in list order: if it qualifies, `carry = value`; if the value is
  non-zero, `carry = a·value / S` (i32, truncating) and, while `bonus != 0`, `bonus -= 1; carry += 1`. If `carry`
  is non-zero the building gets `carry`, then `carry = 0`.
- **Fill** (`a ≥ S`) and **overflow**: per building: if it qualifies, `carry = value`; if `carry != 0` the
  building gets `carry`. `carry` is **not** cleared, so a non-qualifying building right after a filled one gets
  the same amount again (original bug, reproduced; it also leaks into the next good's first pass).
- After each add the amount is taken from the pending counters: from the first counter while it is non-zero (an
  amount larger than it empties it and takes the rest from the second), else from the second (which may go
  negative).

The overflow pass runs only if `a − (sum of adds)` is non-zero after the main pass(es).

## Verified

`0x41E260` run in the emulator (`an analysis script 41e260 … @30000000`, ledger at 0x30000000 with one empty delivery,
gang at 0x20001000 without buildings, `free_wrapper` stubbed) — sale quantities (650, 3000, 6000) and
(−150, 701, 4700) with gang `+0x4F8` = 1000, `+0x514` = 5000 gave 36040 / 40040 and 32650 / 36650, equal to
`sim::goods::sale_income` (test `sale_income_golden`). The backlog step (`+0x4C` 3 → 10 with `+0x40` = 7,
`+0x70` 2 → 7 with `+0x64` = 5) matched as well.

`TODO(verify)`: the passes with real building objects (needs vtable stubs); what fills `+0x7C..+0x84`; the
meaning of delivery flag bit 2.
