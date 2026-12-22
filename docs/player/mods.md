# Optional mods and profiles

> **Not in the download for now.** From 0.2.15 the release ZIP leaves out `OpenGOC Mods.exe` and the mods-enabled game. To try mods, build them from the source: `cargo build --release -p launcher` and `cargo build --release -p game --features mods`.

OpenGOC's mods are optional presentation and utility features compiled into the mods-enabled game build. They are **not** downloaded add-ons or third-party code loaders: importing a profile only reads and validates configuration. It cannot install or execute code. Mods are off in the built-in **vanilla** profile, and a disabled mod is not constructed or asked to draw or handle input.

## The built-in mods

All ten mods start disabled. Run **OpenGOC Mods.exe**, enable only the ones you want, then choose **Play (with these mods)**. **Play vanilla** always starts without the selected mods. For a simpler vanilla-only window, run **OpenGOC.exe**.

| Mod | What it does | Default when enabled |
| --- | --- | --- |
| **Minimap** | Read-only tile and actor map in Street or City Plan; can be dragged. | 2 pixels per tile, medium, bottom-left. |
| **Unit info** | Read-only carried details for the hovered or selected person or vehicle. | Top-right. |
| **Gang overview** | Read-only player-gang cash, weekly income, territory and FBI suspicion. | No settings. |
| **Street zoom** | Wheel and keyboard zoom through the game's existing view path. | Smooth fractional scaling; no zoom unless enabled. |
| **Event log** | Read-only recent events copied from the in-game message log. | Top-right; scroll with wheel or Page Up / Page Down. |
| **Street camera** | Optional edge scroll, WASD/arrows, middle-button drag and wheel camera movement. | Every control is off. Turn on only the controls you want. |
| **Command palette** | Ctrl+P (F10 alias) opens existing game commands; commands use the game's normal path. | No settings. |
| **Bottom HUD** | Docks the weekly clock and shows selected character/business details with Follow and Details controls. | No settings. |
| **Save backup** | Keeps rotating `.bakN` copies before an existing save is replaced or an organiser slot is removed. | Off; three copies when enabled. Configure 1–10. Backups stay beside the save. Install-folder saves are excluded. |
| **Hotkey help** | Ctrl+H shows host game keys and shortcuts declared by enabled mods. | No settings. |

Mod options are per profile. A profile's order affects drawing order where overlays stack; it does not change the simulation. The in-game manager (Ctrl+M) can also change profiles and options.

## Share a profile

In **OpenGOC Mods.exe**, choose a profile and use **Export** to save one `.toml` file. Share that file, not your saves or game install. **Import** validates the file against the mods built into this version and creates a new profile named `imported` (or the next unused `imported2`, `imported3`, …). The launcher reports mod IDs unavailable in this build and skips those entries. Review the imported profile before choosing Play; importing does not start the game or execute anything. You can rename profiles in the launcher.

An exported profile contains its mod IDs, enabled choices, order and settings. It contains no executable code, saves, game assets or install paths. A different OpenGOC version may have different available mods or settings; unavailable IDs are skipped, and invalid settings fall back to that mod's declared defaults.

## If a modded run crashes

When **OpenGOC Mods.exe** starts a profile with a known enabled mod, it records that profile for crash correlation. If the game later writes a panic report for that same profile, the next **OpenGOC Mods.exe** start shows a **SAFE MODE** note and makes **Play vanilla** the default button. Choose vanilla first; you can review or change the profile before trying again. Old crash reports by themselves do not trigger safe mode, and a contained mod panic is shown in the in-game mod manager as **disabled: panic** beside the affected mod for the rest of that session.

Safe mode is a recommendation, not a repair. Keep important saves backed up, and include the named crash log if you report the problem. Do not deliberately crash the game to test this feature.
