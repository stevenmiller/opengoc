# Court cases: weekly step (`Court_cases_week` 0x484CF0)

Status: **case opening/closing decoded**; the weekly trial progress `Court_progress_week` 0x485030 and the
verdict 0x484670 are decoded and verified in [trial.md](trial.md) (`sim::trial`). Rust: `sim::court_week`. Related: crime-event state machine 0x723FC0 and bug G2
([BUGS.md](../BUGS.md)), [police_fbi.md](police_fbi.md).

The cases closed this week (state 3) are printed by the next newspaper ([newspaper.md](newspaper.md) "Court cases",
0x5987A0, run 34 N).

`this` = game `+0x6F20` (the court-case list). Called once per week from `Week_end`. **The list is saved in
chunk 16** (`Chunk16_read` 0x485C40: per case `+0..+3`, `+8`, `+4`; `formats::save::misc::Chunk16Entry`, empty
in every shipped file). World adapter: `sim::court_week::court_cases_week` (week step 18; test
`justice_week::court_cases_on_save`).

```
Court_progress_week()                                      (0x485030, below)
for each crime event e of the police object (game +0x29C) list +0xF8, then of the FBI object (game +0x2A0) list +0x138:
    s = e[+0x14] & 0x1F
    s == 5 and no case with id e[+0x08]:  append CourtCase{state 0, weeks 4, police = (e[+0x20] == 0), verdict 0, id}
    s == 3 and a case exists:             e[+0x14] = (e[+0x14] & ~0x18) | 7;  case.state = 3, verdict = 3, weeks = 1
```
Case record (12 bytes, ctor 0x484500): `u8 +0 state, u8 +1 weeks, u8 +2 police flag (event +0x20 == 0), u8 +3 verdict, u32 +4 event id,
u8 +8`. `sim::court_week::{sync, CourtCase}`.

**Bug G2 — when the crime-event update runs (traced 2026-10-22).** `CrimeEvent_update` 0x723FC0 has one caller,
0x723DA0 (decrements bits 0x60 of `+0x14`, runs the people clean-up 0x724770, then 0x723FC0; types 0x2C..0x39 first
run 0x723E50). 0x723DA0 is called only from two loops, both inside a **weekly** virtual method (vtable slot `+0x50`):

| Object | vtable | slot `+0x50` | Event list walked | call sites |
|--------|--------|-------------|-------------------|-----------|
| police sub-object (game `+0x29C` + 0x48) | 0x77FC20 | 0x56D5E0 | `+0xB0` (= police `+0xF8`) | 0x56E249, 0x56E36D |
| FBI sub-object (game `+0x2A0` + 0x48) | 0x77F298 | 0x4F4340 | `+0xF0` (= FBI `+0x138`) | 0x4F4A06, 0x4F4B01 |

Per event in that loop: state 1 → special path; state 3 → `if e[+0x28] { e[+0x28] -= 1 } else` unlink, EventLog,
0x724DD0, delete; state 6 → unlink/delete; else 0x723DA0. `Week_end` 0x65FA00 calls police `+0x50` at 0x660036, FBI
`+0x54`/`+0x50` at 0x66004B/0x660052, and **then** `Court_cases_week` at 0x66005B. The only writer of state 5 is
0x724284 (inside 0x723FC0, case 4; it also sets `+0x28` = byte game `+0x1707 + 0x20·e[+6]`, then the common
`+0x28 -= 1`). So an event that goes 4→5 gets its case **in the same week**, and the next week's state-5 lookup
(0x724503 → `CourtCases_find`) finds it. **Conclusion: the ordering does not drop in-court events; G2 is not this.**
`+0x28` is not tested in state 5, so it does not matter there. Writers of state 4 (the crime-solved state): 0x56DDBA (police
weekly), 0x4F483C (FBI weekly), 0x4F5C75 (0x4F5AE0), 0x580F37, 0x743185 (detective 0x7425E0).

Remaining suspects (before court): events never reach 4; or stay in 4 because no involved person has `+0x84` bit 0x80
(arrest, set at 0x49A530 / 0x6F8FB4) — note 0x724770 removes every involved person whose life state is not 0 (except
"replaced" with a type 0x1A..0x1F successor), so an arrested hood whose life state changes leaves the event; or the jury
of 12 / `+0x28` = 0 drop in case 4. **x32dbg checks** (game running, memory only): byte 0x7C008C = 1 → EventLog.txt;
breakpoints 0x724284 (event goes to court), 0x484DDB (case opened), 0x72450C (state-5 "not there" drop — expected
never to hit), 0x743185 / 0x56DDBA (crime solved), 0x72446B (case-4 drop: `+0x28` = 0 or jury < 12).

**Rust `--fix-bug G2`**: keep the order (event update before `court_week::sync`); as a minimal, safe fix make the
state-5 "no case" branch open the case (`CourtCase{state 0, weeks 4, police = e[+0x20] == 0}`) instead of dropping
the event. That only matters if a state-5 event can exist without a case (e.g. a save made between the two steps); it
does not fix G2 if the real cause is upstream — confirm with the breakpoints above first.

## Conviction and the gang 

A convicted person in a gang leaves it through `Gang_remove_member` 0x6D87A0 = `sim::actions::sack` (loyalty −2 for
all members when he had `+0x84 & 0x200000` (0x6D40A0 → 0x463400 per member); looked up by id `+0x40` as accountant
`+0x488`, lawyer `+0x48C`, in `+0x13C`, `+0x15C`, as a lieutenant of `+0xFC` / `+0x11C` or in a lieutenant's squad
(virtual `+0x150`), or a gangster of `+0x1BC`; released with virtual `+0x108` (hood 0x6F9300: hostility +0x40
toward the gang, `+0x78` = old gang, gang bits 0xF, `+0x74` = 0, `+0xBC` = `+0xC0` = 0, appended to game list
`+0x124`; the arrest bit was cleared just before, so 0x668AD0 is not reached). `court_week` then puts his gang
bits back and moves him to the jail `+0x1A4`. Only people with a gang (`+0x74`) are moved; for a gang boss
(type 0x1E, jailed or not) `+0x4CD` = 1. A convicted lieutenant (0x48D500: squad to the pool `+0x158`, new Hood,
`Hood_copy_from` 0x6F8C60, copy released with vt `+0x108`, old vt `+8`) / gangster (0x4D93F0) leaves as a new plain
hood copy (type 0x1D, same game id) for hire in `+0x124`, and the old, retired object (life state 3, game list
`+0x24`) is what is jailed: 0x485030 keeps using the event array's old pointer (**bug GL3**, docs/BUGS.md; emulator
golden `run20_courts_convict`, run 20 K: draws, seed, case, judge, jail entries, the copies, list counts all equal).
Rust: `CourtWeek::jailed_replaced` counts them; `court_cases_week_opts(.., fix_gl3)` jails the copy. After the jail
add, 0x436260 (list cursor reset: cursor = head, flag `+0x1C` = 1) runs when the jail cursor `+0x1AC` is 0 (memory
only). Test `justice_week::court_cases_on_save` (1 of 1 convicted left
his gang).

## `Court_progress_week` 0x485030 (outline; full spec in [trial.md](trial.md))

For each case: event = lookup by id (FBI list if `+2`, else police). No event → case closed (state 3, verdict 3).
If none of the event's people (`+0x10[0 .. +0x0C]`) is still arrested and alive, or the event is in state 3, the
case is closed and the event set to state 7. Otherwise by case state:
- 0 (waiting): `weeks −= 1`; when 0 (or nobody is free) → state 1 (trial), weeks 4; else if 0x724AD0() → state 2,
  weeks 4.
- 1 (trial): `weeks −= 1`; when 0 → state 3, event state 7, `verdict = Verdict(case)` (0x484670: jury of
  `e[+0x38]` people summing their hostility toward the accused's gang, a judge picked by 0x7252A0 (load counter
  `+0x74 + 4 * e[+0x40]` += 1), the gang's lawyer `+0x48C` … `TODO`). Verdict 1 → acquitted: bits 0x80/0x40 of every
  involved person's `+0x84` cleared. Otherwise the people are convicted (removed from game list `+0x124`, added to
  game list `+0x1A4` — jail — `TODO`); for FBI-type crimes (event `+6` in 0x25, 0x29, 0x2C..0x3A) a convicted
  hood whose loyalty `+0x9C` + `g_const_court_loyalty_add` (100) is below the judge's byte `+0x70` makes the FBI
  record a prosecution of the gang (FBI `+0x170 + 8g` = crime type, `+0x174 + 8g` = event `+0x24`, if larger).

Gang `+0x48C` (type 0x1B) is the gang's **lawyer** (used by the verdict); `+0x488` (type 0x1A) the accountant.
