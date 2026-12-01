# Mayor elections

Status: **election start, weekly progression, candidate refresh, vote shares, winner application, and mayor creation are ported** in `sim::election*` and wired into `Week_end`. The share helpers (including campaign-block allocation and gang vote counts) have emulator goldens; whole election weeks have field-exact emulator cases. The former `TODO(verify)` on the block filter's categories and its "river" line is settled (see "Voters": the categories are the building-less block layouts and the trace is the river band); what remains below are one unused election-object byte and an original dangling-pointer detail, not an unimplemented normal election rule.

## The election object (game `+0x2554`, save chunk 23)

| Offset | Type | Meaning |
|-------:|------|---------|
| `+0x00` | u8 | `TODO(verify)` (cleared with the rest at the end) |
| `+0x01` | u8 | week of the election: 0 = none, 1..6 running, 7 = ends |
| `+0x04` | u32 | "hold" flag: the next weekly step clears it instead of advancing the week (saved as bit 7) |
| `+0x08` | u8 | number of candidates = civilians + gangs (saved as bits 0–6) |
| `+0x0C`, `+0x10` | ptr | the two civilian candidates (type 0x15 people from game list `+0xE4`) |
| `+0x14..+0x20` | ptr ×4 | gang candidates (gang objects), packed to the front |
| `+0x24..+0x38` | i32 ×6 | vote shares in percent: civilian 1, civilian 2, gang candidates (saved as `u8[24]`) |

Who starts an election (sets `+0x01 = 1`) is not in the weekly turn (`TODO`). A gang runs when its byte `+0x4CB`
is set; while it runs it pays a weekly campaign cost ([gang_week.md](gang_week.md)); a gang that cannot pay drops
out (`Election_withdraw` 0x4BC0A0).

## `Election_week` 0x4BD310 (called from `Week_end`, `this` = game+0x2554)

**Verified (run 9)**: emulator 18 / 18 (`tools/electweekcase.py`, test `election_week_golden`; shares stubbed,
0x4BC130 real). Rust `sim::election_week::election_week` (generic over `RaceWorld`), World adapter `week_world` (wired
into `sim::week`; a whole election runs on each save in `election_weeks_on_saves`). Details found: the refresh's
refill takes the first judge with `+0x80` == 0 (unlike `Election_start`, which stops at the first flagged one); an
empty gang slot stays in place in the compaction (only dead gangs are removed); the dead test is `+0x24 &
0x38000000` of the slot pointer (for the mayor: its civilian part, i.e. T20 `+0x6C`); week 6 runs the shares a
second time (`Election_shares` 0x4BC130) before the winner; the winner's slot and a deleted mayor's slot keep
dangling pointers until the week-7 clear (which runs refresh on them first: an original use-after-free read). The World
stores the new mayor / null instead; that pointer-level difference is not otherwise exposed as a gameplay rule. The
new mayor: `Type20_ctor` 0x4C2E20
(civilian part `+0x48`, type `+0x52` = 0x20, `+0x54/+0x56/+0x57` = 0, `+0xB8` = 4), 0x4C32D0 = `Civilian_copy`
0x5DC340 from the judge (Person base 0x4A4610, `+0x48/+0x4C/+0x5C/+0x60/+0x68/+0x6C`, bits 0 / 13-15 / 16 of
`+0x64`) then `+0x52` = 0x20 again; the judge leaves `+0xE4` (0x4BEB50) and is deleted (vt `+8`).

```
if week == 0: return
Election_refresh (0x4BD090):
    drop a civilian candidate whose state bits (+0x24 & 0x38000000) are set (count -= 1)
    compact the gang candidates, dropping those out of the game (count -= 1 each), zero the rest
    if a civilian slot is empty: take the first person of game list +0xE4 whose byte +0x80 == 0, mark +0x80 = 1,
        count = 1 + (other civilian present) + (number of gang candidates)          (same for slot 2)
shares: count < 2 -> all 0;  count == 2 -> Two_candidate_shares (0x4BC1D0);  else Gang_election_shares (0x4BC3F0)
if hold: hold = 0 else week += 1
week < 6:  refill the civilian candidates as above (inline copy of the refresh code)
week == 6: winner = first slot s in 1..=count with the strictly highest share (+0x20 + 4s); the candidate in that slot:
           a gang (type 0x1E)  -> gang +0x4CC = 1 (its boss is mayor)
           a civilian          -> unless it already is the mayor object's civilian (game +0x2A4, at +0x48): delete the
                                  old mayor object, create a new type-0x20 object (0x4C2E20) from the person
                                  (0x4C32D0), remove the person from its lists (0x4BEB50) and delete it; then put the
                                  mayor on the tile at game +0x23FC/+0x23FE (city hall?) if its kind is 1..9
                                  (tile virtual +0xAC = set controller) and call the mayor's virtual +4 with that
                                  position
week > 6:  clear the whole object (election over)
```
If every share is 0 at week 6 the winner slot stays 0 and the game reads through a null pointer (only possible
with fewer than 2 candidates).

`Election_leader` 0x4BCC50 (this = the election; called by `News_build`'s election generator 0x599780 in week 6
and by the AI's Elections node): the shares recomputed and written into `+0x24..+0x38` (count < 2: zero; 2:
`Two_candidate_shares`; more: `Gang_election_shares`), then the first slot 1..count with the strictly highest share.
Rust: `election_week::leader_world` / `store_leader_shares` (World), `gang_ai_handlers9::election_leader` (AI view).
Emulator-checked on save A through `News_build` (run 34 N, `run34_election_leader.rs`).

`Election_withdraw` 0x4BC0A0 (gang): only when count > 2: finds the gang (by its index byte `+0xF8`) among the
`count − 2` gang slots, moves the later ones down, clears the last, count −= 1.

## Voters (blocks)

Votes are counted in **blocks** (map grid 40 × 32). A gang's block set is its territory bit grid (gang `+0x54C`).
The neutral blocks are those in no gang's territory, minus the blocks removed by `Election_block_filter`
0x4BC9C0:
- blocks with `+0x64 == 0`, and blocks whose `+0x64` is 25..=33 or 62..=67 — the block layouts that hold **no
  buildings**: every one of their 25 tiles is street class (kind 0), with the plaza (0x14 / 0x29), park, rail and
  ground street kinds 0x38..0x3F and the pavement edge kinds (measured on the two shipped saved-game cities:
  26 such blocks, 0 non-street tiles; lane-ai 2026-11-29);
- for each of the 4 player records the whole column `G+0x320+0x44·i` and the whole row `G+0x430+0x44·i`;
- a line across the map traced from chunk 0 (`G+0x1398`, 40 × {u32 value, u32 step}): start row =
  `(value[0] & 0xFE) >> 1`; per column x: if `value[x] & 1`, step (signed byte) rows up/down clearing each, then
  clear (x, row). This is the **river**: on `city1.01` the trace clears 45 map cells, 41 of which hold a river
  street kind (0x46 / 0x47 / 0x54..=0x5A) and whose block types are 0x14 (river, 30), 0x17 / 0x18 (banks, 10),
  0x25 (avenue bridge, 4) and 0x28 (1) — the river band and its crossings, never a voting block (lane-ai
  2026-11-29). A city with no river has every column's row past the map (all values 64, row 32 of 32), so the
  trace removes nothing.

Attitudes: `Actor_attitude(g)` 0x5A4400 = `(byte[+0x18+g] − byte[+0x1C+g] + 256) >> 1` (0..255, 128 neutral;
128 for g > 3), i.e. (hostility − fear + 256) / 2 (names from Constants.txt, see [gang_split.md](gang_split.md)).
`sim::election::attitude`.

## `Two_candidate_shares` 0x4BC1D0 (no gang runs)

```
n[g]    = popcount(gang g territory)             for g = 0..3
neutral = popcount(filtered complement of the union)
total   = neutral + n[0] + n[1] + n[2] + n[3]
a[g]    = attitude of civilian 1 toward gang g
share1  = total == 0 ? 0 : (ceil(neutral / 2) * 256 + sum (256 - a[g]) * n[g]) * 100 / (total * 256)
share2  = 100 - share1
```
`sim::election::two_candidate_shares`.

## `Gang_election_shares` 0x4BC3F0 (gang candidates)

```
grid[g] = copy of gang g's territory
K = Election_free_blocks(&tmp) (0x4BD7E0: blocks of type 11..14 whose tile (1,1) has a controller and 0x712D30() == 0)
w[g] = gang g running (+0x4CB) ? Gang_campaign_weight(gang) (0x4BD890: 0, 1 or 3 by its offices) : 0
if sum(w) != 0: for each g: w[g] = w[g] * K / sum(w); if w[g]: Election_buy_blocks(grid[g], tmp, w[g]) (0x4BD9A0)
neutral = popcount(filtered complement of the union of grid[])
voters  = max(neutral, 500)
A = sum_g attitude(civilian 1, g) >> 2;  B = (sum_g attitude(civilian 2, g) >> 2) + 1
votes[0] = voters * B / (A + B + 1);  votes[1] = voters - votes[0]
for each gang candidate i: votes[2+i] = Gang_votes(gang index, grid[gang]) (0x4BDA70);  total += votes[2+i]
share[j] = votes[j] * 100 / total (j = 0..5);  if sum < 100: share[0] += 100 - sum
```
Note the crossing (civilian 1's count grows with civilian 2's attitudes). `civilian_votes`, `to_percent`.

`Gang_votes` 0x4BDA70 (this = election; g, grid = a copy of g's campaign grid), **verified** (run 9): for every set
block (row by row):
- type 4 / 7 / 9 / 11..14: kept as it is (its tile (1,1)'s controller attitude is read and thrown away);
- else the mean attitude towards g of the controllers (vt `+0xA8`) of the inner 3×3 tiles: kind 2 (own = class 0x1C
  by its gang `+0x74`, **any other class by its own byte `+0xF8`**), kind 3 / 9 unless linked (vt `+0x11C` != 0),
  kinds 6 / 7 / 8 only when the anchor search (0x5C4950; 0x5C4700 with `Charity_type`; 0x5C4A60 with
  `Kind8_subtype`) returns the tile's own position (own for 3 / 6 / 7 / 9 = class 0x1C by `+0x74`, 0x1E by `+0xF8`;
  never for kind 8). Own people count with their hostility to g set to 0 (vt `+0x68`, restored after). No
  controller at all: mean 0. Mean ≥ 164: block cleared; 64..163: moved to a second grid (mean summed); < 64: kept.
- Then `keep = count(second) × (164 − sum / n) / 100`; the second grid is walked **column by column** (x outer) and
  every set cell after the first `keep` is cleared; it is OR-ed back; the result is the popcount.

`Election_free_blocks` 0x4BD7E0 / `Election_buy_blocks` 0x4BD9A0: blocks of type 11..14 whose tile (1,1) controller
is no hood (`Person_is_hood_class` 0x712D30: class 0x1A..0x1F) are "free"; a running gang buys `weight × free / sum`
of them, row by row, gangs 0..3 in turn. `Gang_campaign_weight` 0x4BD890: over the gang's kind-2 list `+0x1FC`: an
office (illegal type `+0x54` = 13) gives 1, and 3 when its front tile `+0x56/+0x58` is a kind-3 business (anchor
through vt `+0x11C`) of type 0x71.

**Verified (run 9)**: tools/electcase.py runs the real code (all helpers, `Election_block_filter`, `Actor_attitude`)
on a fabricated 40 × 32 block map: `Gang_votes` 12 / 12, `Gang_election_shares` 3 / 3 (`sim::election_shares`, test
`election_shares_golden`). On the World: `election_shares::shares_world` (Elections' share hook for count > 2).

## `Election_start` 0x4BCD00 (verified, run 9)

Called by the mayor's weekly when its counter passes 21 (`police_week::mayor_week`). Clears the object; civilian 1 =
the mayor (game `+0x2A4`, its civilian part `+0x48`) when he exists with life state `+0x6C & 0x38000000` = 0, else
the judge search; civilian 2 = the judge search. **Judge search** over game list `+0xE4`: the walk stops at the first
judge whose byte `+0x80` is set — then a **new** judge is made (`Person15_ctor`, vt `+0x0C`, appended to the list);
when no judge is flagged the **last** judge is taken. The picked judge gets `+0x80` = 1. Week 1, `+0x04` = 1, count
2, then `Two_candidate_shares`. Emulator 9 / 9 (`election_start_golden`). On the World `election_shares::start_world`
(wired into the weekly step). save B, save D and save C have flagged judges, so a new election there makes a
new judge.

**New judge** (run 9, `sim::judge`, `World::create_judge`; also used by the court staff top-up 0x663080): `new` 0x84,
`Person15_ctor` 0x486F90 (Civilian ctor 0x5D1D20, vtable 0x77E6F8, type 0x15, clears `+0x0E/+0x0F/+0x10`, the 16
bytes `+0x70` and `+0x80`), then `Person15_init` 0x4870E0 (vt `+0x0C`): `Civilian_init` 0x5D1FB0 (type 0x15);
`+0x28 &= ~1`; `Name_pick` (kind = `+0x28 >> 1 & 0xF`, sex 0); `Body_reroll`; vt `+4` `Civilian_set_pos` to the Pos
at game `+0x2402` (civic slot k1 = the court house, `city.recs_23f0[3]`), home `+0x3E/+0x3F` = its x / y bytes;
per gang 0..3: hostility = byte(JUDGE_HOSTILITY_BASE + rand() % RANGE), fear = clamp(JUDGE_FEAR_BASE + rand() %
RANGE), attitude = vt `+0x78` 0x4871C0 = byte(hostility − fear + JUDGE_SQUEAL_BASE). Appended to `+0xE4` by
0x45F370. Emulator golden 8 cases (`tools/judgecase.py`, test `judge_golden`): 6 runs of 0x4870E0 and 2 runs of
0x4BCD00 with the real ctor (two new judges each: both searches stop at the flagged first judge).

**Verified** against the original (EmuCall oracle, fabricated game/gangs/grids, 8 × 2 map, filter stubbed):
`0x4BC1D0` gave 40/60 and 29/71 for two input sets, `0x4BC3F0` (helpers 0x4BD7E0/0x4BD890/0x4BD9A0/0x4BDA70
stubbed, two gang candidates with 7 votes each) gave 49, 49, 1, 1, 0, 0 — equal to `sim::election`
(tests `two_candidates_golden`, `gang_election_golden`).
