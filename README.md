# OpenGOC

OpenGOC is an unofficial, work-in-progress reimplementation. It does not include the original game files; you must use a copy of a game you own. It is not affiliated with the rights holders. The selected install is read-only.

**Credit:** OpenGOC is based on the Rust implementation of the engine written by **Evilfreud**; see [AUTHORS.md](AUTHORS.md) and [NOTICE](NOTICE).

## Quick start (Windows)

1. Install the game from a source you own and keep its normal folder structure.
2. Extract the OpenGOC player package somewhere you can write to, not into the game install folder.
3. Run `game.exe`, or `launcher.exe` if included in your package.
4. In the launcher, choose the game's executable file with **Browse...**. The install folder is passed separately as the game's data directory. If starting `game.exe` directly, see [Selecting your game executable](#selecting-your-game-executable).
5. Choose **Play vanilla** for the standard experience, or configure mods and choose **Play (with these mods)**. Start a new game or load a save from the game menus.

Known original bugs are fixed by default. To reproduce the original's behaviour exactly, tick **Use original behavior** in the launcher (or start `game.exe --original-bugs`).

## Selecting your game executable

Select the executable file in the launcher, or start the game with its full path and install folder:

```text
game.exe --game-exe "<path-to-selected-executable>" --game-dir "<path-to-install-folder>"
```

You can instead set `OPENGOC_GAME_EXE` or put `game_exe = "<path-to-selected-executable>"` in `opengoc.toml` in the current working folder. An explicitly selected executable takes precedence; `--game-dir`, `OPENGOC_GAME_DIR`, or `game_dir` may be used to specify the install folder. When no executable is selected, a folder is accepted only if it contains exactly one matching 32-bit executable. No standard install location is searched.

If no valid executable is selected, the game shows an error and exits. The launcher can open without one, but its Play buttons remain unavailable until you select a file.

## Saves, mods, and display

The launcher starts OpenGOC from `%LOCALAPPDATA%\OpenGOC`. It reads saves from that folder's `Saved Games` and the selected install's `Saved Games`, but writes new saves and the Hall of Fame only to its own `Saved Games` folder. Direct launches use their current working folder for saves. Keep backups; save compatibility with the original game has not been established.

Useful options: `--save "Save name"`, `--new "Scenario name"`, `--original-bugs` (restore all original bugs), `--keep-bug ID` (restore one), `--version`.

The launcher and in-game mod screen (Ctrl+M, when available) manage the same profiles. Mods can change gameplay or presentation; use separate saves or backups if you want an unmodified playthrough. See the [player guide to mods](docs/player/mods.md) and [display and audio](docs/player/display-and-audio.md).

## Known issues and troubleshooting

OpenGOC is still in development and may differ from the original. Known original bugs are fixed by default (see [known differences](docs/player/known-differences.md)); not every issue has a fix, and presentation may differ. Multiplayer is not available.

- **Executable not found:** select the executable file, set `--game-exe` or `OPENGOC_GAME_EXE`, or select a folder containing exactly one matching executable.
- **Play is unavailable:** select an existing executable file and, if needed, choose the OpenGOC program beside the launcher. Modded Play requires a build with mod support; vanilla Play does not.
- **Could not save:** run OpenGOC from a folder where your account can create and update files.
- **A save or scenario is not listed:** check that its name matches an available item and that it is in a supported location and format.

For bug reports, include `game.exe --version`, steps to reproduce, and the exact error message. If the game crashes, attach the diagnostic log named in the message box. Do not send original game files, extracted assets, or saves.

## More

- [Known differences and measured accuracy](docs/player/known-differences.md)
- [Display and audio](docs/player/display-and-audio.md)
- [Mods and sharing profiles](docs/player/mods.md)
- [Changelog](CHANGELOG.md)
- [Building and developing](docs/DEVELOPING.md)
