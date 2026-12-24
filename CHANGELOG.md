# Changelog

## 0.2.16

- The launcher, its mods window and the Individual fixes page have a new look: the settings lie on a sheet of paper on a 1920s desk, with the OpenGOC title and a large red Play button. All settings are still there. Tab, Enter and Escape now work in the launcher, and Windows' high contrast setting is respected.
- New OpenGOC logo and program icons: a hat over an evening skyline.
- Linux: the game program is chosen by whether its texts can be read when the folder holds several (unpacked offline installer); ./opengoc.sh remembers --game-exe; README Linux steps rewritten.
- Vehicles and weapons page: the lieutenant tabs show only real lieutenants.
- City Plan drags that cross the map edge finish at the last point over the map (discussion #15). GU38 (on): squad promotion waits for a free lieutenant tab (discussion #15).
- Contributor PRs #191 (G1 listed under Gangs and hoods, still off), #192, #194-#201 (GE4, GX2, GB9, GR4, GQ6, GQ1, GW7, GW8, GA29, now on by default), #202 (GA6) and #203 (GQ7).
- Random-city sweep (issue #1, seeds 300-339): 33 of 40 match the original at every weekly check; six fixes (successor order queue, message stacks cleared on save, multi-part lot choice, same-moment building damage, defeated-gang cleanup, FBI escort prisoner link).
- Experimental art and the independent data pack (not shipped): many redraws closer to the original, owner-supplied pistol model for renders only, independent book layouts, menus and hover help.
- Public issue #25: automatic order cancellations (squad, vehicle, weapon, hire rechecks and lieutenant departures) release their targets at once (original 0x687E10). GM4 (on): kerb walkers drawn on the pavement. GU40 (optional): resizable business list, map legend and Tagged Characters window.
- Contributor PRs #210-#213: tests for four rare fixes, original scroll key order, GT1 dying pool hood finishes dying, GX7 passengers leave a car parked beside its stop.
- Contributor PRs #204-#209: decision tape steps must be a list, notes, GQ7 list position, listed car holders test, street view glide keys and Flee, repeatable stress games.
- Discussion #15 saves: GP9 (custody kept when another case is dropped), GU41 (stale investigators removed from the clipboard), GU42 (lawyer separates investigations from solved cases and wanted notices).
- Public issue #28: the Set up business card shows the planned business after Confirm instead of the lot's previous occupant.

## 0.2.15

- Individual fixes page in the launcher's Advanced window (every fix by area, recommended ones marked, Reset). Sharp text display option (issue #21). Extended help (GU36). Mouse wheel steps between street, Rooftop and City Plan.
- Player reports: cancelled or edited orders free their map area (#18); snitch information usable at once (#19); a neutral accepted by a Recruit order is no longer reported as deserted (GU39, #20); discussion #15 hideout marking, person window buttons, building names and boss names.
- Contributor PRs #149-#190 (exactness and fixes, each original-behaviour change with its own switch; GA16 off by default). Long scenario runs match the original to their endings; successor gangs keep their property lists.
- Release ZIP leaves out OpenGOC Mods.exe and the mods-enabled game (make_player_package adds them only with -IncludeMods).
- Experimental art (not shipped): icons, buildings, portraits, pointers, loading-screen cars, recorded sounds; render cache for art builds.

## 0.2.14

- GU33: every clipboard list and the business picker page by the 10 visible rows, with a count and wheel scrolling (public issue #17). GU34: held job-card level arrows stop at the ends. GU35: the Won't Pay Protection list shows last week's refusals. GU31: order hover help names the skills that count.
- Auto UI scale (GU32) uses the largest quarter step that fits the book with a margin: x1.5 at 1920x1080, x2 at 2560x1440, x3 at 3840x2160.
- Contributor PRs #107-#148 (exactness): new-city attack choices and clocks, week-end clock, organiser opening, scenario train row, week-start car speed, rival short names, left-edge block lookup, successor gang counter, new hood flag word, dying member at the map edge, lieutenant order serials, City Plan place, drag and press rules, given order targets, goods store buy report, dock group lead, book tabs, Vehicles button on the Accountant and Lawyer pages, planning-screen click boxes, building window height and stock table, recruit ring order, Go to pavement, detective tile lists, staff order numbers, street-group leaders, new-hood attack counts, black-market picks, right-drag scrolling at every speed, New City counters; City Plan shown when the pool list empties.
- Interface behaviour matching the original: sliders keep the grab, buy screens switch items with the billfold open, pay and job-card buttons step once per click and repeat when held.
- Discussion 15 rounds 4-6: team name editing, boss name in diplomacy, mayor election after a death, single death report (GE6).
- Map editor (not shipped): edits on tutorial cities work again, five-city health test, a game test that fails when the editor stops building.
- Game Rules page (New Game → Game Options → Game Rules): Detectives, Witnesses (GL9, now a per-game rule: Rare = 1998, Standard, Common) and AI expansion with the presets Classic, Standard, Easier, Harder and Custom; Advanced Options is back to its original check boxes. Bug fixes stay with the launcher's Use original behavior, which now starts a new game with Classic.
- Contributor organiser fixes (PR batch): empty recruitment page after hiring all and after one hire, last page kept filled, active recruit cleared while a hire awaits confirmation, current leader saved on a hire or team transfer, pay raise on a squad promotion asks first, portrait selection limited to the portrait, new map windows aligned before centring, order category cleared after acceptance, first automatic business front chosen as the original chooses it.
- PR #76: offline record and replay of player decisions (developer tool, no game change).
- Installed-test fixes (tests only): organiser records initialised first, terminal-week check in the player soak, raid test starts from its own fixture.
- Asset pack (experimental, off by default, not shipped): interface restyle with matching fonts, a new title sign, joined overhead landmarks with signs, map symbols and top-down traffic art kept apart from the traffic rules, natural grass, a lighter organiser map view, an optional damage, fire and ruins kit (`--damage-pngs`), street facade dressings, starting props, train and running figures, optional pointers, map dots and loading pictures (`--cursor-pngs`), fitted window fonts (`--font-metrics`), local traffic layout metrics (`--traffic-layout`), and an audit of what the pack still lacks (`docs/status/art-audit.md`).
- Stage 5 data pack (experimental): street names, crime and illegal-business tables, market share, land value reductions, the crime rule, constants, and the economy block (businesses, running costs, empty-land cost) now come from the pack; relative playtests over ten seeds. The install-only mode is unchanged.

## 0.2.13

- GL10 (gameplay improvement, on by default): the arrest of a person-played gang's hood named by an open police case brings that case to court (a trial), instead of the hood being let go at the week's end.
- GL11 (gameplay improvement, on by default): the lawyer's Bribe Officials list also offers the detectives working on a police case that names a hood of the player's gang (a click on one gives the normal confirm); the bribe itself follows the original's rules.
- GU30 (improvement, on by default): the Kill person card's picker names a rival hood's role (lieutenant, gangster or hood) after his name, with the game's own descriptor text.
- Exactness: police chief replacement and prohibition events (two port fixes), week-end newspaper (GE5), a killed civilian's saved flee flag, order change parks the old vehicle (contributor), player raids and bombings checked against the original.
- The main menu no longer shows the original's version label.
- Asset pack (experimental, off by default, not shipped): portraits, interface kit and organiser pages, lighter overhead views, station, church, quay and street fixes; videos are left out. Stage 5: independent mode and pack-supplied rule tables.

## 0.2.12

- GL9 (gameplay improvement, on by default): witness threshold for police events, so police cases reach trial.
- GT2: a week ends across a 32-bit clock rollover. GU9: plan-cancel bomb return by the cancelled order.
- Scenario start lists placed and retired vehicles on their own tiles (overhead view).
- Exactness: plan cancel, export (verb 31), run for office; lane marks on vehicle retirement in the goods and pool-car weeks.
- Experimental Blender replacement art for the asset pack (off by default, not shipped).

## 0.2.11

- Contributor exactness fixes from random-game sweeps: shared tile links, starting power shares, west-edge walks, refused civic sites, tile controller after slot replacement, civilian fire flag, elected-official links, linked-building anchor flag, reserve list walk, detective car stops, stale tile objects at weekly clean-up.
- Linux: case-insensitive game file lookup, settings stored in a file, correct version string, early `--help`, monitor-size fallback.
- Windows executables carry the application icon.
- Experimental asset-pack loader (off by default).

## 0.2.10

- Multiplayer starts match the original through each start's native limits; fixes for building controllers, tail goals, closed-lot door scans.
- Contributor changes: new-city placement and launch clocks, trial loyalty recheck, investigation and escort state, street and message timing, bribe and court references, loaded AI goals.

- The Windows launcher can check for a newer release at startup and offer its release page; the check is optional and never installs updates.

## 0.2.9

- Fixed: editor export writing through a folder link into the install.
- Fixed: a panic when very short sounds looped at high frequency; window class registration made process-wide.
- Start-up messages for a missing, wrong, read-only or ambiguous game folder say what to do next; `opengoc.sh` passes the folder to the game's own executable selector.
- Street order column avoids the clock and scales; portrait newspaper layout closer to the original.
- Exactness: order-queue copies in squad promotion and demotion, hood and gang details, election counts, new-business owners. Scenario 4 matches 49 weeks, Scenario 3 35 weeks.

## 0.2.8

- Fixed: saves that could not be loaded after a gang member was convicted; a crash and unnamed gang rows in the Objectives window.
- Fixed: cancelling a bribe now applies the officer's hostility and payroll effects.
- Fixed: a vehicle queueing regression from 0.2.7 that made two scenarios drift after about 13 weeks.
- Exactness fixes in vehicles, police cars, shootings, order endings, set-up prices, rebuilt buildings and gang member lists.
- All order types and organiser actions, new-city generation and loading of our saves by the original compared with the original.

## 0.2.7

- Continuous play: the tested starting games match the original for at least 12 weeks (minor bookkeeping fields aside), most for 15 or more.
- Weeks with player orders compared with the original and fixed: building attacks, rubble clean-up, police cars and renewals, lieutenants' weekly reset, detective escorts, gang succession, new hires' equipment and other details.
- New logo and README.
- Linux: the package now carries `opengoc.sh`, which starts the game from a game folder it asks for once and remembers, so `--game-exe` and `--game-dir` need not be typed again.

## 0.2.6

- Native Linux build (x86-64, command line, no launcher): window, sound, music, per-user saves.
- Fixed: clicking organiser pop-up box buttons at the 640-wide view.
- Fixed: loading-screen construction noises playing on into the game.

## 0.2.5

- Two tested scenarios now match the original exactly across eight weeks of continuous play.
- Fixed: the gang link of a gangster hired from the pool; the reported result of a failed building order; clearing of new accountants; retiring of detectives' and FBI agents' cars.
- Known: other starts still drift after several weeks of continuous play; player orders are not yet verified against the original.

## 0.2.4

- Six contributed fixes (thanks to Kevin Wood, woodk123): wage demand for a hood with no gang, the weekly reset of a church group whose leader is marked dead, release of an unclaimed captive squad, net-worth value of a business with linked tiles, clearing a group's pending crime scenes at the week end, and keeping settings and quotes when editing a lieutenant's queued order.
- Closer to the original in long games: report merging, the choice of walking destinations, vehicle stops and the search for them, and linked-tile handling now follow the original; five tested single-player campaigns match week after week through week 56, including one that ends in a win with the right Hall of Fame entry.
- Known: continuous play for many weeks without reloading still drifts from the original after about week 7 to 10 on a few starts.

## 0.2.3

- Long games: the weekly turn was compared with the original through week 43 for the tested single-player campaigns, with no differences at the week checkpoints; weekly processing now also clears the flags, tags and pending messages the original clears.
- Endings and the Hall of Fame: all 30 tested ending cases match the original - ending, page returned to, final rank, complete save and Hall of Fame file bytes. A rejected score keeps the earlier rank, a finished game stays finished, and the Hall of Fame file is created or left alone the way the original does it.
- Corrections now included, on by default (`--original-bugs` restores original behavior): the free game's loss check uses the right gangs; the mistyped net-worth table entry; new members' fear value; a paid gangster's carried-over skim; firebombs and burning projectiles reach the tiles around the impact once each; walkers keep their fourth waypoint; a route that starts in a building without a usable door fails; squads join and leave arrest markers with their leader; a shot inside a squad turn no longer skips the rest of the squad; the weekly walk continues after a deserter; a breakaway gang keeps every remaining vehicle; gangsters answer the right opponent; hoods stop re-adding people they already noticed; the computer gangs' goal walk and bribe price.
- Fixed without a switch: a finished game stays finished (no extra week or week-end box), and a new accountant no longer inherits the previous accountant's tax history.
- Not verified yet: campaigns much longer than the tested weeks, starts and rare situations outside the tested set, every computer-gang decision, every display state and every audio path.

## 0.2.2

- Split the launcher in two: **OpenGOC.exe** (plain play) and **OpenGOC Mods.exe** (profiles and mods), sharing one settings file.
- Quitting to the main menu keeps one window instead of recreating it; the game no longer relaunches itself when leaving a game.
- The game programs run as Windows GUI programs, so no console window appears.
- Several weekly-processing fixes toward the original's results.

- Added launcher view-size choices: 1280×720, 1280×800, 1366×768, 1440×900, 1600×900, 1680×1050, 1920×1080, 1920×1200, 2560×1080, 2560×1440, 3440×1440, and 3840×2160; custom WxH values are also allowed.
- Clarified launcher labels, including **View size**, **UI scale**, **Play vanilla (no mods)**, **Play (with these mods)**, and **Use original behavior**.

## 0.2.1

### First release

This is the first player-facing release. For setup instructions, supported features, known issues, save locations and reporting guidance, see [RELEASE_NOTES.md](RELEASE_NOTES.md).

- Play through the main game cycle: start a city, scenario or tutorial; manage orders; play the street phase; complete weekly processing; and save or load supported files.
- Use the main menu, City Plan, street view, organiser, reports, job cards, building windows, objectives, display options, music and sound controls.
- Use the optional launcher to select the game install folder and the OpenGOC program file, manage profiles and settings, and start vanilla or modded play. Modded play requires a build with mod support.
- Implemented bug corrections are enabled by default. Choose **Use original behavior** or pass `--original-bugs` to restore original behavior; `--keep-bug ID` restores one issue.
- Multiplayer is unavailable. Scenario starts, later-week simulation, selected display states, audio details and cross-version save compatibility have bounded testing and known limitations; see [known differences](docs/player/known-differences.md) and the release notes.
