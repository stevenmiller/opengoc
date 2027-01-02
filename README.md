<p align="center">
  <img src="assets/opengoc-512.png" width="160" alt="OpenGOC logo"/>
</p>

<h1 align="center">OpenGOC</h1>

<h3 align="center">An open-source re-implementation of Gangsters: Organized Crime (1998), for Windows, Linux and macOS (experimental).</h3>

<p align="center">
  <a href="https://github.com/OpenGOC/opengoc/releases/latest"><img src="https://img.shields.io/github/v/release/OpenGOC/opengoc?color=green&label=latest%20release" alt="Latest release"/></a>
  <a href="https://github.com/OpenGOC/opengoc/releases"><img src="https://img.shields.io/github/downloads/OpenGOC/opengoc/total?color=green" alt="Downloads"/></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-blue" alt="Platforms: Windows, Linux and macOS"/>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0--or--later-blue" alt="Licence: GPL-3.0-or-later"/></a>
</p>

> **OpenGOC has moved** to the [OpenGOC organisation](https://github.com/OpenGOC). Old links to `github.com/stevenmiller/opengoc` still bring you here, and the player guide is now at <https://opengoc.github.io/opengoc/>. Launchers from 0.2.18 and earlier no longer show update notices, so download new releases from this page.

---

### Download

| Windows | Linux | macOS |
|---|---|---|
| [**Latest release**](https://github.com/OpenGOC/opengoc/releases/latest): `.zip` | [**Latest release**](https://github.com/OpenGOC/opengoc/releases/latest): `linux-x86_64.tar.gz` (early) | [**Latest release**](https://github.com/OpenGOC/opengoc/releases/latest): `macos.zip` (experimental, [how to install](docs/platforms/macos.md)) |

**You need your own copy of the original game.** OpenGOC contains none of its files.

---

## Contents

1. [Introduction](#1-introduction)
2. [Playing on Windows](#2-playing-on-windows)
3. [Playing on Linux](#3-playing-on-linux)
4. [Playing on macOS](#4-playing-on-macos)
5. [Options, saves and mods](#5-options-saves-and-mods)
6. [Troubleshooting and bug reports](#6-troubleshooting-and-bug-reports)
7. [Building the game](#7-building-the-game)
8. [Contributing](#8-contributing)
9. [Licence and credits](#9-licence-and-credits)

---

## 1. Introduction

**OpenGOC** is a new engine, written in Rust, for the 1998 strategy game Gangsters: Organized Crime. It runs the game from the files of the copy you own. Your install is only ever read, never changed.

- **Faithful:** the simulation is checked against the original, week by week.
- **Fixed:** known bugs of the original are fixed by default, and each fix can be switched off.
- **Modern:** runs natively on current Windows, on Linux and, experimentally, on macOS, with more view sizes and fullscreen.
- **Moddable (from source):** a mods layer with shareable profiles can be built from the source; it is not in the download yet.

It is a work in progress and may still differ from the original. See [known differences and measured accuracy](docs/player/known-differences.md). [Multiplayer](docs/player/multiplayer.md) is an early preview for two people on a private LAN, for one week. [Independent mode](docs/player/independent-mode.md), a city made for this project that needs no original install, is in progress and not released yet. It is not in the downloads, only in builds made from the source.

OpenGOC is unofficial and is not affiliated with or endorsed by the rights holders of Gangsters: Organized Crime. The game's name is used only to say what OpenGOC is compatible with.

---

## 2. Playing on Windows

1. Download the `.zip` from the [latest release](https://github.com/OpenGOC/opengoc/releases/latest).
2. Unzip it somewhere writable, outside the game's folder.
3. Run **OpenGOC.exe**, choose your game's executable with **Browse...**, and press **Play**.

Windows SmartScreen may warn that this is an unrecognised app. To continue, select **More info**, then **Run anyway**. The release page lists the ZIP's SHA-256 hash so you can check the download.

In the launcher, **Advanced → Individual fixes** lists corrections and **Advanced → Extras** lists conveniences such as mouse wheel zoom and resizable lists. **Use original behavior** switches both off. For balance choices such as rival raids and new hoods' skills, choose **New Game → Game Options → Game Rules**. These choices stay with your save. See [Game Rules](docs/player/game-rules.md).

---

## 3. Playing on Linux

The Linux build is early. It runs the game directly; there is no launcher window, so the first start is done from a terminal.

### Step 1: get the original game's files

OpenGOC needs the files of the Windows game you own, in a folder on your Linux machine. Either:

- **Copy an installed game.** Copy the whole game folder from a Windows PC where the game is installed (for example with a USB stick), or
- **Unpack an offline installer.** If you have the game as an offline Windows installer (`setup_….exe`, sometimes with `.bin` files next to it), unpack it with [innoextract](https://constexpr.org/innoextract/) 1.8 or newer, without running the installer:

  ```sh
  sudo apt-get install -y innoextract
  mkdir -p ~/Games/original
  innoextract -e -d ~/Games/original /path/to/setup_….exe
  ```

  Keep any `.bin` files in the same folder as the `.exe`. If innoextract says the installer uses an unsupported or multi-part format, see `innoextract --help` for its options for store installers. Depending on the installer, the game files end up in `~/Games/original` itself or in a subfolder such as `~/Games/original/app`: use the folder that holds the game's `.exe` file.

Tools such as Lutris, Heroic or Wine can also install the game; then use the folder they installed it into.

### Step 2: install the libraries OpenGOC needs

On Ubuntu, Debian, Mint and similar (including WSL):

```sh
sudo apt-get update && sudo apt-get install -y libxkbcommon-x11-0 libpulse0 fonts-liberation
```

### Step 3: download and start OpenGOC

1. Download `OpenGOC-<version>-linux-x86_64.tar.gz` from the [latest release](https://github.com/OpenGOC/opengoc/releases/latest).
2. Unpack it and start it with your game folder:

```sh
cd ~/Downloads
tar -xzf OpenGOC-*-linux-x86_64.tar.gz
cd opengoc-linux
./opengoc.sh ~/Games/original/app
```

`./opengoc.sh` remembers the folder after the game exits normally, so next time `./opengoc.sh` alone is enough. Run without a folder the first time, it asks for one. Other options go after the folder, for example `./opengoc.sh ~/Games/original/app --windowed`.

### If it says it found several possible game executables

A folder with helper programs usually works by itself now: OpenGOC uses the one program it can read its game data from. If the message still appears, run `./opengoc.sh --game-exe ~/Games/original/app/<game>.exe` once; `./opengoc.sh` then remembers that file like a folder, so plain `./opengoc.sh` works afterwards and the script below is not needed.

Some installs include extra helper programs (a store launcher, an old online-play program) next to the game. In that case, name the game's own `.exe` yourself. List the programs in the folder, pick the game's one, and start OpenGOC with both paths:

```sh
ls ~/Games/original/app/*.exe
./opengoc --game-exe ~/Games/original/app/<game>.exe --game-dir ~/Games/original/app --windowed
```

Linux file names are case-sensitive, so type the name exactly as `ls` shows it. This long form is not remembered; to avoid retyping it, put it in a small script:

```sh
cat > ~/Downloads/opengoc-linux/play.sh <<'SCRIPT'
#!/bin/sh
cd "$(dirname "$0")"
exec ./opengoc --game-exe ~/Games/original/app/<game>.exe --game-dir ~/Games/original/app --windowed "$@"
SCRIPT
chmod +x ~/Downloads/opengoc-linux/play.sh
```

### Good to know

- The game starts fullscreen; press **F11** or **Alt+Enter** to switch to a window.
- The game folder is only read, never changed. By default, saves go under `~/.local/share/opengoc/Saved Games`.
- The remembered folder is stored in `${XDG_CONFIG_HOME:-~/.config}/opengoc/game-dir`. Delete that file to be asked again.
- Sound needs a PulseAudio-compatible server (PipeWire works); without one the game runs silently.
- Menu text uses Arial or a similar font (`fonts-liberation` above). `OPENGOC_FONT` and `OPENGOC_FONT_BOLD` can name a font file.
- **Application menu:** the archive includes `opengoc.desktop` and 256- and 512-pixel icons. Put the unpacked folder on your `PATH`, copy the desktop file to `~/.local/share/applications/`, and copy an icon to `~/.local/share/icons/hicolor/256x256/apps/opengoc.png` (or `512x512` for the larger one). The menu entry opens a terminal for the first-run question.
- Something wrong? See [troubleshooting and bug reports](#6-troubleshooting-and-bug-reports).

---

## 4. Playing on macOS

The Mac build is experimental: it has not been played on a real Mac by the team yet, so please [report what you find](#6-troubleshooting-and-bug-reports). One app runs on Apple silicon and Intel Macs. It starts the game directly; there is no launcher window.

1. Copy the whole game folder from a Windows PC where the game is installed to a folder on your Mac.
2. Download `OpenGOC-<version>-macos.zip` from the [latest release](https://github.com/OpenGOC/opengoc/releases/latest), unzip it and drag `OpenGOC.app` to Applications.
3. The app is not notarized. The first time, right-click it, choose **Open**, then confirm **Open**.
4. Choose the copied game folder. OpenGOC remembers it.

If macOS still refuses to open it, or to change the folder later, see [OpenGOC for macOS](docs/platforms/macos.md).

---

## 5. Options, saves and mods

### Choosing the game from the command line

```text
game.exe --game-exe "<path-to-the-game-executable>" --game-dir "<path-to-install-folder>"
```

You can instead set `OPENGOC_GAME_EXE`, or put `game_exe = "<path>"` in `opengoc.toml` in the current folder. `--game-dir`, `OPENGOC_GAME_DIR` or `game_dir` give the install folder. If only a folder is given, OpenGOC uses its matching 32-bit executable; when there are several, it uses the one it can read the game's data from, and otherwise asks you to choose with `--game-exe`. No standard install location is searched.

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

To keep different games or versions separate, use **Save folder → Browse** in the Windows launcher. Choose a dedicated folder outside the original game folder. The game uses it for manual saves, autosaves, loading and the Hall of Fame. **Reset to default** switches back. Neither choice moves or deletes files.

On Linux, use `./opengoc.sh --save-dir "/path/to/folder"` or `./opengoc.sh --browse-save-dir` (requires Zenity). The launcher remembers the choice. Use `./opengoc.sh --reset-save-dir` to switch back.

By default, the Windows launcher runs the game from `%LOCALAPPDATA%\OpenGOC`. It reads saves from that folder's `Saved Games` and from your install's, but only writes to its own. If you start `game.exe` yourself, saves go in the current folder. In our tests the original game could load OpenGOC's saves, but keep backups.

### Mods and display

The download does not include mod support for now. Mods are only in builds made from the source with the `mods` feature, where a mods launcher and the in-game mod screen (Ctrl+M) manage the same profiles. Mods can change how the game plays, so use separate saves for them. See the [guide to mods](docs/player/mods.md) and [display and audio](docs/player/display-and-audio.md).

---

## 6. Troubleshooting and bug reports

- **Executable not found:** select the game's executable file itself, or the folder it is in.
- **Play is greyed out:** select an existing executable and, if asked, the OpenGOC program beside the launcher.
- **Could not save:** run OpenGOC from a folder you can write to.
- **A save or scenario is not listed:** check its name and that it is in a supported folder.

To report a bug, [fill in the bug report form](https://github.com/OpenGOC/opengoc/issues/new/choose) with the version (`game.exe --version`), the steps to reproduce it and the exact error message. If the game crashed, attach the log named in the message box. **Do not attach original game files, extracted assets or saves.**

---

## 7. Building the game

You need a stable Rust toolchain.

```sh
cargo run --release -p game -- --game-exe "/path/to/game-executable" --game-dir "/path/to/game-install"
```

`tools/package_linux.sh` builds a Linux package. More in [building and developing](docs/DEVELOPING.md).

---

## 8. Contributing

Bug reports and fixes are welcome. Please read the [contributing guide](CONTRIBUTING.md) first.

---

## 9. Licence and credits

OpenGOC is released under the [GPL-3.0-or-later](LICENSE) licence.

It is based on the Rust implementation of the engine written by **Evilfreud**. See [AUTHORS.md](AUTHORS.md) and [NOTICE](NOTICE).

More: [changelog](CHANGELOG.md) · [known differences](docs/player/known-differences.md) · [game rules](docs/player/game-rules.md) · [how to judge a front](docs/player/fronts.md) · [third-party notices](THIRD_PARTY.md)
