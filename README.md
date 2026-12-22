<p align="center">
  <img src="docs/logo.svg" width="160" alt="OpenGOC logo"/>
</p>

<h1 align="center">OpenGOC</h1>

<h3 align="center">An open-source re-implementation of the engine of a classic 1990s gangster strategy game, for Windows and Linux.</h3>

<p align="center">
  <a href="https://github.com/stevenmiller/opengoc/releases/latest"><img src="https://img.shields.io/github/v/release/stevenmiller/opengoc?color=green&label=latest%20release" alt="Latest release"/></a>
  <a href="https://github.com/stevenmiller/opengoc/releases"><img src="https://img.shields.io/github/downloads/stevenmiller/opengoc/total?color=green" alt="Downloads"/></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20Linux-blue" alt="Platforms: Windows and Linux"/>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0--or--later-blue" alt="Licence: GPL-3.0-or-later"/></a>
</p>

---

### Download

| Windows | Linux |
|---|---|
| [**Latest release**](https://github.com/stevenmiller/opengoc/releases/latest): `.zip` | [**Latest release**](https://github.com/stevenmiller/opengoc/releases/latest): `linux-x86_64.tar.gz` (early) |

**You need your own copy of the original game.** OpenGOC contains none of its files.

---

## Contents

1. [Introduction](#1-introduction)
2. [Playing on Windows](#2-playing-on-windows)
3. [Playing on Linux](#3-playing-on-linux)
4. [Options, saves and mods](#4-options-saves-and-mods)
5. [Troubleshooting and bug reports](#5-troubleshooting-and-bug-reports)
6. [Building the game](#6-building-the-game)
7. [Contributing](#7-contributing)
8. [Licence and credits](#8-licence-and-credits)

---

## 1. Introduction

**OpenGOC** is a new engine, written in Rust, that runs the game from the files of the copy you own. Your install is only ever read, never changed.

- **Faithful:** the simulation is checked against the original, week by week.
- **Fixed:** known bugs of the original are fixed by default, and each fix can be switched off.
- **Modern:** runs natively on current Windows and on Linux, with more view sizes and fullscreen.
- **Moddable (from source):** a mods layer with shareable profiles can be built from the source; it is not in the download yet.

It is a work in progress and may still differ from the original. See [known differences and measured accuracy](docs/player/known-differences.md). Multiplayer is not available.

OpenGOC is unofficial and is not affiliated with the rights holders of the original game.

---

## 2. Playing on Windows

1. Download the `.zip` from the [latest release](https://github.com/stevenmiller/opengoc/releases/latest).
2. Unzip it somewhere writable, outside the game's folder.
3. Run **OpenGOC.exe**, choose your game's executable with **Browse...**, and press **Play**.

Windows SmartScreen may warn that this is an unrecognised app. To continue, select **More info**, then **Run anyway**. The release page lists the ZIP's SHA-256 hash so you can check the download.

To play with the original's bugs left in, tick **Use original behavior** in the launcher. Balance choices such as how common witnesses are or how fast rival gangs grow are separate: they are on **New Game → Game Options → Game Rules** (see [game rules](docs/player/game-rules.md)).

---

## 3. Playing on Linux

The Linux build is early.

1. Download `OpenGOC-<version>-linux-x86_64.tar.gz` from the [latest release](https://github.com/stevenmiller/opengoc/releases/latest).
2. Unpack it with `tar -xzf`.
3. In the `opengoc-linux` folder, run:

```sh
./opengoc.sh
```

The archive also includes `opengoc.desktop` and 256- and 512-pixel icons. To add it to your application menu, place the unpacked folder on your `PATH`, copy the desktop file to `~/.local/share/applications/`, and copy an icon to `~/.local/share/icons/hicolor/256x256/apps/opengoc.png` (or `512x512` for the larger icon). The desktop entry opens a terminal for the first-run question.

It asks for the folder of the Windows game you own, then remembers it after OpenGOC exits successfully. You can also give the folder yourself, with any other options after it. OpenGOC checks for a unique matching 32-bit game executable; if the folder contains multiple matching executables, select the intended file with `--game-exe` instead:

```sh
./opengoc.sh "/path/to/game-install" --windowed
# If the install has multiple matching game executables:
./opengoc --game-exe "/path/to/game-install/game.exe" --game-dir "/path/to/game-install" --windowed
```

The game starts fullscreen; press F11 or Alt+Enter to switch to a window. The remembered folder is stored in `${XDG_CONFIG_HOME:-~/.config}/opengoc/game-dir`. To be asked for the folder again, delete that file. The install is only read; saves are kept in your user data folder.

On Ubuntu or Debian (including WSL), you may need:

```sh
sudo apt-get update && sudo apt-get install -y libxkbcommon-x11-0 libpulse0 fonts-liberation
```

Sound needs a PulseAudio-compatible server; without one the game runs silently. Menu text uses Arial or a similar font (`OPENGOC_FONT` and `OPENGOC_FONT_BOLD` can name a font file). Saves go under `~/.local/share/opengoc/Saved Games`.

---

## 4. Options, saves and mods

### Choosing the game from the command line

```text
game.exe --game-exe "<path-to-the-game-executable>" --game-dir "<path-to-install-folder>"
```

You can instead set `OPENGOC_GAME_EXE`, or put `game_exe = "<path>"` in `opengoc.toml` in the current folder. `--game-dir`, `OPENGOC_GAME_DIR` or `game_dir` give the install folder. If only a folder is given, it must contain exactly one matching 32-bit executable. No standard install location is searched.

### Useful options

| Option | What it does |
|---|---|
| `--save "Save name"` | Load a save |
| `--new "Scenario name"` | Start a scenario |
| `--original-bugs` | Keep all the original's bugs |
| `--keep-bug ID` | Keep one of them |
| `--windowed` | Run in a window (Linux) |
| `--version` | Show the version |

### Saves

The Windows launcher runs the game from `%LOCALAPPDATA%\OpenGOC`. It reads saves from that folder's `Saved Games` and from your install's, but only writes to its own. If you start `game.exe` yourself, saves go in the current folder. In our tests the original game could load OpenGOC's saves, but keep backups.

### Mods and display

The download does not include mod support for now. Mods are only in builds made from the source with the `mods` feature, where a mods launcher and the in-game mod screen (Ctrl+M) manage the same profiles. Mods can change how the game plays, so use separate saves for them. See the [guide to mods](docs/player/mods.md) and [display and audio](docs/player/display-and-audio.md).

---

## 5. Troubleshooting and bug reports

- **Executable not found:** select the game's executable file itself, or a folder containing exactly one.
- **Play is greyed out:** select an existing executable and, if asked, the OpenGOC program beside the launcher.
- **Could not save:** run OpenGOC from a folder you can write to.
- **A save or scenario is not listed:** check its name and that it is in a supported folder.

To report a bug, [open an issue](https://github.com/stevenmiller/opengoc/issues) with the version (`game.exe --version`), the steps to reproduce it and the exact error message. If the game crashed, attach the log named in the message box. **Do not attach original game files, extracted assets or saves.**

---

## 6. Building the game

You need a stable Rust toolchain.

```sh
cargo run --release -p game -- --game-exe "/path/to/game-executable" --game-dir "/path/to/game-install"
```

`tools/package_linux.sh` builds a Linux package. More in [building and developing](docs/DEVELOPING.md).

---

## 7. Contributing

Bug reports and fixes are welcome. Please read the [contributing guide](CONTRIBUTING.md) first.

---

## 8. Licence and credits

OpenGOC is released under the [GPL-3.0-or-later](LICENSE) licence.

It is based on the Rust implementation of the engine written by **Evilfreud**. See [AUTHORS.md](AUTHORS.md) and [NOTICE](NOTICE).

More: [changelog](CHANGELOG.md) · [known differences](docs/player/known-differences.md) · [game rules](docs/player/game-rules.md) · [third-party notices](THIRD_PARTY.md)
