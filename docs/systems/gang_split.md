# Gang succession and splitting (`Gang_succession` 0x6D1410)

Status: **decision rules decoded and verified**; the creation of the new gangs is outlined; its RNG order and
random pieces are in [succession.md](succession.md) (verified). Rust:
`sim::gang_split`.

## When it runs (`Week_end` 0x65FA00)

A gang is "out" when its state bits (`+0x24 & 0x38000000`) are set, its byte `+0x4CD` is set (boss gone — killed or
jailed, `TODO(verify)`), or its cash `+0x514` is negative. For each gang slot `i` with the in-play flag
`game[+0x20C + i]`:
- **AI** gangs that are out: `Gang_succession(gang)` right away (after `0x6654C0`); if the gang is still out
  afterwards the flag is cleared;
- **human** gangs that are out are remembered (flag cleared), and after the score / Hall of Fame step their flag is
  set again and `Gang_succession` runs for them too (end of `Week_end`; weekly_turn_C.md steps 14 / 28 / 30;
  corrected 2026-10-23, the two were swapped here).

## Rules

```
if cash < 0:  bankruptcy report (0x439920 on the report object 0x7C0038); state = 2 (bits 0x38000000 -> 0x10000000)
if +0x4CD:    state = 2
for each slot i: flag game+0x20C+i == 0 -> slot i is free (free[i] = 1, nfree += 1)
                 else other gang (not this one): track min/max of Gang_size (0x6D8B80), territory popcount (+0x54C),
                 cash (+0x514); start values min 10000 / 10000 / 100000000, max 0
qualifies = size >= min_size and size >= max_size / 5
        and territory >= min_terr and territory >= max_terr / 5
        and cash >= 2000 and cash >= min_cash and cash >= max_cash / 5
not qualified -> the gang ends (0x6E01B0); nothing else
qualified: its own slot counts as free too;
    0x6D6DA0; hoods of +0x27C without a gang (+0x74 == 0) get bits 0-3 of +0x84 set, bit 4 cleared, are added
    to +0x27C again (TODO); the five property lists are SORTED nearest first with a randomised quicksort
    (0x4FA550, 0x6E7FD0, 0x6E8A10, 0x6E8F80; see succession.md, which has the full RNG order)
    hoods = +0x148; if hoods < 3 or Free_blocks() < 100 (0x666BC0): the gang ends
    each hood of +0x13C leaves the old gang's list and:
        loyalty +0x9C > g_const_split_loyalty_threshold (192): virtual +0x108 (TODO: leaves?)
        else if hostility - fear toward the gang (bytes +0x18+g - +0x1C+g) > g_const_split_hostility_fear_threshold
             (64) and nfree > 1: joins group B (the breakaway gang)
        else joins group A (the successor)
    successor: a leader from group A (comparator 0x6D3810: intelligence +0x80 + 4 x byte +0xB5, highest first)
        and an office (a kind-2 tile of +0x1FC with type +0x54 == 10 and state 0, or one is converted to 10)
        -> a new Gang object (0x844 bytes) in the OLD gang's slot, copying +0x4BB..+0x4BE, +0x81E..+0x821,
        +0x340 = g_const_start_explosives; the rest of group A joins it (+0x74)
    breakaway: if group B has a leader, an office is left and a free slot exists: a new Gang in that slot, group B
        joins it
    pctA = A.hoods (+0x148) * 100 / hoods,  pctB = B.hoods * 100 / hoods
    if pctA != 0: A gets count * pctA / 100 elements from the front of each property list (+0x1DC, +0x21C, +0x1FC,
        +0x23C, +0x25C), the same share of the **vehicles** list +0x19C picked at random (corrected: +0x19C is the vehicle list, not orders) (index = rand() % count, game
        RNG 0x712500, one draw per order), and pctA % of +0x32C..+0x340 and of the cash (the old gang keeps the rest)
    if pctB != 0: B gets everything that is left (lists moved whole, the six values and cash copied) — but only ONE
        vehicle (bug GX1)
    report: cash < 0 -> 0x439920, else if A exists -> 0x439830(old, A); 0x6E01B0; the old gang object is deleted
```
`Free_blocks` 0x666BC0: blocks whose type (`+0x64`) is 1..5, 7, 9..18, 45, 49, 50, 53..55 and in which no gang is
present (`+0x6A..+0x6D` all 0).

Constants (Constants.txt): line 157 `g_const_split_loyalty_threshold` 0x9026FC = 192, line 158
`g_const_split_hostility_fear_threshold` 0x90284C = 64 — the latter's comment ("hostility − fear") tells that a
person's byte `+0x18 + g` is **hostility** and `+0x1C + g` **fear** toward gang g (used in
[election.md](election.md) as well).

`TODO(verify)`: what `+0x32C..+0x340` hold (weapons/explosives/… inventory: `+0x340` = explosives); virtual
`+0x108` of a hood; how human control passes to the successor (the successor sits in the human's slot).

**Verified** against the original (EmuCall oracle): 0x6D1410 run from its entry to the decision on fabricated
gangs (jump hooks on the success address 0x6D1691 and the three failure addresses): qualifies for size 10 /
territory 5 / cash 5000 against (20, 20, 10000) and (5, 2, 3000); fails with territory 3 and with cash 2900 —
equal to `sim::gang_split::qualifies` (test `qualification_golden`).
