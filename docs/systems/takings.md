# Business takings at the week end (helper run10_ai, 2026-10-28)

Rust: `sim::takings::book_takings` (called in `sim::week` `Gang_week_update` before the finance close).
Test: `crates/sim/tests/run10_takings.rs`.

Money flow of a gang's businesses:

1. During the week / at `Block_week`: a business controlled by a gangster (type 0x1C) credits his `+0x134`
   (`Illegal_business_week` 0x6EC580, `LegalBusiness_week` 0x626DC0); one controlled by the gang object itself
   credits gang `+0x4F4` / `+0x4F0` and cash directly. At an extort / protection / robbery order's end
   (`Lieutenant_order_done`, types 7 / 0x12 / 0x15) the gangster's `+0x134` moves to his lieutenant's `+0x180`.
2. `Gang_week_update` 0x6CFB30, hood list weeklies:
   - lieutenants (`+0xFC`, `+0x11C`), lieutenant week 0x48E140: `+0x138` = `+0x17C` + `+0x180` + `+0x134`;
     skim (hostility − fear ≥ 65 and wage paid < demanded) `attitude × part >> 8` for the legal `+0x17C` and
     illegal `+0x180` parts, added to `+0x13C`; gang `+0x4F0 += +0x17C − skim`, `+0x4F4 += +0x180 − skim`, cash
     `+= +0x138 − +0x13C`; the three takings fields = 0.
   - gangsters running a business (`+0x150` bit 0; gang `+0x1BC`, lieutenants' `+0x1C0`), `Gangster_week`
     0x4C3AA0: home tile `+0x3E/+0x3F` of kind 2 / 3 / 9 not controlled by him → bit 0 cleared, nothing booked;
     else `hoods::gangster_takings` (skim, quirk G8), gang `+0x4F4` (kind 2) or `+0x4F0` (3 / 9) and cash
     `+= +0x138 − +0x13C`, `+0x134` = 0.
3. Finance close (gang_week.md) taxes the result.

**Check inside the autosaves** (saved right after the week end): for gangs 1 and 2 of `save A`,
`save B`, `save D`, `save C`: `+0x4F0` = Σ gangsters on kinds 3 / 9 + own kind 3 / 9 tiles' profit
(`w_56`), `+0x4F4` = Σ gangsters on kind 2 + own kind-2 tiles (`w_46`) + Σ lieutenants' `+0x138`; the test replays
the booking from those fields and gets the saved values and cash back. The human gang 0 differs by a few thousand
(organiser actions after the week end).

`TODO(verify)`: the lieutenant's `+0x138` reset (taken as "= this week's", true in every save) and whether `+0x13C`
is reset first (0 in every save); the lieutenant with a business (booking the same, role change not ported); the
rest of both weeklies (routes, moves, role changes, plain hood week).

## Where the takings fields are filled during the ticks (helper run11 "income", 2026-10-28)

Every instruction in the exe that writes displacement `+0x134` / `+0x17C` (Ghidra `FieldUses.java`, writes and
LEAs) was checked; the person ones are:

| Field | Writer (original) | Rust |
|---|---|---|
| 0x1C `+0x134` += | `Order_collect_step` 0x4CD730 (0x4CDBD3: fee + arrears of each paying business) | `tick::order_business::collect_act` |
| | `Order_extort_act` 0x4DD9C0 (0x4DDBD2 / 0x4DDE6B: the first fee) | `tick::order_business::extort_act` |
| | `Order_raid_step` 0x4D2250 (0x4D2590: the take) | `tick::order_steps3::raid_act` |
| | `Illegal_business_week` 0x6EC580 / `LegalBusiness_week` 0x626DC0 (controller type byte exactly 0x1C) | `week::credit` |
| `+0x134` → `+0x180` (= 0) | `Lieutenant_order_done` 0x495770, report virtuals 0x4CDDA0 / 0x4D1000 / 0x49AE90 / 0x49B0F0 / 0x4D2810 | `tick::order_steps2`, `tick::order_report` |
| `+0x134` = 0 / copy | `Gangster_week` 0x4C3D29, lieutenant week 0x48E376.., 0x4D9E10 (copy) | `takings`, `takings::lt_week` |
| 0x1F `+0x17C` | only `Hood1F_ctor` (= 0), the lieutenant week 0x48E362 / 0x48F55B / 0x48F7E8 (= 0) and the load / save (0x498AE4 / 0x49902F) | (field kept, booked as 0) |

So the lieutenant's "legal" part `+0x17C` is never credited in play (a dead field: it can only hold a value loaded
from a save until the next week end), and a business controlled by a lieutenant (type byte 0x1F) credits neither
him nor the gang: legal → the business's own bank `+0x48`, illegal → nothing (`week::credit` / `Credit::Bank` do the
same). All tick writers are ported and have emulator goldens (`order_steps_golden` `$me+134`); nothing was missing.
