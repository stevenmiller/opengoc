# Gang member weeklies (helper run10_week2, 2026-10-28)

Rust: `sim::takings` (`book_takings` gangster loop, `member_week`). Test: `crates/sim/tests/run10_week2.rs`.

## Where protection / extortion money goes during the ticks

| Step | Writes | Rust | Check |
|---|---|---|---|
| Collect step 0x4CD730 (order 7) | gangster `+0x134 +=` fee + arrears | `tick::order_business` | EmuSteps golden `order_steps_golden` (`$me+134`) |
| Extort act 0x4DD9C0 (order 0x12) | gangster `+0x134 +=` paid fee | `tick::order_business` | same golden |
| `Lieutenant_order_done` 0x495770 (plan order ends, flag bit 5, `+0xC0` set) | lieutenant `+0x180 +=` gangster `+0x134`, `+0x134` = 0 | `tick::order_steps2` | `orders_steps2_saves` |
| Report virtuals of 0x1C, from `Gangster_report_orders` 0x4C7DE0 for a **living** gangster: `+0x164` 0x4CDDA0 (7), `+0x168` (0x12, body at 0x4D100B), `+0x16C` 0x4D2810 (0x15) | `+0xC0`'s `+0x180 +=` `+0x134`, `+0x134` = 0, gang `+0x838` (7 / 0x12) / `+0x83C` (0x15) `+=` it; 7 / 0x12 then walk the order grid's kind 3 / 9 tiles: shopkeeper `+0x28` bit 0x80 set / cleared (via 0x45F970), result 5 | ported (`tick::order_report::report_orders` / `gangster_report_orders`) | code-read |
| Lieutenant versions 0x49AE90 / 0x49B0F0 (vtable 0x77E9AC / 0x77E9B0, from 0x49B700) | his own `+0x134` → his `+0x180` | ported (`tick::order_report::lieutenant_report_orders`) | code-read |

Lieutenant `+0x17C` (legal takings) has **no writer** other than the ctor and the lieutenant week's resets
(FieldUses over the whole exe: 0x48E362, 0x48F55B, 0x48F7E8): it is always 0. A dying gangster (life state set)
skips the report switch of 0x4C7DE0, so his `+0x134` is not moved (kept until deleted).

## Gangster_week 0x4C3AA0 (0x1C vt `+0x50`)

`+0x150 &= ~0x10`; order lists and the current order `+0x54` freed; `+0x150 &= ~0xC`.
- No business (`+0x150 & 1 == 0`): `Hood_week` 0x6F9950 on himself, then vt `+0x50` of every hood of `+0x114`;
  `+0x154` = 0.
- Business: `+0x154` = 0, `+0x24 &= 0xC7FFFFFF`, off his tile (tile vt `+0x34`), pos = home `+0x3E/+0x3F`; home
  tile of kind 2 / 3 / 9 not controlled by him → bit 0 cleared, **return** (`+0xC0` kept); else takings (takings.md)
  and `+0xC0` = 0 (also when there is no tile). Every saved business gangster has no `+0xC0`.

## HoodBase_week 0x460300 with a gang (`+0x74` set) + Hood_week tail

`+0x5C..+0x5F` = 0; `+0x28 &= ~0x60`; `+0xA4` = 0; `+0x84 &= ~0x840020`; week counter bits 5-7 of `+0xA0`; current
order and route list freed; `+0x24 &= 0xC7FFFFFF`, `+0x11` = 2, anim = `Sprite_anim_index(+0x58, 2)`, `+0x0E` =
`+0x10` = 0; not arrested → vt `+4`(gang `+0x2D0`) = `Civilian_set_pos` 0x5D1E50 for all member classes (run 29, VtSlot; `takings::move_to_hq`); `+0x9D` + 1 (≤ 255);
suspicion −10 %; `+0x84 |= 0x200000`; wage demand / loyalty / hostility (`hoods::member_week`); loyalty < 16 or
`+0x84 & 0x100000` (not arrested) → `Gang_remove_member` 0x6D87A0, then 0x438580 on the object of his id if alive
(`TODO(verify)`); `+0x84 &= ~0x100000`. Hood_week 0x6F9950 adds weapon `+0xC4` = 0, `+0xB8` bit 0 cleared.

Saves (right after the week end, gangs 1 / 2): 40-43 of 42-45 members carry `+0x84 & 0x200000` (the rest hired
since), all have `+0x5C` = 0, and all but the business gangsters have `+0x11` = 2.

## Lieutenant 0x1F with a business → gangster (`0x4D9E10`, a 0x1C ctor from a lieutenant)

`Hood_copy_from_lieutenant`, type byte 0x1C, frees its own order list, copies `+0x134/+0x138/+0x13C`, `+0x150`
bits 2/3 then bit 0, the route list (0x569660 from `+0x140`); with bit 0: tile vt `+0xAC`(him) for a kind 1..11
tile; 0x514990(`+0x158`); `+0xBC` = 0; current goal of kind 2 with `+0x11` 1 / 2 → `+0x11` = 0, anim
`Sprite_anim_index(+0x58, 0)`; vt `+0x9C`. Ported since (`lt_to_gangster::gangster_from_lieutenant`, called by the
lieutenant week in `takings::lt_week`; 0x514990 and vt `+0x9C` are not modelled).

## Hood-list weeklies of `Gang_week_update` 0x6CFB30 and the lieutenant week 0x48E140 (helper run10_ltweek)

Rust: `sim::takings::lt_week` (`gang_lists_week`, `lieutenant_week`), called by `book_takings`. Code-read
(decompile + disassembly for the list each append goes to). `TODO(verify)` in the emulator as a whole.

Gang lists in order: pool `+0x13C` (alive → vt `+0x50`, else removed); candidates `+0x27C` (`gang_week_update::candidates_week`; without a gang `+0x74` the civilian weekly 0x5D1EC0, which draws: run 29); jail
`+0x15C` (current order freed, life state 1 → 0, alive and not arrested → pool (target list `TODO(verify)`) +
vt `+0x50`, dying → removed); lieutenants `+0xFC`, `+0x11C`; gangsters `+0x1BC` (no business or life state 2/3
→ plain hood copy 0x6F8B60 into the pool + vt `+0x50`; else `Gangster_week`). A business gangster moved into
`+0x1BC` by a lieutenant week therefore gets `Gangster_week` twice (second time with `+0x134` = 0).

Lieutenant week 0x48E140:
1. vt `+0x160` (0x49B700, reports; ported, `tick::order_report::lieutenant_report_orders`), week copies `+0x258`
   and schedule `+0x248` freed,
   `+0x240/+0x244/+0x27C` = 0.
2. Not dying and not arrested: `+0x138` = `+0x17C + +0x180 + +0x134`, skim, `+0x4F0/+0x4F4` (no cash yet).
3. `+0x1A0`: vt `+0x50`. `+0x1E0`: current order freed; not arrested → `+0x1A0` (dropped when gang byte 0xF),
   `+0xBC` = 0, vt `+0x50`; the arrested rest → gang `+0x15C` (ECX `[EBP-0x18]` = gang + 0x15C), `+0xBC/+0xC0` = 0.
4. `+0x114`: vt `+0x50`, out, `+0xBC` = 0, arrested or in a gang → `+0x1A0`.
5. `+0x220` vehicles: vt `+0x3C`(gang `+0x2D0`), vt `+0x34`, passenger list freed (not modelled).
6. `+0x1C0` gangster: vt `+0x50` (`Gangster_week`), out of `+0x1C0` (0x4A24D0); his `+0x114` hoods: arrested →
   `+0x1E0`, in a gang → `+0x1A0`; not arrested with a business → `+0xBC/+0xC0` = 0, gang `+0x1BC` (0x45C970);
   else a hood copy 0x6F8B60: dying → deleted, arrested gangster → `+0x1E0`, else `+0x1A0`; the gangster deleted.
7. Plans `+0x200`: person `+0x58` dead → dropped; 7 / 0xE / 0x12 (and 0xF / 0x13 without target `+0x1C`):
   `BitGrid_count(plan + 0x28)` = 0 or manpower `+0x11` > `+0x1AC` + 1 → dropped (`orders::plan_kept`).
8. Himself: dying → vt `+0x158`, out of `+0xFC/+0x11C`, vt `+8`. Arrested → vt `+0x158`, hood copy 0x6F8C60 into
   gang `+0x15C`, out of the lists, `Gangster_week`, vt `+8`, `+0x134` = 0. Business → booking with cash, vt
   `+0x158`, `Gangster_week`, `Gangster_from_lieutenant` 0x4D9E10 into `+0x1BC`, out of the lists, vt `+8`.
   Else `Gangster_week` on himself.
9. Not dying (life state still 0): plan check 0x4917D0 → `+0x174`; while negative and plans remain the last plan
   is dropped; then the booking again **with** cash: `+0x138 +=` the (now zero) parts, cash `+= +0x138 − +0x13C`.

Arrested / business lieutenants: vt `+8` sets life state 3 (Actor 0x5A3830, `+0x24 |= 0x18000000`; code-read of
0x48E140 by the run-11 reports helper), so step 9 is skipped for both: no second booking (an earlier port booked the
arrested lieutenant's old `+0x138` again and the business lieutenant's cash twice; removed in run 11 savefix2).
