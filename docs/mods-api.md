# Third-party mods API

This document defines the public Rust API exposed by the repository's `mods` crate. It is a compile-time interface for mods linked into a game build; it is **not** a binary plug-in or scripting interface.

## Versioning

`mods::MOD_API_VERSION` is the API's major compatibility number. It is currently **3**. A mod is built against the exact `mods` crate source/version used by its host. Since both are linked Rust code, there is no separate runtime ABI negotiation.

- Within an API major, existing public names, field meanings, event semantics, request validation and profile meanings are kept compatible. New optional snapshot data, draw primitives or requests may be added.
- API v2 made `Manager::is_modal` and `Manager::wants_wheel` take `&mut self`; they catch a panicking mod callback and retire that instance safely. Update an immutable manager binding to `mut` before calling either method.
- API v3 makes `Manager::panels` take `&mut self` so a panic from `Mod::panel` can be caught and that mod retired safely. Update an immutable manager binding to `mut` before calling it.
- Consumers should avoid exhaustive matches on public enums and avoid constructing large snapshot records field-by-field. Read snapshot fields, use `WorldSnapshot::default()` in tests, and include wildcard arms in enum matches so additive extensions are easier to adopt.
- Removing or renaming public items, changing a field's meaning/type, or changing existing event/request behavior incompatibly requires incrementing `MOD_API_VERSION` and updating this document with a migration note.
- The API version is not an assurance that every historical commit can link against every later one. Build the mod against the same checkout or a deliberate compatible revision; keep the API constant assertion and host integration test.

The project's development rules and license still apply. An API version does not grant permission to distribute game-derived data.

## Capability boundary

A mod is constructed only when enabled in a profile. Its game-facing inputs are its copied profile settings, immutable `WorldSnapshot` values, edge-triggered `InputEvent`s and additive host lifecycle events. It can draw through `DrawContext` and request only host-defined operations. The `mods` crate has no dependency on `game`, `sim`, `formats`, `platform`, save code, clock or random state.

This is an API boundary, **not a Rust sandbox**: a linked third-party Rust crate executes in the game's process and can use ordinary Rust/OS capabilities available to that process. The API itself does not provide a file, asset or simulation handle. Review third-party source before linking it.

## What a mod can read

### Profile settings

`Mod::init(&Settings)` receives only that mod id's string-to-string settings map. A registered `SettingSpec` can declare finite values and a default for the in-game manager. A mod may return its own `(key, value)` pairs from `settings_writes`; the manager persists them to that mod's profile entry and reinitializes enabled mods. The manager screen offers only declared choices, while a mod may use implementation-owned keys (such as a dragged panel's pixel position). Do not read or write profile files directly through the game API.

### Copied world snapshot

`Mod::draw` receives `&WorldSnapshot`, not a `World` reference. The snapshot has copied display data, including:

- week, view kind, player gang index, selected and hovered ids, and copied focus/business/HUD details when available;
- optional street and City Plan cameras, plus the street viewport's visible tile span for the minimap outline;
- the street-view actor projection: ids, class, tile/subtile position, facing, carried animation/life/flags/visibility, weapon and head-order information, fight-only health/stance, and vehicle/rider markers;
- the copied tile kind and street-kind grid, used by the minimap;
- optional copied player-gang economy/turf values when Gang overview is enabled;
- optional labels read at runtime from the player's install, such as weapon labels.

Some fields are `None` or empty when their view or feature is not active. The actor list is the street projection, not a complete object database. The snapshot does not expose mutable world objects, arbitrary save fields, game assets, the clock, simulation services or the game's random generator. See the field-level comments in `crates/mods/src/overlay.rs` and the display-data notes in `docs/mods-person-data.md`.

### Input events

`Mod::input` receives keys (including Ctrl/repeat state), pointer clicks, pointer movement/release and, only when requested and routed by the host, wheel events. It is event-driven; there is no per-frame polling callback. `Mod::hotkeys` may declare static shortcut/help rows. The optional Hotkey help mod combines declarations from active mods with the host's game-key list; disabled mods are not queried. The first enabled consumer in **stable registry order** wins input conflicts. Profile order controls overlay draw stacking, not input priority. While a modal mod is open, non-modal mods do not receive its key input and the host blocks the covered game input.

## What a mod can draw

`DrawContext` exposes frame width/height, filled rectangles, outlines, text, optional colored text and text measurement. A mod may draw in `Mod::draw` after the normal game UI and before presentation. It cannot ask the API to load a sprite, image, sound or other install asset.

Use the copied snapshot for placement and avoid obscuring existing game controls. Overlay order is profile order: later mods draw over earlier ones. Drawing is meant for presentation; do not mutate the snapshot or use a request as a side channel for unvalidated state changes.

## What a mod can request

`InputResult` indicates whether the mod consumed the event and may carry at most one input `Request`. Requests are a fixed set of host-supported paths: view fit/zoom, open orders/gang, begin week, confirm/cancel/back, camera recenter/follow, opening the original details window, or an existing street-order/person-control button. The host validates whether the current view/selection can take the request and dispatches it through the existing game command path. A request is not a way to create a new order type or bypass target/selection validation.

An additive `HostEvent::BeforeSave` lets enabled mods request supported save-time work. `Request::BackupPreviousSave { generations }` is honored by the game host only: it copies an existing save to rotating `.bak1` … `.bakN` siblings in that save's directory before replacement/removal. The built-in Save backup mod is disabled by default, defaults to three generations, and offers 1–10 in its profile setting. The host refuses to make backup copies of paths resolving inside the install directory; backup failures are returned to the save UI and prevent the destructive replacement/removal, preserving the prior file. Organiser saves and autosaves use this path, including the autosave's prior alternating-slot file before cleanup. The mod never receives a filesystem handle or performs the copy itself.

The current exact variants are in `crates/mods/src/overlay.rs`. A host may not implement every request in every view; an inapplicable request safely does nothing.

## API additions for the street camera (API v1, additive)

The street-camera mod (`streetcam`, built in: *Street camera*) needed three additive pieces, all backward compatible
for API v1 consumers:

- `Request::PanCamera { dx, dy }` - a **pure camera move** in map pixels through the street view's own scroll path
  (`Street::scroll`: the camera's centre is clamped to the map and x rounded to a multiple of 4). No order, no
  selection, nothing in the world; the host ignores it outside the street view.
- `StreetCam` gained `pointer: Option<(i32, i32)>` (the pointer in the street client's pixels, `None` when it is not
  over the client) and `client: (i32, i32)` (the client's size). Optional per-frame data, like the rest of the
  snapshot; a mod that does not read them is unaffected. (Struct literals in consumer tests gain the two fields -
  `pointer: None, client: (0, 0)` is the neutral value.)
- `Mod::frame_request(&mut self, snap: &WorldSnapshot) -> Option<Request>` - at most one view-only request **per
  frame**, after the mods' draw, from the copied snapshot alone. It exists for controls that need the pointer every
  frame (edge scrolling); the host asks only **enabled** mods, so a disabled mod still costs nothing. The first enabled
  mod in registry order that answers wins.
- `InputEvent::MiddleDrag { x, y, held }` - the middle button's press / moves / release (`WM_MBUTTONDOWN` /
  `WM_MOUSEMOVE` while it is held / `WM_MBUTTONUP`). Only the street-camera mod reads it; the original has no
  middle-button use, so a vanilla run never sees one.

### The Street camera mod's settings

`id = "streetcam"`, all switches **off** by default (the original's controls stay the default):

| key | values | what it does |
|---|---|---|
| `edge_scroll` | `off` / `on` | pans while the pointer sits within 12 client pixels of a side (both axes in a corner), one 8-map-pixel step per frame; nothing happens outside the client |
| `keys` | `off` / `on` | WASD and the arrow keys pan one step a press and one per repeat while held (never with Ctrl; every other key is the game's) |
| `middle_drag` | `off` / `on` | the middle button drags the camera by the moved distance |
| `wheel` | `off` / `zoom` / `scroll` | `off` and `zoom` leave the wheel to the game / the street-zoom mod (`off` does not even ask for wheel events); `scroll` pans one step a notch (implementation-owned `scroll_x` / `scroll_y` name the axis) |

The pan rules are pure functions with unit tests (`crates/mods/src/streetcam.rs`): `key_pan`, `edge_pan`,
`wheel_pan` and `clamp_pan`. `clamp_pan` mirrors the host's rule - the camera's centre stays on the map - so a mod never
asks for a pan the host would cut; the request is dispatched through the same `Street::scroll` the original's right-drag
uses, so the camera cannot leave the city and the scroll stays a multiple of 4.

### The Event log mod's API and settings

`id = "eventlog"`, *Event log*, **off by default**: a read-only panel of the player's recent events, copied from the
message log the game already keeps. One additive snapshot field:

- `WorldSnapshot.events: Vec<EventLine>`, oldest first, at most 40 - `EventLine { id, week, kind, text }`, where `id` is
  the log's running number, `week` the week it arrived, `kind` the message kind and `text` the log's own message with
  its line breaks flattened (the game builds that text from the install's `ReportMessages` at run time; this crate
  keeps no game text). The host copies it **only when a mod that reads it is enabled**, so a vanilla run copies nothing.

Settings: `corner` = `top-right` (default) / `top-left` / `bottom-right` / `bottom-left` - where the 300 x 120 panel
sits. Keys (while it is shown): PageUp / PageDown a page, Home / End, a repeated Up / Down a row, Ctrl left to the game;
the wheel (asked for only while the mod is enabled) three rows a notch. The panel draws nothing outside the street and
City Plan views. Its pure rules (`panel_origin`, `panel_height`, `scroll_top`, `scroll_bottom`) are unit tested, and so
is the panel's own draw (rows, counter, clip, nothing over the organiser).

### Panel stacking (API v1, additive)

Several mods draw panels, and two of them can ask for the same corner. The pack therefore hands out every panel's
place itself, by one documented rule, so no two panels can ever overlap and none leaves the frame:

- `Mod::panel(&self) -> Option<PanelSpec>` - a mod that draws a panel reports its size and preferred corner
  (`PanelSpec { w, h, corner }`, `corner` one of `PanelCorner::TopLeft/TopRight/BottomLeft/BottomRight`). `None` (the
  default) means the mod draws no panel.
- The host collects the enabled mods' specs **in registry order** and places them with
  [`mods::layout::place_panels(frame, hud, &specs)`](../crates/mods/src/layout.rs), a pure function:
  * each panel is `MARGIN` (6) pixels from its frame edge and `GAP` (4) from the panel it stacks against;
  * a top corner stacks downwards, a bottom corner stacks upwards, so the first panel of a corner keeps the corner;
  * the optional bottom HUD's strip (`hud` pixels tall) is out of bounds, and a stack that no longer fits wraps into
    a second column inwards instead of running off the frame.
- The host copies the result into `WorldSnapshot.panels: Vec<PanelRect>` (`PanelRect { id, x, y, w, h }`, keyed by the
  registry id) before it calls `Mod::draw`; `WorldSnapshot::panel("id")` looks one up and `PanelRect::overlaps` is the
  test the pack guarantees. A panel mod draws at its own rect when it is there, and keeps its own placement as the
  fallback (a dragged place, e.g. the minimap's, overrides: that mod reports `None` while a dragged place is set).

The rule is unit tested (`layout::tests`), and `crates/mods/tests/pack.rs` renders **every** built-in mod together at
800x600, 1920x1080 and 2560x1440 and asserts pairwise non-overlap, that no panel sits on the bottom HUD's strip, and
that every pixel the pack draws is inside the frame.

### Headless all-mod soak (2026-11-28)

A release-mode ignored test, `crates/game/src/mods_soak_tests.rs`, exercised every registered built-in mod enabled
against a private copy of a week-9 save. It drew the Street view at 800x600 and 1920x1080 after each batch of 100
simulation ticks while advancing 20 game weeks. It completed **479,980 ticks** with all eight mods active and no
panic or retired mod; each resolution was drawn 4,800 times. It also rendered both sizes 200 times on a fixed world
to check for render-only allocation growth.

Observed state grew during the simulation: objects **7,987 → 16,175**, live allocations **240,298 → 284,739** and
live requested bytes **74,982,546 → 90,962,335** from week 1 to week 20. These stayed below test ceilings of 30,000
objects, 500,000 live allocations and 256 MiB of live requested bytes. The fixed-world render check instead went from
230,436 to 230,357 live allocations and 69,501,275 to 69,495,355 bytes over 200 cycles at both sizes (400 renders);
474,496 allocations and 474,575 frees were recorded, with 79 more frees than allocations. This is evidence against a
render-only leak in that run, not proof of asymptotic bounds for simulation state or a different save.

Measured draw costs (release build, same machine; per-mod callback mean / p95 / maximum):

| Mod | 800x600 (ms) | 1920x1080 (ms) |
|---|---:|---:|
| Bottom HUD | 0.0100 / 0.0142 / 0.0812 | 0.0100 / 0.0138 / 0.1059 |
| Economy | 0.0281 / 0.0387 / 0.1661 | 0.0285 / 0.0383 / 0.2094 |
| Event log | 0.0439 / 0.0852 / 0.1989 | 0.0476 / 0.0882 / 0.2871 |
| Minimap | 0.0744 / 0.1064 / 0.3087 | 0.0782 / 0.1100 / 0.3344 |
| Palette | 0.0008 / 0.0013 / 0.0145 | 0.0007 / 0.0013 / 0.0164 |
| Street camera | 0.0003 / 0.0005 / 0.0237 | 0.0003 / 0.0005 / 0.0159 |
| Street zoom | 0.0003 / 0.0005 / 0.0092 | 0.0003 / 0.0005 / 0.0084 |
| Unit info | 0.0016 / 0.0023 / 0.0205 | 0.0029 / 0.0042 / 0.1790 |

No mod exceeded the **2 ms p95 budget at 1920x1080**, so no draw optimization was needed. Total time around each
headless Street render plus all overlays averaged 3.014 ms at 800x600 and 8.504 ms at 1920x1080. Measurements are
specific to this fixture, machine and build; maxima include occasional scheduling/runtime noise. The ignored test
requires `OPENGOC_GAME_DIR` and `GX_MOD_SOAK_SAVE` pointing to the install and a private copied save, respectively.

### Save backup and hotkey help

Save backup is an opt-in utility, not a save editor: the host copies the previous bytes before it replaces or removes a save. Backup siblings stay beside the save in the port's `Saved Games` folder. The install's own folder is explicitly excluded, including when a save path resolves there. Temporary-directory tests cover rotation and this install-path guard. The launcher and Ctrl+M manager describe the mod and expose its generation count.

Hotkey help is a read-only overlay toggled with Ctrl+H. It displays the host's game-key help list and the shortcut descriptions declared by enabled mods via `Mod::hotkeys`; it does not include disabled mods or infer hotkeys from undocumented behavior.

## Build the template without game files

The workspace includes [`examples/hello-mod`](../examples/hello-mod), a minimal library that reads the copied `ViewKind` and draws `Hello, OpenGOC!` in Street view. It contains no game data and can be built and tested without an install or save:

```text
cargo test -p hello-mod-template
cargo build -p hello-mod-template
```

A third-party crate can use the same path dependency while developing inside this checkout:

```toml
[dependencies]
mods = { path = "../../crates/mods" }
```

Its crate implements `mods::Mod`; a host links it and calls `Registry::register` with a unique id, `ModInfo` and constructor. The example's `register` function shows the pattern:

```rust
let mut registry = mods::default_registry();
hello_mod_template::register(&mut registry);
```

The external integration test (`examples/hello-mod/tests/third_party_host.rs`) builds the example as a separate consumer crate, registers it in a host registry, enables it through a profile and checks its draw call. Then the host can enable the `hello` id in a profile and pass the registry to `Manager`. Today, the shipped game registers built-in mods only and does not scan folders, load third-party libraries, or expose a runtime installer. To try a custom crate in-game, the build owner must add it as a dependency and explicitly register it in the host build. Compiling/testing the crate itself does not require or copy the original game files.

## Host integration checklist

1. Build/test the mod library against this repository's `mods` crate; assert the intended `MOD_API_VERSION` (currently 3).
2. Review its source and dependencies (it runs as native code in the host process).
3. Add the dependency to the host build and explicitly register its unique id and constructor.
4. Enable the id in a non-`vanilla` profile; leave the default profile unchanged.
5. Test draw output, input consumption, conflict priority, modal behavior and each returned request against the host's actual validation path.
6. Run the host's vanilla-parity checks. A presentation mod must not change simulation results when it draws or when disabled.
