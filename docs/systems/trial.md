# Trials and verdicts

Status: **decoded and verified** (emulator oracle, golden tests). Rust: `sim::trial`. Opening/closing cases:
[court_week.md](court_week.md) (`sim::court_week`). Names: `re/names_weekly_leftovers.csv`.

Only the verdict uses random numbers: **one `rand()`** (a lawyer defends) or **two** (no lawyer), drawn only when a
trial ends with jurors and a judge.

## `Court_progress_week` 0x485030 (`this` = game `+0x6F20`, the case list)

Runs first in `Court_cases_week` 0x484CF0, before new cases are opened. For each case `c` (12-byte record, see
court_week.md) in list order; the event is looked up by id `c+4`: `c+2 != 0` → game `+0x29C` (0x5785E0), else game
`+0x2A0` (0x4F79D0). Settled (crime_events.md): `+2` is the **police** flag (police events have `+0x20` = 0, FBI events 1), now `CourtCase::police`. Note: the "judge" of the verdict (event `+0x34`, `Judge_pick` on list `+0x104`) is the attorney (type 0x16); the judge proper (type 0x15, list `+0xE4`) is event `+0x30`.

```
no event:                         c.state = 3, c.verdict = 3, c.weeks = 1
held = some involved person (event +0x10[0 .. +0x0C]) has +0x84 bit 0x80 (arrested) and is not dead
       (life state +0x24 & 0x38000000 != 0x10000000)
if (!held or event state == 3) and c.state != 3:
                                  c.state = 3, c.verdict = 3, c.weeks = 1, event state = 7
else by c.state:
0 (waiting): c.weeks -= 1
     if c.weeks == 0 or every person is arrested: state 1 (trial), weeks 4
     else if Squeal_check(event) (0x724AD0): state 2, weeks 4
1 (trial):   c.weeks -= 1; if 0: weeks 1, state 3, event state 7, c.verdict = Court_verdict(c) (0x484670)
     verdict 1: every person's +0x84 bits 0x80 and 0x40 cleared (acquitted)
     otherwise (2 **or 3**): for each person p in order:
         if p in a gang (+0x74):
             if event type +6 in {0x25, 0x29, 0x2C..0x3A} and a judge (event +0x34) and
                p.loyalty (+0x9C) + COURT_LOYALTY_ADD (0x902AB0, 100) < judge +0x70:
                 g = gang +0xF8; if FBI(+0x2A0) i32 +0x174+8g < event +0x24:
                     FBI +0x170+8g = event type, FBI +0x174+8g = event +0x24      (prosecution of the gang)
             p.+0x84 &= ~0x80; gang.0x6D87A0(p) (drops p from the gang's accountant +0x488 / lawyer +0x48C /
             hood list +0x13C; bit 0x200000 → 0x6D40A0(-2)); p's gang bits (+0x84 & 0x1F) restored
             p moved from game list +0x124 to the jail list +0x1A4 (unique append)
         if p is a gang boss (type 0x1E): p.+0x4CD = 1  (whether in a gang or not; makes gang_must_go true)
2 (squealed): c.weeks -= 1; if 0: state 1, weeks 4
3 (closed):  if c.weeks == 0: event state 6 (bits 0, 3, 4 cleared, | 6), Case_remove 0x4849C0
                              (unlinks the case node, frees the case; walks the event's perpetrator array with an
                               offset +4 per visit while CrimeEvent_remove_perp 0x4037EC drops each visited one, so
                               only positions 0, 2, 4, .. are visited, bug GL2; a visited one found in the jail list
                               +0x1A4 leaves it and gets virtual +8 = retire; emulator golden run20_courts)
             else: c.weeks -= 1, event state 7
```

**Bug GL1** (BUGS.md): verdict 3 ("no verdict": first person slot empty, no jurors, no judge available) is treated
as guilty. `sim::trial::progress_case(.., fix_gl1, ..)`.

### `Squeal_check` 0x724AD0 (`this` = event)

```
q = 0
for each person p: if arrested:
    if event +0x20 is 0 or 1: q = investigator (event +0x2C) ? investigator +0x70 >> 3 : 16
    if p.loyalty >> 3 < COURT_INVESTIGATOR_SQUEAL_ADD (0x902824, 0) + q: squeal; stop
if squeal: every person not arrested gets +0x84 |= 0x40; an EventLog crime-solved record;
           result false again when all people are arrested
```

## `Court_verdict` 0x484670 (`this` = case)

```
event not found: return 1
p0 = first involved person; if p0 null or event state 3: return 3
g = p0 +0x84 & 0x1F                                  (the accused gang)
n = event u8 +0x38 jurors (event +0x3C: 8-byte entries, first dword = the juror)
sum = Σ Actor_hostility(juror, g)                    (0x5A2AB0: byte +0x18+g, 0 for g >= 4)
if n == 0: return 3
avg = (sum + n - 1) / n
if event +0x34 (judge) null: judge = Judge_pick() (0x7252A0); none → return 3
                             event +0x34 = judge; judge i32 +0x74 + 4 * (event u8 +0x40) += 1
case = (Actor_hostility(judge, g) + judge u8 +0x70 + 2 (event i32 +0x24 + avg)) * COURT_CASE_AGAINST_MUL (0x902818)
L = g < 4 and gang(game +0x1FC + 4g) +0x48C (lawyer) ? lawyer u8 +0x80 : rand() % 40 + 80
defence = ((L >> 1) + rand() % 66 + 255) * COURT_CASE_FOR_MUL (0x902B40)
return defence < case ? 2 (convicted) : 1 (acquitted)
```
`Judge_pick` 0x7252A0: game list `+0x104`, the first judge with the smallest `+0x7C + +0x80 + +0x74 + +0x78`
(start 9999, strict `<`, stops when the minimum is 0). No RNG.

## Verification

`an analysis script`, `-Proj 3`, fabricated case / event / jurors / judges / gangs / FBI object:
- 0x484670: 8 runs (judge given or picked incl. the stop at 0, lawyer / none / skill 0, accused gang 5, no jury,
  dropped event, event missing, both multipliers) → `sim::trial` test `golden_verdict`.
- 0x485030 on a one-case list (event lookups stubbed to the fake event; verdict stubbed to 1 or 2): 11 runs covering
  every state, the squeal test with and without investigator, conviction (jail list counts, list `+0x124`, FBI
  prosecution record, boss `+0x4CD`), acquittal, removal of a closed case, a dead prisoner, a dropped event →
  `golden_progress`.
