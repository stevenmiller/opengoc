# Hoods (gang members and people for hire)

Status: **partly verified**. Generation, the weekly wage/loyalty step, the wage payment and a gangster's business
takings are verified against the original (EmuCall oracle); gang size and wage bill are checked against the
shipped saves; recruiting and the role changes at the week end are read from the code. Rust: `sim::hoods`
(`crates/sim/src/hoods.rs`), save checks in `crates/sim/tests/hoods_saves.rs`. Names: `re/names_hoods.csv`.
Orders are in [orders.md](orders.md).

## The classes

The debug panel 0x719F90 names every person type; the hood classes all derive from `HoodBase` (ctor 0x460120,
load 0x460BD0):

| Type | Debug name | Ctor / size | Role |
|------|-----------|-------------|------|
| 0x1D | (hood) | 0x6F1AC0 / 0xCC | plain hood: a person for hire (game lists `+0x64`, `+0x124`) or a gang member without a role (lieutenant squad, gang lists) |
| 0x1C | "gangster" | 0x4C3760 / 0x160 | a hood carrying out orders this week (under a lieutenant, `+0x1C0`), or running a business (gang `+0x1BC`, flag `+0x150 & 1`) |
| 0x1F | "lieutenant" | 0x48C950 / 0x284 | 0x1C + the week's orders, a squad and an hourly schedule (gang `+0xFC`, `+0x11C`) |
| 0x1A | "accountant" | 0x4BED80 / 0x110 | gang `+0x488`; also for hire (found in businesses, Population_week) |
| 0x1B | "lawyer" | 0x75C450 / 0x128 | gang `+0x48C`; pays the bribes in its list `+0xCC` (0x75DA90) |
| 0x1E | "gang leader" | 0x6CAB20 / 0x844 | the gang object (docs: gang_week.md) |

The 0x1C / 0x1F objects are **roles**: at the week end the lieutenant turns his gangsters back into plain
0x1D hoods (copy 0x6F8B60, the 0x1C is deleted) — see [Week end](#week-end-roles-and-lists).

### Gang lists (gang object offsets; `List` = 0x1C-byte list, count at `+0xC`)

| List | World field | Contents |
|------|-------------|----------|
| `+0xFC` | `t1f_a` | lieutenants (0x1F) |
| `+0x11C` | `t1f_b` | lieutenants, second list (`TODO(verify)` difference) |
| `+0x13C` | `hoods_a` | hoods without a lieutenant |
| `+0x15C` | `hoods_b` | jail: a lieutenant's `+0x1E0` hoods (his arrested men) when he is dissolved / demoted / arrested (vt `+0x158` 0x48D8F0, run 35 L3); not in the AI's free pool |
| `+0x1BC` | `t1c` | gangsters running a business (0x1C with `+0x150 & 1`) |
| `+0x27C` | `any` | people found by recruit orders, not yet hired (types 0x1A/0x1B/0x1C/0x1D/0x1F; a people-up-for-recruitment line in the AI log 0x6D7080) |
| `+0x19C` | `vehicles` | the gang's vehicles in use (cars / trucks; ticked every tick, [vehicles.md](vehicles.md)) |

Lieutenant (0x1F) lists: `+0x1A0` squad (hoods), `+0x1E0` hoods (arrested ones end the week here), `+0x1C0`
gangsters (0x1C, each with its own hood list `+0x114`), `+0x114` (from the 0x1C base), `+0x220` vehicles,
`+0x200` / `+0x258` order plans ([orders.md](orders.md)).

## Field map (offsets in the person object)

Actor / civilian part (all people):

| Offset | Meaning | Source |
|--------|---------|--------|
| `+0x18 + g` | hostility towards gang g (0..255) | `Actor_hostility` 0x5A2AB0, change 0x5A2B10 (= vtable `+0x6C`) |
| `+0x1C + g` | fear of gang g | `Actor_fear` 0x5A42B0, change 0x5A2BB0 |
| `+0x24` bits 27–29 | life state (0 alive, 1 dying, 2 ?, 3 deleted, 4 burning; debug panel) | lifecycle.md |
| `+0x28` bit 0 | gender (Hoods.txt `+0x15`; random hoods: 1 with probability 1/10) | 0x6A24C0, 0x460640 |
| `+0x40` | object id | |
| `+0x54` | current order (route), see orders.md | |
| `+0x5C..+0x5F` | "gang g can see me" (cleared weekly) | 0x719F90, 0x460300 |
| `+0x68` | meeting (`+0x20` = meeting id) | 0x719F90 |

HoodBase:

| Offset | Meaning | Source |
|--------|---------|--------|
| `+0x74` | gang object (0 = none) | 0x460300, 0x6D8D10 |
| `+0x7C` | suspicion (`i16`, −10 % per week, not below 0) | debug "Suspicion", 0x460300 |
| `+0x7E` | wage paid (`i16`; set by the player/AI 0x4633B0, = demand on hiring) | 0x6D3B20, 0x6D8D10 |
| `+0x80` | intelligence (0..255) | G1 |
| `+0x84` | flags: bits 0–4 gang index (0..3, **0xF = no gang / for hire**); 0x40 wanted by police; 0x80 arrested; bits 12–16 "selected for in-week order"; 0x100000 leave the gang this week; 0x200000 member at the last week end; 0x400000 predefined hood (Hoods.txt) | 0x719F90, 0x460300, 0x6A24C0 |
| `+0x88` | queued orders (route list) | orders.md |
| `+0x9A` | wage demanded (`i16`) | 0x460300 |
| `+0x9C` | loyalty (0..255; initial `LOYALTY_BASE + rand % LOYALTY_RANGE` = 64..255) | debug "Loyalty", 0x460640 |
| `+0x9D` | weeks counter (+1 per week, stops at 255; set to 100 on hiring, `TODO(verify)` meaning) | 0x460300, 0x6D8D10 |
| `+0xA0` bits 0–4 | a counter that falls by 1 every 8 weeks (bits 5–7 count the weeks) `TODO(verify)` | 0x460300 |

Hood 0x1D: `+0xAC..+0xB5` skills (slot order Arson, Fists, Driving, Business, Stealth, Explosives,
Intimidation, Firearms, Knives, Organisation — BUGS.md G1); `+0xC4` the hood's **weapon** (combat.md weapon kinds 1, 2, 3, 9, 10; set by 0x6F9970; counted
into the gang's weapon stock `+0x32C..+0x33C` on hiring, then 0; kinds 9/10 get `+0x60 = 0`).

Gangster 0x1C: `+0xCC` Garage (two vehicle lists, empty in the shipped files); `+0x114` hood list; `+0x134` takings this week,
`+0x138` takings last week, `+0x13C` amount skimmed; `+0x150` bit 0 running a business, bits 2–3 order mode
(0 normal order, 1 in-week order, 2 going to a meeting, 3 at a meeting), bit 4 cleared weekly (every bit and
writer: flags150.md); `+0x154`
position object (debug "Pos").

Lieutenant 0x1F: `+0x17C` / `+0x180` legal / illegal takings (to gang `+0x4F0` / `+0x4F4`), `+0x174` result
of the plan check, `+0x184..+0x194` five counts summed as manpower, `+0x198` / `+0x19C` bomb limit / bombs
planned, `+0x240` / `+0x248` schedule slots (24 hourly entries each), `+0x250` position, `+0x27C` money
committed by plans ([orders.md](orders.md)).

## Generation

### Random hoods: `HoodGen_roll` 0x4F2730 (**verified**)

`this` = the `Character Generation` table (game `+0x86EC`). With type −1: `r = rand() % total_weight`, walk the
types while `r ≥ weight` (subtracting). Then `+0x80 = min + rand() % range` and, only for person types 0x1C,
0x1D, 0x1F, ten draws `+0xAC + i = min[i] + rand() % range[i]` in slot order (byte sums, wrap at 256). The table
rows go to the slots with the same index (the cause of BUGS.md G1). Rust: `hoods::roll`.

Verified: 0x4F2730 in the emulator on a fabricated 3-type table, seeds 0x3039, 1, 0xDEADBEEF, 0x777 (type 0x1A:
no skill draws), 2 (forced type 2), 5, 6: intelligence, skills and the final seed equal `hoods::roll`
(test `roll_golden`).

### A new random hood: `Hood_init` 0x6F1BE0 (vtable `+0x0C`; 0x6F1CD0 = same with a given type)

1. `HoodBase_init` 0x460640: civilian init 0x5D1FB0; gender bit `+0x28` = `rand() % 10 < 1`; appearance
   0x666CC0 (sprite tables, 6–7 draws); per gang g = 0..3: hostility = `ILLEGALPERSON_HOSTILITY_BASE + rand() %
   RANGE`, fear = `ILLEGALPERSON_FEAR_BASE + rand() % RANGE`, then 0x5A43B0(g, squeal) (vtable `+0x78`); face
   and names 0x58DD20; `+0x70` = 0x58DD00(); suspicion, wages, `+0x9D` = 0; flags 0x40/0x80/bits 6–11 cleared;
   loyalty `+0x9C = LOYALTY_BASE + rand() % LOYALTY_RANGE`; intelligence `+0x80 = |rand()|` (overwritten below).
2. Clears `+0x0E`, `+0x0F`, `+0x10`; appearance 0x666CC0 **again**; `HoodGen_roll(-1)`.
3. `+0x60 = 0` if `+0xC4` is 9 or 10, else `rand() % 3 + 1`; `+0x0C` (sprite) = rounded down to a multiple of 4
   plus `+0x60`.
4. Per gang: hostility = `HOOD_HOSTILITY_BASE + rand() % HOOD_HOSTILITY_RANGE`, fear = `HOOD_FEAR_BASE + rand() %
   HOOD_FEAR_RANGE` (overwriting step 1); vtable `+0x9C` (0x6F96F0: squeal values via `+0x78`).

`TODO(verify)`: the full draw order needs 0x5D1FB0, 0x666CC0 and 0x58DD20 (the civilian/appearance helpers are
being decoded elsewhere); only `HoodGen_roll` is in Rust.

### Predefined hoods: 0x6A24C0

A `Hoods.txt` record (0x16 bytes) whose "used" byte `+0` is 0 becomes a new Hood 0x1D: init via vtable `+0x0C`,
then gender, intelligence, the ten skills, ethnic group, names and face from the record; hostility and fear
towards every gang = 0x80; loyalty `+0x9C` = 0x80; flag `+0x84 |= 0x400000`; the record is marked used. Each of
the 40 famous hoods appears at most once per game.

### The hiring pool

- `Population_week` 0x661160 (population.md) keeps game list `+0x64` at 10 hoods, taking predefined hoods
  (random start index, then the next unused record).
- It also houses people for hire in buildings (types 0x1A, 0x1B, 0x1D by business type), list `+0x124`, state
  `+0x84 & 0x1F = 0xF`. These are what a **recruit** order finds.

## Recruiting (order "recruit", 0x4CF0A0 phase 3) — code-read

The recruiter (a 0x1C/0x1F with a recruit order) enters a building and looks at every person in it until 5 have
been found. A person of type 0x1A, 0x1B or 0x1D with no gang (`+0x84 & 0x1F == 0xF`) is tested
(`hoods::recruit_accepts`):

1. refuses if his hostility towards the gang > `128 + recruiter intelligence / 2`;
2. a plain hood (0x1D) refuses if his best skill (`+0x110`) > `(recruiter intelligence + 40) / 4`
   (`RECRUIT_INTELLIGENCE_ADD`, Constants line 178);
3. joins if average skill (`+0x10C`) ≤ gang size + 36 and best skill ≤ gang size + 45 (Constants lines 179,
   180; gang size = `Gang_size`).

On success he is taken out of game list `+0x124`, appended to the gang's `+0x27C` list (candidates), gets the
gang's index in `+0x84`, and the order's counter `+0x20` goes up. For the local player's gang a speech bubble is
shown (CRT `rand`, cosmetic). Hiring a candidate (UI, `TODO(verify)` caller) is `Gang_add_member` 0x6D8D10:
`+0x74` = gang, gang bits, moved to the HQ (`+0x2D0`), `+0x3E/+0x3F` = HQ tile, `+0x9D = 100`, **wage paid =
wage demanded**, `+0xC4` counted into gang `+0x32C..+0x33C` and cleared, current order deleted.

Skill summaries (vtable slots of the hood classes; `hoods::Abilities`):

| Slot | 0x1C / 0x1D / 0x1F | 0x1A / 0x1B / 0x1E |
|------|--------------------|--------------------|
| `+0x10C` average | 0x6F95C0: `(intelligence/4 + Σ skills) / 11` | 0x461B20: `intelligence >> 2` |
| `+0x110` best | 0x6F9620: `max(intelligence/4, max skill)` | 0x461B30: `intelligence >> 2` |
| `+0x13C` strong skills | 0x6FA0A0: number of skills > 52 | 0x463440: 0 |
| `+0x78` squeal (gang g) | 0x6F9720: `HOOD_SQUEAL_BASE + hostility − fear + (20 if 0x6096B0(g) == 0)` (byte arithmetic) | 0x462A80: same with `ILLEGALPERSON_SQUEAL_BASE` |

(0x6096B0(g): whether the person's block is in gang g's territory bitmap, `TODO(verify)`.)

## Weekly step of every hood: `HoodBase_week` 0x460300 (**verified**)

Virtual `+0x50` of all hood classes calls it (0x1D: 0x6F9950 = this + `+0xC4 = 0`, `+0xB8 &= ~1`):

1. Clears "can see me" `+0x5C..+0x5F`, `+0x28` bits 5–6, `+0xA4`, `+0x84` bits 5, 18, 23; ages the `+0xA0`
   counter; deletes the current order `+0x54` and the queued orders `+0x88` (0x569230).
2. No gang: civilian week 0x5D1EC0. In a gang: alive state, animation, and unless arrested moves to the gang HQ.
3. `+0x9D += 1` (stops at 255); suspicion `+0x7C = s + s / −10`, not below 0. No gang: done.
4. `+0x84 |= 0x200000`; **wage demand** (`hoods::wage_demand`):
   `base + (intelligence + best − fear + hostility + average) / 4 + 10 × strong skills`, base 100 for
   accountant, lawyer, lieutenant, 50 for hoods/gangsters (C division; fear/hostility towards the own gang).
5. `+0x9A` (demanded) is raised to the wage paid if lower, and to the new demand only if that is more than 20
   above it — so a demand never falls.
6. `gap = demanded − paid`: `≤ 0` → loyalty +4; 1..20 → nothing; > 20 → loyalty −4/−8/−16/−32/−64 for
   `paid × 100 / demanded` ≥ 77 / ≥ 52 / ≥ 27 / ≥ 2 / below, and hostility towards the gang +4
   (`hoods::wage_week`). Loyalty clamps to 0..255.
7. Not arrested and (loyalty < 16 or flag 0x100000): **leaves the gang** (`Gang_remove_member` 0x6D87A0, which
   first costs every member 2 loyalty if the leaver had flag 0x200000), plus a message (0x438580).

Verified: 0x460300 in the emulator on fabricated people with the real vtables (0x1D hoods, a 0x1A accountant, a
0x1C gangster; stubs for animation 0x48A750, move 0x5D1E50, leave 0x6D87A0) — six cases incl. the loyalty clamps,
negative wage sums, the 255 week cap and arrested hoods: suspicion, demand, loyalty, weeks, hostility and flags
equal `hoods::member_week` (test `member_week_golden`).

The accountant's week (0x4BEF30) then advances his history ring `+0xB0 + 4 × (+0xF0 & 15)` (cleared), resets
`+0x10C`, sends his car (`+0xAC`) back to the HQ, lowers the gang's `+0x830` by `intelligence × gang[+0x4F0] / 31` (not
below 0; unless arrested), clears `+0xF4` when it is no longer a live 0x1C/0x1F, and reports his orders
(goto, lie low, audit) to the weekly report (0x6D9CA0) before deleting them.

## Paying the wages (`Gang_week_update` → `Gang_pay_wages` 0x6D3D20(1)) — **verified**

Wage bill (`Gang_wage_bill` 0x6D3B20, `hoods::wage_bill`): the `+0x7E` of the accountant, the lawyer, every
lieutenant (both lists) and his `+0x1A0`, `+0x1E0`, `+0x1C0` (with their `+0x114`) lists, the gang's `+0x13C`,
`+0x15C` hoods and the `+0x1BC` gangsters. Then:

| Cash | Paid | `+0x51C` | Every member |
|------|------|----------|--------------|
| ≥ bill | bill | 2 | — |
| ≥ bill / 2 | bill / 2 | 1 | hostility towards the gang +8, loyalty −16 |
| less | 0 | 0 | hostility +32, loyalty −48 |

The amount leaves the cash `+0x514` and is added to the wage expense `+0x4FC` (the finance close adds the
lawyer's fee there too). Verified: 0x6D3D20 in the emulator (four cases) = `hoods::pay_wages`
(test `pay_wages_golden`). **Save check:** in all four saved games the computer gangs 1 and 2 have
`+0x4FC` = their wage bill (gang 1 always paid half: `+0x51C` = 1, expense = bill / 2).

`Gang_size` 0x6D8B80 (`hoods::gang_size`, stored in gang `+0x528` each week): 1 + accountant + lawyer + the
`+0x13C`, `+0x15C` hoods + every lieutenant with his `+0x1A0`, `+0x1E0`, `+0x1C0`, `+0x114` lists and his
gangsters' `+0x114` + the `+0x1BC` gangsters and their `+0x114`. Candidates (`+0x27C`) do not count. **Save
check:** equal to the stored `+0x528` for every computer gang in all four saved games (the player's gang
differs in three of them: the save is made in the planning phase, after the player hired people).

## Business takings (gangster week 0x4C3AA0, lieutenant week 0x48E140)

A gangster running a business (`+0x150 & 1`) checks that the building at `+0x3E/+0x3F` is still his (kinds
2, 3, 9 with owner == him), else he loses it (bit cleared). His week's takings `+0x134` move to `+0x138`; if his
hostility − fear towards the gang ≥ 65 **and** he is paid less than he demands, he skims
`attitude × takings >> 8` with `attitude = (hostility − fear + 256) >> 1` (0x5A4400); a negative result → 0.
The gang gets `takings − skim` in cash `+0x514` and in `+0x4F4` (kind 2: illegal) or `+0x4F0` (kinds 3 / 9:
legal). `+0x134` = 0. **Quirk G8:** when hostility − fear ≥ 65 but he is paid in full, `+0x13C` keeps last
week's value and is deducted again (`hoods::gangster_takings`, option to fix). The lieutenant does the same with
his `+0x17C` (legal) / `+0x180` (illegal) takings and `+0x134`, without the quirk (skim 0 when not underpaid).
A gangster *not* running a business gets the plain hood week (0x6F9950) and updates his `+0x114` hoods.

**Verified** (gangster branch): 0x4C3AA0 in the emulator on a fabricated gangster (real vtable 0x77EF60) and
building (map lookup 0x664D50 and the building's kind / owner / remove methods stubbed), four cases incl. the
stale skim and a negative skim = `hoods::gangster_takings` (test `gangster_takings_golden`). The lieutenant's
version is code-read.

## Week end: roles and lists (lieutenant week 0x48E140) — code-read

Per lieutenant (virtual `+0x50`): delete the current order and schedule (`+0x248`), book his takings (above),
weekly update of his `+0x1A0` hoods; `+0x1E0` hoods: not arrested → into `+0x1A0` (weekly update), arrested →
to the gang's `+0x15C`; his own `+0x114` hoods → `+0x1A0`; vehicles (`+0x220`) back to the HQ. Each gangster `+0x1C0`:
weekly update, his hoods → `+0x1A0`; then if running a business he moves to the gang's `+0x1BC`, otherwise he is
replaced by a plain Hood copy (0x6F8B60) in `+0x1A0` (arrested: in `+0x1E0`; dead: dropped) and deleted. The
lieutenant's plans are checked ([orders.md](orders.md)). The lieutenant himself: arrested → replaced by a Hood
copy (0x6F8C60) in the gang's `+0x15C` and removed from `+0xFC`/`+0x11C`; running a business → becomes a
gangster (0x4D9E10) in `+0x1BC`; otherwise the gangster week 0x4C3AA0. `TODO(verify)` in the running game.

## Open questions

- `TODO(verify)`: gang `+0x11C` vs `+0xFC`; `+0x15C` = jail?; `+0x9D`, `+0xA0` meanings.
- Gang 3 of every shipped save has no members, unchanged cash and a stale `+0x528 = 45` (an unused slot?).
- Wage payment and loyalty are applied to lists; the UI that sets wages (0x4633B0) and hires candidates is not
  traced.
