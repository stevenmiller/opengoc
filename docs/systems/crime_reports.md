# Death and order reports, police / FBI car pools 

Rust: `sim::message_log` (`dead`, `order_report`, kinds `KIND_DEAD` / `KIND_ORDER_*`), `sim::tick::officer_die`
(car pools, GP6). Tests: `crates/sim/tests/crime_reports.rs`, `crates/sim/tests/car_pools.rs`. Names:
`re/names_crimerep.csv`.

## The four log makers

Same shape as the other makers (message_log.md): `this` = the log of the person's gang (game `+0x24D4 + 4·gang`),
argument = the person; the order makers take the order type as a second argument (byte). Gate: skipped when the
gang (`+0x84 & 0x1F`) is 0..3 and the log byte `+0x92 + game[+0x214 + gang]` is set; a gang above 3 skips the gate.
Message: running number 0x79B64C, kind `+1`, text `From: <first "nick" last>\nLocation: <place>\nMessage: <text>`,
position `+0xC` = the person's `+4..+9`, then 0x47FE00 (list title into `+4`) and `MessageLog_add` 0x481C20.

| Maker | Kind | List | Text |
|-------|------|------|------|
| 0x480530 | 1 | 0 Combat Messages | `DEAD!` |
| 0x481290 | 8 | 2 Failed Orders | `<order> order failed.` |
| 0x481670 | 10 | 3 Waiting/Priority | `I'm about to start the <order> order.` |
| 0x481860 | 11 | 3 Waiting/Priority | `I've completed the <order> order.` |

`<order>` = `Order_name` 0x561450 (fastcall: ECX buffer, DL type) = the `crime.txt` record's crime string
(game `+0x16F8 + 0x20·type + 0x14`). The duplicate filter 0x481E20 has cases 0, 2 and 7 only, so none of these kinds
is ever dropped or merged (the Rust filter used to treat kind 1 like 0 / 2: fixed).

**Verified** (EmuCases, 12 runs: each maker with a fake log at 0x20010000, person 0x20000000 with a vtable whose
name slots `+0x74` / `+0x12C` / `+0x70` are stubs, game 0x20020000; `0x401BEA` (place text) and `MessageLog_add`
stubbed, the message read from the emulator heap): kind byte, title (list), position copy, the gate (colour byte set
→ no message; gang 5 → message although the byte is set). Not checkable there: the text (the emulator's
`wsprintfA` does not format) — taken from the format strings 0x79B73C.., 0x79B9F8, 0x79BAAC, 0x79BB10.

### Callers wired

| Maker | Caller | Gate at the call |
|-------|--------|------------------|
| 0x480530 | `Hood_tick` die goal 0x6F312B / 0x6F4540, `Civilian_behave` die goal 0x5D346F / 0x5D3E30 | gang ≠ 0xF |
| 0x481290 | every failed-order path already ported (`order_business::report_failed`: extort, bribe, intimidate, meet, buy, assault / kill) | gang ≠ 0xF, order flags & 0xA0 |
| 0x481860 | `Gangster_next_order` 0x4C5E60 | flags bit 5, bit 7 clear, gang ≠ 0xF, bit 1, `Order_far_enough` 0x568380 |
| 0x481860 | `Gangster_stand_down` 0x4E0B08 | bit 7 clear, gang ≠ 0xF, bit 1 (no far-enough test) |
| 0x481860 | `Lawyer_next_order` 0x75EEE3 | bit 5, gang ≠ 0xF, bit 1, far enough |
| 0x481670 | `Gangster_next_order` 0x4C5F07 (new order: bit 7 clear, bit 5, bit 1, gang ≠ 0xF), `Lawyer_next_order` 0x75EF36 (no bit-7 test) | |

### Wired later (helper vpark)

`Accountant_next_order` 0x4C00A0 (calls 0x4C00E3 / 0x4C0136): 0x481860 for a finished plan order (bit 5, gang ≠ 0xF,
bit 1, far enough; no bit-7 test) and 0x481670 for the new one (bit 5, gang ≠ 0xF, bit 1), as the lawyer.

Still not wired, because the Rust counterpart does not exist yet (audit of every 0x481290 call in the decompiled
code): the step functions still stubbed in `order_steps::step` — export 0x4CB340, guard 0x4CBD00, own business
0x4CC070, set up 0x4CCEF0, donate 0x4CE040, recruit 0x4CF0A0 (call 0x4CF59F), raid 0x4D2250, bomb 0x4D2950,
smash up 0x4D3290, torch 0x4D3AB0, kidnap 0x4D45B0 — the block branch of `Order_goto_step` 0x4CB870 (stub "goto
block order 0x4C67A0") and the lawyer's bribe officials 0x75F940 (call 0x75FB93; stub "lawyer bribe officials").
The ported callers — buy 0x4CC470, bribe 0x4D0060, extort act 0x4DD9C0, intimidate act 0x4DE030, assault 0x4D6060,
kill 0x4D6E40 — already make it. 0x4DBF10 (called from 0x487EF0 / 0x488BF0), the lieutenant die extra 0x496FF0
(0x4978A3) and the gang die extra 0x6D9C20 (0x6D9C79) have no Rust counterpart (die extras: stub in
`hood_goals`).

## Police / FBI car pools

The police object (type 0x21, game `+0x29C`) keeps its spare cars in `+0xD8`, the FBI (type 0x22, `+0x2A0`) in
`+0x118`. Both are **saved** (chunk 10: `Type21::vehicles`, `Type22::vehicles`, the `vehicles` child lists of the
World), so nothing has to be rebuilt on load. `patrol::patrol_cars` ticks the pool before the bosses' cars.

`Detective_die` 0x7450F0 / `Leader_die` 0x582820 end with: if my car (`+0xB8` / `+0xB4`) is still set →
`PtrList_add_unique` 0x42C4B0 on the pool, then my car = 0. The detective clears `+0xB8` after handing the car to
his successor, so only a boss without a living member returns his car. The leader does not clear `+0xB4`
(**GP6**, BUGS.md): his car goes to the successor **and** into the FBI pool. Rust reproduces it (the car is the
successor's `vehicle` child and listed in the FBI's `vehicles` as well, so it is ticked twice and saved twice);
`PeopleOptions::fix_gp6` keeps it out of the pool.

Car slot `+0x40` (dead boss riding, no successor; 0x618D40 → vtable `+0x40`): for cars (vtable 0x780560) and the
vehicle base (0x780780) it is `Vehicle_park` 0x615730: clears `+0x60` bit 6; unless the head way-point is a stop
(kind 2) it updates `+0x158` bit 0 from the tile's kind, and — when not already driving to a stop / owned flags —
finds a stop near the car (`Vehicle_find_stop` 0x6161E0, avenue first, then 0x618360), moves the tile marks `+0x2C`
(0x80 / 0x40 / 0x20) from the old destination to the new one, pushes a stop way-point when the queue is empty
(`+0x4F` = 6) and sets `+0x158` bit 1. **Ported later** (helper vpark, emulator-checked): see vehicle_park.md
(`officer_die::park_car`; an empty queue also returns at once).

Tests: `car_pools::a_boss_without_living_members_returns_his_car_to_the_pool` (3 detectives + 3 leaders of
save A, members killed, a pool / game car given where the boss has none), `car_pools::gp6_…` (the FBI has no
squads in any shipped save: an agent of the FBI pool `type13` is put into the first leader's squad; with and without
the fix, then the written save: the FBI pool and the leaders' cars as in the World).
