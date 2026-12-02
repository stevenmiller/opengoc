# OpenGOC 0.2.1

## What's new in 0.2.1

- The launcher's two file pickers are now labelled clearly: **Your game (original)** is the executable from your own install, and **OpenGOC game.exe** is the mods-enabled build that sits next to the launcher.
- Closer match to the original in long games: the city-tile state after weekly processing, a gang-report edge case, and a few smaller simulation fixes.

OpenGOC is an independent reimplementation of the original game. It reads game data from a copy you own; those files are not included. Windows and a writable folder for OpenGOC are required.

## Getting started

1. Install the original game from a source you own.
2. Run `launcher.exe` if included, or run `game.exe` directly.
3. In the launcher, set **Your game (original)** to the executable file from your own install. Set **OpenGOC game.exe** to the game.exe next to the launcher if it was not found automatically.
4. Choose **Play vanilla**, then start a new city or scenario, play a tutorial, or load a save.

## What works

- The main play cycle: start a game, manage your gang and issue orders in the organiser, play the street phase, complete weekly processing, and continue into the next week.
- New cities, scenarios and tutorials, and loading and saving supported save files. The main menu, Hall of Fame and game-ending flow are also available.
- Saving and loading through the menus, weekly autosaves, and save files written in the original game's format. Keep backups: compatibility has been tested on selected cases, not guaranteed for every save or every version.
- Street view, City Plan, organiser pages, reports, job cards, building windows, objectives, and common display controls. Resizing, wide views, scaling and filters are available; some layouts differ from the original game.
- Audio controls, music, speech, interface sounds, combat sounds and ambient audio. Some sound details are still unverified (see Known issues).
- The launcher can select the install executable, manage settings and profiles, and start vanilla or modded play. Built-in mods provide optional display and utility features; modded play requires an OpenGOC build with mod support.
- Implemented bug corrections are on by default. To restore original behavior, check **Use original behavior** in the launcher or start OpenGOC with `--original-bugs`. To restore one issue while keeping other corrections, use `--keep-bug ID`.

## Known issues and limits

- Multiplayer is unavailable. Multiplayer-scenario files can be used as offline starts where supported; there is no network multiplayer.
- OpenGOC is not fully equivalent to the original game. Some later-week simulation results differ in tested scenarios, including police/squad behavior and gang-vehicle or city-tile state. The AI and long campaigns have not been exhaustively verified.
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
