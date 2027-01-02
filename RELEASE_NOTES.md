# OpenGOC 0.2.19

## What's new in 0.2.19

- **OpenGOC has moved** to [github.com/OpenGOC/opengoc](https://github.com/OpenGOC/opengoc). Launchers from 0.2.18 and earlier no longer show update notices, so download this release by hand. This one checks the new address.
- **Mac download (experimental):** the release now includes `OpenGOC-0.2.19-macos.zip`, one app for Apple silicon and Intel Macs. It has not yet been played on a real Mac by the team, so please report what you find. It is not notarized: the first time, right-click the app and choose **Open**. See [installation and first launch](docs/platforms/macos.md).
- Enable **Incident Book** under **Advanced → Extras** and press **N** to see the week's trouble on one page while the clock waits. Press **Tab** for Rival watch. **F** reveals hidden information only if you enable **Full Intelligence (CHEAT)**. Both options start off and work only in single player. Copy the **Incident Books** folder with your saves to keep the history. The files can contain spoilers even with the cheat off.
- When you load a save without Incident Book history, the book now counts last week's arrests. People who have been released no longer appear to be in custody.
- With the Incident Book (GU50) on, you can see what each shop or racket earned and how much reached the gang (#336).
- **Why won't this shop pay?** In single player, turn on `GU55` under **Advanced → Extras**, then click a shop to see what happened and which orders to try next. If your men might have been turned away at the door, the note just says the shop still isn't paying.
- Wanted hoods in the recruitment pool show their wanted star again, with or without Use original behavior (#37).
- During the week, opening an eleventh building window leaves the ten open windows alone. On the organiser map, the first window still shows the new building (#322).
- With GZ3 on, the original game can load mid-week saves made during an arrest, while a body is on the street or while a street order is running. It may still crash or hang when play resumes, especially during a street order (#323).
- With GU45 on, the front table fits more shops on each page. Use the two sets of arrows to browse shops and operations separately. Click a column heading to sort.
- Under **Advanced → Individual fixes → Experimental**, tick **GO7** to pay the land price when buying an empty shop gives you just a lot. It starts off.
- Under **Advanced → Individual fixes → Experimental**, tick **GC5** to send a squad beaten in a street Assault home for the rest of the week. It starts off.
- Under **Advanced → Extras**, turn on **Enhanced Diplomacy (GU57)** by mikeyslo to see a rival’s hostility towards you and how much it changed last week. A dash appears until you finish a week after starting or loading a game.
- The separate **GU56** option by woodk123 and mikeyslo shows the rival’s personality. Hover over the name for its group and description. Both options start off and work only in single player.
- You can now tell saves from the same day apart by their local date and time on the Save and Load screens and in the main menu Load list.
- Right-drag either organiser map to scroll all the way to where you let go. You can start near the right edge at 640x480. Pressing an order button leaves the map in place.

## Also in 0.2.18


- **Police and courts** now lets you keep arrest trials without making free partners wanted just because someone was arrested. Leave GL10 on and tick GL12 under **Advanced → Individual fixes → Police and courts**. GL12 starts off. Testimony and detective work can still make partners wanted.
- **Continuing a game** now picks your latest weekly autosave. Slot 12 wins a tie. Turn off GU49 to use slot 12 alone. A failed manual save or autosave keeps the previous file.
- **Saved choices** for Skills and Rival Raids stay off if you set them that way, even after switching profiles, restarting or recovering from a failed load.
- **Map orders** keep their targets when you reopen a save. Editing an order no longer puts an unavailable shopkeeper or another team's Intimidate targets back on the list.
- **Gangs page:** each gang now sits under the tab of its own colour, so your boss no longer shows under the red tab when you picked another colour.
- **Collections** with GO6 keep the usual random door check when skipping empty shops, so the skip no longer changes unrelated decisions.
- **Land values** can change after a reload because the original saves three fields in a different order from the one it reads. Enable experimental fix GW16 before saving to preserve those fields. It starts off. Existing saves still load, and earlier changes to land values remain.

## Also in 0.2.17

- **Mac preview (no download yet):** the source now builds one app for Apple silicon and Intel, with saves in Application Support. A ready-made Mac download will follow once it has been tested on a real Mac; until then see [installation and first launch](docs/platforms/macos.md).

### Multiplayer

- **Choose the game** in the lobby: the host picks a scenario or a generated city (with its seed). The other player sees the choice. If their PC lacks that scenario, both PCs say so.
- **Rules in force** are shown in the lobby. The host's Game Rules apply to both players for that game only. The fix settings must match on both PCs; if they differ, the message now lists each differing fix.
- **Load, Restart and New City** on the organiser's options page now work for the host. The other player presses **Y** to agree or **N** to refuse.
- **Internet play.** One player hosts; the other joins by the host's address, with no OpenGOC server. The host forwards one TCP port on the router (38421) and allows it in the firewall only while hosting; OpenGOC never changes either. See the guide's new section "Playing over the internet".
- **Encrypted connections, also on the LAN.** The host's waiting room shows a join code (four groups of four letters and digits). On the LAN, type the host's address and the code. Over the internet, the host clicks **Copy invitation** and sends the line; the other player clicks **Paste invitation** and **Join**. A code or invitation works once, for 15 minutes. A wrong code, an old invitation or a different host is refused with a message that says which.
- The host keeps waiting if someone connects and sends nothing, or if the other player's game does not match. Before, either ended hosting.
- Both PCs now read their scenario lists before connecting, so a slow disk does not delay the first reply.
- Play keeps a good pace on slow or distant connections.
- **Retry Order** on last week's report now works for the accountant and the lawyer.
- **Go straight** now works. It ends only your own game, like a knockout. The other player plays on, and the computer runs your gang from the next week.
- The lawyer's "give this order again?" box no longer shows "Not available in a multiplayer game."
- You can switch to another window without stopping the game for the other player.
- After the week ends, both players get to plan again. If you finished planning first, the game could mark you ready for the following week too.
- Leaving the organiser no longer tells you it is saving. The host still keeps a checkpoint at the start of each week.

### Replacement art

Rebuild the rendered pack to see these.

- **Buildings:** opened buildings show dark rooms between floor joists, or a cellar with a long stair. Roofs no longer change shape when you turn the view. Shops have plain doors, glass and side walls as well as awnings.
- **Street:** bigger paving slabs, dirtier kerbs, a finer road surface and round trees. The common saloon is squarer and its paint is quieter. People are taller and wear what the original's people wear: dark suits with white shirts, raincoats, slim dresses and dark blue police uniforms.
- **Deaths and blasts:** a body now falls away from where the person stood, and the chalk outline matches it. As in the original, wounds show, and blood spreads under the dead until the outline replaces them. Bomb blasts grow from a flash to smoke.
- **City Plan and Rooftop View:** buildings, yards and streets are easier to tell apart.
- **Toolbars and message log:** the keys are quieter and closer to the original. A lens turns red only when its view is chosen, and the message filters are easier to tell apart.
- **Prompts and window titles:** thumbs in steel rings, and worn brass title bars.
- **Staff buttons:** softer frames with rounded corners, warm backgrounds and a raised gold dollar sign.
- **Small pieces:** a tommy gun on the headquarters badge, a darker street clock, a plain white waiting watch, smaller order pointers, a clearer dollar sign, and a new staff card, gangs tab and map tab.
- **Organiser book:** redrawn roster figure, lawyer and accountant tabs, boot, ladder and crew keys, staff note and brass rings.
- **Newspaper, trial and card file:** letter-shaped newsprint, warm ruled trial slips and a wheel of dark cards.
- **Cars in Resources:** a long-bonneted saloon with brown wheels, and a plain brown van, photographed closer to the front.
- **Desk at 1024 x 768:** the telephone, coffee, papers, pen and watch now lie round the book. It was bare before.

### Fixes

- **Organiser maps** now let you keep several building windows open side by side. Clicking another part of the same roof uses the same window. You can click across the full width of a place label. Building windows use short gang names and wrap long lines of text.
- **Promotions** work from the pool while a confirmed plan stays open.
- **Building windows** stay open when you right-click the street and close at the end of the week.
- **Person popups** now include the button strip when checking for space. Click a popup once to bring it forward. Double-click the picture to centre the view on that person.
- **Street clicks** pass through selection marks and empty picture halves. The bottom and right borders no longer take map clicks.
- **Mid-week saves** preserve the marker type of a street order in progress.
- **Informers** can offer information about a rival again when counting a business manager used to hide the offer. You can still see known managers on the Gangs page.
- **Street movement** now stops a lieutenant heading towards a finished kidnapping scene. Hoods who choose a door they have already reached no longer throw off other walkers' movements.
- **Week end** now places a new manager inside the shop. Saves also drop a leftover link to the defeated boss when a gang qualifies to split but has no office for a successor.

- **Bombed lots:** your squad and rival gangs can buy and build on cleared lots again. The next week end also fixes marked lots in older saves. Use `--keep-bug GX18` for the original behaviour.
- **Shop repairs:** turn on `GW15` under **Advanced → Individual fixes → Experimental** to let shopkeepers reopen when repairs finish after a smash or fire. Off by default. Shops already repaired stay shut.
- **Organiser:** switching tabs or viewing a lieutenant’s orders no longer closes the clipboard. With the search box active, Space types a space instead of switching maps. Leaving Gangs or closing a job card still closes the clipboard.
- **Independent mode:** police detectives' cars no longer get stuck on street corners for the rest of the week.
- **Week end:** a breakaway gang now gets its properties in the original order. A lieutenant who becomes a gangster keeps his previous gang link, and an FBI leader returning to the pool is no longer marked as running.
- **Police:** when an arrest brings an open case to court (`GL10`), the case now gets an investigating detective the same way as a case a detective solved. Before, it could keep pointing at an officer who had left the case. That officer's skill decides whether an arrested man talks. The fix list now also says that the others named on that case become wanted.
- **Lawyers:** a queued bribe now goes to the official it names, not to the target of an earlier order.
- **Police:** one successful hit on a shopkeeper now adds police suspicion once, not twice (`GP10`). This changes new hits, not cases already on file.
- **Shopkeepers:** a successful hit now removes the owner from the business and from the Squealers list. Before, a case card could show the death while the same owner was still alive and in charge of the shop.
- **Legal Proceedings:** a case waiting for an investigator now says "pending with" the police or the F.B.I. The name on the card is the suspect, not an informer (`GU42`).
- **Court officials:** if sacking someone closes their trial, the judge and DA now leave the clipboard's case lists unless they have another open case against you. The full city lists stay the same (`GU44`, on by default).
- **Gangs:** a hood left with the Kidnap icon when nobody holds him gets his portrait back, also when you load an old save. Real prisoners still show the icon (`GZ16`).
- **Gang splits:** when a computer gang splits, the successor can no longer take more than all of the money and weapons and leave the breakaway gang with negative amounts (`GX16`, on by default). Turn it off with `--keep-bug GX16`. (Thanks to `woodk123`, pull request #217.)
- **Accountants:** an accountant without a gang now drops his queued and finished orders at the end of the week, like one on your payroll. (Thanks to `woodk123`, #221.)
- **Lawyer and accountant vehicles (issue #31):** click the highlighted car button again to go back; it was hidden behind the page. The number above their pay now changes as soon as you give them a car or take it back.
- **Audit and Bribe Officials (issue #32):** the map highlights the buildings you can pick. Click a managed business to select its manager, or an official's building to select the official. If the map zooms in, click the building in the closer view. The clipboard list still works, also after a payroll check or after reopening it.
- **Organiser at 640 x 480:** the whole Hit the streets button now answers a click. On the Lieutenants page its top rows went to a map button drawn over it; now the streets button (and Help) come first, as in the original. Only the drawn part of the button counts, not its clear corners.
- **Organiser:** the Lawyer and Accountant tabs show the city map beside your specialist once the post is filled, whichever page you came from.
- **Resizing lists (`GU40`, optional):** the corner you did not grab now stays in place while you drag, even when the pointer leaves the screen.
- **Launcher:** hovering over a shortened description in Individual fixes or in the mods list shows the full text. Before, it showed a blank bar.
- **Speed in later weeks:** cars waiting on tiles they cannot drive on no longer slow every tick. In independent mode, later weeks now run up to about three times faster. Games play out exactly as before.
- **Collect Protection:** turn on `GO6` under **Advanced → Individual fixes → Experimental** to skip businesses marked empty. They will no longer appear as refusals from those orders. Off by default.
- **Experimental (off by default):** `GU46` lets a lieutenant pick a squealer whose shop has closed for Assault, Intimidate or Kill. Bribe already worked. Turn it on under **Advanced → Individual fixes → Experimental**.

### Extras

- **Screen size** (`GU48`, off by default) lets you change the view during single-player games. Turn it on under **Advanced > Extras**, then open **Game Options** in the organiser. The launcher remembers your choice.

- **Help:** the Accept and Reject buttons for a front now explain why the match matters and why a profitable shop is not always good cover.
- **Advanced** in the launcher now has two pages. **Individual fixes** lists corrections; **Extras** lists conveniences such as mouse wheel zoom and resizable lists. **Show only changed** lists just the rows that differ from the recommended set, and the **Recommended** column shows both settings when yours is different. **Use original behavior** and **Reset to recommended** cover both pages.
- **How good is this front? (idea #29, `GU45`, off by default):** turn it on under **Advanced → Extras**. Open a legal business you run to compare its recorded income and costs with current conditions. A front also shows how much cover it gives an operation you run. Click **Front table** to compare every pairing, then click an operation to see its best fronts first. [How to judge a front](docs/player/fronts.md) explains each figure.
- **Sort recruits by skill (idea #26, `GU43`, off by default):** turn it on under **Advanced → Extras**. Click a skill on the Recruit page's Hoods tab to see the best hoods first. Click it again for the usual order. Hiring all still hires every hood.
- **Save folder (idea #27):** the launcher's **Save folder → Browse** keeps manual saves, autosaves and scores in a folder you choose, outside the game's own folder. **Reset to default** goes back.

### Game Rules

Open **New Game → Game Options → Game Rules**. These choices stay with your save. Rival raids (`GA16`) and new hoods' skills (`G1`) moved here from the launcher; your earlier choices carry over. See [Game Rules](docs/player/game-rules.md).

- **New hoods' mix (idea #24):** with the skills rule on, choose **Fewer**, **Standard** or **More** all-rounders and businessmen among new hoods.
- **Your collections (idea #22):** choose **+4 neighbours** (also in Easier) or **+8 neighbours**. A paying protection stop can then also collect from nearby shops that pay you, so you can order fewer blocks. You still need collectors each week.
- **Accountant: Evaluate block (idea #30):** turn it on, or choose Easier. Pick **Evaluate block** in the accountant's Orders and click a block. His visit takes the week. Open **Block reports** to see land value, known attacks, nearby shops and weekly estimates for suitable vacant sites.
- **Schools and hospitals take donations (`GDON`, off):** let any gang donate to them. Use a lieutenant's **Donate** order.
- **Rival gangs donate now and then (`GRDON`, off):** well-funded rivals may give to charity once in a while. Look for the donor and amount in the newspaper.
- **Rival gangs bribe more (`GRBRIBE`, off):** rivals with money to spare try to bribe the police chief every 8 weeks, without spending more than a tenth of their cash. (Discussion 15.)
- **Rival gangs spread their cars (`GRCARS`, off):** the cars a rival buys go to its different buildings in turn, so a cluster of cars no longer gives away its headquarters. (Discussion 15.)
- The three rival-gang rules now share one row on the Game Rules page; each button shows and switches its rule.
- **No squealer tips (`GTIP`, off):** turn it on and people who dislike a gang no longer tip off the police when they refuse or beat an order. This applies to every gang. Crimes are still reported, witnesses still count and cases already open stay open.
- The Game Rules page's OK, Restore Defaults and Cancel buttons sit a little lower to make room, and the line about Fixes and Extras moved up under the presets.

### Independent mode

This mode plays without an original install. It is built from the source, not part of the download. See [Play OpenGOC without an original install](docs/player/independent-mode.md).

- **Seven starts and random cities:** **New Game → Game Options → Scenarios** lists seven fixed cities, including an inland town. The game screens each random city before it starts. To replay or share one, type its seed in the New Game **City seed** box; **Options → Objectives** shows the seed of the city you are in.
- **Trains and streetcars** run across a platform, not a gap or a row of houses, and streetcars run on visible tracks. Cars, trucks and streetcars move more slowly in new cities.
- **Words:** the message log names orders instead of numbers. Job cards tell buying property from collecting dues. Person windows, accounts, audits and court cases, City Plan districts and landmarks, buildings and rackets all have descriptive names.
- **Fixes:** a missing save no longer searches the install or loads a city template by mistake. The Recruit button says it hires every available hood, and the start-week button says it starts play.
- **Experimental replacement art** (still off by default, not in the download): the organiser book, menus, dialogs, pointers and map labels are laid out closer to the original, with new binder rings, key backings, covers, staff cards, diplomacy and pay controls.
- **Overview slides:** Tutorials → Overview now has eight slides on the basics, without narration. The quit box and the first newspaper are closer in size to the original.
- **Replacement art, faces and hats:** every portrait now shows the same person as the original: complexion, age, hair, glasses, and a moustache only where he has one. Each outfit has the right hat, or none. The eyes stay clear on the small cards. Rebuild the pack to get them.
- **Replacement art, small portraits:** the start menu and the 640 x 480 book now follow the original's own small portraits, which wear some other clothes colours and show a few other people than the large ones. Rebuild the pack to get them.
- **Replacement art, press photographers:** their camera is now as big as in the original. The back of a man's hat brim is now behind his head, not across his temples.
- **Replacement art, big scenes:** the prison picture now has its prisoner, and the main menu table, the new-game desk and the strongroom are laid out and lit like the original's. Rebuild the pack to get them.
- **Replacement art, market and small map:** each car and gun in the market sits on its own photograph. At 640 x 480 the City Plan keys beside the small map are full size and sit on their seats. Rebuild the pack and update the game together.

### Multiplayer preview

- **Two players on a private LAN, week after week:** choose **Multiplayer**, host or join a friend, and play with the normal organiser and street orders. Pause and speed are shared, and the host can keep the speed to themselves. There is no internet play yet. [Two people on a LAN](docs/player/multiplayer.md) lists what to check first and what is not available yet.
- **Saving and resuming:** the host's PC saves a checkpoint at the start of each week, and when the host presses **Save**, in its own **Multiplayer Checkpoints** folder. Normal saves are never touched. To continue later, the host chooses **Resume saved game** and the same friend joins again.
- **Clearer lobby:** a line under the buttons says who acts next. Only the host has **Start** and **Change speed rule**; the joining player no longer sees buttons that do nothing.
- **Dropped connections:** the game pauses. The other player presses **R** to reconnect and catch up, or the host presses **C** to let the computer run the missing gang. If the two games ever differ, both rebuild from the last point where they agreed.
- **Fixes:** joining no longer freezes the window, and searching for games asks again if the first try is lost. A rare stop right after the opening check or the week check is fixed.

### Single-player cheats

- **Debug mode** starts off. Tick it in the standard launcher for one launch only. It reveals hidden information and is disabled in multiplayer.
- **Tab, then B** during a week shows the goals behind each rival's orders and how the gangs see one another.
- **F12** shows order results and law cases. Try your orders on a copy before starting the week, or follow rival crews on a recording of last week's map.

### Closer to the original

- **Protection:** a shop run by a former boss still counts as his gang's. A refusal there no longer goes on the clipboard as a shopkeeper turning you down.
- **Rank changes:** promotion or demotion clears a gang member's age counter and the mark that he tipped off the police.
- A donation now makes the whole reporting team less hostile to your gang, not just the lead reporter.
- On either map, click another person’s building to change a job card’s target. Click the same one again to clear it. This works without the old GU5 switch.
- Cars still waiting to park when the week ends now park as they return to base.
- People shot at the edge of the map now fall on the last tile instead of sliding off the map.
- Passers-by stop walking towards a body once the crowd disperses.
- Rival gangs now count a controlled apartment building even if they know only a side part. This can change where they explore.
- Federal agents now use their own gunfight stances instead of police stances, including a normal run when moving closer.
- **Random-city comparison, seeds 340 to 379:** four more differences are fixed. A gang that another gang replaces in its slot keeps its property lists; saving prunes sightings only for the people it writes; a reused shooting goal is tracked; and every link of a body is restored.
- **Contributor fixes (pull requests #215 and #216, thanks to `woodk123`):** a gangster told to stand down has his order marked finished before his lieutenant takes it over, and a retired gangster or lieutenant no longer names a car in the saved game.
- **Developer tools (pull requests #218 and #219, thanks to `woodk123`):** `--debug-info` lets you look at the rival gangs' plans of the week, and the stress bot counts what came of each game. They do not change a normal game.

## Also in 0.2.16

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

Mods are not part of the download for now (see 0.2.15 below); they can still be built from the source.

## What works

- The main play cycle: start a game, manage your gang and issue orders in the organiser, play the street phase, complete weekly processing, and continue into the next week.
- New cities, scenarios and tutorials, and loading and saving supported save files. The main menu, Hall of Fame and game-ending flow are also available.
- Saving and loading through the menus, weekly autosaves, and save files written in the original game's format. Keep backups: compatibility has been tested on selected cases, not guaranteed for every save or every version.
- Street view, City Plan, organiser pages, reports, job cards, building windows, objectives, and common display controls. Resizing, wide views, scaling and filters are available; some layouts differ from the original game.
- Audio controls, music, speech, interface sounds, combat sounds and ambient audio. Some sound details are still unverified (see Known issues).
- **OpenGOC.exe** is the launcher: it holds the install, display and fix settings. A mods launcher is built only from the source for now.
- Implemented bug corrections are on by default. To restore original behavior, check **Use original behavior** in the launcher or start OpenGOC with `--original-bugs`. To restore one issue while keeping other corrections, use `--keep-bug ID`.

## Known issues and limits

- Multiplayer is an early preview: two people on a private network, week after week, with checkpoints the host can resume. Multiplayer-scenario files can also be used as offline starts where supported. There is no internet play.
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
