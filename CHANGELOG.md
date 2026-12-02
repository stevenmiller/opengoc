# Changelog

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
