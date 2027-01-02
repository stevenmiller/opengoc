# Changelog

## 0.2.19

- When you load a save without Incident Book history, the book now counts last week's arrests. People who have been released no longer appear to be in custody.
- Continue skips weekly saves marked for the other game mode. If both modes need the same weekly slot, each keeps its own copy. For a manual save, choose another slot (#335).
- With the Incident Book (GU50) on, you can see what each shop or racket earned and how much reached the gang (#336).
- Added GU55 by woodk123 for single player, off by default. A shop's window can show a missed protection payment or that your men never reached the shop. If the reason is unclear, the note just says the shop still isn't paying. It also suggests orders to try.
- Wanted hoods in the recruitment pool show their wanted star again, with or without Use original behavior (#37).
- **Mac download (experimental):** the release now includes `OpenGOC-<version>-macos.zip`, one app for Apple silicon and Intel Macs. It has not yet been played on a real Mac by the team, so please report what you find. It is not notarized: the first time, right-click the app and choose **Open**. See [installation and first launch](docs/platforms/macos.md).
- Independent games now start with enough federal agents to investigate cases and send full raid teams.
- In new independent games, civilians can now come forward as witnesses from the first week, giving detectives a chance to solve cases.
- In new independent cities, a rare shop no longer costs as much as dozens of shops.
- Your headquarters earns more in independent scenarios to help cover the crew's first payday.
- New saves remember whether you used Independent or normal mode. Loading in the other mode tells you how to restart. A change in game data gives a warning. Older saves still load as before.
- OpenGOC now lives at github.com/OpenGOC/opengoc. The launcher checks for updates there; launchers from 0.2.18 and earlier stop showing update notices, so download this release by hand.
- During the week, opening an eleventh building window leaves the ten open windows alone. On the organiser map, the first window still shows the new building (#322).
- With GZ3 on, the original game can load mid-week saves made during an arrest, while a body is on the street or while a street order is running. It may still crash or hang when play resumes, especially during a street order (#323).
- GU45 now fits the front table to the screen and its text. The table shows 18, 25 or 35 shops at 640×480, 800×600 or 1024×768 respectively (#324).
- Added GO7, an experimental fix for buying an empty business. If the sale clears the building, the gang pays for the single lot it receives (#326).
- Added GC5, an experimental fix that sends a squad beaten in a street Assault home and cancels its remaining jobs for the week (#328).
- Under **Advanced → Extras**, turn on **Enhanced Diplomacy (GU57)** by mikeyslo to see a rival’s hostility towards you and how much it changed last week. A dash appears until you finish a week after starting or loading a game.
- The separate **GU56** option by woodk123 and mikeyslo shows the rival’s personality. Hover over the name for its group and description. Both options start off and work only in single player.
- Save and Load show the local time beside the date. The main menu Load list shows both too (#317).
- Right-dragging either organiser map now includes the last movement and ignores presses on order buttons. Fixed the right edge of the City Plan at 640x480 and shortened the wait between frames while panning in single player (#319).
- Added the optional single-player Incident Book (GU50). Press N to see attacks, losses and the week's other trouble on one page. The separate Full Intelligence cheat (GU51) shows unknown attackers and which rivals know your addresses. Both start off. History stays in a separate file beside your saves.

## 0.2.18

- Gangs page: tabs are matched to each gang's saved colour (as the original's 0x74EDA0 lookup), so the player's boss no longer appears under the red tab after picking another colour (public discussion 15).
- Added GL12, off by default. With GL10 on, arrests still lead to trials without automatically making free partners wanted.
- Continue now opens the newer of your two weekly autosaves. Original behaviour keeps the slot 12 rule (GU49).
- Manual and weekly saves keep the previous file until the replacement succeeds. Saving stops if two files share a slot.
- Explicit Skills and Rival Raids choices survive a change of launcher profile, a restart or recovery from a failed load.
- Reopening a save keeps booked map targets reserved. Editing an order respects the current shopkeeper list and other teams' Intimidate orders.
- Collectors now check the entrance before skipping an empty shop with GO6. This keeps the random choices that follow in step.
- The experimental GW16 option preserves building counts and minimum land values in new saves. It starts off and cannot repair earlier saves.
- Legacy is the only edition in player builds. Independent mode now offers seven standard-size starts and standard random cities.

## 0.2.17

- Place labels on the organiser maps now respond across their full width. Several building windows can stay open, with one window per building. Short gang names and corrected line breaks keep the windows from covering extra space.
- A confirmed plan can stay open while you choose someone to promote from the pool.
- Double-click a person in a popup to centre the view. A single click brings the popup forward. Street clicks ignore selection marks and empty picture halves.
- Building windows stay open on a street right-click and close at the end of the week. Mid-week saves keep the marker type for an active street order.
- A lieutenant stops walking towards a finished kidnapping scene. A hood who picks the door he is already standing at no longer changes the next person's random move.
- Informers now leave the gang's own business managers out of their offers. Known managers still appear on the Gangs page.
- A new business manager now moves inside the shop on the map. If a defeated gang qualifies to split but has no office for a successor, its empty list of goals no longer points to the old boss in the save.

- Experimental macOS app for Apple silicon and Intel: choose your copied Windows game folder on first launch. See [the Mac guide](docs/platforms/macos.md). Not yet tested on Mac hardware.

- Single-player cheats: Debug mode in the standard launcher starts off and resets after one successful launch. Multiplayer ignores both `--debug-info` and `--people`.
- Debug mode: press Tab during a week, then B for the goals and relations behind rival orders. The plans export includes them too.
- Debug mode: F12 shows order reports and law cases, tries the week on a copy and replays recorded rival movements.
- A shop run by a former boss still counts as his gang's, as in the original. A failed protection demand there no longer goes on the clipboard as a shopkeeper's refusal.
- Changing rank now clears a gang member's age counter and the mark that he tipped off the police, as in the original.
- Rival gangs now count an apartment block when they know only a side tile of a building another gang controls.
- A donation now makes the whole reporting team less hostile to your gang, not just the lead reporter.
- On either map, click another person’s building to change a job card’s target. Click the same one again to clear it. This works without the old GU5 switch.
- Cars still waiting to park when the week ends now park as they return to base.
- People shot at the edge of the map now fall on the last tile instead of sliding off the map.
- Passers-by stop walking towards a body once the crowd disperses.
- Federal agents use their own gunfight stances and run normally when closing in, even with a gun out.
- Enable GU48 under **Advanced > Extras** to change the screen size during a game. Open the organiser's Game Options page, click **Screen size** and pick one from the list. The game carries on at the new size and remembers it.
- New Extra GU47, the Little Black Book (hidden from the launcher for 0.2.17 and left out of the release notes: to be expanded into a wiki-style guide first; testers use `--fix-bug GU47`): click the small black book in the organiser's top-left corner for rules the game never explains. It has five sections to flick between: which shops hide which operation (type a business's name to see what it hides), whose skills count in a raid, the skill behind each job, when to threaten, smash, burn or bomb, and how your lieutenants choose their men. Off by default: tick it under Advanced > Extras in the launcher; see [the Little Black Book](docs/player/black-book.md).
- The Little Black Book has the old boss's own pencil sketches of the business, one for each section, in place of a stock photograph, and its bars are filled in by hand. Its advice on witnesses, smashed shops, bombed lots and squealers follows the fixes and game rules you play with.
- Replacement art, small pieces: the headquarters badge carries a level tommy gun. The slumped staff member has a turned face with closed eyes. The yes, no and cancel prompts and the job card show thumbs in steel rings. Window titles are worn olive brass.
- Replacement art, toolbars: quiet stone keys, thin pale lenses that turn red only when chosen, a building that becomes an empty plot when hidden, and a blank key for the view on show. The City Plan's keys sit on connected tabs. Message filters use a gun over a badge, a gold shield and an eagle. Rebuild the pack to see them.
- Replacement art, instruments and lettering: darker clock case with etched ticks, a plain white waiting watch, smaller warm rings on the order pointers, clearer B, 6, 8, 9 and $ in the window and book type. The staff card, the gangs tab and the map tab are closer to the original.
- Replacement art, staff keys: every key of the personnel page and the building window now has its own mottled field, a soft pale rim with cut corners, and a red line between two dark ones when pressed. The money key carries a raised gold sign with a dark outline and a soft shadow. Unavailable keys on the personnel page are blank stock.
- Replacement art, the organiser book: the lieutenant on the roster tabs stands a little turned with his arms folded level across his chest, one forearm above the other, the fingers of one hand resting on his sleeve. The lawyer sits, hands out of the picture, beside one hanging pan of coins, and the accountant has white side hair, a thin red chart and a smaller tilted dollar. The boot, ladder and crew keys, the staff note with its clip and rolled corner, and the brass rings follow the original.
- Replacement art, printed matter: newspaper columns are set in small letter shapes with loose paragraphs, few headings and hairline rules instead of rows of bars. The lawyer's card file is a wheel with a rod, end discs, paired rings and dark stepped cards, the trial slip has warm ruled stock with its punched hole, and four spare staff cards have the original's name rows, bands, gauge and priced rows.
- Replacement art, cars in Resources: the saloon has a long bonnet, warm glass and brown wheels. The list shows it from the side, the sale page from its front corner. The van is plain brown, and no cold light falls on the roofs.
- Replacement art, the desk at 1024 x 768: the telephone, coffee, papers, pen, watch and other objects now lie round the book, as on the original's desk. It was bare before. Other sizes are unchanged. No rebuild is needed.
- Replacement art: the card portraits are cast by face ID. Each of the 62 faces has the complexion, age, build and four haircuts of that ID in the original, and each costume choice wears the same kind of hat (or none) and clothes. Eyes keep their whites, irises and lids at 64 px. Moustaches appear only where that man has one in the original. The staff keys, press photographs and clipboard insets use the same sitters. Rebuild the pack.
- Replacement art: the small portraits (start menu and the 640 x 480 book) wear the original small set's own clothes colours, which differ from the large portraits in 80 of 345 clothes pictures. Face IDs that the small set casts differently (another woman, two women who change places, other haircut orders, two men with a moustache) follow it too. At both sizes, one fair-haired man gets the thin moustache he has in the original, and the grey ruffled blouse is now pale linen. Rebuild the pack.
- Replacement art, reporters: the press camera is as big as the original's and runs out of the bottom of the picture: a tilted black folding camera on the large portraits, an upright brass one on the small.
- Replacement art, hats: the back of a felt hat's brim is behind the head, as in the original. Its dark lining no longer covers the temples and the hair. Rebuild the pack.
- Replacement art, scenes: the prison picture shows a standing convict between two bunks instead of an empty cell. The main menu's roulette table and the new-game desk are seen through a leaning lens, with the original's layout, long shadows and blind stripes; Load Game, Tutorials, Details, Scenarios and the option pages share them. The strongroom on the options page looks into the room past its bars and table to the deposit boxes. The night street loading picture is unchanged. Rebuild the pack. Menu backdrops shade with fine dots, as the original does, instead of hard-edged colour patches.
- Independent mode: clergy and press costumes are dealt only to clergy and reporters, and nobody is dealt the empty costume.
- Replacement art, buildings: opened buildings show joists over dark rooms on the upper level and a cellar with a long stair on the lower one. Roofs keep the same plan and slope when the view turns, and shops have plain entrances, glass and side walls beside the awnings.
- Replacement art, street: larger staggered paving slabs with dirty kerbs, finer road grain with fewer oil marks, round kerb trees with slim guards, square saloons in muted paint, taller people, and a blast that grows from a flash to embers.
- Replacement art, people: everybody is dressed after one of the original's own looks: dark, navy, cream and brown jackets, raincoats and overcoats, bare heads and two hats for the men, slim dresses, jackets and knee-length skirts for the women, and a deeper blue police uniform.
- Replacement art, blood: people shot in the street show a wound as they fall, and a pool grows under the dead until the chalk line replaces them, with the original's sizes and timing. Two of the eight falls stay clean, as in the original. Rebuild the pack and update the game together.
- Replacement art, falls: people fall away from where their feet stand, and the chalk line has the same place and limbs as the body before it.
- Replacement art, City Plan and Rooftop View: more contrast between roofs, courts and streets, and more roof detail. Rebuild the pack for these changes; the game itself is unchanged.
- Multiplayer: both PCs now read their scenario lists before connecting, so slow disk reads do not use up the time allowed for the first reply.
- Multiplayer: the host chooses the game in the lobby (a scenario, or a generated city with its seed and, in Independent mode, its size). The joining PC checks that it has the same scenario and says what is missing. Both players can inspect the host's Game Rules and the fix settings. Fixes must match, and a mismatch now names each differing fix. Load (the host's checkpoints), Restart and New City on the organiser's options page work after the other player agrees.
- Multiplayer: internet play by address. Every connection is now encrypted and checks the host's identity. The host's page shows a join code for the LAN and copies a single-use invitation (address, host key and secret, valid 15 minutes) for internet play; the joining player types the address and code, or pastes the invitation. IPv4 and bracketed IPv6 addresses with a port. The host keeps waiting when a connection stays silent, a code is wrong or a player's game does not match. On slow links the host runs further ahead, so play no longer waits for a round trip every 40 ticks.
- Multiplayer: Retry Order for the accountant and the lawyer and the lawyer's repeat-order box now work through the host. Go straight ends only that player's game; the computer takes the gang over from the next week.
- Independent mode: police detectives' cars no longer stop on a block corner and wait there for the rest of the week (the generated pull-in now runs over a whole tile).
- Buildings: squads can buy and build on cleared bomb sites again. In older saves, the next week end clears the mark that turned squads away. Use `--keep-bug GX18` for the original behaviour.
- Organiser: changing tabs or viewing another lieutenant’s orders keeps the clipboard open. It closes when you leave Gangs or close a job card.
- Week end: breakaway gangs receive properties in the original order, former lieutenants keep their old gang link, and returning FBI agents no longer keep their running flag. Use `--keep-bug GX17` for the original breakaway gang marks.
- Police (GL10): a case brought to court by an arrest drops its old investigator link, so it gets a detective like any solved case. The GL10 fix-list line now says the others named on the case become wanted.
- Lawyers and accountants: a queued order now starts with its own target, not the target of an order that ended earlier (a lawyer could bribe the wrong official).
- Experimental fix GW15 (off by default): a smashed or torched shop opens and earns again once its owner has repaired it. In the original it stays shut.
- Replacement art: the market's vehicles and weapons now sit on their own photographs, where the original places them, in both packs. Rebuild the pack and update the game together.
- Help: the entry for a front's Accept and Reject buttons now explains how to choose a shop: a good match hides the operation best, and a poor one is no better than no front.
- Replacement art at 640 x 480: the small map's keys are full size, line up with their seats and no longer touch the start-week building.
- Independent mode: the quit box, the first front page and the newspaper's printed columns now match the original's size and density.
- Independent mode: Tutorials > Overview shows eight silent slides in our own words instead of a "no slides" note.

- Independent mode: seven scenario starts, screened Standard and Huge random cities, seed entry on New Game and seed display in Objectives.
- Early preview: two players can play a whole game together on a private LAN with the full organiser, live street orders, a shared pause and speed, week after week. Each sees only their own news and reports. No internet play.
- LAN preview: switching to another window no longer stalls both players. Waiting for the other player to hit the streets no longer skips planning next week. Leaving the organiser no longer shows a saving message when nothing is saved.
- LAN preview: the host saves a lossless checkpoint at the start of each week (and on Save) in a separate Multiplayer Checkpoints folder and can resume it later with the same players. A dropped player can reconnect, or the host can hand their gang to the computer. If the two games ever differ, both rebuild from the last agreed point and continue only if they then agree.
- LAN preview: the lobby says who acts next. The joining player no longer sees a Start or speed button that does nothing, the other side is called "Other player", and the speed button is named Change speed rule.
- LAN preview: joining no longer freezes the window while it waits for the host, Find LAN games asks again if its first query is lost, and a game no longer stops when the host acts just as a comparison finishes on a busy link.

- Headless playtests: `--help` now distinguishes `--weeks` (no street work) from `--play-weeks` (full weeks).
- Faster later weeks when many cars wait on tiles they cannot drive on: such a car no longer copies the whole map each round. Independent city seed 3 now plays its six idle-player weeks about three times faster, with the same results. `GX_WEEK_COUNTS=1` prints list sizes per played week.

- Independent mode: the Recruit and start-week buttons now explain that one hires all available hoods and the other starts play.
- Independent mode: a missing save no longer searches the installation or loads a city template by mistake.
- Independent mode: trains now cross a platform instead of a gap or a row of houses. Rebuild the rendered pack and update the game together.
- Independent mode: the message log now names orders instead of showing their numbers.
- Independent mode: job cards distinguish buying property from collecting dues. Person windows, accounts, audits and court cases now show descriptive labels instead of numbers or letters.
- Independent mode: City Plan labels now identify districts and landmarks. Building and racket names now match their roles and street sounds.
- Organiser (0x58F100, 0x62A6C0): the streets button, then Help, are tested before the page's records, and the streets button answers only on its drawn pixels. At 640 x 480 the lieutenant map's overlay group no longer takes the top rows of the streets button.
- GTIP: optional Game Rule "No squealer tips" (off by default, all gangs). The attitude-triggered police tips of extort, collect, intimidate, assault, bribe and the lawyer's bribe are skipped before the tip's crime event is made. Unconditional crime reports, witnesses and open cases are unchanged.
- GRDON: optional Game Rule for occasional rival donations. Each rival gets at most two extra chances in 52 weeks, and only with money to spare.
- GRBRIBE: optional Game Rule (off). Every 8 weeks a rival with $25,000+ cash tries to bribe the police chief when he dislikes it, if the price is at most a tenth of its cash and a quarter of its weekly budget.
- GRCARS: optional Game Rule (off). Cars a rival buys go to its buildings in turn instead of all to the headquarters.
- Game Rules: the rival donation, bribe and car rules share one row of on/off buttons.
- New art and independent mode: aligned the organiser rings, keys, graph and newspaper columns. Independent mode also lines up the staff cards, order slips, clipboard, payment controls and save slots.

- GDON: optional Game Rule for donations to schools and hospitals. It uses the existing Donate order and is off for older saves.
- GP10: Register a shopkeeper's murder once. The second report used to add suspicion again even when the police removed the duplicate.
- GU42: Pending cases no longer imply that somebody informed on the suspect.
- Fixed a Kill order recording a shopkeeper's death while leaving the owner alive and in charge of the shop.
- New art and independent mode: aligned the menu panels, button edges, confirmation boxes, map labels, tooltips and pointers with the original layout.
- New art and independent mode: the organiser now has a darker inset cover, layered page edges, lighter staff cards and flatter button strips.
- An accountant without a gang now clears both order lists and resets the last-order week at week end (thanks to woodk123, #221).
- Independent mode: streetcars now run on visible tracks. Cars, trucks and streetcars travel more slowly in new cities.
- GU45: Legal businesses now show which operations they hide best. Open **Front table** to compare all pairings (idea #29).
- Independent organiser: aligned binder rings, removed raised button backings, centred diplomacy and pay controls, narrowed the orders strip and made billfold amounts clearer. Transfer buttons show a period car and revolver. Owned weapons appear in colour without a red outline.
- Experimental fix GO6 (off by default) lets Collect Protection skip businesses marked empty, even on blocks with other shops.
- Experimental fix GU46 (off by default) lets lieutenants target a squealer at a closed shop with Assault, Intimidate and Kill.
- Hoods left marked as kidnapped when nobody holds them get their portraits back, including in existing saves (GZ16).
- Game Rules: Accountant: Evaluate block lets you spend the accountant's week on a saved report about a known block (idea #30). Easier turns it on.
- Game Rules: Your collections can reach four or eight neighbouring blocks from a paying protection stop. Easier includes four; Classic, Standard and Harder keep the original reach.
- Advanced now separates Individual fixes from Extras. Rival raids (GA16) and new hood skills (G1) are saved Game Rules. Existing choices carry over.
- The Lawyer and Accountant tabs now show the city map when the post is filled, whichever page you came from.

- Launcher: Individual fixes now highlights and counts changes from the recommended set. Tick Show only changed to see just those fixes.
- GU40: resizing the business list, map legend or Tagged Characters window keeps the opposite corner in place, even if the pointer leaves the screen.
- Launcher: hovering over a cut-off description in Individual fixes or the mods list now shows the full text instead of a blank bar.
- Audit and Bribe Officials now highlight buildings on the map. Pick a manager or official there, or use the clipboard (issue #32).
- Accountant: Audit now opens the right list after a payroll check or when you reopen the clipboard (issue #32).
- Vehicles: the lawyer and accountant now show the button to return to their page, and the car count above their pay updates when you move a vehicle (issue #31).
- When a computer gang splits, the successor can no longer take more than 100% of the money and weapons and leave the breakaway gang with negative amounts. GX16 is on by default; use `--keep-bug GX16` to restore the original split.
- Extra GU45 shows a legal business's income, costs, land band, market and efficiency. A front can also show how much cover it gives your operation. See [how to judge a front](docs/player/fronts.md).
- GU44: sacking a defendant no longer leaves a closed case's judge and DA on the clipboard's case lists (discussion #15).
- Game Rules: new hoods' skill mix. With G1 on, choose Fewer, Standard or More all-rounders and businessmen (idea #24).
- GU43 (Extra, off by default): click a skill on the Recruit page's Hoods tab to show the best hoods first; click again for the usual order (idea #26).
- Launcher: Save folder lets you keep manual saves, autosaves and scores in a folder outside the install (idea #27).
- Contributor PRs #215 and #216: a gangster who stands down has his order marked done before the lieutenant takes it over; a retired gangster or lieutenant names no car in the save.
- Contributor PRs #218 and #219: the stress bot counts what came of each game; `--debug-info` shows the rival gangs' plans of the week in the organiser, `--plans-out FILE` writes them as text. PRs #214 and #220: notes for GE1 and GZ11 (BUGS.md and status pages only).
- Random-city sweep 340-379: a gang displaced from its slot keeps its property lists; saving prunes sightings only for written people; a reused shooting goal is tracked; every body alias is relinked. All 906 weekly comparison rows stayed within baseline.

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
