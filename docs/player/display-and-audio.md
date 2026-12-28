# Display and audio

This guide explains the display controls, resolution choices, optional view-changing mods, and the in-game audio settings.

Windows programs use the OpenGOC badge as their application icon; the editor uses a different colour. The Linux archive includes icons and a desktop entry; see the Linux section of the README for menu setup. Linux window icons are not currently set by the application.

## Fullscreen and windowed mode

- Press **F11** or **Alt+Enter** to switch between fullscreen and windowed mode. Both shortcuts do the same thing.
- Press **Ctrl+F11** to cycle the scaling mode: **Integer → Fit → Stretch → Integer**.
  - **Fit** preserves the game's frame shape and leaves bars where the monitor is wider or taller.
  - **Integer** enlarges by a whole-number factor for crisp pixels. If the window is too small for even a 2× enlargement, it falls back to Fit.
  - **Stretch** fills the window, which can change the frame's shape.
- Press **Shift+F11** to cycle the available image filters: Sharp keeps pixel edges crisp, Smooth softens enlarged pixels, and Pixel Art preserves a crisp pixel-art appearance when enlarged. The available choices and starting filter can depend on the build.
- The game window can be resized. These controls change how the rendered frame is presented; they do not change the game's simulation speed.

## Sharp text

The game draws its text very small and then enlarges it to your screen, so on a big monitor the letters look soft or blocky. With **Sharp text** on, the letters are drawn at your screen's own resolution instead.

- Turn it on with the **Sharp text** box in the launcher, or in the game with **New Game → Game Options → Sharp Text**. Both are the same setting, and it is remembered. For one run you can also start the game with `--sharp-text` or `--no-sharp-text`, or write `sharp_text = true` in `opengoc.toml`.
- It is **off** at first.
- The words, their place, size, colour and line breaks stay the same, and so does everything you can click. Only the shape of the letters changes a little, because the game's own letters exist only as small pixels. The replacement letters come from free fonts; the menus use your system's Arial.
- It does nothing when the picture is not enlarged (for example a 1280×720 view in a 1280×720 window).
- Some words keep their pixels: words that are part of a picture (the newspaper's small columns, painted buttons), name balloons and place labels on the street, the numbers beside the graphs, and the small weapon and star symbols. A line that would not fit keeps its pixels too.
- It works with every image filter, and screenshots in feedback reports show it as you see it.

## View size and UI scale

**During a game:** enable `GU48` under **Advanced > Extras**. Then open the organiser, go to its **Game Options** page (the safe) and click **Screen size**. Pick a size from the list and the game carries on at that size. The list has 640×480, 800×600, 1024×768 and the wide views below, up to your monitor's size. Your choice is remembered, and the launcher's **View size** follows it (the three smallest count as **Native**). It is not offered in multiplayer or with **Use original behavior**.

On Windows, **Check for updates at start** is on by default. The launcher makes one background request to the public GitHub releases API, using only the launcher version as its User-Agent; it quietly ignores failures. If a newer release is available, a line and button offer to open its release page in your browser. Nothing is downloaded or installed, and turning the checkbox off prevents the request at the next start.

The launcher offers **View size** and **UI scale** for a wide-view layout. Its view-size choices are **Native**, 1280×720, 1280×800, 1366×768, 1440×900, 1600×900, 1680×1050, 1920×1080, 1920×1200, 2560×1080, 2560×1440, 3440×1440, and 3840×2160. You can also enter a custom **WxH** value. The 800×600 and 1024×768 frames are native modes, not `--view-size` values.

- **Native** uses the normal frame. Larger choices show more of the street at its normal zoom.
- **Auto** (the default) enlarges the interface as far as the organiser book still fits with a small margin around it: the organiser book, windows, toolbar, clock, tooltips and the pointer grow (by 1.5× at 1920×1080, 2× at 2560×1440, 3× at 3840×2160), while the street view keeps the whole wide view and shows more of the city. Whole factors stay sharp; 1.5× and other in-between sizes follow the display setting, smooth or sharp (Shift+F11). A view of 1366×768 or smaller stays at 1×.
- **1×** keeps controls at their original pixel size (small on a big screen). **2×** doubles them where the view is at least 1600×1200; on a smaller view it uses Auto instead.
- Auto is an Extra (`GU32` in **Advanced → Extras**); **Use original behavior** or `--keep-bug GU32` gives the old 1× interface. The front-end menus keep their own original-sized window, which the display scales to the screen.

A larger frame uses more memory and drawing time. If performance is poor, choose a smaller view size or Native.

## Mods that affect the view

Mods are optional and disabled in the built-in vanilla profile. Enable them in the launcher if you want the added behavior. The most direct view changes are:

- **Street zoom** changes how much of the street is visible.
- **Street camera** adds optional panning controls. Its movement options are off until enabled in that mod's settings.
- **Minimap** adds a small, read-only map overlay.
- **Bottom HUD**, **Unit info**, **Gang overview**, and **Event log** add information panels or overlays that occupy part of the screen.

The command palette adds another way to access existing commands, but does not change the underlying view. Mod settings and ordering are profile-specific; use the launcher to review what is enabled.

## Experimental replacement asset pack

OpenGOC can draw people, vehicles, buildings and street pieces from a pack of replacement pictures made by the project, instead of the original pictures. This is **optional and experimental**, and it is off by default: nothing changes unless you set it up. No pack is included in the download, and you still need your own game install for the text, tables and scenarios and for anything the pack does not cover.

- Build a pack from the source tree, as described in the art pack guide (`docs/art-pack-guide.md`), then set the environment variable `OPENGOC_ASSET_PACK` to the pack folder before starting the game. Remove the setting to go back.
- By default the game uses the pack where it has a picture and your install otherwise. `OPENGOC_ASSET_MODE=packonly` uses only the pack, which is useful to see what it does not cover yet.
- A pack changes the look, not the rules. The exception is a pack that carries its own actor data (`actors.json`): it also supplies movement data, so timing and save compatibility are not promised. Keep separate saves when you try one.
- Expect gaps: some pictures, sounds and videos are not covered, and moving cars and walking people in the newest art are not yet checked in play.

## Audio settings

Open the in-game organiser and select its settings page to find the sound controls. Sound effects and music have separate volume controls and mute switches. The music controls also offer playback modes, track selection, and separate ambient-music choices for the city and organiser. Changing a volume or mute setting takes effect immediately.

The music mute control silences playback; it does not act as a stop button. The sound effects test control can be used to check whether effects are audible. Windows' own volume mixer remains separate from the game's controls.

## Known limits

- Display scaling can look different from the original game, especially in Stretch mode. Integer scaling can fall back to Fit when the window is too small.
- Wide-view layouts enlarge the playable street area; with **UI scale** Auto the interface is enlarged to match, with 1× some menus and planning screens keep their original pixel size.
- Optional view mods add overlays or controls and therefore do not reproduce a vanilla screen exactly.
- Audio parity is still in progress. Some modulated ambient loops are not yet wired, and the exact conditions for spatial pitch changes are not fully verified. As a result, some ambient behavior may differ from the original.
- The asset pack is experimental; see the section above for what it does and does not cover.
- The game uses the data files in the selected game installation. Missing or inaccessible audio data can prevent some sounds or music from playing.
