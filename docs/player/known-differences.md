# Known differences and accuracy

OpenGOC is an independent reimplementation, not a promise of complete parity. Its behavior depends on the build, game-data installation, selected display options and enabled mods. This page summarizes measured limits and intentional compatibility choices; it contains no original dialogue or game-data tables. The exactness scoreboard documents the measurements and their limits. The project also keeps a separate technical issue register for maintainers.

## Game Rules

Choose **New Game → Game Options → Game Rules** for Detectives, Witnesses, AI expansion, rival raids (GA16), new hoods' skills and mix (G1), how far your protection collections reach, the accountant's Evaluate block, and two donation rules (schools and hospitals; rival gangs). These are balance choices saved with the game. Classic and Standard leave GA16, G1, Evaluate block and both donation rules off. Older launcher choices carry over when a save has no setting for them. See [Game Rules](game-rules.md) for details.

## Changes in 0.2.19

- **GC5** in **Advanced → Individual fixes → Experimental** lets a successful street Assault send the defeated squad back to headquarters. They give up their remaining jobs for the week. A knockdown alone is not enough. An armed rival may still shoot back. GC5 starts off.
- **GO7**, in the same Experimental group, charges only the land price when buying an empty business leaves you with a bare lot. It starts off.
- New displays under **Advanced → Extras**, all off by default and for single player only: the Incident Book (`GU50`), why a shop isn't paying protection (`GU55`), rival personalities (`GU56`) and Enhanced Diplomacy (`GU57`). Full Intelligence (`GU51`) reveals hidden information and counts as a cheat. These are OpenGOC additions, not claims about the original.
- On by default, each can be turned off under **Extras**: wheel scrolling for Tagged Characters and debug reports (`GU52`), restarting a generated city with its opening roster (`GU53`), and spaces, digits and some punctuation in the leader's names (`GU54`).
- Fixed: wanted hoods in the recruitment pool show their wanted star again, with or without **Use original behavior**.
- With `GZ3` on, the original can load more kinds of mid-week saves, but it may still crash or hang when play resumes, especially during a street order.

## Changes in 0.2.18

- To keep trials after arrests without automatically making free partners wanted, leave **GL10** on and tick **GL12** in **Advanced → Individual fixes → Police and courts**. GL12 starts off. It leaves existing wanted notices in place. A partner can still become wanted if someone talks or a detective solves the case.
- On by default: **Continue** opens the newer of your two weekly autosaves (`GU49`). Turn it off to use slot 12 alone, as the original does.
- Experimental, off by default: `GW16` keeps building counts and minimum land values in the right places in new saves. It cannot repair earlier saves.

## Changes in 0.2.17

- Fixed (on by default, each can be turned off with `--keep-bug ID`): one hit on a shopkeeper adds police suspicion once instead of twice (`GP10`); the clipboard's case lists drop the judge and DA of a trial that closed after a sack (`GU44`); a hood stranded with the Kidnap mark and no captor is cleared, also on loading a save (`GZ16`); a gang that splits no longer leaves the breakaway gang with negative money or weapons (`GX16`); and the lawyer calls a case that waits for an investigator "pending" instead of reported (`GU42`).
- Optional: `GU43` (sort recruits by skill) and `GU45` (shop accounts, front cover and the Front table) are Extras, off by default. `GU46` (a lieutenant can pick a squealer at a closed shop for Assault, Intimidate or Kill) is Experimental, off by default.
- New in Game Rules, all off in every preset except where noted: **Your collections** (+4 or +8 neighbouring blocks; Easier uses +4), **Accountant: Evaluate block** (Easier turns it on), schools and hospitals take donations, and rival gangs donate now and then. These are OpenGOC additions, not claims about the original.
- Independent mode (in progress and not released; built from the source, no original install needed) has seven fixed scenarios and screened random cities with a shareable seed; see [independent mode](independent-mode.md). Its outcomes are not the original's.
- Multiplayer is a preview for two people on a private LAN for one week; see [multiplayer](multiplayer.md).
- The full list for players is in the [release notes](../../RELEASE_NOTES.md).

## Earlier changes (mostly 0.2.12 to 0.2.14)

- Changed on purpose in 0.2.12 (`GL9`, on by default): police street-crime cases can now be solved and reach a trial, as F.B.I. cases always could. In the original, ordinary witnesses almost never count, so police cases were almost never solved. This is a gameplay improvement, not a confirmed original defect. It is now the **Witnesses** rule of the [Game Rules](game-rules.md) page (Standard; Rare is the original): a save keeps its own choice in both modes (a save without one gets Standard, or Classic under Use original behavior), and `--keep-bug GL9` forces the original for testing.
- Changed on purpose in 0.2.13 (`GL10`, on by default): when the police arrest a hood of a gang that a person plays and an open police case names him, that case is now brought to court, so his arrest is followed by a trial with a judge, an attorney and a jury. In the original an arrest alone solved nothing and the hood was let go at the end of the week. Computer gangs are not covered. This is a gameplay improvement, not a confirmed original defect; `--original-bugs` or `--keep-bug GL10` restores the original.
- Changed on purpose in 0.2.13 (`GL11`, on by default): the lawyer's Bribe Officials list now also offers each detective who is working on a police case that names one of your hoods. Open the lawyer's Orders, Bribe Officials, pick the detective on your case (the row shows his name and the case) and confirm; the price and the chance are the usual bribe rules (he refuses if he hates your gang too much, and then hates it more), and if he accepts the case is dropped. In the original a player could not pick a detective at all. This is a gameplay improvement, not a confirmed original defect; `--original-bugs` or `--keep-bug GL11` restores the original.
- Fixed in 0.2.12: a week now ends if the game clock wraps past its largest value during it (`GT2`; the original never ends such a week), and cancelling a plan gives the bomb back by the order cancelled (`GU9`).
- Changed on purpose (`GU32`, on by default): with a wide view (the launcher's **View size**, for example 1920x1080 on a 1440p monitor) the interface now fills the screen's height. Before, the organiser book, the windows, the toolbar and the loading pictures kept their original pixel size and sat small in the middle of the screen. The street view still uses the whole wide view and shows more of the city. The launcher's **UI scale** now offers **Auto** (the default, this change), **1x** (controls at their original size) and **2x**. This is an OpenGOC improvement, not an original defect: the original only ran at 640x480, 800x600 and 1024x768. `--keep-bug GU32` (or **Use original behavior** / `--original-bugs`) gives the old small interface.
- Changed on purpose (`GU35`, on by default): on the clipboard's Business Owners page, the **Won't Pay Protection** list now shows the businesses whose owners refused your gang's Collect Protection order during the week that just ended. In the original it was always empty: the refusal mark is wiped at the end of the week, before the planning screen opens. The list keeps last week's refusals until the next week end replaces them. It is not stored in the save, so after you load a save it starts empty until the next week ends. The game's results do not change. `--keep-bug GU35` (or **Use original behavior** / `--original-bugs`) gives the original's empty list.
- Changed on purpose (`GU34`, on by default): on the **Adjust protection** card, holding a level arrow down used to be able to run on past Zero or Very high, if the original's code is read as it stands (not seen in play). Now a held arrow stops at Zero or Very high, as a single click does. `--keep-bug GU34` (or **Use original behavior** / `--original-bugs`) lets the level keep going; the card then shows no level text outside Zero to Very high.
- Changed on purpose (`GU33`, on by default): in the **Set up business** type list, the last illegal business type is no longer hidden. The list has room for 10 names on the page, but the original pages by 11, so on the illegal tab (15 types) the last type ended up in an eleventh row below the edge of the page and looked missing. Now page down shows the last 10 types, two short lines under the arrow tell you which ones you see (for example `1-10` and `of 15`), and the mouse wheel scrolls the list. The same now goes for every list on the organiser's clipboard (people, buildings, your lieutenants and businesses, bribed officials, also when the clipboard opens to pick an order's target): the original showed 11 names a page there too, with the eleventh hidden under the page edge. Now each page shows the 10 names you can see, the count under the arrows tells you where you are (for example `11-20` and `of 2003`), the mouse wheel over the clipboard scrolls one name at a time, and typing a name scrolls so it is in view. This is an OpenGOC improvement; `--keep-bug GU33` (or **Use original behavior** / `--original-bugs`) gives the original lists.
- New (a setting, not a fix): the mouse wheel zooms between the street view, the Rooftop view and the City Plan, one view per notch, centred where the pointer is, and swaps the Rooftop and City Plan windows on the organiser's map pages. The launcher's **Advanced → Extras** page has a **Mouse wheel zoom** box to turn it off (`--no-wheel-zoom`). The original reads no mouse wheel.
- The organiser no longer prints short confirmation lines (for example that an item was given, sold or hired) at the bottom edge of the book, nor short refusal lines inside the lawyer's and accountant's order cards (for example that there is not enough money). The original shows no such lines; where it answers a refusal by a spoken line, that line still plays.
- Experimental and optional: a replacement asset pack (people, vehicles, buildings, street pieces) can be used instead of the original pictures. It is off by default and not included in the download; see [display and audio](display-and-audio.md).

## Changes in 0.2.11

- Fixed in 0.2.11: about a dozen more rare differences from the original found in random games (shared street links, starting power, map-edge walks, parked police and detective cars, week-end clean-up). The Linux build now starts on a normal install; it has been tested under WSL only.

## Changes in 0.2.10

- Fixed in 0.2.10: several rare differences from the original in generated cities, trials, investigations, bribes, rival-gang goals and street timing; multiplayer starts match the original as far as it survives. The Windows launcher can tell you about a newer release.
- Some very long games crash or hang in the original, and a few runs vary from run to run even there; those cannot be compared further.

## Changes in 0.2.9

- Fixed in 0.2.9: the map editor writing into the install folder, a crash from very short repeating sounds, and unclear start-up messages. Scenario 4 now matches the original for 49 weeks and Scenario 3 for 35.
- The original itself crashes or hangs in some very long games; those cannot be compared further.

## Changes in 0.2.8

- Fixed in 0.2.8: saves that could not be loaded after a conviction, a crash in the Objectives window, and a drift in two scenarios that 0.2.7 introduced.
- All order types and organiser actions and the generation of new cities have been compared with the original. Some games, especially multiplayer starts and random cities, still differ in later weeks.
- A native Linux build, first released in 0.2.6.
- Fixed in 0.2.6: organiser pop-up boxes could not be clicked at the 640-wide view, and the loading screen's noises carried on into the game.
- Closer to the original in continuous play, in 0.2.7: the tested starting games match for at least 12 weeks played straight through (minor bookkeeping fields aside), most for 15 or more.
- Weeks with player orders are now compared with the original; the tested order types match apart from a few rare cases.

## Changes in 0.2.3

- Long games: the tested single-player campaigns were compared with the original week by week through week 56 with no differences at the checkpoints, and weekly processing now clears the same flags, tags and pending messages the original clears.
- Endings and the Hall of Fame: every tested ending matched the original - 30 cases covering natural and constructed wins and losses for every ending, plus free games forced far beyond their usual length. The ending, the page returned to, the final rank, the complete save and the Hall of Fame file all matched, byte for byte for the file.
- Corrections now included (each behind a switch): the free game's loss check, the mistyped Hall of Fame table entry, a new member's fear value, a paid gangster's carried-over skim, firebombs and burning projectiles around the impact, a walker's fourth waypoint, a route starting at a building without a usable door, a squad joining an arrest marker, a shot inside a squad turn, the weekly walk after a deserter, a breakaway gang's vehicles, a gangster answering the right opponent, repeated sighting-list entries, and the computer gangs' goal walk and bribe price. The endings fixes, the finished-game stop and the accountant's tax history are unconditional.
- Not verified yet: campaigns much longer than the tested weeks, starts and rare situations outside the tested set (unusual organiser combinations, unusual fights between several gangs, hand-edited saves), every computer-gang decision, every display state and every audio path.

The switch table below says which correction is behind which switch name.

## Original behavior, Fixes and Extras

Recommended bug fixes are enabled by default. Experimental fixes must be selected explicitly. Check **Use original behavior** to switch off all Fixes and Extras. From the command line, use `--original-bugs --no-wheel-zoom`; `--keep-bug ID` restores original behavior for one issue while leaving the other fixes enabled. The launcher checkbox is off by default. The older `--keep-bugs` and `keep_bugs = true` setting remain accepted as aliases.

### Individual fixes (launcher, Advanced)

**Advanced** has two pages. **Individual fixes** groups corrections by area. **Extras** lists conveniences: rival roles (GU30), skill hints (GU31), wide-view scaling (GU32), longer help (GU36) and mouse wheel zoom start on. Resizable lists (GU40), recruit sorting (GU43), the front readout (GU45) and the in-game screen size (GU48) start off.

- Hover over a row for its description. **Recommended** shows the default and, if different, your choice. **Show only changed** and the count apply to the current page. The launcher total covers both.
- Changes are saved at once and apply the next time you press **Play**. **Reset to recommended** resets both pages.
- **Use original behavior** unticks both pages. Tick a row afterwards to switch to **Custom** with everything else off.
- **Experimental** fixes are listed in their own group at the end. They are off unless you tick them, because what the original intended there is not certain. Some, such as `GJ1` (crossing traffic), can change how a whole campaign plays out.
- Under **Advanced → Individual fixes → Experimental**, tick `GU46` to let a lieutenant target a squealer at a closed shop with Assault, Intimidate or Kill. Bribe works without it.
- In the same place, tick `GW15` to let a shopkeeper reopen a smashed or burnt shop when repairs finish. This does not reopen shops already repaired or those for sale. It does not change which businesses count as empty for `GO6`.
- Tick `GO7` to pay for one lot when buying an empty business clears the building. If the shop becomes empty after you give the order, the cost can go down. A shop that still passes to you as a business keeps its usual price.
- Tick `GW16` before saving to keep each block's building count and minimum land value in the right places. This prevents a reload from distorting later land values. It cannot recover values already lost.

Unticking **Mouse wheel zoom** sends `--no-wheel-zoom`. Scrolling lists is part of the separate GU33 fix for hidden entries.

A Custom choice does not make a new game start with the Classic rules; only **Use original behavior** does. A fix that changes how saves are written (`GZ3`) follows the same switch as before.

`--fix-bug ID` (repeatable or comma-separated) and `--fix-bugs` remain available to explicitly enable individual or all fixes, including in original-behavior mode. `original_bugs = true` in `opengoc.toml` selects original behavior; `fix_bugs` continues to accept a list or `"all"`. The table below gives examples. For the full list, including opt-in fixes, see both Advanced pages. The maintainers keep a technical register of every fix. Some fixes change simulation outcomes; others affect only presentation, saving, or new-city generation. They are not a guarantee that every reported issue is fixed.

| Area | ID | What the setting changes |
|---|---|---|
| AI and weekly planning | `GA1` | Base AI diplomacy on the other gang's stance toward the AI gang. |
| AI and weekly planning | `GN1` | Use the shortest distance when comparing territory. |
| AI and weekly planning | `GA2` | Use the same skill requirement when selecting and hiring guards. |
| AI and weekly planning | `GA3` | Exclude the AI gang itself as an attack target. |
| AI and weekly planning | `GA4` | Select an attack strategy from the matching stance rather than falling through other strategies. |
| AI and weekly planning | `GA5` | Avoid dividing by zero when a robbery has no candidates. |
| AI and weekly planning | `GA6` | Correct AI weapon buying and assignment. |
| AI and weekly planning | `GA7` | Evaluate the AI's money need using full amounts rather than low bytes. |
| AI and weekly planning | `GA9` | Keep the AI's juror choice within the valid jury. |
| AI and weekly planning | `GA10` | Shift tile territory bits before using them as manpower. |
| AI and weekly planning | `GA12` | Include the first order's bonus and reset manpower for unrelated order types. |
| AI and weekly planning | `GA14` | Keep a goal type marked present while another goal of that type remains. |
| AI and weekly planning | `GA15` | Assign the best weapons to the most exposed members first. |
| Game Rules | `GA16` | Choose **More targets** in [Game Rules](game-rules.md). Off by default. |
| AI and weekly planning | `GA17` | Include the outermost row and column in nearby-block scans. |
| AI and weekly planning | `GA19` | Test each possible hideaway or headquarters tile's visibility. |
| AI and weekly planning | `GA21` | Avoid adding a duplicate protection goal each turn. |
| AI and weekly planning | `GA22` | Start information searches around the mean known block. |
| AI and weekly planning | `GA23` | Include the first map column when spreading patrol orders. |
| AI and weekly planning | `GA26` | Use the map's actual height when exploring blocks. |
| AI and weekly planning | `GA27` | Check for a leader before starting a whole-week plan. |
| AI and weekly planning | `GO3` | Perform the intended retry for an area order. |
| AI and weekly planning | `K7` | Use the correct business record for type-specific extra-cost and share calculations (0x55F540). |
| AI and weekly planning | `GA11` | When the AI bribes a prosecutor, price it as the prosecutor's bribe, not the judge's. |
| AI and weekly planning | `GA13` | Do not skip the next step of an AI gang's plan when the step before it finishes. |
| AI and weekly planning | `GW6` | Give every squad member their weekly pay and loyalty check even when one ahead of them deserts. |
| AI and weekly planning | `GX1` | Give a breakaway gang all the remaining vehicles it inherits, not just one. |
| AI and business accounting | `G8` | Do not carry a previously skimmed amount into a later takings calculation. |
| AI and business accounting | `OD1` | Credit the gang with the takings actually transferred from a completed order. |
| Game Rules | `G1` | Choose **By label** in [Game Rules](game-rules.md). Off by default. |
| Game Rules | `GDON` | Off by default: schools and hospitals take donations too. Choose it in [Game Rules](game-rules.md). |
| Game Rules | `GRDON` | Off by default: well-funded rival gangs donate now and then. Choose it in [Game Rules](game-rules.md). |
| Game Rules | `GRBRIBE` | Off by default: rival gangs with money to spare try to bribe the police chief every 8 weeks. Choose it in [Game Rules](game-rules.md). |
| Game Rules | `GRCARS` | Off by default: rival gangs leave the cars they buy at their different buildings, not all at the headquarters. Choose it in [Game Rules](game-rules.md). |
| Game Rules | `GTIP` | Off by default: no squealer tips for any gang. Choose it in [Game Rules](game-rules.md#no-squealer-tips). |
| People and street behavior | `GS1` | Correct the scan-goal timing test. |
| People and street behavior | `GT1` | A pool hood who is on fire burns to death instead of burning on. |
| People and street behavior | `GT2` | Let the week end if the game clock wraps past its maximum value during the week; the original never ends such a week. |
| People and street behavior | `GB2` | Stop adding seen people when the four-entry list is full. |
| People and street behavior | `GB3` | Decrement sightings for the hood's gang, not gang 0. |
| People and street behavior | `GO5` | Look up the witness, so an intimidation order can affect the crime event. |
| People and street behavior | `GM3` | Use the target's row sub-coordinate for line-of-sight checks. |
| People and street behavior | `GY1` | Do not assign another scene to a busy member when the member search ends. |
| People and street behavior | `GC1` | Let a blast or fire reach people on the neighbouring tiles, once each, not only those on the impact tile. |
| People and street behavior | `GB4` | Do not count the same person again every time a gangster who already knows them sees them. |
| People and street behavior | `GB7` | A gangster who spots another gang judges that gang, not himself. |
| People and street behavior | `GB8` | A gangster whose companion dies responds to the officer who is there, not to the dead companion. |
| People and street behavior | `GK1` | Let wandering people walk to their fourth stop instead of replacing it with a random place. |
| People and street behavior | `GQ10` | Do not skip the rest of a squad for a moment after a shot or an attack. |
| People and street behavior | `GQ4` | Make a squad join and leave an arrest or body marker together with its leader. |
| People and street behavior | `GM2` | Report no route when the starting building has no usable door. |
| Police and investigation | `GP1` | Correct the witness-withdrawal test used by detectives. |
| Police and investigation | `GP2` | Check the next witness after removing one from the list. |
| Police and investigation | `GL9` | Gameplay improvement, not a confirmed original defect, now the **Witnesses** game rule ([Game Rules](game-rules.md); Use original behavior does not change it, a new game under it starts with the Classic preset): a civilian who clearly dislikes a gang more than he fears it (by more than 16 points instead of 64 with Standard) can act as a witness to its crimes. Without it police street-crime cases are almost never solved and only F.B.I. cases reach a trial; with it a few police cases per game do. `--keep-bug GL9` forces the original margin for testing. |
| Police and investigation | `GL10` | Gameplay improvement, not a confirmed original defect: a prisoner of a gang a person plays who is named by an open police case is tried for it, instead of being let go at the end of the week because no one solved the case. Computer gangs' prisoners are unchanged. By default the other people on the solved case become wanted too. |
| Police and investigation | `GL12` | Off by default. With GL10, send the prisoner to trial without making free partners wanted just because of his arrest. Enable with `--fix-bug GL12`. |
| Police and investigation | `GL11` | Gameplay improvement, not a confirmed original defect: the lawyer's Bribe Officials list also offers the detectives working on a case that names one of your hoods, so you can bribe the one investigating your gang. Prices and refusals are the original's bribe rules. |
| Police and investigation | `GP4` | Allow police to select a lone plain hood as a target. |
| Police and investigation | `GP5` | Preserve patrols already assigned when allocating patrols to a multi-gang area. |
| Police and investigation | `GP6` | Transfer a dead FBI leader's car only once. |
| Police and investigation | `GP7` | Continue the detective weekly walk after a dissolved detective. |
| Police and investigation | `GP8` | Include the listed crime categories in FBI investigations. |
| Police and investigation | `GZ1` | Remove a killed prisoner from the gang. |
| Gangs and hoods | `GZ16` | Clear the Kidnap mark from hoods left on hold without a captor. This also works when you load a save. |
| Gangs and hoods | `GU46` | Experimental, off by default: a lieutenant can pick a squealer at a closed shop for Assault, Intimidate or Kill. Bribe works without it. |
| Police and investigation | `GX7` | Keep an arrest team aboard its truck until it reaches its stop. |
| Police and investigation | `GP10` | One successful hit on a shopkeeper adds police suspicion once, not twice. |
| Courts and elections | `GL1` | Release the accused when a trial has no verdict. |
| Courts and elections | `GL2` | Visit every perpetrator when removing a court case. |
| Courts and elections | `GL3` | Jail the convicted lieutenant or gangster, not a retired copy. |
| Courts and elections | `GL4` | Keep the elected judge's candidate slot associated with the new mayor. |
| Courts and elections | `GL5` | Correct the response used for accepted and refused lawyer bribes. |
| Courts and elections | `GL6` | Clear an official's payroll status when the lawyer drops the official. |
| Territory, buildings and saves | `GE1` | Limit the newspaper-office filter to the nearby columns. |
| Territory, buildings and saves | `GU49` | Continue uses your most recent weekly autosave. Choose Load Game for a manual save. |
| Territory, buildings and saves | `GX4` | Check the dock group's actual block when testing existing coverage. |
| Territory, buildings and saves | `GX5` | Give each inner building tile its own map position. |
| Territory, buildings and saves | `GW5` | Drop deleted crime events from gang-group scene lists. |
| Territory, buildings and saves | `GX9` | Put a breakaway gang in the first free gang slot. |
| Territory, buildings and saves | `GX10` | Continue the FBI leader walk after a dissolved leader. |
| Territory, buildings and saves | `GX11` | Unlink a killed person from the tile list that actually contains them. |
| Territory, buildings and saves | `GX12` | Remove a demolished, unmanaged business from its owner's property list. |
| Territory, buildings and saves | `GX13` | Count a lieutenant-run illegal business for the correct gang in elections. |
| Territory, buildings and saves | `GX16` | Share a splitting gang's money and weapons by everyone who is split, so a breakaway gang no longer starts with negative money or weapons. |
| Territory, buildings and saves | `GX17` | Give the hoods who follow a breakaway gang its gang mark instead of their old gang's. |
| Territory, buildings and saves | `GX18` | Let gangs buy and build on a bombed lot again once the ruin is cleared. |
| Territory, buildings and saves | `GW10` | Return a dropped gangster's own squad to the gang's pool. |
| Territory, buildings and saves | `GW12` | Remove a hired hood from every other gang's candidate list. |
| Territory, buildings and saves | `GW15` | Experimental, off by default: a smashed or torched shop opens again once its owner has repaired it. |
| Territory, buildings and saves | `GW16` | Experimental and off by default. Keep the block fields in their correct order in new saves. |
| Territory, buildings and saves | `G4` | Check the right rival gangs for a loss in a free game. |
| Territory, buildings and saves | `G5` | Correct a mistyped entry in the Hall of Fame wealth table. |
| Territory, buildings and saves | `G7` | Work out a new gang member's fear from the fear setting instead of reusing the hostility one. |
| New-city generation | `NC1` | Keep a refused civic-building attempt from affecting later spacing checks. |
| New-city generation | `NC2` | Apply the base component of the new FBI head's fear calculation. |
| Organiser and job cards | `GU3` | Make lieutenant swap mode select a target and enable the move action. |
| Organiser and job cards | `GU4` | Show the prison and captive overlays on squad-hood cards. |
| Organiser and job cards | `GU9` | Take a bomb from the correct stock when retrying an order, and give it back by the cancelled order when a plan is cancelled. |
| Organiser and job cards | `GU10` | Handle an empty interrogation result list without reading an entry. |
| Organiser and job cards | `GU12` | Show each accountant card's own order. |
| Organiser and job cards | `GU13` | Show the protection level stored on each order. |
| Organiser and job cards | `GU14` | Disable buying information about the player's own gang. |
| Organiser and job cards | `GU15` | Preserve the candidate list for the second hood category. |
| Organiser and job cards | `GU16` | Clear the pressed appearance of the Recruit to Team control. |
| Organiser and job cards | `GU18` | Allow typed search to select the first matching list item. |
| Organiser and job cards | `GU19` | Keep the hood-pay editor within its supported range. |
| Organiser and job cards | `GU20` | Hide inactive business-management controls for another gang's business. |
| Organiser and job cards | `GU22` | Clear stale City Plan button states when returning from a map spread. |
| Organiser and job cards | `GU23` | Make the Set Up Business panel's front control actionable. |
| Organiser and job cards | `GU24` | Prevent dragging a squad portrait that is not drawn. |
| Organiser and job cards | `GU25` | Refresh clipboard lists after the organiser opens. |
| Organiser and job cards | `GU27` | Keep the Recruit category tab and candidate cards in sync. |
| Organiser and job cards | `GU28` | Redraw the lieutenant panel to match the selected report tab. |
| Organiser and job cards | `GU35` | The clipboard's Won't Pay Protection list shows last week's refusals (empty after loading a save until the next week end) instead of always being empty. |
| Organiser and job cards | `GU34` | A held level arrow on the Adjust protection card stops at Zero / Very high instead of running on. |
| Organiser and job cards | `GU33` | Show every entry of the clipboard's lists (people, buildings, lieutenants, bribed officials) and the Set Up Business list: page by the 10 rows that fit on the page, show a count such as `1-10 of 15`, and scroll with the mouse wheel. An OpenGOC improvement. |
| Organiser and job cards | `GU44` | The clipboard's case lists drop the judge and DA of a trial that closed after the defendant was sacked, unless they have another open case against you. |
| Extras | `GU36` | The help window adds OpenGOC's own longer explanation below the original short line (what the control does, what helps or hurts, what to try). An OpenGOC improvement; `--keep-bug GU36` shows the short line only. |
| Extras | `GU32` | In a wide view (launcher **View size** larger than Native), the interface fills the screen's height: the organiser, windows, toolbar, clock, cursor and loading pictures are enlarged smoothly from a 1024x768-sized layout instead of sitting small in the middle. An OpenGOC improvement (the original had no wide view). |
| Extras | `GU48` | **Screen size** on the organiser's Game Options page changes the size during a game. An OpenGOC addition: the original only offers it before a game starts. See [View size and UI scale](display-and-audio.md#view-size-and-ui-scale). |
| Extras | `GU45` | Off by default: a legal business shows its income, costs, land band, market and efficiency, and a front shows its cover. **Front table** compares every pairing. See [how to judge a front](fronts.md). |
| Extras | `GU55` | Single player only, off by default. Click a shop to see whether your men never reached it or missed a payment, and which orders to try next. The records can look the same for a refusal and a blocked visit. In either case the note says the shop still isn't paying. |
| Extras | `GU43` | Off by default: on the Recruit page's Hoods tab, click a skill to show the best hoods first. |
| Extras | `GU40` | Off by default: drag a corner to enlarge the business list, the map legend or the Tagged Characters window. |
| Audio and save compatibility | `GU2` | Use the installed sound filenames for women's organiser actions. |
| Audio and save compatibility | `GZ3` | A save made while an arrest is under way can be loaded by the original. It lists no people for the arrest, in the layout the original reads. |

The switch descriptions above summarize the implemented corrections, not a claim that each one's intent has been confirmed by a full playthrough. The technical register identifies which issues are emulator-confirmed, code-read, or still uncertain. In particular, `GZ3` addresses an original save-reader incompatibility; saves made before or without that fix may not have the same cross-version behavior.

## What has and has not been measured

The exactness scoreboard's dated measurements are bounded comparisons, not an overall parity score:

- All 20 original scenario and multiplayer-scenario starts and all four tutorial starts were field-equal in the measured comparison. Five generated-city starts retained five differences in five fields.
- Week-end checkpoints were equal in all 100 measured comparisons. This isolates the week-end routine; it is not the same as a complete played week.
- Week-processing comparisons were equal in all 99 rows of the current scoreboard summary. The campaigns followed past week 32 add 36 more rows at weeks 33 to 38, all equal, so the tested single-player games were compared week by week into week 38.
- The weekly comparison guard has 906 rows. 835 compare with no differences. 71 keep small recorded differences (1 or 2 fields each) in three multiplayer or scenario starts and one generated city. A difference is only recorded once it is understood, and no row is above its baseline.
- Tick coverage is partial. Some city and scenario checkpoints matched; a later-week save retained differences in eight fields.
- Endings and scoring: on 30 tested cases (natural wins at the weeks where the tested campaigns end, constructed wins and losses for every ending, and free games forced far beyond their usual length) the ending code, the page returned to, the final rank, the complete save and the byte-for-byte Hall of Fame table all matched the original.
- The measured Street, City Plan and selected UI image areas had no differing pixels in those comparisons. This does not cover every resolution, moving scene, organiser contents, or UI state.

These results do not establish full campaign parity, every AI decision, all scenarios after many weeks, every save state, or every display and audio path. Two limits matter most for players: the campaigns were followed to week 38, not to the end of every possible long game, and rare situations (unusual organiser states, unusual multi-gang fights, hand-edited save files) are reached neither by the fixed set of comparisons nor by the tests. Audio parity remains in progress; some ambient loops and spatial-pitch conditions are not fully verified. Many UI states and organiser contents remain unmeasured. See the scoreboard for definitions, dates and evidence.

## Saves and multiplayer

There is bounded positive evidence for cross-version saves: the original executable accepted several saves written by OpenGOC in its original-format layout, then completed selected week-processing comparisons. This is not a guarantee for every save or every point in a game. In particular, the `GZ3` issue concerns saves taken while arrest markers hold people; use the fix and keep backups when testing transfers. Expanded-city and additional-gang save formats are not readable by the original game. Do not rely on saves being transferable between OpenGOC builds or to the original game.

[Multiplayer](multiplayer.md) is an early preview for two people on a trusted private LAN. It has one scenario, a small planning screen and one fixed-speed week. It does not support live orders, saves, resume, internet play or connections to the original game. A disconnect or a difference between the two games stops play.

## Game and display options

- The game has one gameplay mode. Display options include original-size and wide/custom high-resolution layouts, with scaling and filtering choices. Resizing, filtering and scaling can change how the picture looks; some screens keep their original layout.
- **Sharp text** is an optional display setting, off by default. It draws the game's text at your screen's resolution with similar free fonts, so the letters look a little different from the original's; words, places, sizes, colours and line breaks are the same. It is not a bug fix, so `--original-bugs` leaves it alone. See [display and audio](display-and-audio.md#sharp-text).
- An experimental replacement asset pack is optional and off by default. Setting it up does not change what happens in the game, only how it looks (a pack that carries its own actor data can also change movement timing). It still needs your own game install for text, tables, scenarios and anything the pack lacks. See [display and audio](display-and-audio.md).
- Mods are optional additions, not part of a vanilla run. The built-in vanilla profile starts with mods disabled. A modded profile can change presentation or other behavior; keep separate saves or backups if you switch profiles.
- The launcher checkbox opts back into original behavior; otherwise each item uses its own default. The launcher's **Advanced...** button opens Fixes and Extras ([individual fixes](#individual-fixes-launcher-advanced)). See [display and audio](display-and-audio.md) and [mods](mods.md).
