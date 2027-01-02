# Play OpenGOC without an original install

> **In progress, not released.** Independent mode is still being built. It is not in the downloads, only in builds made from the source, and cities, rules and saves may change between versions.

Independent mode uses a city, people, rules, pictures and words made for this project. You do not need an original game directory, program or save. It is a work in progress, not a copy of the original campaign.

## First start

Use a source checkout, stable Rust with Cargo, Python 3.10 or newer, and **Blender 5.2 or newer**. Every build needs Blender, the quick one too: the interface pictures are partly rendered with it. Open a terminal in the top folder of the checkout. On Windows, run:

```powershell
python -m pip install Pillow numpy
cargo build --release -p game
python tools/independent.py ../my-city --game target/release/game.exe --new
```

On Ubuntu, follow the [Ubuntu steps](#ubuntu) below. Use a **new folder** in place of `../my-city` if that name is already taken. The last command checks for Blender, draws the interface, creates the game data and artwork, and starts a single-player city. Drawing takes about ten minutes. This quick build renders the interface only and uses simple stand-ins for people, vehicles and buildings. If `blender` is not on your command path, add `--blender` and the quoted path to the Blender program.

To play again without rebuilding, use:

```powershell
python tools/independent.py ../my-city --play --game target/release/game.exe --new
```

Leave off `--new` for the main menu, including loading your own saves. Use this command rather than the normal launcher, which expects an installation. The script does not change your system settings. On Windows your saves go under `Saved Games` in the output folder; on Linux they go under `~/.local/share/opengoc/Saved Games`. Keep backups and use separate save slots for independent games.

## Ubuntu

Checked on a fresh Ubuntu 24.04 under WSL on 2026-12-20, not yet on a laptop. Open a terminal (Ctrl+Alt+T) and run these one block at a time. `sudo` asks for your password.

1. System packages. `build-essential` is the C linker Rust needs. `python3-venv` makes a private Python folder. The `lib…` packages are what Blender and the game window load; a normal desktop Ubuntu already has them, and listing them does no harm.

   ```sh
   sudo apt update
   sudo apt install git curl xz-utils build-essential python3-venv \
       libsm6 libice6 libopengl0 libxt6 libxi6 libxxf86vm1 libxrender1 libxkbcommon0 libxkbcommon-x11-0 libpulse0
   ```

2. Rust. Press Enter for the default install, then load it into this terminal:

   ```sh
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   . "$HOME/.cargo/env"
   ```

3. Blender 5.2 from blender.org (Ubuntu's own package is older). This unpacks it into `~/blender-5.2` and makes `blender` a command:

   ```sh
   curl -L -o /tmp/blender.tar.xz https://download.blender.org/release/Blender5.2/blender-5.2.3-linux-x64.tar.xz
   mkdir -p ~/blender-5.2 ~/.local/bin
   tar -xJf /tmp/blender.tar.xz -C ~/blender-5.2 --strip-components=1
   ln -sf ~/blender-5.2/blender ~/.local/bin/blender
   export PATH="$HOME/.local/bin:$PATH"
   blender -b --version
   ```

   The last line should print `Blender 5.2.3`. After you next log in, Ubuntu puts `~/.local/bin` on the path by itself; until then, run the `export` line again in each new terminal.

4. The source, a Python folder for the drawing tools, and the game program. Use the clone address you were given. The build takes a few minutes.

   ```sh
   cd ~
   git clone <repository address> opengoc
   cd opengoc
   python3 -m venv ~/opengoc-venv
   . ~/opengoc-venv/bin/activate
   python -m pip install Pillow numpy
   cargo build --release -p game
   ```

5. First start: build the pack (about ten minutes) and open a new city.

   ```sh
   python tools/independent.py ../my-city --game target/release/game --new
   ```

   For sound effects, add `--sound` and use a new folder: `python tools/independent.py ../my-city-sound --sound --game target/release/game --new`. A build with sound starts with sound; one without starts muted.

6. Play again later, in a new terminal:

   ```sh
   cd ~/opengoc
   . ~/opengoc-venv/bin/activate
   python tools/independent.py ../my-city --play --game target/release/game
   ```

   Add `--new` to skip the menu. Saves are in `~/.local/share/opengoc/Saved Games`.

If something is missing, the script says what to install: no Blender, an old Blender, a missing system library, no game program (run `cargo build --release -p game`; on Linux it has no `.exe`), or a `--play` folder without a finished build. A game that cannot open its window names the missing library and the `apt` package.

## Full artwork

For rendered people, vehicles, buildings, damage, overhead views, portraits and pointers, add `--full`. Use a fresh output folder. This is a much longer build.

```powershell
python tools/independent.py ../full-city --full --game target/release/game.exe --new
```

Omit `--game target/release/game.exe --new` to build only. The playable files are in `full-city/pack`; the other picture folders are intermediate artwork. Use `--play` with `../full-city` next time. `--full` and `--sound` can be combined. If generation fails, fix the reported problem and try a fresh folder. Do not point the generator at a save folder or installation.

### Manual setup

For a quick build without the helper, run these in order with a new destination. Pass `--blender` with the Blender path to the first command if `blender` is not on your path. For full artwork, instead follow the [art build instructions](../art-pack-guide.md#try-it) through the art pack command, then run the last line below on that same pack. Do not use private font or traffic measurements.

```sh
python tools/ui_art/render.py ../my-city/ui
python tools/make_art_pack.py ../my-city/pack --ui-pngs ../my-city/ui
python tools/make_data_pack.py ../my-city/pack
```

To start manually, set `OPENGOC_ASSET_PACK` to the absolute path of the **pack** folder and `OPENGOC_ASSET_MODE` to `independent` in your terminal. Leave the game directory, executable and install allowance settings unset. Run the OpenGOC game executable with `--mute` for the menu or add `--new "Dockside Dues"` for the city. No list of exceptions is needed. A message about “mixed” street names refers to the custom data, not to a missing installation. If a required file is missing, rebuild both art and data from the same checkout.

## Choose a city

Use a pack built with this version. **New Game > Game Options > Scenarios** lists seven fixed starts.
Select a title to read its description, then load it. The helper's `--new` shortcut still starts Dockside Dues.

| City | Seed | Opening |
| --- | ---: | --- |
| Dockside Dues | 8596 | Six hoods, one business and $6,000. All three rivals start at peace with you. |
| Last Train to Cinder | 19492 | An inland railway town. Two businesses, $3,400, a weak economy and passive rivals. |
| The Gilt Mile | 5458 | A boom, ten businesses and $9,700 for each gang. Rivals are aggressive. |
| Ten at the Table | 4499 | Ten hoods share one business and $5,200. Rival temperaments are random. |
| Stillwater Bend | 15907 | A river and bridges, no railway. The same starting resources as Dockside Dues. |
| Long Acre | 5853 | Strong trade, five businesses, $8,600 and passive rivals. |
| Ashbelt | 3506 | Weak trade, three businesses, $4,500 and aggressive rivals. |

### Random cities and sharing

All independent cities measure 40 by 32 blocks. For a random city, leave **City seed** blank on
**New Game**. In **Game Options**, choose the economy, opponents, money, hoods and businesses,
then press **OK** and **Start Game**.

The game tries up to twelve random seeds. It checks for four separate headquarters, walking access to
populated blocks and nearby businesses to expand into. If none pass, try again or pick a scenario.

To share a city, open **Options > Objectives** in the organiser. Note the **city seed**.
Share it, your Game Options and Game Rules, and the version of the pack. To replay, choose the same
settings and type the number on **New Game** before starting. Use digits only (0 to 4294967295).
A typed seed gets one check: if it fails, the game tells you rather than substituting a different city.
A seed starts the city from scratch; load a save to continue a game in progress.

## What to expect

- Single-player scenarios and random cities, the organiser, city view, rival gangs, weekly play, saving and loading. Try `--res 640` or `--res 800` when starting the game manually.
- The pack has its own economy and encounter rules. Outcomes can differ from an installed game. Do not rely on exchanging saves between modes.
- Without `--sound` the helper starts muted (placeholder sounds only). `--sound` adds the project's own sound effects ([credits](../art-pack-guide.md#audio-credits-and-use)). Independent mode has no music, so the CD player and music volume controls are unavailable. No voices, narrated slides, videos or playable tutorials. Hover hints are the project's own short names for each control; the help window shows only OpenGOC's longer notes, so some controls have no help text. Rankings start with project defaults if you have no local scores.
- The interface and art are still being refined. Some pictures are placeholders even with the full build. Not every menu, control or longer game has been tested.
