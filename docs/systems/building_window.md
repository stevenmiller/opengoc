# Building window (window type 10)

`BuildingWindow_update` 0x6B3DE0, `BuildingWindow_refresh` 0x6B10A0, text builder `BuildingWindow_build_text`
0x6B1840. Actions (kinds 0x24..0x27, 0x29) and the tile flag word: actions.md "Building window".
Rust: `sim::building_window` (view of one tile; test `crates/sim/tests/building_window_saves.rs`),
`sim::buildings` (actions), front end `crates/game/src/building_win.rs` (opened by every map-tile click).

## Title 0x6B3C90

`BuildingWindow_title` 0x6B3C90 runs after the refresh and the text builder when the window gets its tile
(`BuildingWindow_set_tile` 0x6B0900) and when its surface is rebuilt (0x6B0870). It sets the title with
`Window_set_title` 0x7389C0(text, colour 3, align 1 = left). The text by the kind of the window's tile `+0x14C` (vt
`+0x20`): kind 1 at a block centre (x % 5 = y % 5 = 2) that the player's gang does not know (vt `+0x90`): exe text
0x7BC908; kind 2 not known: 0x7BC91C; kinds 3 and 6..10: the tile's name (vt `+0xF8`); kind 12: 0x7BC910; any other
kind: 0x7BC924. When window `+0x1A0` is set (the refresh's `+0x150` branch: a tile that is not kind 2 and is the door
`+0x56/+0x58` of its block's kind-2 centre tile) the exe suffix 0x7BC92C is appended. Rust:
`sim::building_window::title`, `View::front`; drawn by `BuildingWin::draw_at` (it was stored but not drawn before;
player photos, discussion #15 round 9). Test `building_win::run58c_tests::title_bar_shows_the_place_name`.

## Refresh 0x6B10A0 (window fields)

| Window | Source | Meaning |
|-------:|--------|---------|
| `+0x17C` | kind 10 | the outside-city-limit line (the window's only text) |
| `+0x180` | kind 8 | the municipal-building line (no money can be made here) |
| `+0x1BC` | kind 12 | the alley line |
| `+0x148` | virtual `+0xA8` (0x525700) | controller `+0x2C` (the person the sack confirmation names, wage `i16 +0x7E`) |
| `+0x1AC` | virtual `+0xB0` (0x526560) | owner `+0x30` |
| `+0x150` | virtual `+0x5C` (0x61FB40) | kind 1..10 and the controller is a hood 0x1C/0x1D/0x1F with `+0x74` = game `+0x210`, or that gang itself → the window is **active** (`+0x140` = 1, else 6) |
| `+0x168` | virtual `+0xE0` (selected gang) | value = the price the sell confirmation shows |
| `+0x174` / `+0x178` | virtual `+0xB8` / `+0xDC` | "bankrupt" / "empty" texts |
| `+0x15C` | virtual `+0x144` (kinds 3/5/9) | "Business appears to be poor. (<4) / reasonable. (<8) / good. (<12) / excellent." |

Draw `BuildingWindow_draw` 0x6B09B0 (decompile): when window `+0x114` (its portrait record) **and** `+0x170` are set it
calls `Portrait_draw` 0x53E610(0, x, y, window `+0xA8`) at the client origin - the **controller's** face, a type-0x1E gang
object's included - and then, while `+0x1A8` (the star level) is non-zero, draws `BuildingWindow.spr` frames 10 / 11 at
(client 0x46 + 0x10i, 0x23); otherwise, while `+0x1C0` is set, the shop-front frame (sprite 9). Measured on the original's
windows: tile (102, 42) has `+0x114` non-zero, `+0x170` 1, `+0x1A8` 0 and a face of its gang-object controller; (102, 41)
/ (102, 43) a hood's face with `+0x1A8` = 8. With the strip (`+0x40` = 7) it draws the strip buttons' state frames per
`+0x120..+0x123` and (mode 4) the pay editor 0x4765C0, and in modes 2 / 3 / 5 the confirm buttons (0x6B05A0).

Buttons (2 = disabled): `+0x120` open/close (state 0; value = flag 0x100), `+0x121` construction switch (state
≠ 0), `+0x122` shut down, `+0x123` sell. Shut down / sell are off when the block's centre tile (x/5·5+2, y/5·5+2)
is kind 2 or 4 and its `+0x56/+0x58` point at this tile (the office); sell is off for kind 2 (`+0x190`); flags
0x80 / 0x200 disable open, shut down and sell; `+0x178` ("empty") disables open and shut down.

`+0x122` / `+0x123` are 2 (shut down / sell off) when the **virtual** tile's block centre
(`vx/5*5+2`, `vy/5*5+2`) is kind 2 / 4 and its `+0x56` / `+0x58` is that virtual tile (window `+0x14C`): for a linked part
the anchor, not the clicked tile (decompile 0x6B10A0 at 0x6B1679..0x6B16F6, measured: tile (102, 41) -> `+0x14C` tile
(101, 42) -> the office (102, 42) whose pair is (101, 42) -> bytes [1, 2, 2, 2]).

Texts (exe strings): the shut-down confirmation, the sell confirmation with the money amount and a question
mark, the pay line (%s the hood, %i the weekly wage), the empty line, the bankrupt line, the warehouse line,
the soup-kitchen / church / orphanage lines (kind 7 by 0x55EBD0), the info labels (float, profit / loss / broke
even), the value label and the security level (none / low / medium / high / very high; `\x01` = tab).

## Text builder 0x6B1840 (`sim::building_window::text`)

Window fields read (besides the table above): `+0x154` known = virtual `+0x90(g)` 0x5256A0 (bit g of `+0x28`;
class 0x781260 forwards every virtual to the tile at `+0x6C`), `+0x158` market (kinds 3/5/9: `0x46F1F0(+0x44)` on
the economy object game `+0x998` = record CC `+0x58` × 100 / NP `+0x64`; kind 2: `0x4FB880(+0x54)`), `+0x15C`
appearance (virtual `+0x144`; kinds 3/9 byte `+0x50`), `+0x160` security (virtual `+0xE4` 0x524720: people on the
tile — police / FBI 0x11..0x14 when nobody controls it, else hoods of the controlling gang — capped at 15),
`+0x164` profit (virtual `+0x108`: kinds 3/9 `i16 +0x58`, kind 2 `i16 +0x5E`, kind 1 / 6 minus a cost-table cell
of game `+0x9E8`, kind 7 0x55F540), `+0x16C` "has market" (kinds 3/5/9; kind 2 when `+0x54` ≠ 10), `+0x170`
show the person / the portrait (controller set and not game `+0x210`, the player's gang object; bug GX9's
shifted pointer never matches, so it is 1 for every controlled tile - measured on the original's windows for tiles
(102, 42) / (102, 41) / (102, 43) of one save, `docs/status/render-oracle.md` sixteenth round), `+0x174` bankrupt (byte `+0x34`), `+0x178` empty
(bit 4 of `+0x28`), `+0x1B4` trading (flag 0x40 clear), `+0x1D4` setting up (state `+0x38 & 7` == 4).

Branches (a = active `+0x150`, k = known `+0x154`): header 0x6B4BC0 first (person name, red 0xB0 for an
underpaid hood = 0x603030 `+0x7E + 20 < +0x9A`, else 0x15; without a person, the nobody-running-it line when
active, else the unknown-controller line). Not a, not k: kinds 1/3/5/9 the empty and bankrupt lines, or an
appears-to-be line with poor / reasonable / good / excellent; kinds 2/4 the empty line (person hidden);
kind 6 the warehouse line (no header); kind 7 appears empty / bankrupt, or the soup-kitchen / church /
orphanage line (`+0x44`). k (rival or own): an appears-to-be empty / bankrupt line stops; control line 0x6B4D60
for a hood (the player or a gang is said to control the place); Profit `$x` / the broke-even line / Loss `$-x`
(red); Value; Security None (0) / Low (<5) /
Medium (<9) / High (<15) / Very High + an extra blank line; with `+0x16C` Status Setting up / Trading / Closed
and Market Slumped (<70) / Poor (<91) / Stable (<110) / Good (<130) / Booming; last the protection line 0x6B4F20
(run 66 d, owner play-test 3 P5; kinds 3 / 5 / 9, window `+0x188`): when the tile's owner `+0x1AC` (vt `+0xB0`) is a
hood, "<keeper surname> is paying you $<fee> a week." (our gang; with arrears "... and owes you $<arrears>." in
0xB0) or "<keeper> is paying <gang name> $<fee> a week." in the gang's colour (not when the keeper is a hood of
that gang); fee = vt `+0x134` 0x626D10 (`+0x4E`), arrears = vt `+0x13C` 0x626D30 (`+0x54`). Own (a and k) adds first "You're
paying <name> $<wage> a week." (hoods; not for the HQ kind 2 `+0x54` = 10), kind 9 has no Security line, kinds
2/4 with `+0x54` = 10 show "Float: <gang cash +0x514>" instead of the profit and with `+0x54` = 8 / 2 "Produced"
`(+0x4C + 99) / 100` and "Dispatched" `(+0x74 + 99) / 100` (sub 2: `+0x74 / 100`), and while virtual `+200` ≠ 0
"Cost:" / "Time: %i weeks" (functions 0x628D10 / 0x6EE4D0 / 0x52D6E0 / 0x55F530, `TODO(verify)`). Kind 6 rival:
profit plus the other-warehouse line. a without k: no text. Labels use 5 × `` (tab) before the value; the pen walk 0x6A31E0 / 0x6A29A0 moves each tab to the next 16-pixel
stop, so the value column is the **80**-pixel stop (measured: 84 client-relative with the body's 4-pixel margin). Each
`Piece` carries the colour its `Text_flow` call gets (0 normally, 0xB0 for the loss / arrears / underpaid pieces, 0x15 for
the person's and the paid wage's, a gang colour for the rival control line); 0x6B4BC0's header piece is 0x15, red 0xB0
while `0x603030` (`+0x7E + 20 < +0x9A`).

`Money_format` 0x6A3C50 (fastcall: buffer, value, &size; called once with size 0 for the length): wsprintf
"$%i", "$-" → "-$", a comma after every third copied character from the right when the next is a digit:
`$1,234,567`, `-$1,234`. `TODO(verify)`: not run in the emulator (Emu stubs `wsprintfA`); i32::MIN overflows.

## Pay and sack (0x6B3DE0)

Window bytes `+0x124` sack, `+0x125` give, `+0x126` pay; all 2 (off) on the player's HQ (kind 2, `+0x54` = 10, at
gang `+0x2D0/+0x2D2`) and while `Window_current_layer` 0x62ECF0 is 0. Zone 0x19A toggles the pay editor (mode 4);
zones 199 / 200 = edited wage `+0x1C8` ±1 within 0..999 (held: first repeat after 300 ms); `+0x1C8` = controller
`+0x7E` at every refresh. Leaving the editor (0x19A again or 0x198) sends kind 0x23 (0x686220 → `Hood_set_wage`)
when `+0x1C4` (changed) is set. Zone 0x198 → mode 5, the sack confirmation naming the person; 0x19B → kind 0x28
(0x686870 → `Gang_remove_member` 0x6D87A0), 0x19C cancels. Front end: Sack / Pay (-, +, Done) buttons.

## Tile virtuals used by `Tile_set_controller` 0x525710 (kind 0x29)

Same slots in all 10 tile vtables (0x77E140 …): `+0x94(g)` 0x5256E0 sets bit g of `+0x28` (bits 0..3, one per
gang); `+0x98(g)` 0x5256C0 clears it; `+0xA4(i, v)` 0x527980 sets nibble i of `+0x40` bits 8..23 to min(v, 4);
`+0xB4(gang, _)` 0x526570 sets the owner `+0x30` (block count `+0x6A + g` −1 for the old owner, 0x411EC0 when it
reaches 0, tile leaves the old owner's list `+0x21C` for kinds 3/9); `+0xBC(v)` 0x526880: `+0x34` = v; `+0xD8`
0x5274F0 bit 4 of `+0x28`; `+0xAC` 0x626F90 → 0x525710. `+0x9C` 0x527910: `+0x28 &= ~0xF`; `+0x60(g)` 0x61FCA0: kind
(`+7`) 1..10 and the owner (`+0xB0`) has gang index `+0xF8` = g; 0x411E80 / 0x411EC0 set / clear the block cell of the
gang's territory grid `+0x54C` (`ECX = gang + 0x54C` at every call); 0x434C60 appends unique at the tail.

Rust: `sim::tile_controller` (`set_controller` 0x525710, `set_owner` 0x526570, `give_business` = kind 0x29 with the
player's gang, game `+0x210`); Give button (zone 0x199) in the front end, shown with Sack / Pay. Test
`give_business_saves` (save A: 52 hood-run businesses given; presence bytes unchanged, gang lists hold the tile).
`TODO(verify)`: hood `+0x150` bit 0 (not in the World); the destructor's list unlinks for an old 0x0F / 0x18
controller; 0x435260 / 0x435560 / 0x434F60 taken as the same unique append; `this` of the grid calls in 0x526570;
virtual `+4` (move) sub-tile fields.

## TODO(verify)
- Line order / layout and the art (`BuildingWindow.spr`) — the front end is text-only; its controller / status
  lines are front-end wording.
- Which clicks open the window in the original (`Popups_add_location` 0x752BD0, street view).
