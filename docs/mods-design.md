# Mod layer design (OpenGOC Rust)

Status: design for **this** code base, in its own words. The owner's brief is the requirements; this
page fixes the Rust mapping and the exact insertion points. Everything behind a build switch; the
vanilla guarantee is a test obligation (§8), not an assumption. Counts, ids and addresses only.

## 1. Goals (owner decisions, restated)

1. The game stays 1:1 with the original by default. With no mod enabled, behaviour is identical to the
   engine without the layer.
2. A disabled mod costs nothing: never constructed, initialised, fed a snapshot or input, or called per
   frame; it cannot reach the world, saves, the clock or the random state.
3. The whole layer can be compiled out; the compiled-out build behaves identically to the layer built in
   and empty.
4. Mods are removable without editing engine core: a mod registers by id; deleting its registration and
   files removes it.
5. Overlays read, they do not write: an immutable, copied snapshot and a draw-only renderer. Anything
   that changes the game goes through the same command path a player click uses.
6. Mods never touch the original's random stream (a mod that needs randomness gets its own isolated
   stream — owner decision first).
7. Saves stay honest: the save format is not extended; mod settings are per-profile sidecar files in the
   user's config folder.
8. The original files and the game folder are never edited.
9. No game data in mods or the layer; mods read original assets at run time from the player's install.
10. The 1:1 UI layout is not edited to host the manager; the manager owns its own screen and hooks the
    main loop at the fewest points.

## 2. Crate layout

- **New crate `mods`** (member of the workspace, `crates/mods/`). No dependency on `game`, `sim`,
  `platform` or `formats`. It is the layer: profile, registry, manager, the overlay trait, the
  `WorldSnapshot` data type, the draw context trait, the input/request types, and the built-in mods.
  The `game` crate is the only bridge: it builds the snapshot and hands the two hooks in.
- **Cargo feature `mods` in the `game` crate** (off by default). When off, no mod code is linked: the
  hooks are compiled out and the game loop is unchanged. The `game` crate depends on `mods` only under
  the feature.
- `mods` has **no build feature** of its own; it is always compiled for `cargo test -p mods` and is
  dependency-light (std only).

```
crates/mods/
  src/lib.rs        // re-exports, feature-free
  src/profile.rs    // Profile, ModEntry, reader/writer, profile listing, tests
  src/registry.rs   // Registry, ModConstructor, ModInfo, SettingSpec, test mods
  src/manager.rs    // Manager: activation order, dispatch, profiles, settings, the screen state
  src/overlay.rs    // Mod trait, WorldSnapshot, ActorSnapshot, DrawContext, InputEvent, InputResult, Request
  src/minimap.rs    // built-in minimap mod (street view and City Plan)
  src/unitinfo.rs   // built-in unit-info mod (hovered / selected people and vehicles; carried fields only)
  src/economy.rs    // compact copied gang cash, income, territory and suspicion overview
  src/streetzoom.rs // built-in street-zoom mod (wheel, through the game's own zoom)
  src/palette.rs    // built-in command palette mod (Ctrl+P, F10 alias; existing commands only)
  src/bottomhud.rs  // optional selection band; the game docks its existing clock here
  src/manager_screen.rs // the Ctrl+M screen (drawn by the layer)
  tests/contract.rs // the manager contract (runs fast, no game needed)
```

`crates/game/src/mods_glue.rs` is the bridge (only compiled with the feature): it reads the profile,
owns the `mods::Manager`, builds the `WorldSnapshot` from `sim::world::World` + the street projection,
and offers `game` two entry points (input, draw) plus the Ctrl+M toggle. The API contract and version policy
are in [`docs/mods-api.md`](mods-api.md); `examples/hello-mod` is a standalone, no-game-files template.

## 3. Profiles and persistence

- A **profile** is a name plus an ordered list of `ModEntry { id, enabled, settings }`. `settings` is a
  per-id string-to-string map.
- The default profile is **`vanilla`**: empty list, no settings, no active mods.
- **Missing or invalid config falls back to `vanilla`, never to anything enabled.** A reader error, an
  unknown/duplicate mod id, duplicate section/key, malformed `enabled`, wrong type or oversized profile
  falls back as a whole. A bad value for a declared optional setting is dropped so that mod's declared
  default applies. Profile files are bounded to 64 KiB / 64 entries; names, keys and values are length-limited.
  Launcher settings likewise fall back to defaults on malformed, duplicate, wrong-type or oversized data.
- **Enabling a mod from `vanilla` creates (or renames to) a working profile `custom`**; the `vanilla`
  profile file is never written by the layer.
- **Reordering is explicit and stable**: order changes only via an explicit method on the manager; the
  activation order is the profile order.
- **Persistence location** (ordinary user config, not repo content, not game data):
  `%LOCALAPPDATA%/OpenGOC/mods/profiles/` on Windows,
  `$XDG_CONFIG_HOME/opengoc/mods/profiles/` else `$HOME/.config/opengoc/mods/profiles/` elsewhere.
  One file per profile, `<name>.toml`.
- **File format**: a hand-written, dependency-free ini/toml-like format (the repo has no external crates;
  the game's own `opengoc.toml` is parsed by hand in `edition.rs`, the same style):

  ```toml
  # mods profile "<name>"
  [minimap]
  enabled = true
  scale = 3

  [vanilla]        # an entry that is disabled, with settings that are ignored while disabled
  enabled = false
  ```

  Keys are `[id]` sections; the only reserved key is `enabled` (true/false); everything else in a
  section is a setting for that id. Order in the file is the profile order. A `# mods profile` header
  must match the safe file name; missing/mismatched headers are invalid (fall back). Mod ids are checked
  against the current static registry before activation.
- **Test override**: the reader/writer takes a base directory (or an explicit path). The production
  entry point passes the user's real config dir; unit tests and the manager contract pass a temp dir and
  **never touch the user's real configuration**. A process-local override of the selected profile exists
  for checks (`OPEN_GOC_MODS_DIR` / `OPEN_GOC_MODS_PROFILE`).
- **Profiles on the screen**: `profile::list(dir)` lists the `<name>.toml` files (names of letters, digits,
  `-` and `_` only; anything else is not a profile name) with `vanilla` first. The manager can switch,
  create (the next free `custom`, `custom2`, …) and reorder; a missing or invalid file falls back to
  `vanilla`, never to anything enabled. The `vanilla` baseline file is never written.
- **Per-mod settings**: a mod declares them in the registry (`SettingSpec { key, label, values }`, the
  first value the default) and reads its profile entry's map in `Mod::init`. The Ctrl+M screen's mods pane
  shows each mod's settings rows under it; Left / Right cycle a value through the declared set, the manager
  writes it to the profile entry (creating `custom` out of `vanilla` first) and re-initialises the mods.
  An unknown value in a file is not guessed: `SettingSpec::resolve` returns the declared default.

## 4. Registry and manager

- The **registry** is a static list keyed by a stable unique id, each entry a `ModConstructor`
  (a `fn() -> Box<dyn Mod>`) and display metadata (`label`, `description`). The game registers built-ins;
  a host may also explicitly link/register third-party Rust crates (see `docs/mods-api.md`). No scripting,
  dynamic libraries or runtime discovery.
- The **manager** holds the current `Profile` and the resolved list of **enabled** mods, in profile
  order. Only enabled mods are constructed and initialised. A missing id in a profile is reported (a
  warning the manager screen shows) and skipped.
- Dispatch: one input pass over enabled mods in stable registry order (the first consumer wins), and one
  `draw(&mut DrawContext, &WorldSnapshot)` pass in profile order after the regular game UI and before
  presentation. Reordering changes overlay stacking, not which mod wins a conflicting input.
- A mod that is not in the enabled list is never constructed, initialised, sent input, or drawn (the
  contract test asserts this).

## 5. The overlay API

- **`WorldSnapshot`** is a plain copied struct built only when at least one mod is enabled:

  ```rust
  pub struct WorldSnapshot {
      pub week: u32,
      pub view: ViewKind,              // Street | Rooftop | Plan | Organiser | None
      pub player_gang: u8,
      pub selected_ids: Vec<u32>,      // the street view's click-selection (sim object ids)
      pub hover_id: Option<u32>,       // the actor under the cursor (sim object id, the street hit test)
      pub street: Option<StreetCam>,   // street camera when ViewKind::Street
      pub plan: Option<PlanCam>,       // City Plan camera when ViewKind::Plan (see §6)
      pub actors: Vec<ActorSnapshot>,
      pub tiles: TileGrid,             // copied display-safe map fields (see §6)
      pub weapon_labels: Option<Arc<Vec<Option<String>>>>, // the install's own weapon names, by kind
      pub economy: Option<EconomySnapshot>, // copied player-gang cash, weekly income, territory and suspicion
  }
  ```

  `ActorSnapshot` mirrors `street::Drawable` (docs/mods-person-data.md §1) — position, kind/class,
  facing, frame, action, animation, life bits, the game id, the sim object id (`obj_id`, the key the
  street view's selection and hit test use), `f84`, `seen`, order marker, marker-passenger id, height,
  `is_vehicle`, the hood's weapon, his head goal kind (`goal_kind`) and — while a close fight is at that
  head — the fight health and stance (`fight_health`, `fight_stance`; docs/mods-person-data.md §5). No
  references into mutable sim state; no save, sim or random access.

  Selection and hover are copied, not invented: `selected_ids` is the street view's own click selection and
  each selected hood's `flags` carries the same `0x1F000` bits (`mods::is_selected`); `hover_id` is what the
  street view's person hit test finds under the cursor. The mods read them; the API has no setter for
  either (docs/mods-person-data.md §2).

  `weapon_labels` is the one install read: the labels are indexed by the hood's weapon kind, built once by
  the `game` crate from the player's own table text at run time (the comment above the row the sim's gun
  mapping uses), and `WorldSnapshot::weapon_label(kind)` falls back to the layer's own wording ("weapon
  #n", or "no weapon" for 0) when the install's text is absent or does not name that kind. Nothing from
  the install enters the repo (docs/mods-person-data.md §4).

  `EconomySnapshot` is optional and is copied only when Gang overview is enabled: signed cash, this week's legal
  + illegal + other income, the number of set blocks in the gang's territory grid, and gang suspicion (`+0x7C`,
  labelled heat). The label is explicit: this is FBI suspicion, not an invented or inferred police-response measure.
  The opt-in **Gang overview** draws these values in street and City Plan views and has no input or write path.
- **`DrawContext`** is a draw-only trait the layer implements over the game's 32-bit frame buffer:
  `fill`, `rect`, `text`, `text_width` (and the primitives those need). No texture or asset access to the
  game folder. The game passes `&mut Frame` + `&Art` (for glyphs and palette) into the context.
- **`InputEvent`** is an immutable event: a key with its modifier bits, a click at a frame point with the
  button, or a mouse-wheel turn with its delta (a per-frame "no event" pass is not made — input is
  edge-triggered like the rest of the loop). A wheel turn reaches a mod only when it declares
  `Mod::wants_wheel`; the Fan edition's own street zoom keeps the wheel to itself, so the two never run
  together.
- A mod answers with **`InputResult { consumed, request }`**: whether it took the event (the game loop must
  not also process it) and at most one **`Request`**, an enum limited to **existing** commands: `FitView`,
  `ZoomIn`, `ZoomOut`, `OpenOrders`, `OpenGang`, `BeginWeek`, `Confirm`, `Cancel`, `Back`. The app
  validates and dispatches a request through the ordinary command path (the same keys or buttons a player
  uses), never a new order type or a bypass of selection / target validation; a request the current view
  cannot take does nothing. A mod that is showing an overlay declares `Mod::is_modal`, and the game then
  swallows clicks and characters while it is open.

## 6. The snapshot and map data (for the minimap)

The actor projection does not carry building / street layout, which the minimap needs. So the snapshot
carries a copied, display-safe **`TileGrid`**: `{ w, h, kind: Vec<u8>, street_kind: Vec<u8> }`, copied
from `sim::map::Map` (`Map::tiles_w`, `tiles_h`, `Tile.kind`, `Tile.street_kind`) — the same in-memory
grid the street drawing already uses. The classification of a tile (street / building / other) is
exactly the street drawing's own rule in `street::tile_items` (kind 0 with street_kind < 0x38 = street;
kind 0 or 1..=13 = building; else other). This is copied structural map data, not game assets or table
values; the minimap draws only dimmed tile blocks plus the carried actor positions and gang colours.

**The second minimap view: the City Plan.** It reads the plan's own camera, copied into
`WorldSnapshot::plan` (`PlanCam { centre_tile, view_tiles }`) from the plan view's scroll rectangle
(`plan::View`: `sx`, `sy`, `w`, `h`): a 5-tile block is `plan::BLOCK` = 32 plan pixels, so a plan pixel is
1/6.4 of a tile and `tile = plan pixel * 5 / 32`. The minimap draws the same tile window (its own pixels
per tile, `scale`) centred there, and outlines the plan's visible rectangle from `view_tiles`. Actors:
the same street projection the snapshot already carries (the view is only a camera; the plan is not
drawn from `plan::markers`, which is not carried). What the plan view does **not** add: block
boundaries, block types, overlays, or the plan's own dots — the second view is tiles, camera and actors
only. On the street view the panel also draws vehicles (blue), hoods (gang colours) and other people
(dim); projectiles, bird flocks and marker effects get no dot (their dots made the map unreadable). Another
gang's people and men for hire get no dot inside a building: it would show a headquarters the player has not found.

## 7. The hooks and the Ctrl+M screen (exact points in `crates/game/src/main.rs`)

The layer touches the game loop at **five** points, all behind the feature:

1. **Key hook** — in `main`, inside the `while win.is_open()` loop's event `match`, as the first key
   branch (before the existing key handlers): `mods_glue::key(k)`. The open manager screen owns the key
   first; `Ctrl+M` (VK 0x4D with the Ctrl bit) toggles it; otherwise the key goes to enabled mods in
   stable registry order and the first one that consumes it wins. Profile order controls drawing only. The manager screen is drawn by the layer, not by
   the 1:1 UI code.
2. **Click / character guard** — the loop's `Event::Click` / `Event::Char` branches are swallowed when
   `mods_glue::blocks_input()` (the manager screen, or a modal mod overlay such as the palette). Mods do
   not receive clicks in this slice.
3. **Wheel hook** — the `Event::Wheel` branch keeps the Fan edition's own street zoom; when the edition
   is not Fan and the pointer is over the street view's map, the turn goes to `mods_glue::wheel`. The
   platform is asked for wheel events only in the Fan edition or when an enabled mod wants them
   (`mods_glue::wants_wheel`), so a vanilla Legacy run reads no wheel, as the original.
4. **Post-frame draw hook** — immediately after `render(&mut frame, &art, &s, &mut ui, &marks)` (and the
   same call in the headless `--png` paths) and before the cursor / `org_view` / `win.present_px(...)`
   sequence, `mods_glue::draw(..., last_mouse)` builds the snapshot (only when a mod is enabled), draws
   each enabled mod and then the manager screen. The manager screen is **not a gameplay mod** (not in the
   registry, does not count as "a mod enabled").
5. **Command dispatch** — after the frame's events, `dispatch_mod_requests` drains
   `mods_glue::take_request()` and runs each request through the existing path: zoom about the pointer
   through `street_ui::Street::zoom_at` (the Fan wheel's own code, without writing the stored display
   value), the order column through `Orders::col::open_at` / `refresh`, Begin Week through
   `organiser::Click::HitTheStreets`, confirm / cancel through the app's Enter / Esc.

**Snapshot source** — `mods_glue` builds `WorldSnapshot` from `&s.world` and `&ui`: the current view
(`ui.in_street` / `ui.roof` / `ui.organiser`), the street camera (centre tile + zoom quarters from
`street_ui::Street`), the street hover (the street view's own person hit test at the last mouse point),
the plan camera, the actor list (from `street::objects_by_tile` / `Objects::all`, the same projection the
street view draws), `TileGrid` (from `sim::map::Map`) and the install's weapon labels (read once).

When no mod is enabled, `mods_glue::draw` returns immediately and builds **no snapshot** and makes **no
calls**; `mods_glue::key` / `wheel` / `wants_wheel` return false without a mod that takes them. The manager
screen (open via Ctrl+M) is the one thing the layer draws with no enabled mod, and it draws only from the
registry and the profile, not the world.

## 8. The vanilla guarantee check

A focused tool, `tools/check_mod_vanilla.py` (not part of a full test run), runs one played week
headless and requires identical results across three configurations:

- (a) the layer compiled out (no `--features mods`),
- (b) the layer built in with the empty `vanilla` profile,
- (c) the layer built in with every built-in mod enabled (minimap, unit info, street zoom, command
  palette and bottom HUD; none of them changes the simulation without input).

Compared, per played week: the week number, the save-file hash (the world dump), the tick count and
`--play-weeks`'s printed final random seed. The seed is the CRT LCG state, which advances one step per
draw, so an equal final seed means the same number and order of random draws. The wall-clock / cycle
fields are not compared (timing noise). The tool also runs the manager contract test on every
invocation. The feature build goes to `target-mods/` so the normal build is not disturbed.

Measured 2026-11-25, **second run after the owner's play-test round** (release, one played week on a copied
save of the owner's install, `--game-dir`) — all three configurations identical, so the layer still changes
nothing; the world dump differs from the earlier row because `main` gained other lanes' simulation changes
between the two runs:

| Configuration | week | world-dump hash | ticks | final seed |
|---|---|---|---|---|
| (a) compiled out | 11 | `e0b86dc11edbce4b` | 2400 | `0x6814aa5a` |
| (b) built in, empty `vanilla` | 11 | `e0b86dc11edbce4b` | 2400 | `0x6814aa5a` |
| (c) built in, all four built-in mods enabled | 11 | `e0b86dc11edbce4b` | 2400 | `0x6814aa5a` |

Earlier rows (same command; the other lanes' simulation changes moved the hash):

| Configuration | week | world-dump hash | ticks | final seed |
|---|---|---|---|---|
| (a) compiled out | 11 | `9f74659b2eea3e16` | 2400 | `0x6814aa5a` |
| (b) built in, empty `vanilla` | 11 | `9f74659b2eea3e16` | 2400 | `0x6814aa5a` |
| (c) built in, all four built-in mods enabled | 11 | `9f74659b2eea3e16` | 2400 | `0x6814aa5a` |

Command: `python tools/check_mod_vanilla.py --game-dir <install> --save <copy>` (it builds (a) in
`target/` and (b)/(c) in `target-mods/` and runs the manager contract first). All three identical. The
negative control (`--negative --save A --save-b B`, two different copies) reports a mismatch — week 11 vs
10, hash `9f74…` vs `7863…`, seed `0x6814…` vs `0xea8b…` — so the comparison is not vacuous.

An earlier row (2026-11-24, another save, minimap + unit info only) measured week 1, hash
`6887cecda7661b5a`, ticks 2400, seed `0xd32d911e` for all three configurations.

A frame-level check adds: the feature build with the empty `vanilla` profile writes a byte-identical PNG
to the compiled-out build (`--png --view street`), and with all four mods enabled the only differing
pixels are the minimap panel — 16 384 pixels, bounding box x 7..134, y 7..134 at `scale` 2.

## 9. Answered / still open

1. **Minimap tile meaning** (answered): the copied `Tile.kind` / `street_kind` and the street drawing's own
   classification are the minimap's ground truth; the City Plan view adds the copied plan camera (§6). The
   plan's block data and overlays are still not carried, and the second view does not show them.
2. **Settings convention** (answered): per-profile `[id]` sections, not the game's `opengoc.toml`; a mod
   declares its settings in the registry and reads them in `Mod::init` (§3).
3. **Random for mods**: still none. A mod that wants randomness needs an isolated stream after an owner
   decision (not implemented).
4. **Unit info, health** (answered): there is no persistent per-person health; the only health the original
   keeps is a close fight's, in the fight goal's `+0x10` bits 10..13 (0..15, created at 15), and the mod shows
   it as `health n / 15` while a fight is at the hood's head, `not in a fight` otherwise
   (docs/mods-person-data.md §5, measured in the emulator). The weapon is decoded, carried, and labelled from
   the install's own table text (docs/mods-person-data.md §4).
5. **Drop-in plug-ins**: out of scope (built-in only); a stable interface and a licensing decision come
   first.
6. **Palette commands**: the palette only lists commands whose path exists today. `OpenGang` and `Back` are
   in the `Request` enum but no palette entry uses them (no such existing command); they do nothing.
7. **Skip street phase** (not added): the main loop's `render` is not a draw-only phase that can safely be
   skipped. On the street path it refreshes the actor projection used for hits and mod snapshots, advances
   rooftop/balloon presentation state, synchronises overlays and refreshes order controls; the game has no
   separate presentation-update call to run in its place. Skipping it can therefore change input-visible state,
   while trying to run extra ticks would change the number/timing of simulation updates. A safe fast-forward needs
   a refactor that splits these updates from rasterization, followed by same-tick/save/seed comparisons; until then
   there is no skip control.

## 10. How to try it

**Start with the launcher** (docs/mods-launcher.md): `launcher.exe` is the mod manager app — pick and
order the mods, choose a profile, set each mod's settings, point at the player's own install and start the
game with those mods or vanilla, without cargo and without touching the game folder.

```text
cargo build --release -p launcher
set CARGO_TARGET_DIR=target-mods
cargo build --release -p game --features mods
tools\make_mod_bundle.ps1 -Out <a folder outside the repo>    # launcher.exe + game.exe + README.txt
```

Run `launcher.exe` from that folder: it finds `game.exe` next to itself, reads that program's own answer
line (`mods-supported: yes` / `no` — the line `game.exe --mods-supported` prints; the program is never run
to check it, docs/decisions/mods.md D21), and starts it with `--game-dir <folder>` and the profile name in
`OPEN_GOC_MODS_PROFILE`. Profiles and the launcher's settings live under `%LOCALAPPDATA%\OpenGOC`
(`mods\profiles`, `launcher\settings.ini`); `vanilla` is never written. Steps, the full checks and what was
not run: docs/mods-launcher.md §1–§6.

**The same thing in game (Ctrl+M)** — the layer's own screen, unchanged by the launcher, and the way to
change a profile while playing:

Build (one command, release, into `target-mods` so the normal build is not disturbed):

```text
set CARGO_TARGET_DIR=target-mods
cargo build --release -p game --features mods
```

Run it from a folder outside the repo, with the player's own install and one of the player's saves:

```text
<repo>\target-mods\release\game.exe --game-dir "<install>" --save "<save name>"
```

- **Ctrl+M** opens the manager screen. Two panes (**Tab** switches): *Profiles* (Up / Down, **Enter**
  switches, **N** creates the next free `custom…` profile) and *Mods* (Up / Down, **Enter** / Space toggles
  a mod, **<** / **>** cycles the setting row under the cursor, **PgUp / PgDn** moves an entry earlier or
  later in the activation order); **Esc** or Ctrl+M closes. The registered mods are **Minimap** (street
  view and City Plan), **Unit info**, **Gang overview**, **Street zoom**, **Command palette** and **Bottom HUD**; all six start disabled.
- **Unit info** (street view): hover a person or vehicle with the street view's own person/vehicle hit test;
  selected people and vehicles are listed too. Hoods retain the install-labelled weapon and fight-only state. Other people
  and vehicles display only copied fields: id, class, tile position and facing; a vehicle also shows its
  train flag and rider id when those are carried. No names, health outside fights or inferred meanings are
  added. The overlay cannot issue commands or mutate selection.
- **Minimap**: a panel at the **bottom left** by default (`corner`, default `bl`; `br`, `tl`, `tr`), clear of
  the toolbar at the top and the clock at the bottom right, with `scale` pixels per tile (1–4; the default
  is 2) and a `size` setting (`small`, **`medium`**, `large`). It is **moved like the clock panel**: a left
  press on the panel grabs it, the mouse carries it while the button is held (clamped to the frame), and the
  release ends the drag; the press, the moves and the release are consumed, so a drag never selects or gives
  an order under the panel. The place is remembered per profile (the mod writes `x` / `y` into its own
  profile section through the new `Mod::settings_writes` → the manager persists them) and clamped to the
  frame when read back. A press and release without a move is a click: the street view's camera is centred
  on the map tile under that point through the view's own `centre_on_tile` (a pure view change, request
  `Recentre`). In both Street and City Plan it outlines the visible viewport; the City Plan uses its own
  visible rectangle, and both views show the copied tiles and actors.
- **Street zoom** (off by default): once enabled, the mouse wheel zooms the street view about the pointer
  **out to 0.25x as well as in to 3x** (steps 0.25, 0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 2.5, 3), and the keys
  `+` / `-` step and `Home` resets while the street view is shown (one step a press; Ctrl and auto-repeat are
  left to the game, so the clock's own `+` / `-` keys keep working whenever the street view is not shown).
  Wheel and keyboard zoom anchor under the pointer when it is over the street; keyboard zoom falls back to
  the street viewport centre otherwise. The mod profile remembers the last zoom, without writing the game's
  global display setting. Its `fractional zoom scaling` setting defaults to **smooth** (the existing display
  default): at fractional magnifications above 1x, smooth uses the edge-aware sprite scaler and sharp repeats
  the source pixels. Integer magnifications and the existing area-filtered zoom-out are unchanged.
  Below 1x the street is drawn into a larger virtual frame (0.5x: twice as wide and high) and scaled down to
  the window with a box / area filter, through the same client↔frame map the hit tests use, so a click still
  picks what is drawn under it; the minimap, the popups and the toolbar / clock are not scaled. The original
  rules edition has no zoom of its own, so with this mod off nothing changes; the Fan edition keeps its own
  F9 / wheel and the mod does nothing there. Measured draw time per frame at 800x600: 1x 1.8 ms, 0.75x
  1.6 ms, 0.5x 2.8 ms, 0.25x 15.3 ms (earlier measurements on a different view).
  On a later copied save, 0.25x took about 34 ms before optimization, exceeding the 30 ms target.
  **0.25x remains in the normal wheel and `-` sequence**; an attempt to make it opt-in was reverted.
  Instead the renderer avoids an otherwise 28 MB per-frame owner table below 1x (a click reconstructs
  ownership at that pixel), reduces work in the box filter and uses two workers for 0.25x. The
  client-to-screen hit-test map is refreshed after camera movement. At 800x600, 10 scrolling frames
  averaged **13.17 ms/frame** in a final repeat (an earlier repeat was 10.51 ms); at 1024x768,
  **18.85 ms/frame** (earlier 18.05 ms). The final 800x600 screenshot's
  SHA-256 is unchanged from before the optimization. This isolates drawing, not live sim time;
  slower machines may still exceed the budget.
- **Bottom HUD** (off by default): a **100-pixel** warm beige band in Street and City Plan, equal
  to the original clock's bottom-right reserved space. The real clock (88-pixel artwork) keeps its
  hands, time and speed controls; disabling the mod restores its old position. No horizontal divider
  crosses the panel. The map remains behind this opaque band, with HUD hits consumed before street
  selection; changing the internal street/plan canvas size is unnecessary and would disturb click
  projection at each zoom. The smaller band returns 60 vertical pixels of visible street to the user.
  Selected characters show their name, the original live status line, weapon, tile and fight-only
  health plus a compact **72×76 live street preview**. Businesses show the install name and real
  status. The three original tagged-person order controls (**Cancel order**, **Wait/Continue**,
  **Exit vehicle**) are now direct, labelled HUD buttons: disabled states come from the original
  window, and presses revalidate against the live world before sending its existing order messages.
  A separate **Open original window** button retains its full view toggle, centring and ability
  panel; business actions remain in the original business window under a clearly labelled button.
  The street's original Kill / Assault / Tail / Go to / Flee / Cancel sprites also dock here with
  unchanged states, tooltips and `press_column` dispatch; target selection stays on the map. Follow
  remains camera-only, eased and bounded; it stops on deselection/death, disabling the HUD or
  loading a new world. The minimap/unit info avoid the band, and only the enabled minimap copies
  the expensive tile grid. At 0.25× with a selected person on a copied save (10 scrolling frames),
  HUD+zoom drew in 10.70 ms/frame at 800×600; all five mods drew in 18.38 ms/frame at 1024×768
  (headless draw-only, no live simulation/presenter; not a guaranteed in-game frame rate).
- **Gang overview** (off by default): in Street and City Plan, a compact read-only panel shows the player's copied
  gang cash, current-week legal + illegal + other income, claimed territory blocks and gang FBI suspicion
  (labelled heat). It shows the exact fields the loaded world carries; it does not estimate income or police response.
- **Command palette** (off by default): **Ctrl+P** opens it (**F10** remains an alias); Up / Down choose,
  Enter runs, Esc closes. It lists only commands the current view can take: fit view (street zoom 1x), zoom in / out, open orders (with
  hoods selected or hovered), Begin Week (in the organiser), Confirm, Cancel. Each runs through the game's
  ordinary command path.
- Enabling a mod (or changing a setting) from the default `vanilla` profile creates the working profile
  **`custom`**. Its file is written to `%LOCALAPPDATA%\OpenGOC\mods\profiles\custom.toml` (or
  `$XDG_CONFIG_HOME/opengoc/mods/profiles/custom.toml`). The `vanilla` baseline is never written.
- To go back to vanilla: reopen Ctrl+M and disable every mod (the profile stays `custom` with nothing
  enabled), or delete the `custom.toml` file and restart (missing config falls back to `vanilla`).
- A disabled mod costs nothing and never runs; the vanilla guarantee check (§8) proves the game plays
  identically with the layer compiled out, built in and empty, and built in with every built-in mod
  enabled.

**In this order** (the quickest way to see everything, five minutes):

1. Start the game. Press **Ctrl+M**: the manager opens on the **Mods** pane; **Tab** reaches the *Profiles*
   pane (`vanilla` is the baseline, nothing enabled). Press **Tab** back.
2. **Enter** on *Minimap*: the profile becomes `custom` and a panel appears in the street view's **bottom
   left** corner (clear of the toolbar and the clock). Close the manager and **drag the panel** with the left
   button: it follows the mouse, a drag never gives an order, and the place is remembered for that profile
   (reopen the game and it is where you left it). **Click** the panel (press and release without moving): the
   street view is centred on the map tile under the click. **Down** to *Minimap*'s `pixels per tile` row and
   press **>** a couple of times: the panel grows; **Down** to `panel size` and press **>** (`small` /
   `medium` / `large`); **Down** to `panel corner` and press **>**: it moves to another corner
   (`bl` / `br` / `tl` / `tr`) when it has not been dragged.
3. **Down** to *Unit info*, **Enter**: then close the manager (**Esc**) and hover a person or a vehicle in
   the street view. The overlay shows the id and carried class/position/facing; a vehicle may also show its
   train/rider fields. Hover a hood to see the install-labelled weapon and, only during a close fight, its
   carried health and order kind. Click-select a person where the original selection accepts it; the overlay
   remains read-only and shows no invented name or off-fight health.
4. **Down** to *Gang overview*, **Enter**: close the manager and check the compact panel's cash, weekly income,
   territory-block count and heat (gang suspicion); compare these with the values the current world already carries.
5. **Down** to *Street zoom*, **Enter**: turn the **mouse wheel** over the street view — the view zooms about
   the pointer, in to 3x and **out to 0.25x** (0.75 / 0.5 / 0.25 show more and more of the city); `+` / `-`
   step and `Home` resets to 1x while the street view is shown. The wheel works in the other direction at
   every step (a fast multi-notch turn no longer eats the next one).
6. **Down** to *Command palette*, **Enter**: **Ctrl+P** opens the list (**F10** also works); **Up/Down** choose *Fit view* (street
   zoom 1x), *Zoom in / out*, *Open orders* (with a hood selected or hovered), *Begin Week* (in the organiser),
   *Confirm*, *Cancel*; **Enter** runs the highlighted one, **Esc** closes.
7. **Down** to *Bottom HUD*, **Enter**, then **Esc**: the weekly clock docks at the right of the
   bottom band. Select a gangster or business on the street/City Plan; its details appear there.
   A compact live street preview, status and the original Street Order icons appear there. Your
   own hood's available **Cancel order**, **Wait / Continue** and **Exit vehicle** controls are
   directly in the HUD; grey ones are unavailable. **Open original window** keeps the full popup,
   its view toggle, centring and abilities available without making it the primary action surface.
   For a living gangster, **Follow** tracks him smoothly; **Stop follow** turns this off.
   Disabling this mod restores the clock, floating order menu and ordinary street popups.
   The minimap shifts above the band.
8. **Ctrl+M** again shows the settings rows under each mod; **Left / Right** change them, **PgUp / PgDn** move
   a mod earlier or later in the activation order, **N** (on the *Profiles* pane) creates a new profile.
   Every change is saved to the profile file, and a disabled mod never runs.
