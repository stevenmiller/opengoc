# Officers' die slot and the remaining log makers 

Rust: `sim::tick::officer_die` (wired into `hood_goals::die`, used by the squad fight `squad_enter` and every other
slot `+0x30` caller), `sim::message_log::simple`. Names: `re/names_officerdie.csv`.

## `Policeman_die` 0x51B400 (0x11) / `Agent_die` 0x429990 (0x13)

```
if life state (+0x24 & 0x38000000) not 0 / 4: return
if order +0x54 and head goal h (order +0x54 list, GoalList_head):
  h kind 3 (shoot), h+8 != 0, h+8 == order +0x1C, boss +0x88: boss.slot+0x5C(order +0x1C, 5)
  h kind 6 (tail),  h+8 != 0, h+0x18 bit 6,      boss +0x88: boss.slot+0x5C(h+8, 5); policeman only: h+0x18 &= ~0x40
Person_die 0x5DB940
```
Boss slot `+0x5C`: `Detective_message` 0x745E70 / 0x583400; code 5 counts the squad's tail goals with bit 6.
**Verified**: 18 EmuCases runs (9 per function: shoot at / not at the order target, no target, tail in / out of
sight, no boss, dying, burning, walk goal), boss slot pointed at 0x5A40C0 and logged with `hitargs`, Person_die
stubbed. Rust: `officer_die::tests::base_die_golden`.

Spec used (one case; addresses: officer 0x20000000, order 0x20001000, goal 0x20004000, boss 0x20002000):
`func 51b400 / this 20000000 / w 20000024 <life> 4 / w 20000054 20001000 4 / w 20000088 <boss> 4 /
w 2000101c <order target> 4 / w 20001058 1 2 / w 2000105c 20004000 4 / w 20004005 <kind> 1 /
w 20004008 <goal target> 4 / w 20004018 <flags> 4 / w 20002000 20005000 4 / w 2000505c 5a40c0 4 /
stub 408864:0:0 / hit 408864 / hitargs 5a40c0 2 / read 20004018 4` (`the analysis runner`
with 8.3 short paths: the wrapper splits arguments with spaces).

## `Detective_die` 0x7450F0 (0x12) / `Leader_die` 0x582820 (0x14)

Code-read (no emulator run: needs the whole object graph).
```
life state 0 / 4 only
riding = slot +0xA4 (Person_in_car 0x5DDD60)
car (+0xB8 / +0xB4): remove me from its passengers +0x28
held +0x68: slot +4(me)
m = first member of the squad list (+0x98 / +0x94) with life state exactly 0
no m:  detective: Police_cell_replace 0x579850(me, 0); riding: car slot +0x40
m:     m out of the list (FBI: m +0x88 = 0)
       new = new 0xCC detective / 0xC8 leader copied from m (0x519900 / 0x427E60), +0x88 = 0
       detective: slot +0x9C (0x74A8D0: attitude[g] = hostility − fear − 6 as a byte)
       new's order deleted; riding: m and new unlinked from the map (0x712810)
       car: new +0xB8/+0xB4 = car, new added to its passengers (detective: my +0xB8 = 0; FBI: NOT cleared)
       new order = copy of mine with goals (0x568CF0); queue +0x78 = copies of mine (0x569660)
       detective: Police_cell_replace(me, new)
       target +0xBC / +0xB8 copied; a 0x1C / 0x1F (FBI also 0x1A, 0x1B, 0x1D) target gets +0xA4 = new
       list +0xC4 / +0xC0 copied (0x514990; not saved)
       m deleted (slot +8)
       every other member: out of my list, +0x88 = new, into new's list
       held object to new (slot +8(new)), my +0x68 = 0
       detective: appended (add-unique) to each police list +0x118/+0x138/+0x158/+0x178/+0x198 that holds me
                  (the first one found); FBI: appended to FBI +0xB8
my car (if still set): into the car pool (police +0xD8 / FBI +0x118); my +0xB8/+0xB4 = 0
my event link (+0xC0 / +0xBC) = 0; base die (0x51B400 / 0x429990); PtrList_free(+0xC4 / +0xC0)
```
`Police_cell_replace` 0x579850(dead, new) (police method): only when the dead one's current order is a patrol
(type 0x0E) or, when it is not / missing, one of his queued orders is; the cell `(x/4, y/4)` from that order
(0x411FF0); if he is in the cell list (`+0x1D8 + (y/4 + (x/4)·8)·0x20`) he is removed and `new` appended.

Rust model (run 37 D2; before, the member's object changed class in place and fought on as a defender): a **new
object** of class 0x12 / 0x14 with the member's game id (`Actor_copy`), his data and links (not `+0x88`, not his
route / queue: the copy's route is deleted and the queue replaced by the dead one's), then the member's vt `+8`
(policeman 0x51B5F0: orders freed + `actions::retire`; agent: `actions::retire`): the old object stays in game list
`+0x24`, class 0x11 / 0x13, life state 3. Draws: the new detective's vt `+4` (`Detective_set_pos` 0x74A5B0) called by
`Entity_copy` with the member's position (`police_week::area_copy_draws`; none on a building tile); a leader's takes
none. Order serials: the member's route and queue (copied, one each), `Order_ctor` for the dead one's order, one
per order of the dead one's queue. The dead boss stays in his police list (as the original), the new boss is
appended. Verified: emulator squad fights on save A against police tiles (`tests/run37_sqenter_real.rs`
`sqenter_real_police`, 32 cases, draws / seed / life / class equal; detectives only, the FBI leader is the same code
read from the decompile, not probed). Run 38 D: draw-exact goldens `tests/run38_officer_die_real.rs`
`officer_die_real_golden` (`tools/officerdiereal.py`; 45 emulator cases on save A: detectives dying off a building tile (the
copy's `Detective_set_pos` draws, 28 street cases, differ without them) and on building tiles, FBI leaders 0x1265 with 0-3
agents as squad (`Leader_die`, no draws), seed after / life / class / boss link of every member), all equal.
`TODO(verify)` / not modelled (counted stubs): the held object's slots, the map unlinks, car slot `+0x40`
(`Vehicle_park` 0x615730, crime_reports.md), the patrol cell taken as the one that holds the dead one,
the byte sign passed to `Actor_set_attitude`, the leader copy's `+0x64` bits (0x5DC4C0 not decoded; kept).

**Original bug GP6** (FBI): the dead leader's car goes to the new leader but `+0xB4` is not cleared, so the same car
is also added to the FBI car pool `+0x118`. Reproduced, fix `PeopleOptions::fix_gp6`; the car pools `+0xD8` /
`+0x118` are modelled (saved `vehicles` lists): crime_reports.md.

## Message log makers (0x4808C0, 0x480A90, 0x480C60, 0x480E30)

All build `From: <name>\nLocation: <place>\nMessage: <text>` about the person `p` at his position and call
`MessageLog_add` with kind:

| Maker | Kind | Text | Gate |
|-------|------|------|------|
| 0x4808C0 | 3 | I've been kidnapped! | `+0x92 + colour` byte |
| 0x480A90 | 4 | The police are raiding my site! | log `+0x96` |
| 0x480C60 | 5 | The F.B.I. are raiding my site! | log `+0x97` |
| 0x480E30 | 6 | I've been arrested! | `+0x92 + colour` byte |

Callers wired: `Gangster_on_message` 0x4C9A60 code 0x16 while running a business (sender class 0x12 → police raid,
else F.B.I.), `HoodBase_arrest` 0x4616D0 (arrested), `Gangster_answer_arrest` 0x4D9FB0 surrender: arrester 0x12 /
0x14 → arrested, 0x1C / 0x1F → kidnapped, and after the squad is arrested once more "arrested" (0x4DA649; kind 6 is
not merged by the duplicate filter, so two entries; `TODO(verify)` in a game).
Death report 0x480530 and the order reports 0x481290 / 0x481670 / 0x481860: crime_reports.md.
