# OpenGOC 0.2.16

## What's new in 0.2.16

- **New launcher look:** the launcher, and its Individual fixes page, now look like a sheet of paper on a 1920s desk, with the OpenGOC title and a large red **Play** button. All the settings are still there. Tab, Enter and Escape work in the launcher, and Windows' high contrast setting is respected.
- **New logo and program icons:** a hat over an evening skyline.
- **Linux: easier start with an unpacked installer:** when the game folder holds extra helper programs next to the game (as an unpacked offline installer does), OpenGOC now picks the one it can read the game's data from, so `./opengoc.sh /path/to/game` works without `--game-exe`. If it still cannot choose, the message lists the programs and gives the exact command, and no longer mentions a launcher that Linux does not have. `./opengoc.sh` also remembers a game program given with `--game-exe`. The README has new step-by-step Linux instructions.
- **Vehicles and weapons page:** the lieutenant tabs down the left now show only your real lieutenants, with the empty ones greyed out, as on the gang page and in the original. Before, all eight tabs showed a lieutenant.
- **City Plan drags at the map edge:** dragging a Lieutenant's Area or order selection off the City Plan no longer leaves the box stuck. Drag back in, or let go outside the map, and the box ends at the last point you were over.
- **No hidden ninth lieutenant (`GU38`, on by default):** promoting a hood from a lieutenant's squad could give you a ninth lieutenant with no tab to show him; the original has the same gap. Promotion now waits until a tab is free. A ninth lieutenant from an older save shows up once a tab is free.
- **Orders cancelled by the game no longer stay greyed out (issue #25):** when an order is cancelled because its team no longer has enough men, cars or weapons (for example after moving hoods to the pool or moving vehicles), or because its lieutenant leaves, its places on the map are free again at once, as when you cancel an order yourself.
- **Set up business card (issue #28):** after you press Confirm, the card shows the business you chose. Before, it could show the lot's previous business (for example a dance studio), although the business you chose was still the one built.
- **Police and court fixes from a player's saves (discussion #15, all on by default, bugs the original has too):** clearing away an old dropped case no longer frees someone who is held or wanted on another case (`GP9`); the clipboard's list of investigating detectives drops detectives whose work on your case has ended, so it matches who can be bribed (`GU41`); and the lawyer tells a crime still under investigation apart from a solved case or a wanted notice (`GU42`).
- **Policemen and other walkers on the kerb (`GM4`, on by default):** people walking along the edge of the pavement are drawn on the pavement, not on the road. The original draws them right on the kerb line, so they can look as if they are walking in the road.
- **Bigger lists (`GU40`, optional):** turn it on to drag a corner of the business list, the map legend or the Tagged Characters window and see more rows at once.
- **More from our contributors (pull requests #204 to #213):** a lieutenant sent back from another lieutenant's street squad returns to his old place in the list (`GQ7`); a hood shot while in the pool now dies and leaves the gang instead of staying there (`GT1`); passengers get out when their car parks beside its stop instead of sitting in it for the rest of the week (`GX7`); in the street view a held scroll key scrolls smoothly, with several held the original's key order decides, scrolling no longer cancels a pending Flip Screen turn, and a waiting Flee order starts once the view has turned; plus new tests and developer-tool fixes.
- **Nine fixes from our contributors now on by default (pull requests #192 and #194 to #201):** a guilty plea no longer closes the case against the other suspects (`GE4`); F.B.I. escorts look up F.B.I. cases (`GX2`) and their cars turn as they drive (`GB9`); unfinished vehicle routes at the map edge are rejected (`GR4`); men leaving a car keep their queued walking steps (`GQ6`); a street squad that splits keeps its rally point (`GQ1`); deleted cars are cleared from police routes at the week's end (`GW7`); blocks keep displaying correctly after attacks on building sites (`GW8`); and the set-up price of a new legal business, for rival gangs and on your own Set up business card, uses that business's own running cost (`GA29`). Each can still be turned off on the Individual fixes page.
- **Two more fixes from our contributors:** sending two lieutenants out on one street order no longer makes the next save fail, including the autosave at the start of the next week (`GQ7`, pull request #203); and a rival gang in debt no longer ends up with fewer than zero weapons, paid for weapons it never had (`GA6`, pull request #202).
- **New hoods' skills (`G1`):** the fix for new hoods' scrambled skills is now listed under **Gangs and hoods** instead of Experimental. It stays off by default because it changes every new hood's skills from the first week (pull request #191).
- **Long games closer to the original:** we played 40 new random cities side by side with the original for up to 30 weeks each. 33 now match the original at every weekly check, and the other 7 stop only where the original reads leftover memory, which cannot be copied. Six differences we found are fixed: a gang taken over by a successor keeps its order queue; saving clears the messages detectives, F.B.I. agents and gangsters were holding, as the original does; choosing a lot for a building reads the right parts of a multi-part building; men acting after a building is damaged in the same moment see the damage; clearing up a defeated gang updates all of its multi-part buildings; and an F.B.I. escort's prisoner link is used when the escort is paused.
- **Experimental replacement art (still off by default, still not in the download):** chalk outlines where men fall, a bar through every $, fewer moustaches (as in the original), proper eyes on small figures, a new pistol on the menu desks, rival bosses in side view on the Diplomacy page, many City Plan, Rooftop, Organiser and street pictures redrawn closer to the original, redder street brick, and new burning, kneeling, lying and sitting poses. See `docs/art-pack-guide.md` to try it. The default game, with your own files, looks as before.

## Also in 0.2.15

- **Individual fixes page:** the launcher's **Advanced** window has a new **Individual fixes** page that lists every bug fix and improvement by area (police and courts, rival gangs, street, interface and more), each with a one-line description, the recommended ones marked, and a Reset button. **Use original behavior** still turns them all back to the 1998 game in one click.
- **Sharp text (new display option, off by default):** draws the game's words at your screen's own resolution instead of drawing them small and enlarging them, so text stays crisp on big screens. It covers the menus, the organiser, dialog boxes, tooltips, the message log and the newspaper's name, headline and stories. Turn it on with the **Sharp text** box in the launcher (thanks for the idea in issue #21).
- **Fixes for your reports:**
  - A cancelled or edited order gives its area of the map back at once, so it no longer stays greyed out (issue #18).
  - Information bought from snitches can be used in the clipboard straight away, not only the next week (issue #19).
  - A neutral hood who accepts a recruit order is no longer listed as **DESERTED** before you hire him. This bug was in the original too (`GU39`, issue #20).
  - Kidnap, Assault and Kill orders on a boss whose hideout you have not found no longer mark the hideout on the map or move the map there; neither do Recruit orders on another gang's man, and the City Plan's people dots (key D) are a developer aid again (discussion #15).
  - The person window's buttons (Cancel Order, Wait / Continue) are visible again, the building window shows the place's name, and the boss's chosen name is used on Most Wanted, the trial panel, the informer and the street balloons (discussion #15).
- **Extended help:** the help window keeps the original's short line and adds a longer OpenGOC explanation for about 240 controls (`GU36`).
- **Mouse wheel:** the wheel steps between the street view, the Rooftop view and the City Plan, centred on the pointer (turn it off under **Mouse wheel zoom** in the launcher's Advanced window); action messages are no longer drawn over the organiser book.
- **Closer to the original, from our contributors (about 40 pull requests, #149 to #190):** rival gangs' diplomacy, attack plans, robberies, weapons, guards and patrols; police targets, patrols, witnesses and FBI escorts; blasts and fires, twin pistols, crossings, sightings and street squads; detectives' successors, prisoners after an FBI raid, vehicle sales, patrol positions, Rooftop kidnap picks and more, with new tests for juries, trials and verdicts. Each one that changes the original's behaviour has its own switch on the Individual fixes page; **GA16** (rival gangs can find businesses to rob) is off by default. Thank you to the contributors who found and fixed these.
- **More exactness work:** long scenario runs now match the original to their natural endings, a rival gang taken over by a successor keeps its own property lists, the street caption is kept when a location lookup fails, your own gang's diplomacy offer is recorded, and the Resources page shows the team's name.
- **Experimental replacement art (still off by default, still not in the download):** new organiser tabs, icons and keys, street buildings, lieutenant portraits, pointers, car models on the loading screens, recorded car horn, police siren, rain and city sounds. See `docs/art-pack-guide.md` to try it. The default game, with your own files, looks as before.
- **Mods launcher left out for now:** the download no longer includes **OpenGOC Mods.exe** or the mods-enabled game. Run **OpenGOC.exe** as before; mods can still be built from the source (see the guide to mods).

## Also in 0.2.14

- **Game Rules screen:** New Game → Game Options → **Game Rules** puts the balance settings in one place, with presets **Classic (1998)**, **Standard**, **Easier**, **Harder** and **Custom**: how many detectives the police keep free, how readily passers-by become witnesses, and how fast rival gangs expand. The rules are saved with each game. Bug fixes are separate: **Use original behavior** in the launcher still turns the original's bugs back on and starts new games on Classic.
- **Lists you could not reach:** every clipboard list (people, buildings, lieutenants, businesses, bribed officials) and the business picker now page by the rows you can actually see, show a count such as "1–10 of 15" and scroll with the mouse wheel. In the original the last entry of a page sat hidden under the page edge, so, for example, the last illegal business type could not be chosen (`GU33`).
- **Won't Pay Protection list:** the clipboard's list now shows last week's refusals; in the original it was always empty (`GU35`).
- **Smaller fixes:** a held job-card level arrow stops at Zero and Very high (`GU34`); hovering an order shows which skills count for it (`GU31`); team names can be edited again; the diplomacy page names the rival boss; a mayor election follows a mayor's death; a death is reported once.
- **Bigger interface on large screens:** the automatic interface size now uses more of the screen (×1.5 at 1920×1080, ×2 at 2560×1440, ×3 at 3840×2160). The launcher's UI scale 1× still shows the original size.
- **Closer to the original, from our contributors (about 40 fixes):** recruiting looks for buildings in the original's order; Go to orders move the place onto the pavement; detectives find the man they follow only where the original does; staff orders take order numbers as the original does; dying members leave their street group at once; new hoods start without attack counts; new cities pick their attacks and clocks as the original; rival short names, the week-end clock, the scenario train row and car speeds at week start; the City Plan press, drag and place rules; the book tabs and the Vehicles button on the Accountant and Lawyer pages; planning-screen clicks; black-market picks; the building window's height and its table of stored goods (space, crates and value); right-button map scrolling at every clock speed; New City and Restart keep the running counters; and on the recruitment pages, hiring all the recruits leaves the empty page as the original does, the last page stays filled after a hire, and a hire or team transfer saves the right leader. Thank you to the contributors who found and fixed these.
- **Interface details matching the original:** sliders keep the grab, buy screens switch items with the billfold open, pay buttons step once per click and repeat when held, the City Plan shows when the pool list empties.
- **Developer tools:** a recorder that replays a player's decisions in two versions of the program to compare them (it does not change the game), and a feedback key for test builds.
- **Data pack, stage 5 (experimental):** a game can now take street names, crime and illegal-business tables, market share, land values, constants and the economy tables from a data pack instead of the install. It is still a different game from the original. Playing from your own install is unchanged.
- **Experimental replacement art (still off by default, still not in the download):** new organiser tabs, a desk with objects around the book on wide screens, warmer city colours, new street trees, rounder cars and trucks, shopfronts by trade, our own sounds and more. See `docs/art-pack-guide.md` to try it. The default game, with your own files, looks as before.

## Also in 0.2.13

- **Arrests now lead to trials:** in the original, arresting one of your hoods did not solve the police case against him, so he was let go and no trial followed. Now, when your hood is arrested and an open police case names him, that case goes to court with a judge, attorney and jury. This is a gameplay improvement (switch `GL10`) and only affects gangs played by a person.
- **Bribe the detective on your case:** the lawyer's **Bribe Officials** list now also offers the detective investigating your gang. If he accepts, the case is dropped; a detective who dislikes your gang too much refuses. The original had no way for a player to reach him (switch `GL11`).
- **Closer to the original:** police chief replacement, the week-end newspaper, and a few save details now match the original exactly; raids and bombings by the player were compared with the original and behave the same.
- The main menu no longer shows the original's version number.
- To play any of these the original way, tick **Use original behavior** in the launcher, or use `--keep-bug GL10` / `--keep-bug GL11`.
- **Experimental replacement art (off by default):** new portraits, interface art, lighter rooftop and city-plan views, and many street fixes. It is not in the download; see 0.2.12 for how to build a pack.

## Also in 0.2.12

- **Police cases now reach trial:** in the original, a crime handled by the police almost never got a witness, so police cases never went to court; only F.B.I. cases did. Witnesses now come forward more readily, and a long game has a few police trials, about as many as F.B.I. trials. This is a deliberate gameplay improvement (switch `GL9`). Tick **Use original behavior** in the launcher, or use `--keep-bug GL9`, to play it the original way.
- **Fixes:** a week now ends normally if the game clock passes its largest value during it (`GT2`, thanks to a contributor); cancelling a plan gives a bomb back by the order you cancelled (`GU9`); gang cars placed at the start of a scenario are now drawn on the right street in the overhead view.
- **Closer to the original:** cancelling a plan, the export order and running for office were compared with the original. They match, after small fixes to street lane marks when vehicles are retired at the end of a week.
- **Experimental replacement art (off by default):** OpenGOC can draw the city with replacement art that we model ourselves in Blender: buildings, streets, water, trees and lamps, people, vehicles, and the rooftop and city-plan views. It is not included in the download and changes nothing unless you build a pack from the source code and point the game at it. Everything else still comes from your own game install.
- **Honest limit:** the original crashes or hangs in some very long games, and a few runs differ from run to run even in the original, so those cannot be compared further.

## Also in 0.2.11

- **Closer to the original:** about a dozen more rare differences found by running many random games against the original are fixed. They cover shared street links, the starting power of each gang, walks at the edge of the map, parked police and detective cars, officials in refused building sites, and clean-up at the end of a week. Thanks to a contributor for these.
- **Linux fixes (experimental):** the Linux build now finds game files whatever their upper or lower case (before, it could not start on a normal install), keeps its settings in a plain file instead of reporting a registry error, reports the right version, and prints help with `--help`. It has been tested under WSL only, not yet on a real Linux desktop, so treat it as experimental.
- **New icon:** the Windows programs now carry the OpenGOC icon.
- **Behind the scenes:** the first step towards running with replacement art and sound is in, switched off by default. It changes nothing unless you set it up.
- **Honest limit:** the original crashes or hangs in some very long games, and a few runs differ from run to run even in the original, so those cannot be compared further.

## Also in 0.2.10

- **Update notice (Windows launcher):** the launcher now checks once when it starts and tells you if a newer release exists, with a button to open the download page. It never downloads or installs anything. You can turn the check off with the new "Check for updates at start" box.
- **Closer to the original:** after more comparison with the original, the multiplayer starts now match it for as many weeks as the original itself survives, and several rare differences in generated cities, trials, investigations, bribes, rival-gang goals and street timing are fixed. Thanks to a contributor for several of these.
- **Honest limit:** the original crashes or hangs in some very long games, and a few runs differ from run to run even in the original, so those cannot be compared further. Some random cities may still drift in later weeks.

## Also in 0.2.9

- Fixed: the map editor could write files into the game's install folder through a folder link. It now refuses.
- Fixed: a sound that repeated very quickly could crash the game.
- Clearer start-up: if the game folder is missing, wrong, read-only or holds several programs, the message now says what to do next, on Windows and Linux. On Linux, `opengoc.sh` now lets the game pick the right program from your folder.
- Screens: the list of street orders no longer overlaps the clock and now scales at other window sizes, and the newspaper is laid out much closer to the original in the narrow view.
- **Closer to the original in long games.** Scenario 4 now matches the original for 49 weeks and Scenario 3 for 35. Several multiplayer starts and generated cities match further than before.
- **Honest limit:** the original itself crashes or hangs in some very long games, and some games still drift from it in later weeks, especially multiplayer starts and random cities.

## Also in 0.2.8

- Fixed: a save could become impossible to load after one of your gang members was convicted. A save already broken this way is not repaired.
- Fixed: the Objectives window crashed the game when there were five or more Fan gangs, and showed `?` instead of gang names.
- Fixed: cancelling a bribe now turns the officer against you, as in the original.
- Fixed: two scenarios that drifted from the original in 0.2.7 after about 13 weeks.
- **Closer to the original** in later weeks and in randomly generated cities, including shootings, police cars, rebuilt buildings and the end of orders.
- Every order type and organiser action has now been compared with the original, and newly generated cities match it at the start. The original game loaded the OpenGOC saves we tested.
- **Honest limit:** some games, especially multiplayer starts and random cities, still drift from the original in later weeks.

## Also in 0.2.7

- **Much closer to the original in continuous play.** The tested starting games now match the original week for week for at least 12 weeks played straight through, apart from minor bookkeeping fields, and most for 15 weeks or more. Before, several drifted from week 4 or so.
- **Weeks with your orders are now checked against the original.** The tested order types match, apart from a few rare cases. This also fixes bugs in bombing and torching, rubble clean-up, police cars and lieutenants' weekly turns.
- Linux: the package now includes `opengoc.sh`, which asks for your game folder once and remembers it.
- A new logo and an easier-to-read README.
- **Honest limit:** some games still drift from the original after about 12 weeks, and the Linux build is still early.

## Also in 0.2.6

- **First native Linux build** (x86-64). It is early: it has been played only under WSL on one PC, has no launcher, and has not been tried on a desktop Linux install. See the Linux section of the README for the libraries it needs and how to start it.
- Fixed: at the 640-wide view, pop-up boxes in the organiser (for example "Are you sure?" when loading) could not be clicked where their buttons are drawn.
- Fixed: the construction noises of the loading screen carried on into the game.

## Also in 0.2.5

- **Long continuous play is much closer to the original.** Two tested scenarios now match it exactly across eight weeks played straight through, without reloading. Both had drifted badly from week 4 and week 7.
- Fixed: a gangster hired from the pool keeps its link to the gang; a failed building order is reported as the original reports it; new accountants start fully cleared; detectives' and FBI agents' cars are retired as in the original.
- **Honest limit:** other starts still drift from the original after several weeks of continuous play, and player orders have not yet been compared with the original.

## Also in 0.2.4

- **Six fixes from a community contributor** (thank you, Kevin Wood, `woodk123`): a hood with no gang no longer borrows another gang's attitudes when its wage demand is worked out; a church group whose leader was marked dead still does its weekly reset; a captive squad that nobody holds is sent back to its base; a business with linked tiles is valued as a whole in net worth; a group's pending crime scenes are cleared at the week end; and editing a lieutenant's queued order keeps its settings and quoted price.
- **Closer to the original in long games:** several more places where the port's results drifted from the original after many weeks were found and fixed, including how reports are merged, where people choose to walk, and how vehicles pick a stop. Five tested single-player campaigns now match the original week after week through week 56, including a campaign that ends in a win with the correct Hall of Fame entry.
- **Honest limit:** when a game is played continuously for many weeks without ever reloading, a few starts still drift from the original after about week 7 to 10. Those are being tracked down one by one; see the known-differences guide.

## Also in 0.2.3

- **Longer games match the original more closely.** The weekly turn was compared with the original week after week for the tested single-player campaigns, through week 43, with no field differences at the week checkpoints. Weekly processing now also clears the same flags, tags and pending messages the original clears.
- **Endings and the Hall of Fame match the original on every tested path.** Every way a game can end was compared on 30 tested cases: natural wins at the weeks where the tested campaigns end, constructed wins and losses for every ending, and free games forced far beyond their usual length. The ending, the page returned to, the final rank, the complete save and the Hall of Fame file all matched, byte for byte for the file.
- **More of the original's behaviour matched in long games**, including court cases, police work, the computer gangs' plans and the organiser's routines.

## Corrections in this build

**Scoring, endings and saving** (no switch; the port now does what the original does)

- A game's final score is recorded at the moment the original records it, so the Hall of Fame entry and the rank are right; a score the table rejects keeps the rank from an earlier week.
- The Hall of Fame file is created, updated and preserved the way the original does it, including when the file is missing or too short.
- A finished game stays finished: no extra week and no week-end box.
- A new accountant no longer inherits the previous accountant's tax history.

**Gameplay corrections** (each can be switched off, and **Use original behavior** restores all of them)

- The free game's loss check looks at the right gangs.
- The Hall of Fame net-worth table no longer contains a mistyped entry.
- New gang members take their fear from the fear value, as the original intended, instead of the hostility byte.
- A gangster who is paid in full no longer carries last week's skimmed amount into the takings.
- A thrown firebomb or burning projectile reaches people on the tiles around the impact, and each of them only once.
- Walkers keep their fourth waypoint instead of being sent to a random place.
- A route that starts in a building without a usable door is reported as failed instead of quietly succeeding.
- A whole squad joins and leaves an arrest or body marker together with its leader.
- A shot fired during a squad's turn no longer skips the rest of the squad for that frame.
- The weekly turn keeps going down a squad after a member deserts, instead of skipping everyone behind him.
- A breakaway gang takes all of the old gang's remaining vehicles, not just one.
- A gangster who spots a rival gang reacts to the sender, and a gangster whose hood died goes after the officer he saw instead of the dead hood.
- Hoods stop adding people they have already noticed to their sighting list again.
- The computer gangs no longer skip the child after a finished one in their goal list.
- A district attorney's bribe is priced from the district attorney, not from the judge.

## Still not verified in 0.2.3

- Campaigns much longer than the tested weeks, and starts outside the tested set.
- Rare situations: unusual organiser combinations, unusual fights between several gangs, and save files edited by hand.
- Every computer-gang decision, every display state and every audio path.
- Multiplayer is still unavailable.

The 0.2.2 notes below still apply.

# OpenGOC 0.2.2

## What's new in 0.2.2

- Two launchers: **OpenGOC.exe** is the simple one (pick your game's executable, then Play); **OpenGOC Mods.exe** has the profiles and mod settings.
- More view sizes in the launcher, from 1280x720 up to 3840x2160 (any other size can be typed in).
- Quitting to the main menu now keeps the same window instead of closing and reopening it.
- No console window appears behind or in front of the game when it starts.
- Closer match to the original in long games (several weekly-processing fixes).

OpenGOC is an independent reimplementation of the original game. It reads game data from a copy you own; those files are not included. Windows and a writable folder for OpenGOC are required.

## Getting started

1. Unzip the package somewhere writable, outside the game install.
2. Run **OpenGOC.exe**, choose your game's executable with **Browse...**, and press **Play**.

For profiles and optional mods, run **OpenGOC Mods.exe** instead.

## What works

- The main play cycle: start a game, manage your gang and issue orders in the organiser, play the street phase, complete weekly processing, and continue into the next week.
- New cities, scenarios and tutorials, and loading and saving supported save files. The main menu, Hall of Fame and game-ending flow are also available.
- Saving and loading through the menus, weekly autosaves, and save files written in the original game's format. Keep backups: compatibility has been tested on selected cases, not guaranteed for every save or every version.
- Street view, City Plan, organiser pages, reports, job cards, building windows, objectives, and common display controls. Resizing, wide views, scaling and filters are available; some layouts differ from the original game.
- Audio controls, music, speech, interface sounds, combat sounds and ambient audio. Some sound details are still unverified (see Known issues).
- **OpenGOC.exe** is the compact vanilla launcher; **OpenGOC Mods.exe** provides profiles, mod settings, and vanilla or modded starts. Both share the selected install and display settings.
- Implemented bug corrections are on by default. To restore original behavior, check **Use original behavior** in the launcher or start OpenGOC with `--original-bugs`. To restore one issue while keeping other corrections, use `--keep-bug ID`.

## Known issues and limits

- Multiplayer is unavailable. Multiplayer-scenario files can be used as offline starts where supported; there is no network multiplayer.
- OpenGOC is not fully equivalent to the original game. Some later-week simulation results differ in tested scenarios, including police/squad behavior and gang-vehicle or city-tile state. The AI and long campaigns have not been exhaustively verified.
- The Linux build has had little testing and has no launcher or mod manager screen of its own; settings are given on the command line.
- Some organiser content and display states still differ. Rendering checks cover selected views, sizes and states, not every screen or situation.
- Some ambient sound behavior and spatial pitch details are not fully verified. A few original audio behaviors remain absent or uncertain.
- The bug-correction switches address specific documented issues, not every known or reported issue. Corrections can change simulation outcomes; use original behavior when you need to compare against the original game.
- The mods, the 2x interface scale and the large view sizes have only had automated checks and little live play testing. If a panel looks wrong, switch it off in the launcher and tell us.
- Save compatibility evidence is limited to selected tests. Keep backups, especially when moving saves between OpenGOC and the original game.

## Files and settings

- The launcher starts OpenGOC from `%LOCALAPPDATA%\OpenGOC`. It reads saves from that folder's `Saved Games` and the selected install's `Saved Games`, but writes new saves and the Hall of Fame only to its own `Saved Games` folder. Direct launches use their current working folder for saves. The install is read-only.
- Launcher settings are stored at `%LOCALAPPDATA%\OpenGOC\launcher\settings.ini`; profiles are stored under `%LOCALAPPDATA%\OpenGOC\mods\profiles`.
- The selected install is read at runtime and is not modified. Do not install OpenGOC into that folder. The launcher's working folder is created under your user account when the game starts.

## Reporting a problem

Report issues in the OpenGOC repository's issue tracker. Include the OpenGOC version (`game.exe --version`), the steps to reproduce the problem, and the exact error text. For a crash, attach the diagnostic log named in the error message. Do not send the original game's files, extracted assets or tables, or save files.

Credits: OpenGOC is based on the Rust engine implementation by Evilfreud; see [AUTHORS.md](AUTHORS.md).
Licence: GPL-3.0-or-later; see [LICENSE](LICENSE).
