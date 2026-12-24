# Organiser actions (what the planning screen's buttons do)

Status: **personnel actions decoded and in Rust** (`sim::actions`, crates/sim/src/actions.rs; front end:
crates/game/src/organiser.rs). `Gang_add_member` and the kept-demand formula are verified in the emulator (golden
tests `add_member_golden`, `demand_kept_golden`, cases from `tools/actioncases.py`); the list moves are read from the
code and checked on the shipped saves (`crates/sim/tests/actions_saves.rs`). The resources page and the lawyer's bribe cancel are in
`sim::resources` (below); the building window: `sim::buildings`; orders are catalogued but not implemented. Names: `re/names_organiser.csv`.

## Structure in the original

The organiser's page click handlers (ui.md, e.g. Lieutenants `0x5E5E70`) only change page state (selected slot,
pressed buttons, open editors) and open the "Do you really want to sack / kill "%s" %s?" boxes. The game-state
work is done by one **action module at 0x67C300..0x688440**: per action a *sender* that, in a single-player game
(`0x46B540() == 0`), calls the *local* implementation, and in a network game sends message kind *k*
(`0x5F9C70(k, buf, len)`) — the receiving side applies it with `OrgMsg_apply` 0x687630 (a switch on the kind,
objects looked up by id with 0x487550). That dispatcher is the complete list of organiser actions:

| Kind | Sender → local | Action | Game-state calls | Rust |
|-----:|----------------|--------|------------------|------|
| 1 | (remote of sack from a team) | sack hood of a lieutenant | `Gang_remove_member` 0x6D87A0 | `sack` |
| 2 | 0x67C300 → 0x67C390 | Sack Lieutenant | 0x687E10 per plan `+0x200`, 0x6D87A0 | `sack` |
| 3 | 0x67C720 → 0x67C7B0 | Kill Lieutenant | 0x687E10 per plan, `Gang_kill_member` 0x6D8360 | `kill` |
| 4 | 0x67CED0 / 0x67D050 | Kill Hood (of a lieutenant) | 0x6D8360 | `kill` |
| 5 | 0x67D340 / 0x67D600 → 0x67D3D0 / 0x67D6AF | Demote Lieutenant | vtable `+0x158`, 0x687E10, new Hood 0x6F1AC0 + copy 0x6F8C60, pool add | `demote` |
| 6 | 0x67DBD0 → 0x67DC90 | Promote Hood (from a squad) | lt `+0x15C`, new 0x1F 0x48C950 + 0x499F80, wage 0x460870(0x1F), `+0xFC` add 0x68BE60 | `promote` |
| 7 | 0x67E330 / 0x67E6E0 → 0x67E3F0 / 0x67E7A0 | Send Hood to Pool | lt `+0x15C`, add to gang `+0x13C` | `send_to_pool` |
| 8 | 0x67ED30 | Give pool hood to lieutenant | remove from `+0x13C`, `Lieutenant_add_hood` 0x48DE90 | `assign` |
| 9 | 0x67F270 → 0x67F2F0 | Promote Hood (from the pool) | as 6 | `promote` |
| 10 | 0x67F8B0 / 0x67FA60 → 0x67F9A0 / 0x67FB50 | Move hood to another lieutenant (the send-to-other-team action) | 0x48DE90 | `assign` |
| 0xB | 0x67FC90 | Lieutenant's Pay | `Hood_set_wage` 0x4633B0 | `set_wage` |
| 0xC | 0x67FE60, 0x680090 | Hood's Pay (squad / pool) | 0x4633B0 | `set_wage` |
| 0xD | 0x680610 → 0x6806C0 | Sack (pool page) | 0x6D87A0 | `sack` |
| 0xE | (remote) | Kill (pool page) | 0x6D8360 | `kill` |
| 0xF | 0x6808C0 → 0x680980 | Recruit to Team | `Gang_add_member` 0x6D8D10, out of `+0x27C`, 0x48DE90 | `hire(Team)` |
| 0x10 | 0x680DC0 → 0x680E40 | Recruit as New Lieutenant | new 0x1F (0x499F80 / 0x499F30), `+0xFC`, 0x6D8D10 | `hire(Lieutenant)` |
| 0x11 / 0x12 | 0x681DE0 | Sack / Kill (accountant page) | 0x6D87A0 / 0x6D8360 | `sack` / `kill` |
| 0x13 / 0x14 | (remote) | Sack / Kill (lawyer page) | 0x6D87A0 / 0x6D8360 | `sack` / `kill` |
| 0x15, 0x16 | 0x682450, 0x6826A0 | (business / resource transfer: 0x566900, 0x701200, 0x760A70, 0x48F860 …) | | `TODO` |
| 0x17–0x19 | 0x682850 / 0x682BB0 / 0x682F60 | assault / kill / … a person from the organiser (0x4A7D00, 0x4A7D90, 0x4A7CD0; ManAssault / ManDie samples) | | `TODO` |
| 0x1A | 0x6813A0 → 0x681460 | Recruit to Pool | 0x6D8D10, `+0x13C` | `hire(Pool)` |
| 0x1B / 0x1C | 0x6831E0 / 0x6834A0 (appliers 0x6833C0 / 0x683680) | Resources page: weapon row `k` stock → lieutenant / back | gang `+0x32C…` ∓ 1, lt `+0x184…` ± 1 | `resources::give_weapon` / `take_weapon` |
| 0x1D / 0x1E | 0x683760 / 0x683AA0 (0x683980 / 0x683D00) | buy for a lieutenant / sell his | cash ∓ price | `buy_weapon` / `sell_weapon` |
| 0x1F / 0x20 | 0x683E20 / 0x6841C0 (0x6840A0 / 0x684440) | vehicle model `m` gang `+0x19C` → holder (lt `+0x220`, accountant `+0xAC`, lawyer `+0xEC`) / back | 0x531880 / 0x531CF0 / 0x531A60 | `give_vehicle` / `take_vehicle` |
| 0x21 / 0x22 | 0x684560 / 0x685BC0 (0x6851D0 / 0x686080) | buy a new vehicle for the holder / sell his | new car 0x5FA0D0 + 0x5FA220 or truck 0x605EB0 at the HQ; 0x5320A0 / 0x5322F0 | `buy_vehicle` / `sell_vehicle` |
| 0x23 | 0x686220 | Pay (by id; accountant / lawyer page) | 0x4633B0 | `set_wage` |
| 0x24 | 0x686300 → 0x686470 | building open / close (tile by position 0x664D50) | flags `\| 0x100` / `(f & ~0x100) \| 0x40` | `buildings::set_open` |
| 0x25 | 0x6864F0 | building construction switch | 0x529420: `+0x40` bit 1 | `buildings::set_works` |
| 0x26 / 0x27 | 0x686610 / 0x686740 | shut down / sell: flags `(f & ~0x100) \| 0xC0` / `\| 0x240` via vtable `+0x88/+0x8C` | | `buildings::shut_down` / `sell` |
| 0x28 | 0x686870 | Sack (by id) | 0x6D87A0 | `sack` |
| 0x29 | 0x686960 | give the business to the selected person (game `+0x210`) | tile virtual `+0xAC` = `Tile_set_controller` 0x525710 | `TODO` |
| 0x2A / 0x2B | 0x680250 / 0x6803C0 | Pay (other pages) | 0x4633B0 | `set_wage` |
| 0x2C | 0x680530 / 0x6805C0 | Evade Tax switch | accountant `+0xF8` = 1 / 0 | `set_evade_tax` |
| 0x2D | 0x686A90 → 0x74EF40 | Diplomacy offer | gang `+0x4BF + target` = stance | `set_offer` |
| 0x2E | 0x686B90 | Lawyer: cancel a bribe | 0x75D6E0 (remove the entry of list `+0xCC` whose `+4` is the target) | `resources::cancel_bribe` |
| 0x2F | 0x6818F0 → 0x681980 | Recruit to Pool (other list) | 0x6D8D10, `+0x13C` | `TODO(verify)` source list |

The remaining calls in the local functions are UI: 0x687030 (commit the lieutenant-name edit to `+0x160`),
0x50F510 (take the person out of the clipboard's visit lists 12, 13 + colour, 23, 30, 31: BUGS.md GU25, run 78 g), 0x5BBB30 / 0x5FF5E0 / 0x686D80 / 0x416C90 / 0x417390
/ 0x417780 (rebuild the page state), sounds (`Samples\ManDie.wav` / `WomenDie.wav` by the gender bit `+0x28 & 1`).

## The game-state functions

**`Hood_set_wage` 0x4633B0**: `+0x7E` = wage. The pay editor (`+0x4138`) starts at the current wage
(0x417E40 / 0x417EB0) and changes by **1 per frame** while +/− is held (zones 0xA0..0xA3 in 0x5E6C20), within
0..999; closing the editor (0x416A70 / 0x416B20 → 0x67FC90 / 0x67FE60) sets it. Rust: `pay_step`, `set_wage`.

**`Gang_add_member` 0x6D8D10** (verified): accountant: history `+0xB0..+0xEF`, `+0xF0` cleared (0x4BEEE0); unlink
from the map tile (0x712810); `+0x74` = gang; `+0x84` bits 0–4 = gang `+0xF8`; move to the HQ (vtable `+4`, gang
`+0x2D0`), home `+0x3E/+0x3F` = HQ x / y low bytes; `+0x84 |= (1 << g) << 8` (0x4615A0); demand `+0x9A` =
`HoodBase_set_demand` 0x460A20 (the weekly formula of hoods.md, 0 for other classes); `+0x9D` = 100; **wage =
demand**; attitudes (vtable `+0x9C`); for 0x1C/0x1D/0x1F the weapon `+0xC4` is counted into the gang's stock
(10 → `+0x32C`, 9 → `+0x330`, 2 → `+0x334`, 1 → `+0x338`, 3 → `+0x33C`) and cleared; the current order `+0x54`
is deleted.

**`HoodBase_demand_kept` 0x460870(class)** (verified): the same formula with the base of `class` (100 for
0x1A/0x1B/0x1F, 50 for 0x1C/0x1D, else returns 0), but the current `+0x9A` when the new value is ≤ `+0x9A + 20`.
Used for a promoted lieutenant's wage and demand.

**`Gang_remove_member` 0x6D87A0** ("sack"): if the person has `+0x84 & 0x200000` (member at the last week end)
every member's loyalty −2 (`Gang_change_loyalty_all` 0x6D40A0: accountant, lawyer, lieutenants with `+0x1A0`,
`+0x1E0`, gangsters `+0x1C0` and their `+0x114`, pool `+0x13C`, `+0x15C`, runners `+0x1BC`; 0x463400 clamps
0..255). Then the person is searched as accountant `+0x488`, lawyer `+0x48C`, in `+0x13C`, `+0x15C`, as a
lieutenant (`+0xFC`, `+0x11C`) or in a lieutenant's lists (vtable `+0x150` 0x48D5A0: `+0x114` (0x4D94F0),
`+0x1A0`, `+0x1E0`, `+0x1C0` recursively), or in `+0x1BC`; he is unlinked and his **released** virtual `+0x108` runs:

| Class | `+0x108` | Effect |
|-------|----------|--------|
| 0x1D | 0x6F9300 | hostility towards the gang +64 (vtable `+0x6C` 0x5A2B10, clamped), `+0x78` = `+0x74`, `+0x74` = 0, `+0x84 = (+0x84 & ~0x10) \| 0xF`, `+0xBC` = `+0xC0` = 0; not alive → vtable `+8`; else into game list `+0x124` (for hire), map unlink 0x712810; arrested (`+0x84 & 0x80`) → 0x668AD0 |
| 0x1A / 0x1B | 0x4C0A20 / 0x760170 | his car `+0xAC` back to the gang's vehicles `+0x19C`, then as 0x1D **but `+0x84` untouched** (the old gang bits stay, so he is in `+0x124` without being for hire, and `Population_week`'s inverted reuse test, BUGS.md GW1, takes him: run 34 U3, decompile and emulator, the second played week of save A), always into `+0x124` |
| 0x1F | 0x48D500 | vtable `+0x158` (0x48D8F0: counts `+0x184..+0x198` back to gang `+0x32C..+0x340` (0x48D830); `+0x114` hoods (0x4D9720), `+0x1A0` hoods to the pool `+0x13C`, `+0x1E0` hoods to the jail list `+0x15C` (run 35 L3, disassembly 0x48DA35; emulator); each gangster `+0x1C0`: his hoods to the pool, a 0x1D copy (0x6F8B60) to the pool; vehicles `+0x220` → 0x42C4B0), a new 0x1D copied from him (0x6F8C60) is released, the lieutenant is deleted |
| 0x1C | 0x4D93F0 | if running a business whose tile names him, tile vtable `+0xAC`(gang); vtable `+0x158` (hoods to the pool), a 0x1D copy is released, deleted |
| 0x1E | 0x461840 | the hood-base part of the above |

**`Gang_kill_member` 0x6D8360**: loyalty −10 for every member first. Accountant: slot cleared, vtable `+8`, life
state 2 (`+0x24 = (+0x24 & 0xD7FFFFFF) | 0x10000000`), the lawyer's fear of the gang +16 (0x5A2BB0), every 0x1A in
game list `+0x124` hostility +16 (vtable `+0x6C`). Lawyer: the same with the accountant and the 0x1B for hire.
Pool `+0x13C` / `+0x15C`: unlinked, vtable `+8`, state 2, every hood left in `+0x13C` fear +16. Lieutenant `+0xFC`:
vtable `+0x154` (0x48D170: his team's fear +16 (0x48D0B0), `+0x158` squad to the pool, `+8`), state 2, every
lieutenant left in `+0xFC` fear +16 (`+0x11C`: no last step). In a squad: `Lieutenant_kill_member` 0x48D1A0
searches `+0x114`, `+0x1A0`, `+0x1C0` (a gangster: vtable `+0x154`) and the gangsters' `+0x114` — **not `+0x1E0`**;
the victim is unlinked and deleted, the lieutenant's hostility towards the gang +16 and his team's fear +16.
Runners `+0x1BC` are not searched (returns 0).

**Promote / demote / move**: lieutenant vtable `+0x15C` (0x48DC70) takes a hood out of `+0x114` / `+0x1A0` /
`+0x1E0` / a gangster's list without releasing him; `Lieutenant_add_hood` 0x48DE90 appends to `+0x1A0`
(`+0xBC` = 0, `+0xC0` = lieutenant); the pool add is `List_add_unique` on gang `+0x13C`. A promoted hood becomes a
new 0x1F object (the hood object is deleted), a demoted lieutenant a new 0x1D object; the game id `+0x40` is
copied, so stored references by id still find him.

**Hiring** (candidates in gang `+0x27C`, found by recruit orders, hoods.md): the candidate is unlinked from
`+0x27C`; an accountant / lawyer replaces the current one (who is sacked with 0x6D87A0) — to the pool (0x681460)
and to a team (0x680980) alike; a hood goes to the pool `+0x13C` (0x681460), to the selected lieutenant's squad
(0x680980) or becomes a new lieutenant appended to `+0xFC` (0x680E40); every hire runs `Gang_add_member`.

## Resources page (kinds 0x1B–0x22) and bribes (0x2E): `sim::resources`

Read from the appliers (the local functions do the same and redraw). Weapon row `k` (page order, icons
`sp_resources.spr` 37 + 2k: two pistols, tommy gun, rifle, shotgun, pistol, dynamite) → gang stock / lieutenant
count: `+0x32C`/`+0x184`, `+0x33C`/`+0x194`, `+0x338`/`+0x190`, `+0x334`/`+0x18C`, `+0x330`/`+0x188`,
`+0x340`/`+0x198`. The page disables a give when the lieutenant has 200 and a take when the stock has ≥ 200
(0x5306E0). Vehicle model `m`: 0 car kind 0 (sedan), 1 truck (0x0C), 2 car kind 1 (convertible) (0x531880
classifies by type `+0x0A` and car `+0x164`). Prices: the game constructor's fixed table (not saved), game `+0x2542`
u16[6] = 3000, 2000, 750, 750, 100, 500 and `+0x254E` u16[3] = 3000, 3000, 5000; buying costs the price (0x530E00,
refused when cash is short), selling gives half (0x530EC0). A bought vehicle is new (car 0x5FA0D0 + 0x5FA220(model),
truck 0x605EB0 with `+0x0C` = 0x11), placed at the HQ `+0x2D0` with `+0x54 |= 4`; `TODO(verify)` the Rust copies an
existing vehicle of the model as a template instead (constructor not ported) and does not set `+0x54`.
The lawyer's bribe list is `Type1B.pairs` (list `+0xCC`, 0x0C bytes: `+0`, target `+4`, `+8`; the meanings of `+0`
(~150 in save A) and `+8` (0) are `TODO(verify)`). Test: `crates/sim/tests/resources_saves.rs`.

## Building window

The **building window** (type 10, `BuildingWindow_update` 0x6B3DE0; `BuildingWindow_refresh` 0x6B10A0 reads the
tile, 0x6B1840 builds the text) sends kinds 0x23 (pay by id), 0x24..0x27 (below), 0x28 (sack by id) and 0x29
(give the business to the selected person, game `+0x210`). All act on the tile at the window's position
(`Map_tile_at`, no anchor lookup). Rust: `sim::buildings` (test `crates/sim/tests/buildings_saves.rs` on Week
25.011, unit tests `flag_rules`, `button_rules`). Names: `re/names_building.csv`.

The tile flag word (virtual `+0x88` / `+0x8C` = `+0x38` bits 3..13):

| Bit | Meaning | Set by | Read by |
|----:|---------|--------|---------|
| 0x40 | closed this week | 0x24 close, 0x26, 0x27; week end = NOT 0x100 (0x6654C0) | business income (`active` needs `& 0xE0 == 0`), window refresh |
| 0x80 | shut down | 0x26 ("Do you really want to shut down …"), police raids | `Block_clear_destroyed` 0x557A40 removes the building at the week end |
| 0x100 | open (trading) | 0x24 open, `Business_setup`, construction finished (0x52D330) | goods deliveries `GoodsWeek` 0x41E260 (state 0 too); window toggle |
| 0x200 | for sale | 0x27 ("Do you really want to sell for …") | week end: `Gang_sell_property` 0x6D8E60 |

So closing is immediate and opening takes effect at the week end. Tile `+0x40` bit 1 (save `bits_40_lo` bit 6;
0x529420 / 0x529440) is the **construction switch** of kind 0x25: while the state (`+0x38 & 7`) is not 0 the
weekly updates (0x52D330, 0x55F270, 0x627454, 0x6ED1A4) pay `cost / countdown` from the gang's cash (into gang
`+0x504`, or `+0x508` for state 4) and count down only when it is set; at countdown 0 the state becomes 0 and the
flag 0x100 is set. `Building_attacked` also sets it for a human gang's attack (`TODO(verify)` why). The button
text is `TODO(verify)`.

Buttons (window bytes, 2 = disabled): `+0x120` open/close (state 0 only; value = flag 0x100), `+0x121` works
(state ≠ 0; value = the bit), `+0x122` shut down, `+0x123` sell; flag 0x80 or 0x200 disables `+0x120/+0x122/+0x123`;
further rules (HQ tile, an illegal business at the block centre, a countdown `+0xDC`) are not ported. Zones: 100
toggles 0x24, 0x65 toggles 0x25, 0x66 / 0x67 open the confirm modes 2 / 3 (`+0x140`), 0x19B confirms (2 → 0x26,
3 → 0x27, 5 → sack 0x28), 0x19C cancels, 0x199 gives the business (0x29).

`Tile_set_controller` 0x525710 (kind 0x29; not ported): no-op if unchanged; `+0x2C` = new; virtual `+0xA4(i, 0)`
for i 0..3, `+0x3C` = 0; the old controller is released (0x0F / 0x18: deleted; hood 0x1C / 0x1F: its gang's
count in the block `+0x6A + g` −1, back home to his gang's HQ; gang 0x1E: block count −1) and the tile leaves
the old gang's property list (kind 2: `+0x1FC`, 3/9: `+0x1DC`, 6: `+0x23C`, 7: `+0x25C`); the new controller
(hood: `+0x150 |= 1`, moves onto the tile, block count +1, gang bit grid) and the tile joins the new gang's list.

## Automatically cancelled orders (public issue #25, single player)

A reservation belongs to the organiser visit, shared by all the player's lieutenants. It is not a saved gang
flag or a disabled button. Removing a plan must put its selection back into the corresponding grid, not rebuild
the lists. The port used to remove the orders without releasing their targets, so even a new card for a different team
could not select the places until the organiser reopened.

- Sending a hood to the pool, transferring him, promoting him, sacking him or killing him rechecks his old
  lieutenant (0x5BBB30). Giving a pool hood or hiring a hood directly into a team rechecks the recipient.
  Giving, taking, buying or selling a weapon or vehicle rechecks the holder. On a missing person the original
  calls 0x687E10 at 0x5BBBA8 before unlinking a plan. Other failures, including insufficient men and time,
  call it at 0x5BBD19 before removing the highest plan id. The check repeats.
- Sacking, killing or demoting a lieutenant releases **all** his given plans (calls at 0x67C423, 0x67C843,
  0x67D49D). In both cases 0x687E10 reconstructs the selection from the order, not the current card. Its
  nine destinations match [manual cancellation](ui.md) (“Job card map picks”): the same eight list grids
  and the lot grids with the larger sites rebuilt. The port keeps the plan heads across the change and restores
  only the orders that went away.
- Street deaths and arrests do not share this cache. The organiser closes before week processing. Starting
  orders (0x48FF60), cleaning up running orders (0x494D50), computer planning (0x6D4690) and dropping plans
  at week end (0x48E140, including 0x48F263 and 0x48F6C0) do not call the organiser release routine. A new
  visit builds fresh targets (0x5AB500). No change to those paths.

Checked the callers statically and ran the original release and removal loops in an emulator with synthetic
one-tile selections. The check result, allocation, tile lookup, building expansion, list deletion and lot rebuild
were supplied or intercepted; the grid OR ran in the original. Each of the nine orders restored its own grid
on both removal branches and on all three lieutenant actions. A passing check restored none. This was not a
full play-through.

## Rust

`crates/sim/src/actions.rs`: `set_wage`, `pay_step`, `sack`, `kill`, `hire` (`Hire::Pool | Team(lt) |
Lieutenant`), `send_to_pool`, `assign`, `promote`, `demote`, `set_evade_tax` / `evade_tax`, `set_offer`, plus the
helpers `add_member`, `change_loyalty_all`, `change_hostility` / `change_fear` / `change_loyalty`,
`refresh_attitudes` (vtable `+0x9C`: squeal values into `+0x20 + g`), `demand_now` / `demand_kept`.

Deviations / `TODO(verify)`:
- The World keeps no map-tile occupant lists: the unlink 0x712810 and the HQ move's sub-tile position are not
  reproduced (the gang position `+0x2D0` is copied).
- A promoted / demoted person is a new object (new `ObjId`) with the old game id; his saved references (orders) are
  not carried over; the lieutenant's team name `+0x160` is left empty (0x499F80 writes "%s's team").
- 0x668AD0 (arrested person released) is not reproduced; a killed person is removed from the world at once
  (the original's vtable `+8` unlinks him from map and lists; `TODO(verify)` whether a body stays).
- Where a lieutenant's vehicles go when his squad is released (0x42C4B0): the gang's vehicles here.
- What reads the diplomacy offer `+0x4BF` (the human gang's weekly turn 0x6D6860).
