# UI parity 1 (organiser desk, street caption, main menu)

Task `ui-parity-1`. Addresses are of the shipped `selected executable` (virtual addresses). No game text, values or images
are in this file. "Code-read" = read from the exe's code and data, not run; "measured" = the port's headless PNG
compared pixel by pixel with a picture made from the install's own files.

Commands used (private work folder for the pictures; `OPENGOC_GAME_DIR` = the install, a shipped save "A"):

```
game.exe --game-dir <install> --save <save A> --res 1024 --png <out> --organiser newspaper
game.exe --game-dir <install> --save <save A> --res 800 --in-street --png <out>
game.exe --game-dir <install> --menu-png <out>
cargo test --release -p game --bin game      # 504 passed, 9 failed (see "Checks")
```

## 1. Organiser desk

**Original.** `Organiser_open` 0x5FD740 loads the book picture by the screen mode: the format string `%sNewspaper.bmp`
(the 640 / 800 folders hold the 640x480 / 800x600 picture) or `%sNewspaper1024.bmp` at 1024x768. The 1024 file is a
full-frame (1024x768, 8 bit) picture: the desk objects around the book, with the 800x600 book inside it at (112, 84)
(the organiser offsets `+0x45FC/+0x4600`). Measured from the install's files: placing the 800 book at (112, 84) in the
1024 picture agrees in 472,851 of 480,000 pixels; the rest are the book's edge pixels (the desk shadow) and palette
entry 0, which differs between the two files (the other 255 palette entries are equal).

**Wrong.** The port only ever loaded the 800x600 file and centred it on black at 1024x768 (`org_art.rs` `book`,
`organiser.rs` `draw_pages`). So the desk was not a crop or a wrong path: the second picture was never loaded.

**Changed.** `OrgArt::load` also reads `Newspaper1024.bmp` (800 set only; optional) with its own palette;
`OrgArt::desk` draws it over the whole frame, and only at exactly 1024x768 (the original's mode); the page art,
tabs and text are drawn over it exactly as before (same layering: backdrop first). 640 / 800 and the Fan sizes
are unchanged (the Fan edition keeps the book alone on black in its own sizes; not touched).

**Checked.** Measured: the port's 1024x768 newspaper page against the install's picture, outside the book rectangle
(112..912, 84..684): 306,432 pixels compared, 0 differ. Inside the rectangle the page is the same book as before.
All organiser pages share `draw_pages`, so the other pages get the same backdrop.

**Unknown.** Whether the original paints the desk once or on every redraw does not change the picture. The 1024
file's palette entry 0 differs from the 800 file; the port draws the desk with the 1024 palette and the sprites with
the 800 palette (the original has one palette in the DirectDraw surface: TODO(verify) which; entry 0 is the colour
key of the sprites, so only index-0 pixels of the desk itself could differ; none were seen in the comparison).

## 2. Street view caption

**Original.** `StreetView_draw` 0x7074E0 (code-read): it turns the scroll `+0x110/+0x114`, the client size and the flip
flag `+0x13C` into a map point with 0x7381B0 (the same isometric formula as the port's `StreetView::map_at`, at the
client's bottom-right pixel (width, height), not the centre), divides both by 0x60 (C division) and calls
`Loc_describe` 0x70A8A0 on that tile (buffer of 200 bytes). A non-empty result goes to `Window_set_title`
0x7389C0(text, colour 0xFF, align 0 = centred). The format strings are in the exe's data (0x7B0A00..0x7B1040: the between-two-streets, corner, river, bridge and park forms, 56 strings); the street names are the save's
(`+0x14E8` / `+0x156C`). The caption text is exactly the location text; 0x70A8A0 is already ported and checked in `sim::news::location`
(120 emulator cases, `docs/systems/frontend.md`); only the call from the street view was missing. The caption the owner described (corner of two streets) is the corner form of that one function.

**Wrong.** The title bar showed only the front end's own notices ("Paused", etc.), never the location.

**Changed.** `main.rs` `street_title` builds the caption from the street view and the world; it is shown when no notice /
"Paused" is showing (those are port additions, not in the original, so they keep priority). `toolbar::draw` now
places the title with `winframe::draw_title` (centred between the corner sprite's inner edge and the right border,
as 0x736FA0 does, colour 0xFF) instead of centring on the full width (a 1..2 pixel shift for every titled window).

**Checked.** Headless frame at 800x600 with the street view: the bar reads the location text of the tile at the
bottom-right of the view (the rendered text is the between-two-streets form with three street names of save A's city).
Code-read, not run against the original: the choice of the bottom-right pixel (0x7381B0's use of the client width and
height), and that the cache words `+0x194/+0x198` are never written in 0x7074E0 (the text is found again each frame).
TODO(verify): when 0x70A8A0 gives no text the original keeps the previous caption; the port shows none.
TODO(verify) with a run of the original: the pixel row and colour of the caption (colour index 0xFF of the window
palette; the port draws with the window font and index 0xFF).

## 3. Main menu

**Original.** `MainMenu_init` 0x634B20, page 0 code at 0x635480..0x635760 (code-read): a text static
(`FE_create_static` 0x644CE0) at (10, 10), 0x80 x 0x2D, white, transparent, font `+0x550` (Arial 10 pt), text at
0x7B416C (the version label); then eight buttons at x 0xE0, y 0x57 + 0x28 i, 0xC0 x 0x18, texts at 0x7B4174,
0x7B4180, 0x7B4198, 0x7B41A4, 0x7B41B8, 0x7B41C4, 0x7B41D4, 0x7B41DC. All nine are plain strings in the exe's data
(they are the exe's own; the install's other files do not hold them). The last button's string is not the word the
port had. The Hall of Fame page's button at 0x6361AD uses a different string of the exe (0x7B454C), so the port's
Hall of Fame label stays.

**Face.** The exe makes the menu fonts with `Font_create` 0x646C90("Arial", 100 / 80): GDI Arial 10 pt / 8 pt,
`lfWeight` from bit 0 of a flag argument (0 for these two calls as far as the stack offsets can be read; code-read,
TODO(verify) with the debugger), and draws with `TextOut` into the button / static. The store install is not the plain
exe: it loads a shim `ddraw.dll` and a `gangsters_patch.ini` with `render_button_labels=1`; the shim's log says it
patches the button painter's `TextOutA` at 0x64386E ("labels are drawn by the overlay") and the shim's code creates its
overlay font with weight 0x2BC (bold), Arial, quality 4 (anti-aliased), at the output resolution. That is the bold
sans face the owner sees: it is a property of the store build, not of the 1998 exe.

**Wrong.** Last button read "Exit" (the exe says another word); no version label; thin face (the port's GDI path
draws regular weight, which is what the 1998 exe asks for; the owner's reference is the bold overlay).

**Changed.** `mainmenu.rs` reads the nine strings from the install's `selected executable` at run time (`main_texts`; it
checks that the page's code pushes exactly those addresses and that each is a short printable string; otherwise the
generic labels written in the source are used and no version label is drawn). The version label is drawn at (10, 10).
All menu button labels and the version label are now drawn in Arial 10 / 8 pt at weight 700 (non-anti-aliased, as the
8-bit screen; `platform::gdifont::GdiFont::create_weight`) to match the overlay's face. Edits, list boxes and the
static texts of other pages keep the regular weight (the overlay also draws statics: not changed, see below).

**Checked.** Headless menu picture (`--menu-png`): version label top-left, eight bold labels, the last reads as the
exe's string. Tests `mainmenu::*` pass (31 passed with the toolbar / org_art / title tests).

**Unknown.** The overlay's exact size (it scales with the output window, the port draws at 640x480), its
anti-aliasing and whether its statics (labels on other pages) are also bold; only buttons and the version label
were changed.

## 4. Other pages (data-based list)

- Organiser pages at 640 / 800: the 800 and 640 `Newspaper.bmp` are exactly frame-sized (800x600, 640x480): no desk
  exists for them in the files; nothing missing. At 1024 every page now has the desk (item 1).
- Front-end button labels of the other pages: 21 of 22 labels in `mainmenu.rs` are present as exact strings in the exe
  (command: a script over the source's `button(...)` calls against the exe's NUL-delimited strings); the one that is
  not ("Rival Gangs") is a Fan edition control. Presence does not prove that each is used on that page.
- Open: the static texts of the other front-end pages (descriptions, summaries) are generated by the exe's
  formatting; not compared here. The Fan sizes keep the book on black (no desk art exists for them).
- The 1024 mode's Loading / Prison bitmaps exist in 1024 size (`Loading1024.bmp`, `Prison1024.bmp`); not examined here.

## Checks

`cargo test --release -p game --bin game`: 504 passed, 9 failed. The 9 failures (`street_draw::marker_tests::*`) read
a shipped save that is not in this install's saved-games folder (a shipped save); they fail the same without these
changes (they panic at a `g.read(...).unwrap()` of the missing file, before any drawing).

## 2026-11-24 second round

### Week-end message box position (was: top-left corner, over the toolbar)
- Evidence (read from the original, addresses only): `Week_end` 0x65FA00 opens the box with `Window_open` 0x62CC00
  (owner 0, type 0x12, x 0, y 0, client 200 x 60), looks the window up by index (0x62EBD0) and calls
  `Window_center` 0x4A6010 on it (call sites 0x65FBE9..0x65FC0B). `WeekEndDialog_open` 0x43DDB0 (the class's open
  slot, run inside `Window_open`) has already set the text, so the box is centred at its final size.
- `Window_center` asks the window for its size (vtable slot +0x6C = 0x737E30: the +0x58 / +0x5C size, less the title
  height when a title is set) and moves it to `((W - w) >> 1, (H - h) >> 1)`, `W` / `H` = the screen size words
  0x7C002C / 0x7C0028 (the frame size: 640 x 480 or 800 x 600), through slot +0x80 (0x738FD0, which clamps to the
  window limits). So the position is the centre of the **frame**, not of the view or client area. The (0, 0) of
  `Window_open` is only the placeholder before this call; the earlier port drew at that placeholder.
- Port: `week_box()` in `crates/game/src/main.rs` centres with the same formula (as `weekproc.rs`, the quit box and the
  organiser's centred boxes already did); a dragged box keeps its dragged place. Checked by rendering
  (`game --png --week-box`, 800 x 600: centred, clear of the toolbar); no automated test for it.
- `TODO(verify)`: whether the size at slot +0x6C is the client size (as the port and `weekproc.rs` assume) or the frame
  size; the difference is a few pixels of border. Not compared with a screenshot of the original.
- Other boxes, same placement code: the week-processing box (`weekproc.rs`), quit box (`quitbox.rs`), merger offer
  (`merger_ui.rs`), the organiser's the repeat box box (`organiser/audit_card.rs`) and the organiser's confirmation boxes
  that the original centres (`organiser/confirm.rs`: quit panel, begin-week, objectives) all centre on the frame; the
  other organiser boxes keep their layout-record position (confirm.rs notes, run 34 AF). Only the week-end box was wrong.

### Window state kept across screens (was: loading a game un-maximised the window)
- Cause: the game opens a new window for each screen (main menu, then the game), and every new window got the first-start
  default size and place (`platform::win32::Window::create_with`).
- Fix: when a window is destroyed its placement (position, size, maximised or not; in fullscreen the windowed placement
  it returns to) is remembered; the next window of the process starts with it. The first window still gets the default
  size. A frame-size change needs no resize: the picture is scaled into the client area. A stale fullscreen record of
  a destroyed window is cleared so the stored fullscreen setting still applies to the new one. F11 / Alt+Enter and the
  stored display settings are unchanged.
- Test: `cargo test -p platform reuse_tests` (the pure rule for the remembered show state: maximised stays, minimised
  or hidden comes back normal). The real-window behaviour (maximise, Load Game, Back to the menu) is a manual check.
- Not run by me: no way to click the real window here (maximise, then Load Game); the code path was only built and unit-tested.

## 2026-11-25 screens round: inventory and the pictures compared with the install's own

Task `ui-screens` (lane ui). Scope: every screen the player reaches without long play. The inventory (port code,
original routine, install art, records, what is measured) is `docs/ui-screens.md`; this section is the evidence and
the fixes.

**What the numbers below are, and are not.** They compare the port's pictures with **the install's own art** — the
bitmaps and sprite banks the original loads — at the places the exe's layout records put them. They are *not* a
comparison with the original's own drawing of the screen: the original's draw code (tile pieces, sprite placement,
clip regions, GDI text) does not run in them, and text is outside them (except where a page's text zone is excluded
from the mask). "0 differing" in this section means "the art, its palette and its place are the install's", nothing
more; the count is a count of pixels compared, not a claim about the original's picture. The original's own drawing
is compared separately: the street view's item list (run 68 g) and markers (run 69 d) in
`docs/systems/street_view.md`, and the street-view draw comparison added later in this section.

**Method.** `tools/ui_measure.py` (committed with this round) runs the port headless and compares its picture with
the install's own art:

```
python tools/ui_measure.py --game-dir <install> --section menu,organiser --res 640,800,1024
```

`menu` walks the front-end pages by clicking their buttons (`--menu-png` + `--menu-rects` + `--menu-click`, one
render per button), reads each page's background path from the port's own dump, loads that 8-bit BMP itself (own
BMP/palette reader) and counts the pixels that differ from the port's picture outside the boxes the port says it
draws its controls in. `organiser` renders each organiser page at 640 / 800 / 1024 by a `--script` step list and
compares the frame with `Newspaper.bmp` / `Newspaper1024.bmp` the same way. Counts only; no art, text or values are
printed.

**Ported for the tool.** `mainmenu.rs`: `--menu-rects` (with `--menu-png`) prints the page, its background's
install-relative path and its control boxes. A button's box is the pixels `FE_draw_button` 0x642E40 can touch,
which include the pressed / disabled face two pixels further in; the list box (Load / Scenarios / Tutorials) is
reported too, and the video page reports no background. `--display-filter linear` (below) and the platform tests.

### Front end: every page's picture is the install's, pixel for pixel

12 pages with a background bitmap, 176 controls, **2,710,446 pixels compared, 0 differing** (the 13th page the
buttons lead to is the video stand-in, which has no background):

| Page | Pixels outside the controls | Differ | Page | Pixels | Differ |
|---|---|---|---|---|---|
| Main | 258,970 | 0 | Hall of Fame (3 best) | 198,097 | 0 |
| New Game | 231,008 | 0 | Top Gangsters (8 more) | 165,865 | 0 |
| Change Details | 233,699 | 0 | Tutorials | 198,005 | 0 |
| Game Options | 184,399 | 0 | Tutorial overview slide | 307,200 | 0 |
| Scenarios | 201,542 | 0 | Load Game | 201,542 | 0 |
| Short Game | 264,927 | 0 | Advanced Options | 265,192 | 0 |

What this measures: the page bitmap the original loads (`FE_set_background` 0x6352F0), its palette
(`GetNearestPaletteIndex`), the picture at (0, 0) and the page's background layer. What it does not: the text and
the button faces over it (drawn on purpose), and the *place* of every control (that is read from the exe's create
calls, see `docs/front_end_controls.md`; the tool prints each page's control count).

### Fonts and labels on the pages other than the main menu

- **Face.** The store build's shim replaces the button painter's `TextOutA` (0x64386E inside `FE_draw_button`
  0x642E40) with its overlay font (Arial, bold, anti-aliased), so **every** front-end button label in the owner's
  build is bold, on every page — not only the main menu's eight. The port already draws all button labels with
  `platform::gdifont` weight 700 (`gdi_text_w(..., true, ...)`) on every page; statics (0x644FA0 / 0x644CE0) and
  edits (0x644780) keep the regular face, which the shim does not patch. Nothing changed; this states the rule the
  earlier round established for the main menu only.
- **Labels the exe's own.** New test `mainmenu::tests::front_end_button_labels_are_the_exe_strings`: it builds each
  front-end page, takes every button label without a placeholder, and requires it to be a NUL-terminated string of
  the install's `selected executable`. Result: **52 labels checked, 0 not found**. The Hall of Fame's statics are the
  exe's one format string for the four-line stats block (the port's literal is byte-identical to it), and the
  Advanced Options check boxes' texts come from `main_texts`' five strings read from the exe at run time.
- Not checked: the overlay's *size* at the output resolution (it scales with the window; the port draws at 640x480
  and the frame is scaled), and its anti-aliasing. Unchanged unknowns.

### Organiser: the desk is exact on every page

At 1024x768 the port draws `Newspaper1024.bmp` over the whole frame and the 800x600 book inside it at (112, 84).
Measured for all 11 pages (news, lieutenants, recruit, accountant, lawyer, resources, gangs, maps, options,
newspaper, graphs): **306,432 pixels outside the book rectangle compared, 0 differing** on every page (the frame's
8-pixel border included: 28,416 pixels, 0 differing). The 480,000 book pixels are the page's own content.

At 640 and 800 the frame *is* the book picture (`Newspaper.bmp`, 640x480 / 800x600), so the same comparison counts
the page content drawn over it and cannot be split by masking today: the tool prints those counts as "page content
over it is unmasked" and they are not used as a measurement. The page content (sprites and text records) comes from
the exe's record sets read at run time (`org_rec.rs`); the inventory lists each page's member and draw routine.
Open: a per-page blit trace (or a font reimplementation outside the port) to compare the content layer too.

### Boxes, dialogs, city plan, street view: code-read, with their positions

No picture comparison for these yet: their art is window-frame sprites (`Sprites.spr` frames 0..7, 0x736FA0) and
`Buttons.spr` faces composed at run time. What is known and where it comes from is the inventory
(`docs/ui-screens.md` §3–5) and the earlier sections above (week-end box position, window frame and title centring,
box centring on the frame). Nothing changed in this round.

### Smooth scaling: measured at the owner's window, and a bilinear option

The store install runs the original through cnc-ddraw; the wrapper's configuration names a **Catmull-Rom bicubic**
interpolation shader (`Shaders/interpolation/catmull-rom-bilinear.glsl`) and borderless 4:3 fullscreen, so the
original the owner sees is *soft* at every size — it never shows nearest-neighbour pixels.

The port's default stays the area-weighted filter (owner's choice 2026-11-24). What it does at the owner's window
(800x600 frame in a 1390x1042 client -> shown at **1389x1042**, ratio 1.73625), measured by
`cargo test -p platform --lib scaling_uniformity_numbers -- --nocapture` (a source of 8-pixel stripes, 99 edges of
one row, the width in shown columns of each blend):

| Shown | sharp (nearest) | smooth (area-weighted) | linear (new) |
|---|---|---|---|
| 1389x1042 (owner's client) | 99 edges of width 0 (hard) | 99 edges of width 1 | 27 of width 1, 72 of width 2 |
| 1280x960 (ratio 1.6) | 99 of width 0 | **19 of width 0, 80 of width 1** | 40 of width 1, 59 of width 2 |
| 1024x768 | 99 of width 0 | 19 of width 0, 80 of width 1 | 40 of width 1, 59 of width 2 |

So the area-weighted filter is uniform at the owner's own window (every edge blends), but at ratios where source
pixel edges fall exactly on shown pixel edges (1.6x, 1.5x, 2.4x ...) some edges stay hard and others blend — the
"uneven" grain. The new **linear** filter (bilinear at the shown pixel's centre, `Sampling::Linear`) blends every
edge, always 1 or 2 columns: uniform softness, at the cost of staying soft at whole factors too (2x: 0.75/0.25
mixes, `linear_taps_sample_the_pixel_centre`), where area-weighted is exactly sharp.

On a rendered frame (street view, 800x600, shown 1390x1042; `--shown`, sharp / smooth / linear, the tool's
`scaling` section), the share of column pairs with a full-contrast step: sharp 5.57 %, smooth 2.66 %, linear
1.16 %; smooth vs linear differ in 1,327,103 pixels with a mean |d| of 7.8 of 765, i.e. a visibly softer picture
rather than a different one. Cost per shown frame at that size: sharp 2.4 ms, smooth 18.5 ms, linear 24.2 ms
(the presenter's own timing; the game's frame budget is 30 ms).

Decided (recorded in `docs/decisions/ui.md`): keep area-weighted as the default, add `linear` as an option
(`--display-filter linear`, `--linear`, `display_filter = linear`, and Shift+F11 sharp -> smooth -> linear -> sharp;
Fan: sharp -> smooth -> pixel-art as before). `bilinear` stays the name of the area-weighted filter it has always
been. A bicubic filter closer to the wrapper's shader is left as a possible next step (16 taps per pixel, about
four times the cost).

### Street view and city plan toolbars: measured, and a border overdraw fixed

The toolbar strip and the window frame of both full-screen views are composed from the install's own sprite banks
(`Graphics/WindowIcons.spr` frames 0 / 2 (street / plan), the 32-pixel frame 8 tiles, the message-button base frame
5 and the override frame 0x35; `Graphics/Sprites.spr` frames 1..7 and 0x11 for the frame) through
`Graphics/game.pal`, exactly as `toolbar::draw` / `winframe::draw` place them. The tool's `street` section does that
comparison:

```
python tools/ui_measure.py --game-dir <install> --section street --res 640,800,1024
```

| Frame | Strip pixels, street / plan | Differ | Window frame pixels (title bar text excluded), street / plan | Differ |
|---|---|---|---|---|
| 640x480 | 15,168 / 15,168 | 0 / 0 | 8,384 / 8,384 | 0 / 0 |
| 800x600 | 19,008 / 19,008 | 0 / 0 | 9,984 / 9,984 | 0 / 0 |
| 1024x768 | 24,384 / 24,384 | 0 / 0 | 12,224 / 12,224 | 0 / 0 |

178,304 pixels compared in total, 0 differing. The title bar's text span (x 68 .. right border - 32, rows 0..20) is
left out: the port draws the caption there (`docs/ui-parity.md` §2), which is text, not sprite art.

**Defect found and fixed.** Before the fix the comparison found exactly 95..96 differing pixels per picture: the
frame's right border, 4 columns x rows 21..44. `toolbar::draw` (crates/game/src/toolbar.rs) clipped the strip to the
whole screen instead of the client's right edge, so the last 32-pixel `WindowIcons.spr` frame-8 tile painted over
the border's 4 columns; the original's `Window_draw_frame` 0x736FA0 clips the strip at `+0xB0` = frame x + 4 +
client width (which `winframe::draw_strip` already did, and the other windows that use it were never affected).
Fixed by clipping at `frame x + 4 + client width`; test `toolbar::tests::strip_stops_at_the_client_edge` (a sentinel
in the border's 4 columns survives `draw` with every button lit, held and filtered). After the fix all six strip and
all six frame comparisons are 0.

### Message boxes: the week-end box and the quit box, measured

`msgbox.rs` prints a laid-out box when `GOC_MSGBOX` is set (`msgbox x=.. y=.. w=.. h=.. style=.. button_y=..
buttons=frame:client_x,…`). With that the tool's `boxes` section composes the box from the install's files — the
frame pieces of `Graphics/Sprites.spr` (corner style, frames 1..7), the client fill (`game.pal` index 0xF5) and the
button faces of `Graphics/Buttons.spr` — and compares it with the rendered picture, leaving out the client zone above
the buttons (that is the port's own text drawing):

```
python tools/ui_measure.py --game-dir <install> --section boxes --res 640,800,1024
```

| Box | 640x480 | 800x600 | 1024x768 | Differ |
|---|---|---|---|---|
| Week-end box (`--png --week-box`) | 208x119 at (220, 193) | 208x119 at (300, 253) | 208x119 at (412, 337) | 0 of 13,152 per frame size |
| Quit box (the street view's close box, zone 400) | 134x134 at (257, 185) | 134x134 at (337, 245) | 134x134 at (449, 329) | 0 of 8,758 per frame size |

65,730 pixels compared, 0 differing. Measured here: the box's frame and fill art, the button faces and their places,
and the box's own rectangle as the port draws it. The place *the original* would give it is what `Window_center`
0x4A6010 computes from slot +0x6C (0x737E30); the port centres the client rectangle, which is what this round
confirms is drawn — whether the original centres the client or the frame is still TODO(verify), a 4-pixel /
12-pixel difference (the port's week-end box at 800 is at x 300 where frame-centring would be 296). Recorded here as
evidence, not changed without the routine read.



Reviewed `crates/platform/src/win32.rs` and the main loop for the task's list; the one defect found this round is
the toolbar clip above (a window-frame pixel, not an input or placement one). No other defect was established that a
headless test or a unit test reproduces:

- **Mouse mapping at every scale.** `platform::display::to_frame` maps a client point to `j * src / dst` per axis,
  the same rule the nearest filter uses, so the pixel under the pointer is the pixel the game acts on
  (`tests::shown_pixel_is_the_mapped_pixel`: frames 640 / 800 / 1024 x the client sizes x all three scale modes,
  every shown pixel checked; `view_to_frame` for the cropped Fan organiser). With the two smooth filters the shown
  pixel is a blend of two frame pixels and the mapping takes the first one, so a one-frame-pixel-wide target could
  be clicked on its other blended half — a sub-pixel property of any scaled filter, and no target in the UI is that
  small (the smallest button box is 16 frame pixels). The owner's window (1390x1042) and a one-pixel-off size were
  added to the test matrix.
- **Maximise / restore / fullscreen.** Placement is kept across the program's windows (maximised stays maximised,
  `win32::reuse_tests`), F11 / Alt+Enter enter borderless fullscreen on the monitor and return to the windowed
  placement (`set_fullscreen` with the saved `WINDOWPLACEMENT`), Ctrl+F11 cycles fit / integer / stretch, and in the
  Integer mode the client area snaps to whole frame multiples while dragging (`snap_sizing`). Not reproducible
  headlessly: clicking the real window's maximise box and the wrapper's own scaling. The display keys and settings
  are covered by `display::tests::settings_store_and_args`, `pixel_art_filter_option`.
- **Resolution changes between screens.** The frame size is fixed per window (640 / 800 / 1024 chosen in the front
  end before the game window is created); a new size is a new window, which takes the kept placement and scales the
  new frame into it (`layout`). The frame itself is never resized, so no stale-frame stretch can happen. The layout
  maths is tested for all three frames and the owner's client.
- **Keyboard shortcuts.** Keys are mapped by *scan code* to the US layout (`platform::key_by_position`, tested for
  US / AZERTY / QWERTZ, `tests::keys_by_position`); text entry stays with `WM_CHAR`; F11's three uses are
  distinguished by Ctrl / Shift, with auto-repeat ignored (bit 30).
- **Cursor shapes.** The window shows no system cursor over the frame (`WM_SETCURSOR`; the arrow only over the
  black bars) and the game draws `Sprites.spr` frames 8..0x18 itself (`cursor.rs`). The ids and their artwork are
  code-read; the system side is not testable headlessly.

### Open

- The content layer of the organiser pages and every sprite-composed window (boxes, street view, city plan) is not
  picture-compared. The next step is an emulator trace of the original's blits (destination and sprite id per page)
  or a reference compositor over the same records.
- The wrapper's exact Catmull-Rom result at 1389x1042 is not reproduced; linear is the closest cheap filter.
- The overlay font's size at the output resolution, and whether it draws the statics too: unknown, unchanged.


## 2026-11-25 second round: the original's own street-view drawing (what could and could not be compared)

Task `ui-drawcheck` (lane ui). The task asked for the street-view *frame* compared with the original's own
draw calls in the emulator, the text sources per screen, and the click-to-tile mapping. This section records what was
run, what it measured, and what is blocked and why. Everything below is either a count from a run or a code-read with
the address it came from; nothing is claimed as identical that was not compared.

**What the numbers in the sections above are.** They compare the port's pictures with the install's own art. They are
not a comparison with the original's drawing; that is what this round started, and it is only partly reached (see
"blocked").

### The port's draw-call list (committed, the reference for any future comparison)

`crates/game/src/street_draw.rs` now writes its own drawing to a file when `GOC_STREET_DRAWS` is set (nothing is
written without it; normal pictures are unchanged): one line per blit in the order the drawing paints them (back to
front — the original paints the same calls front to back and stops at the first non-transparent pixel), each line
`x y w h <source>` (`piece <n>`, `veh <n>`, `people <n>`, `shadow`, `damage <b> <f>`) and, for sprites, the anchor
the sprite was placed by (`anchor <x> <y>`, the 0x5CBB00 bottom-centre rule). Five frames were rendered with it:

| Frame (save, camera) | Draw calls | Pieces | Sprites |
|---|---|---|---|
| a shipped save, headquarters | 1,707 | 1,564 | 143 |
| the same save, tile (100, 50) | 1,388 | 1,308 | 80 |
| the same save, tile (100, 50), flipped | 1,545 | 1,420 | 125 |
| a second shipped save, headquarters | 1,704 | 1,560 | 144 |
| a third shipped save, headquarters | 1,555 | 1,455 | 100 |

The clock does not change the tile layer: the same frame after 5,000 ticks has the same piece multiset (1,564 calls,
multiset equal) and 7,075 of 480,000 pixels moved (people and vehicles only).

### The original's own drawing in the emulator: what runs, what does not

A new oracle script (not committed: it lives with the other Ghidra scripts) loads a saved game exactly as
`EmuCut.java` does (the original's loader 0x657D90 with the chunk reads stubbed, sprites loaded by 0x5C2780, heads by
0x53FD80), sets the screen to 800x600 and the cut-away state to the game's start values, then runs
`StreetDraw_region` 0x5C5400 for each view (792x551 client at (4, 45)). It logs (a) every call of the
`Sprite_draw_under` 0x5CC720 thunk 0x401500 with its six stack arguments and the sprite offset, and (b) the finished
surface (game `+0x520`, 800x600 bytes). Three views of one shipped save were run in the emulator (one slot at a time):

- **the drawing completes** (`done=true` for all three views) and the *sprite calls are logged*: 731 calls in three
  views, e.g. `s 273413136 368 1117 2256 10 14 spr 94` (arg4 / 24 = sprite 94) and
  `s 273414208 400 1117 2256 13 9 spr 94`;
- **no pixels are drawn**: all three surfaces are 480,000 zero bytes. The emulator stubs the graphics loaders (the
  same reason `EmuMarker`'s note gives: the sprite records are zero), so the original's own *picture* cannot be
  produced without injecting the art (the `.tyl` banks at game `+0x7C8`, the sprites at `+0x938` / `+0x940`) — that
  injection is the next step, not something this round reaches.

**So the position of each draw call could not be compared yet.** Two things are known about the original's sprite
primitive from the run: it is called through the thunk 0x401500 (13 call sites inside 0x5C8F80..0x5CAE04, six stack
arguments pushed at each, e.g. 0x5C9324) and the sprite argument is an offset in units of the 0x18-byte record (94, 96
for the first calls). Which two arguments carry the cell and which the sub-cell is not established: the values read
(368, 1117, 2256, 10, 14) do not fit a 792x551 canvas, and EmuMarker's reconstruction
`left = arg2 + arg5, bottom = arg3 + arg6` (which its marker audit used) is a *marker-call-site* reading. Turning
these into canvas positions needs 0x5CC720's calling convention decoded (a decoder job) — recorded as
`TODO(verify)`; no comparison is claimed.

What *is* compared against the original and holds (earlier rounds, unchanged): the sorted draw-item list per frame
(kind, depth, tile, object class and position — 10 cases, `street_audit::items_match...`), the cut-away levels and
every tile's pieces (1863 tiles, 239 cut — `street_draw::cut_matches_original_emulator`), the marker sprites and
their count animation (run 69 d). This round's 5 frames are the port side of the call-level comparison that follows
once the sprite primitive's arguments are known.

### Text: which routine draws it per screen (code-read)

| Where | Original | Port |
|---|---|---|
| Front-end pages (all 12): statics, edits, list boxes | GDI, `Font_create` 0x646C90("Arial", 100 / 80), `TextOut` / Windows controls | `platform::gdifont` (GDI Arial, `NONANTIALIASED`), `mainmenu.rs` |
| Front-end **button** labels | GDI `TextOutA`, replaced in the owner's build by the wrapper's overlay font (0x64386E, bold, anti-aliased, output resolution) | bold GDI Arial at 640x480, scaled with the frame (not reproducible from the exe; decided 2026-11-25) |
| Organiser pages, cards, box texts | bitmap fonts from the install: `Interface/{640,800}/Font.spr` (`Organiser_load_fonts` 0x5FEDF0, `CText` 0x6A2770) | the same file, `Frame::text` with `use_org_font` |
| Newspaper headline / title / article | `SP_HEADLINE_FONT.spr`, `SP_TITLE_FONT.spr`, `SP_LEADER_FONT.spr`, glyph spacing 0, own colours | the same files (`Art::sp_fonts`, `Sp`), spacing 0 |
| Street view, building window, message boxes, tooltips | `Graphics/TextFont.spr` (window font 0x80C3CC) / `Graphics/TooltipFont.spr` | the same files (`Art::font`, `Art::tip_font`) |
| Organiser layout records' texts (`Org_draw_text_rec` 0x6298E0) | the record's font pointer, fg/bg palette indices | the record's colours, the organiser font |

No screen mixes the two in the port: `gdi_text` is used only in `mainmenu.rs` (the front end), everything else draws
with the install's bitmap fonts at the size the font file defines. Positions come from the exe (GDI create calls for
the front end, layout records for the organiser, `Window_set_title` for titles). The port's bitmap-font drawing is
NOT compared with the original's glyph rasterisation in this round (the emulator's surfaces are blank, see above);
what is checked is the *font file*, the *size* (the file's own glyph metrics) and the *position* (the records).

### Click-to-tile mapping: the original's routine and why it is not compared yet

The original's click path is `StreetView_hit_test` / 0x708470 for the item under the pointer (via the 32x16 owner
cells the drawing fills) and 0x7381B0 for the map point under a pixel. 0x7381B0 is **thiscall on the window**: it
reads the window's `+0x48` (strip), `+0x60/+0x64` (frame x/y), `+0x40` (icon strip), the global mouse position
`0x80C9D0/0x80C9D4` and the flip flag, then divides by 2 and adds `0x30` — it needs a crafted window object and two
globals to run in `Tools/pe_emu.py`, which is a decoder-sized job and was not done in this round. The port's mapping
is `StreetView::map_at` = the documented inverse of 0x737F20 / 0x737FD0 (the iso formula: a = (sx + px)/2,
b = sy + py + 0x30, map = (a − b, a + b); flipped: a = (sx − px)/2, b = sy − py − 0x90), tile = map / 0x60 (C
division), used by the caption and the info panel; clicks on items use the pixel-exact owner table instead of the
original's cell table. `TODO(verify)`: the two routines compared pixel by pixel on 20 samples per save once
0x7381B0 can be run on a crafted window.

### Blocked / next

- The original's *picture* needs the art injected (locations bank, sprite tables); until then only the draw *calls*
  and the item list can be compared.
- 0x5CC720's argument layout (sprite cell/sub-cell) and 0x7381B0's window/global setup are the two decoder pieces
  that unblock the per-call positions and the click mapping.
- The port's dump (`GOC_STREET_DRAWS`) is the reference for both.

### 2026-11-25 third round: the art injection (step 1) — the exact blocker

Task `ui-drawcheck-2`. The goal was the original's own street picture. One more emulator experiment (a private
oracle script, not committed) ran the original's start-up with `Locations_load` 0x727660 and then
`Game_load_map_graphics` 0x5C1E50 (the loader that also calls `Locations_load`) **without** the emulator's stubs
`727db0:0:1` and `72e160:0:1`:

- with the stubs, `Locations_load` returns "success" but loads nothing: after the start-up the art pointers are
  `game +0x7C8` = 0 (locations records), `+0x52C` = 0 (maptiles), `+0x938` = 0 (the object sprite records) — so every
  surface stays 480,000 zero bytes;
- without the stubs the original **stops at PC = 4** ("instruction decode failed") inside the first of those two
  loaders: they are the `mediumroofs.tyl` / maptiles loaders (0x727DB0 `MapGfx_load_mediumroofs`, 0x72E160), and they
  go through DirectDraw surface calls (created surfaces to build the 20x20 tile art), which the emulator stubs out.
  So the exact blocker is: **the tile / locations art loaders need DirectDraw `CreateSurface` + `Lock`/`Blt`
  stand-ins backed by plain memory**, and only after that can `StreetDraw_region` 0x5C5400 paint real pixels. The
  piece-drawing loops themselves are the original's own code and would then work; the sprite records (+0x938) also
  need their loader (the object sprite path is separate from the people table at +0x858, which already loads).

Next step recorded: implement the minimal software DirectDraw stand-in (surface object with width/height/pitch and a
pixel buffer; `CreateSurface`, `Lock`, `Unlock`, `Blt` with source rect, destination point and colour key 0), let
0x727DB0 / 0x72E160 run, then the sprite-table loader, then dump the surface as a PNG and compare with the port's
picture per pixel.

### Click mapping: the port side pinned to the original's two routines

`crates/game/src/street.rs` gains `click_tests::click_mapping_is_the_scroll_formulas_inverse`: 20 sampled pixels per
client size (792x551 and the 640x480 client 632x431) and per flip direction (**80 samples**) — the map point under a
pixel (`StreetView::map_at`, the documented inverse of `MapView_scroll_for_centre` 0x737F20 /
`MapView_centre_of_scroll` 0x737FD0) goes back through `scroll_for` + `centre` to the same point (the view's scroll x
is a multiple of 4, hence the 2-pixel tolerance). The emulator comparison with 0x7381B0 itself stays
`TODO(verify)`: it is a window thiscall that reads `+0x48`, `+0x60`, `+0x64`, `+0x40` and the globals
`0x80C9D0`/`0x80C9D4`, so it needs a crafted window object and the mouse globals; that was not built this round.

### 2026-11-25 fourth round: window/display, window sizes and front-end flows by script

Task `ui-drawcheck-3` (ui lane, everything that does not need the original to draw).

**Window sizes (item 3).** The port was rendered at three client sizes x three scale modes x two samplings (18
pictures, `--shown … --display fit|integer|stretch --smooth|--sharp`, 800x600 street frame of a shipped save): every
one rendered, and for the nine `sharp` pictures the picture is exactly the client size and every non-black pixel lies
inside the computed layout rectangle and every black pixel outside it (sampled every 3rd pixel: 1280x720, 1920x1080,
2560x1440 x fit / integer / stretch, **0 stray pixels**). The 16:9 clients letterbox (1280x720 -> 1280x720 frame
rect at 1280x720? fit gives 960x720 at x=160; integer gives 800x600 at (240, 60); stretch fills) and the integer mode
keeps whole multiples. `platform::display`'s client matrix gained **1280x720** (17 sizes now), so the layout, mouse
mapping and bar-gating tests all cover the 16:9 case; 26 display tests pass.

**Maximise / restore / fullscreen / DPI / resolution (item 1).** Reviewed again: placement survives the program's
windows (`win32::reuse_tests`: maximised stays maximised, minimised/hidden come back normal), F11 / Alt+Enter
borderless fullscreen restores the saved `WINDOWPLACEMENT`, Ctrl+F11 cycles the scale mode and the Integer mode snaps
sizing to the frame's multiples, WM_DPICHANGED takes Windows' suggested rect, and the per-monitor DPI awareness is V2
where available. What cannot be tested headlessly (real window's maximise box, monitor DPI changes) is unchanged and
listed in the section above; no defect was found this round.

**Front-end flows by script (item 2).** The game already has the generic headless input the task asks for:
`--script FILE` (playscript.rs) feeds clicks, drags, keys, typed text, wheel, ticks, `png`, `status`, and the organiser's
pages/buttons; `--menu-png --menu-click` drives the front-end pages. Runs this round: a new city at 640 / 800 / 1024
(`--menu new --res N --png`) renders and exits 0 (pictures 922,218 / 1,440,773 / 2,360,312 bytes); the earlier rounds
already render every front-end page (`--menu-png --menu-rects`, 12 pages), the organiser's 11 pages at all three
resolutions (`--script "org PAGE"`), the week-end box (`--png --week-box`) and the quit box (street close box). No
panic in any run; "plausible content" is the pixel measurements above (front-end backgrounds exact, organiser desk
exact, boxes' frame/fill/buttons exact). Not covered: the save/load name dialog's full flow and the back-to-menu path
in one script (each step exists; a single end-to-end script was not written).

### 2026-11-25 street view and city plan against the original's own rendering (task render-oracle)

The blocker of the third round (the art loaders need DirectDraw surfaces) is lifted. `tools/oracle/render_oracle.py`
runs the original's start-up, its `Display_create` 0x5CDE70, its map / locations / sprite loaders, its saved-game
loader 0x657D90 and then `StreetDraw_region` 0x5C5400 (or `CityPlanView_draw` 0x4EE5B0) on a Unicorn machine, with
`DirectDrawCreate` answered by a fake IDirectDraw whose surfaces are plain memory (8 bits per pixel; Lock, Unlock, Blt,
BltFast, SetColorKey, GetAttachedSurface, SetPalette; any other slot stops the run, see `docs/decisions/render-oracle.md`).
After the loaders the art pointers are set (game `+0x7C8`, `+0x52C`, `+0x858`, `+0x938`, `+0x940`; with the old stubs
`+0x7C8` / `+0x938` were 0). The street frame (game `+0x520`, 800 x 600 bytes of palette indices) holds real pixels:
479,789 .. 479,952 of 480,000 bytes non-zero per frame (was 0). The port is compared against that frame, through
`Graphics/game.pal`, by `tools/render_compare.py`.

Commands (counts only are quoted; the pictures stay outside the repo):

```
python tools/oracle/render_oracle.py --game GAME --save SAVE.bin --views VIEWS.txt --out PREFIX --snapshot SNAP
python tools/ui_measure.py --exe PORT_EXE --out DIR --section draws-views --draw-manifest MANIFEST   # the port side
python tools/render_compare.py --game-dir GAME --manifest CMP.txt                                      # per-pixel counts
python tools/oracle/render_oracle.py ... --plan PLAN.txt            # city plan; compare with --crop 4,45,792,551 --exclude 696,492,104,108
```

(`SAVE.bin` = an unpacked save, `formats::pack::unpack`; a view line is `sx sy w h flip +0x2534 +0x984 main`; the saved-game
load takes 69-130 s, `--snapshot` makes later runs about 10 s.)

| Frames (street view, 800 x 600, three shipped saves) | Pixels compared | Differing |
|---|---:|---:|
| default state (+0x2534 = +0x984 = 1): 5 frames (headquarters view x 3 saves, one scrolled, one scrolled and flipped) | 2,400,000 | **0** |
| cut-away variants (Remove Buildings / B off) on 2 of those views: 4 frames | 1,920,000 | **0** |
| City Plan, 3 saves x 3 scrolls (window client 792 x 551 at (4, 45); the port's clock box left out) | 3,833,928 | **0** |

**Classes of difference found on the way (all explained, none left):**
- *View size.* `ui_measure.py --section draws-views` writes view specs for the original's client size 792 x 551, but the
  port's `--view street` snapshot draws the street over the whole 800 x 600 frame (`STRIP = 0`). The cut-away rectangle
  follows the view's height, so with 792 x 551 two scrolled frames differed by 90,715 and 82,079 pixels (building heights
  inside the cut rectangle) and the headquarters frames did not. Same size on both sides: 0. The port's drawing is not
  what differed; the 792 x 551 client of the real window is **not** compared headlessly (the port cannot render that size
  in a snapshot) - `TODO(verify)` on a live window.
- *Plan origin.* The original draws the plan into the window's client; the port's frame has the client at (4, 45). With
  the original's window placed at (4, 45) the frames are equal; at (0, 0) the best alignment was a 4-pixel x shift.
- *Sprite call logging.* The original logs a sprite call before it clips; the port drops what lies off the picture.

**The sprite primitive's arguments, decoded** (answers the 2026-11-25 second round's open item; `Sprite_draw_under`
0x5CC720 through the thunk 0x401500, thiscall on the game object, six stack arguments): arg 1 the owner, arg 2 / arg 3 the
cell position, arg 4 the sprite record (0x18 bytes; first two words = width, height), arg 5 / arg 6 the offsets inside the
cell. From the routine's own use: left edge = arg 2 + arg 5, bottom edge = arg 3 + arg 6, top = bottom - height, so the
rectangle is (arg 2 + arg 5, arg 3 + arg 6 - h, w, h). Checked against the port's `GOC_STREET_DRAWS` list (the 5 default
frames plus the 4 variants): every one of the port's sprite rectangles (143, 63, 62, 140, 61 and the variants' 143 / 143 /
62 / 62) is a call of the original (0 port-only), and the original's other calls (166, 122, 175, 159, 91 ...) lie wholly
outside the picture (0 visible original-only). Which arguments are the "cell" and which the sub-cell stays `TODO(verify)`
beyond the sums above.

**Remaining parity work (with evidence and blockers):**

- **Person-popup strip state:** the frame, title, and street client are covered; the client is pixel-identical. The
  2,975 differing strip pixels are its 24 button rows. The oracle does not run the popup's update path: calling
  `0x4A8D20` directly fails because the harness has not built the object expected by `0x4A8D9B`. This is a harness
  state-construction gap, not a known rendering mismatch; see the tenth and twenty-fourth rounds below.
- **City Plan edge rows:** current oracle cases cover ordinary in-map scroll positions, not scrolls clamped at or beyond
  each map edge. Add boundary scroll cases to `render_oracle.py` before claiming those rows are compared; no mismatch
  is established yet. Overlay selectors are supported now: Land Value and Crime Hot Spots match exactly. The other
  overlays derive block values inside `CityPlanView_draw` (`0x4EE5B0` calls `0x555F30` / `0x555C10`), so repeated
  original draws change the bytes and frame; compare equal draw counts/state before interpreting their remaining
  differences. The port intentionally keeps eager derivation, as recorded in `docs/decisions/render-oracle.md`.
- **Tooltips:** type `0x13` is constructed by `0x61B5E0` and timed by `0x42B600`; the oracle has no hover/timer/update
  scenario that creates and draws one. This needs a real hover state and an oracle script step, not a new sprite
  primitive.
- **Front-end controls and text:** all 13 page backgrounds match outside the port's controls. The original draws those
  controls and their text through GDI, which the current DirectDraw oracle stubs rather than rasterizes; until that
  GDI path is captured or reproduced, the pixels cannot be compared. This is a tooling gap, not a measured mismatch.

**Closed by later rounds:** street and City Plan drawing at 640 / 800 / 1024 and the real window client, and the tested
animation ticks (10, 100, 1,000, 3,000 and 10,000 in the named suites) are covered in the tables below. The original's
remaining tick differences belong to simulation state / draw-time update behavior, not an untested display size. The
person-popup client, City Plan overlay inputs, and front-end page backgrounds also gained coverage as described below.

### 2026-11-25 render-oracle, second round: resolutions, window client, ticks, organiser pages; `render_compare.py --suite`

One command now runs the whole comparison: `python tools/render_compare.py --suite SUITE.txt [--only NAME,..] [--no-oracle]
[--table OUT.md]` (format in `tools/render_suite.py`; the manifest and its work folder stay private because they name the
install and saves). It runs the port for each frame, the original once per loaded save (the saved-game load is 69-130 s;
`<work>/<save>.snap` keeps the loaded game; the organiser frames of each screen size get a run of their own) and prints one
row per frame. What the oracle (`tools/oracle/render_oracle.py`) gained: `--script` (`screen WxH`, `ticks N`, `street`, `plan`,
`organiser`, `snap`), screen sizes 640 / 800 / 1024 (`set_screen`; the cut rectangle's percentages 35 / 35 at 640 wide, else
45 / 10), `Game_tick` 0x663EF0 called N times, the Gang Organiser (constructor 0x5FC220, `Organiser_open` 0x5FD740,
`Organiser_set_pages` 0x414BA0, drawing hook `Organiser_draw` 0x46FAD0), a real `wsprintfA`, the program's current directory,
and stubs for the GDI region / palette and sound-mixer calls those windows make.

**Resolutions, window client, ticks (street view and City Plan)** - `suite1` (23 frames, three shipped saves; port at 640 / 800 /
1024). Definition as in the section above ("equal" = same RGB per pixel through `game.pal`):

| Frames (suite1) | Pixels compared | Differing |
|---|---:|---:|
| street 800 x 600: default, scrolled, flipped, Remove Buildings, B off (5); 640 x 480 (1); 1024 x 768 (1) | 3,493,632 | **0** |
| street inside the port's real window client (792 x 551 at (4, 45) at 800; 632 x 431 at 640; 1,016 x 719 at 1024), 5 frames | 2,260,072 | **0** |
| City Plan: w10 at 640 / 800 / 1024, w11 and city1 at 800, w10 after 100 and 1,000 ticks (7 frames; clock box left out) | 3,112,056 | **0** |
| street, other saves at tick 0 (w11, city1) and w10 after 100 ticks (3 frames) | 1,440,000 | **0** |
| street, w10 after 1,000 ticks (1 frame) | 480,000 | **213** |

(The suite's own total over its 23 frames: **10,785,760** pixels compared, **213** differing. The rows above group them.)

**After N ticks** - `suite3`, the original's `Game_tick` N times on the loaded save against the port's `--ticks N`:

| Frame | Pixels compared | Differing | Sprite calls matched / port-only / original-only visible |
|---|---:|---:|---|
| w10 100 / 1,000 / 3,000 / 10,000 ticks | 480,000 each | 0 / 213 / 10,261 / 8,247 | 133/0/0, 151/4/5, 133/88/82, 133/152/74 |
| w11 100 / 1,000 ticks | 480,000 each | 441 / 755 | 153/6/6, 140/14/27 |
| city1 100 / 1,000 ticks | 480,000 each | 0 / 0 | 98/0/0, 121/0/0 |
| w10 City Plan after 10,000 ticks; the street in the window client after 1,000 | 425,992 each | 0 / 0 | - |

First differing draw call, by the call log (`calls_diff`: rectangles of the original's `Sprite_draw_under` calls against the
port's `GOC_STREET_DRAWS`): every difference is one person drawn from different animation pieces. w11 at 100 ticks: one person
(anchor (564, 251) in the port's list): the original draws 6 pieces, the port 6 pieces of other sizes, and the two head
pieces (5 x 5, 5 x 6) sit 1 pixel apart in x - a different position or frame, class **sprite id / position of a moving
person**, i.e. the simulation state of that person, not the drawing. w10 at 1,000 ticks: one person at the top edge, 5 pieces
in the original, 4 in the port. The original's tick calls the C runtime `rand()` **0** times in 1,000 ticks (measured), so
the emulator's fixed `rand()` is not the cause. These are leads for the sim-tick lane (the save, the tick, the screen place
above); the port's tick is equal to the original's on the other 5 of 10 frames, and the plan frames (no people) are equal at
every tick.

**Organiser pages** - `suite2`, save w10, port `--organiser PAGE` against `Organiser_draw` after `Organiser_set_pages`:

| Page (left, right) | 800 x 600 differing of 480,000 | note |
|---|---:|---|
| News (0xB, 0xB) | 162,239 (was 162,844) | |
| Graphs (0xC, 0xC) | 39,250 (was 40,443) | |
| City Maps (2, 2) | 358,915 | |
| Game Options (0xD, 0xD) | 16,512 (was 18,591) | |
| Lawyer (8, 8) | 213,236 (was 213,235) | |
| Diplomacy (0xE, 0xE) | 101,503 (was 102,329) | |
| Lieutenants (3, 4) | 176,906 (was 177,029) | |
| News / Options at 640 x 480 | 305,976 / 259,884 of 307,200 | not isolated: the whole frame differs |
| News / Options at 1024 x 768 | 169,254 / 16,512 of 786,432 | |

Where the pixels differ (looked at, not all pages): **Options** - the right panel (87 x 217 at (655, 287)) is drawn
disabled (sepia) by the original and enabled (red arrow) by the port: **state**, not drawing; and rows 574..576 (693 pixels
each): the original's page art reaches y 576, the port's page clip stopped at 573 - **clipping**; fixed in
`crates/game/src/organiser.rs` (`PAGE_ART_H`, unit test `page_clip_covers_the_whole_page_art`): Options 18,591 -> 16,512
(exactly the 2,079 pixels of those rows), Graphs -1,193, News -605, Diplomacy -826, Lieutenants -123, Lawyer +1 (one pixel at
(409, 574) where the port's right-page sprite now draws a shadow pixel the original's page does not). **Graphs** - the
original opens on the bar graph, the port on the line graph (the button states differ too), and the labels sit 1-2 pixels
apart (**state**, then **text position**). **City Maps** - the original's page holds no map (the City Plan is a separate window
drawn over it), the port draws the plan inside: **composition**. **News** - sub-headline layout (the original: 2 lines
right of the portrait from x 135; the port: under the portrait from x 50), the portrait's clothes differ (the emulator's
`rand()` is a fixed generator there, so not counted), article column text offsets: **text position / layout**. Text is inside
these numbers: the organiser's bitmap-font routines are part of the original's drawing, so for the first time the text is
measured, not only the font file.

**Assumption to verify:** the book picture (`Newspaper*.bmp`, frame-sized) is put on the back buffer by the oracle with a plain
copy of the surface `Organiser_open` makes of it, before the hook runs; the original routine that does this was not identified
(no blit from that surface occurs inside `Organiser_draw`). `TODO(verify)`. The 640 and 1024 organiser frames rest on the same
assumption; their counts are recorded, not explained.

**Not done, with the exact blocker:** (1) *Resources (10, 10) and Accountant (7, 7)*: `Organiser_draw` runs into 4,000,000,000
instructions in the text routine at 0x6A3746 / 0x6A3773 (251 s each, then stops) - the routine measures text through GDI
(`DrawTextA` / `GetTextMetricsA` are stubbed to zero); `TODO(verify)`. (2) *Front-end screens* (main menu, new game, load / save,
options, hall of fame, credits, quit): the original draws them with Windows dialogs and GDI bitmaps (`DialogBoxParamA`,
`CreateDialogParamA`, `BitBlt`), not through DirectDraw, so the fake DirectDraw does not see them. (3) *Person popup, building
window, selected hoods' order buttons, fire / damage / weather*: each is another window class with its own constructor and
state; not built this round. (4) *Time of day*: the street drawing's inputs are the view, the two cut flags and the flip; it
has no time-of-day input, and no palette change was found in it (the clock face is the toolbar's, outside the street client).

**Addendum (same day): Graphs default, Resources and Accountant.** The original's Bar Graph byte `+0x3C7C` is 1 straight after
`Organiser_open` (bytes `+0x3C7B..+0x3C7E` = 0, 1, 0, 1: bar, all data), so its Graphs page opens on bars; the port opened on the
line graph. `Graph::default` (`crates/game/src/organiser/pages.rs`) is now bar + all data, with unit test
`graphs_page_opens_on_bars_of_all_data`: Graphs page **39,250 -> 2,373** differing pixels of 480,000 (the bars, axes and
buttons are now equal). The remaining 2,373 are text position: the title sits about 12 pixels left of the port's and 3 higher,
and the gang-name tabs at the bottom differ in position (about 4 pixels) and in which gang each slot shows (state). **That edit is in
`pages.rs`, which is untracked in this checkout (the UI lane's in-progress file), so it is not committed here; it rides
with that lane's next commit of the file.** The unit test is in the tracked `organiser.rs` and is committed.
Resources (10, 10) and Accountant (7, 7) now draw (the text routine was waiting on `DrawTextA` / `GetTextMetricsA`; the oracle
answers them with a stand-in of 8 x 16 pixels per character, not Arial's metrics, `TODO(verify)` whether the pictures depend on
it): 237,849 and 212,153 of 480,000 differ (not looked into). 13 organiser frames in all: 6,507,264 pixels compared, 2,233,312 differing.

### 2026-11-25 render-oracle, third round: the organiser's palette per screen size, and the per-page classes

**The organiser screen's palette is the book picture's, not `Graphics/game.pal` (measured).** `Organiser_open` loads
`Graphics/Interface/<set>/Newspaper*.bmp` and that picture's palette is the one the screen shows: the 640 picture's
palette differs from `game.pal` at 247 of its 256 entries by up to 3 per channel, the 800 one at 1 entry (index 0, the
colour key, which the picture does not use), the 1024 one not at all. The comparison of the original's 8-bit organiser
surface therefore has to read a 640 frame through the 640 book's palette. Through `game.pal` nearly every pixel of a
640 organiser frame differed, which hid the real differences (the whole frame was one component of "small colour delta").
Re-measured (same port binary and original surfaces; only the palette the surface is read through changed):

| Frame | Pixels compared | Differing, through game.pal | Differing, palette-corrected |
|---|---:|---:|---:|
| org-news-640 | 307,200 | 305,976 | **35,303** |
| org-options-640 | 307,200 | 259,884 | **12,885** |
| 13 organiser frames (suite2b) | 6,507,264 | 2,233,312 | **1,715,640** |

`tools/render_compare.py` gained `organiser_palette` (reads the book BMP's own 256-entry palette; the BMP stores
b, g, r, 0) and `compare(..., palette=...)`; `tools/render_suite.py` prints, once per organiser screen size, which
palette the frames are read through and how far it is from `game.pal`, and passes it for `organiser` frames. The
oracle (`tools/oracle/render_oracle.py`, `Scene.log_display_palette`) now logs the palette object that sits on the
primary / back surface after `Organiser_draw` and how it compares with `game.pal` and the three book pictures' palettes;
the code is in place, the run that captures its line for a 640 and an 800 page is still waiting for an emulator slot
(`python tools/oracle/render_oracle.py --save <w10.bin> --snapshot <w10.snap> --script <file with `screen 640x480` and
`organiser news 0xB 0xB`>`). The pixel measurement above is already decisive: through the 640 book's palette the same two
frames are 35,303 / 12,885 differing instead of 305,976 / 259,884.

**How the classes below are counted.** The difference mask of each frame is split into 8-connected components (counts
and bounding boxes from `orgdiff.py` in the private work folder, which also writes `original | port | difference`
crops of the eight biggest components per page). *text-class* = the pixels of components at most 24 pixels tall or at
most 400 pixels — a glyph or a line of the bitmap font; *area-class* = everything taller and bigger, i.e. pieces of
art. The area-class components are then attributed to **state** (the same art in a different UI state: a pressed /
disabled / selected panel, a different person's portrait) or **composition** (the port draws something else there:
another page, a window over the page, a list the port does not fill).

**Per page at 800 x 600** (480,000 pixels each; bounding boxes as `x,y  w x h`):

| Page | Differing | text-class | area-class | Classes, with evidence |
|---|---:|---:|---:|---|
| News | 162,239 | 7,618 | 154,621 | **text-layout**: the article's columns are one merged component (0,213) 773x387, mean colour delta 58 — the port sets the body text in different columns and the headline / sub-headline at other x (the 20-pixel-high bands at y 253 are the sub-headline lines); **state**: the portrait's clothes (the emulator's `rand()` is fixed there). |
| Graphs | 2,373 | 2,373 | 0 | **text** (131 glyph-sized components): the title at (425..455, 72..86) and the gang tabs at y 548..562; **state**: which gang each tab slot shows. No area-class difference at all — the bars, axes and buttons are equal. |
| City Maps | 358,915 | 81 | 358,834 | **composition**: the original's page holds no map, the port draws the plan inside it — one component (56,51) 689x523 = 357,984 pixels; 850 pixels at (747,62) are the Close Page button. |
| Game Options | 16,512 | 62 | 16,450 | **state**: the right panel (655,287) 87x217 (16,450 pixels) — the original draws it disabled (sepia), the port enabled; the 62 text pixels are 32 small pieces on that panel's rows. |
| Lawyer | 213,236 | 1,271 | 211,965 | **composition**: a City Plan map page over the right page — (408,48) 337x527 = 171,292 pixels and its right edge (746,56) 37x492 = 15,824; the original's right page is blank paper. **state**: the staff card's picture (43,69) 100x92 = 8,235 and the 40x40 stat boxes at x 327 (1,544..1,600 each). |
| Gangs | 101,503 | 7,932 | 93,571 | **composition**: the left page's lower half (11,301) 394x299 = 80,494 — the original has a scrolled list of names there, the port an empty panel — and a 268x23 row at (481,577) = 5,721; **state**: the portraits and business icons (1,776..2,040 each). |
| Lieutenants | 176,906 | 1,477 | 175,429 | **composition**: the same City Plan map page over the right page — (409,48) 338x527 = 173,482; the original's right page is blank paper with its note. **state / text**: 835 + 640 (card icons), 472 (43,69) 14x132. |
| Resources | 237,849 | 1,585 | 236,264 | **state**: the port's weapon / vehicle panels where the original's pages are empty — (409,49) 338x526 = 162,667 and (56,212) 215x358 = 66,638, plus three 35x52 icons in the left column; the original's mode group (`+0x828`) shows nothing in this state. |
| Accountant | 212,153 | 1,347 | 210,806 | **composition**: the City Plan map page again — (408,48) 375x528 = 190,432; the original's right page is the money table (INCOME / OUTGOINGS … TOTAL HEALTH), which the port does not draw on this page at all. **state**: the staff card's picture (8,279) and the 40x40 stat boxes. |

**One window over several pages.** The Lawyer page's and the Accountant page's right pages are identical in the port
(0 of 198,000 pixels differ) and both are the map page `acc_map` (`lawyer.rs` `law_right`: `law.right != RIGHT_LAW` →
`acc_map`), which `accountant.rs` uses too. The original's right pages there are page content (blank / the money
table), so this is one **state** difference in the port's page state (`law_entry` sets `law.right = RIGHT_MAP` when the
gang has a lawyer; the original's right-page byte after `Organiser_set_pages(8,8)` is what to compare it with —
`TODO(verify)`, the oracle does not read that byte yet), and for the Accountant a missing **composition** (the money
table is not drawn anywhere on the port's Accountant page).

**640 x 480 and 1024 x 768** (307,200 / 786,432 pixels; palette-corrected at 640):

| Page | Differing | text-class | area-class | Classes |
|---|---:|---:|---:|---|
| News 640 | 35,303 | 28,296 | 7,007 | **text-layout**: the same class as 800 — the headline band (42,80) 534x17, the sub-headline (151,202) 210x20, the article lines and a 600x20 band at (0,460); **state**: the portrait (61,102) 64x56; **composition**: one top tab (326,0) 68x39 = 2,374 — the port draws a *different tab picture* there (a 2x2-block comparison rules out a dither phase or a 1-pixel shift; best alignment still 2,001 differing). |
| Options 640 | 12,885 | 138 | 12,747 | **state**: the same disabled panel at (501,222) 71x175 = 10,432; **composition**: one top tab (530,0) 68x39 = 2,315, the same class as News 640. |
| News 1024 | 169,254 | 8,096 | 161,158 | the same classes as 800, moved by the desk's origin: the article area is (112,297) 773x398 (800: (0,213) 773x387), the same 20-pixel sub-headline bands at y 337, the same text pieces. |
| Options 1024 | 16,512 | 62 | 16,450 | the same disabled panel at (767,371) 87x217 and the same 62 text pixels; the desk and page composition at 1024 are otherwise equal. |

So the resolution only moves the frames (the desk at (112, 84) at 1024) except at 640, where one top tab per page is a
different picture and the text-layout class is the dominant one.

**What is measurable for the front end, the popups and the windows** (the fourth item of this round).

*Front end, measured and exact.* `python tools/ui_measure.py --game-dir GAME --exe target/release/game.exe --out DIR
--section menu` walks the front end (`--menu-png` / `--menu-click`) and compares every page with the install's own
background picture outside the control rectangles: **13 pages, 2,710,446 pixels compared, 0 differing** (Main 258,970,
NewGame 231,008, Load 201,542, Tutorials 198,005, HallOfFame 198,097, ChangeDetails 233,699, Options 184,399, Overview
307,200 against `Tutorials\BMP\00000 Logo.bmp`, TopGangsters 165,865, Scenarios 201,542, ShortGame 264,927, Advanced
265,192, Video — no background bitmap). So the front end's *composition* (picture, size, origin, the controls' places) is
equal; the pixels *inside* the controls and the text are not compared, because the original draws those with Windows GDI
and the port with its own art.

*Why the DirectDraw fake cannot see the front end.* The exe's import table carries the GDI / USER32 path and the fake
DirectDraw sees none of it: `DialogBoxParamA`, `CreateDialogParamA`, `BeginPaint` / `EndPaint`, `GetDC` / `ReleaseDC`,
`CreateCompatibleDC` / `SelectObject` / `BitBlt` / `StretchBlt`, `CreateBitmap` / `CreatePalette` / `RealizePalette` for
the pictures, and `CreateFontIndirectA` / `DrawTextA` / `TextOutA` / `SetBkMode` / `SetTextColor` for the text. A fake
GDI DC (memory bitmaps behind `CreateCompatibleDC` + `SelectObject` + the blits) is the next step; the text would still
be the host's font rendering unless the font is rasterised, so the front end's text stays outside a headless comparison
(the wrapper's overlay text of the brief is a different, third-party text and is not measured either).

*Popups, building window, order buttons, fire — reachable, not built yet.* All four are game windows drawn through
DirectDraw (window types 6 and 10, and the street window's own toolbar / balloons), so the same oracle can draw them; each
needs its own state. The addresses and the recipe, so the next round starts from a list:
- **person popup** (type 6): ctor 0x4A89E0 (vtable 0x77EBC8), set person 0x4A91C0, draw 0x4A8D10 (slot 5), opened by
  `Popups_add_person` 0x752820, which also sets the button strip (`0x62EA80(i, 4)`; the four setters at 0x752ABA). Its
  client is `StreetDraw_region` with the popup's scroll (0x4A9380) and its title is `"%c%c. %s"` through
  `Window_set_title` 0x7389C0 (colour 0xFF). Build: load a save, take one hood of the player's gang, ctor, set person,
  the setters + strip, call 0x4A8D10, read the back buffer; the port's frame comes from `--click` on that person.
- **building window** (type 10): ctor 0x6B0380 (vtable 0x7811A8), draw 0x6B1040, opened by `Popups_add_location`
  0x752BD0 from the label click 0x754420; `BuildingWindow_refresh` 0x6B10A0 sets its strip.
- **order buttons / balloons / fire**: drawn by the window that owns the street client, not by `StreetDraw_region` — the
  oracle's street frames therefore exclude them. `UI_frame` 0x62D850 draws those frames; it needs a window registered
  through `Window_open` 0x62CC00 (types 0 / 1 / 2) instead of the bare view constructors `--plan` uses, plus the input
  object. That is the next piece of the oracle (one script line `uiframe` + a whole-frame comparison, the port's side is
  its `--png` frame at the same size).

### 2026-11-25 render-oracle, fourth round: the page's *entry state*, and the Options page exact

**Correction for the staff pages (issue #32 follow-up).** The right-page results below do not generalise to
a staffed office. The navigation tabs request the City Plan (0x5E6609 / 0x5E6629, also 0x5E8864 / 0x5E9148
between specialists). 0x414C1D / 0x414C46 override that request only for a missing accountant / lawyer.
0x601045 branches to the Finances opener only without an accountant. The earlier comparison did not establish
the state of the two staff pointers; its pixel counts describe that snapshot, not normal staffed navigation.

**Fourth-round interpretation (superseded for staff pages above).** The port enters a page the way its own entry code does
(`Organiser_set_pages` 0x414BA0's tail), and the original's tail *rewrites the right page*: entering left page 8 from
page 0xB leaves `+0x118` = 8 whether the call passes 8 or 2 (`0x6011B0`), entering left page 7 leaves `+0x118` = 7
(`0x601020`, and the frame is the money table), while left page 3 keeps the argument (2 or 4). The suite passed a copy of
the left page as the right page (`(8, 8)`, `(7, 7)`), so on the Lawyer, Lieutenants and Accountant pages the port's own
entry (map page / sheet) was compared with a page pair the game cannot produce, and the third round's "composition: a
City Plan map page over the right page" class was that mismatch, not a port gap. Measured with the original's organiser
(the `peek` probe on a restored snapshot: `set_pages` then the draw, counts only): the two `(8, 8)` / `(8, 2)` frames are
the **same bytes**, `(7, 7)` / `(7, 2)` the same bytes, `(3, 2)` / `(3, 4)` differ.

**Three port fixes, measured** (all in the pages' own entry code, the addresses and the docs' statements in the
comments):

| Page | Before | After | What the port did |
|---|---:|---:|---|
| Lawyer 800 | 213,236 | **26,483** | `law_entry` opened right page 2 (map); the original's entry forces 8 (plain paper with a lawyer) |
| Accountant 800 | 212,153 | **23,395** | `acc_entry` opened right page 2 (map) with Finances closed; the original's entry forces 7 and 0x601020 opens Finances, so the right page is the money table |
| Options 800 / 1024 | 16,512 / 16,512 | **0 / 0** | the Load panel's button was drawn in face 19 (state 0); the original draws face 21 (state 2), and then the whole page is pixel-identical |
| Options 640 | 12,885 | 17,935 | the same change is **worse** at 640: face 21 there is 94 x 182 where the original's button is 71 x 175 — open (`TODO(verify)`: the 640 face set's numbering) |

**Totals** (`python tools/render_compare.py --suite <w10 suite> --no-oracle`, 13 organiser frames, each read through its
screen size's book picture palette): **1,715,640 -> 1,312,887 differing of 6,507,264**. Per frame: lawyer 26,483,
accountant 23,395, graphs 2,373, options 800 / 1024 0 / 0, options 640 17,935, news 800 162,239 / 640 35,303 / 1024
169,254, maps 358,915, gangs 101,503, lieutenants 177,638 (the real pair `(3, 2)`; the third round's `(3, 4)` frame was
176,906), resources 237,849.

**The map pages' remaining difference is the harness, not the page.** The City Maps (2), Lieutenants (3, 2) and
Accountant's map page draw the plan in a *City Plan window* that `Organiser_set_pages` opens in the window list, behind
the organiser (`docs/systems/ui.md`: "0x414BA0 opens the windows by the right page alone ... the map window lies behind
the organiser"). `Organiser_draw` 0x46FAD0 never draws it, so a frame drawn by `Organiser_draw` alone has *no map* where
the port draws one (the third round's "composition" class on City Maps / Lieutenants: 357,984 and 173,482 pixels). The
`organiser-ui` script line (Window_open type 0xD, then every window of the list through its draw slot) does create and
draw those windows — two / three windows in the list, confirmed in the log — but the map's *content* still differs
(maps 348,178, lieutenants 173,511): its scroll and overlays are window state the harness does not set. Open.

**A missing global behind every game window: the frame manager.** A window's client rect (`Window_client_rect` 0x736B90)
comes from the *window frame* metrics, read through the global frame manager 0x80C818 (`0x6A08C0(manager, style)`). The
oracle never created it (the app start-up routine at 0x72D63C calls `0x62C6D0`; the oracle's start-up list does not), so
`[0x80C818]` was **0** and every window opened by `Window_open` got a 0 x 0 client and drew nothing — the reason the
person-popup frames could not be produced. `Scene.frames_init` now calls 0x62C6D0 once; the organiser frames' counts are
unchanged by it (the organiser paints the book picture, not a frame).

**The person popup's frame now draws; its street client does not.** New script line `popup NAME x y w h PERSON`:
`Window_open` 0x62CC00 type 6 with the client rect, the four setters `Popups_add_person` 0x752820 calls after the ctor
(window `+0x24` / `+0x30` / `+0x28` = 1 through 0x62E5A0 / 0x62EA60 / 0x62E5C0 by window index, `Window_set_strip`
0x62EA80 index 4), `PersonPopup_set_person` 0x4A91C0(popup object, person), then the window's own draw (vtable slot 5,
0x4A8D10) on a cleared back buffer. With `mwK` (the K-th most-wanted slot, game `+0x1E4 + 4K`) it draws the frame, the
close box and the title with a real hood name (`"%c%c. %s"`): **7,516 of 480,000** back-buffer bytes at a 124 x 155
client, and the same for two different slots. The client area is **black**: the popup's scroll 0x4A9380 reads the
person's Pos at person `+4` (dword x) / `+8` (word y), and the most-wanted pointers' values there are not map
coordinates (0x74FF97, 0x3030), so the street draw runs outside the map — `TODO(verify)`: the right Pos base for a hood
object (or the popup wants a different object pointer than `+0x1E4`); the port's side is `--popup ID|lt`. The building
window (type 10) and `UI_frame` 0x62D850 need the same treatment next (`UI_frame` looks for a type-0xD window only, so
the popups are drawn by their own slot).

**Not done:** the front end's fake GDI DC (the front end's controls and text stay outside a headless comparison), the
Gangs page's member list (the original's left page, 82,397 pixels: a scrolled name list the port does not draw at all —
`0x4789EF` with `+0x42B8` set, the per-tab list `[org + tab*4 + 0x4320]` through `0x53E610`), the News text layout, the
Resources page (the original shows an empty page at a bare `(0xA, 0xA)` because the page is only entered from a
lieutenant's Vehicles / Weapons item; the port picks a holder itself), and the 640 face sets.

### 2026-11-25 render-oracle, fifth round: the Gangs member list's rows, and the 640 record position

**The Gangs left page's member list (0x4789EF's `+0x42B8` branch) is now half ported.** What the original draws there,
measured on its own 800 x 600 frame: the selected tab's people as 11 rows of "Surname, First", the ink bands starting at
y 369 with a 21-pixel step and the text starting at x 124, in ink 227 (0xE3, the blue); the list is scrolled (a red down
arrow at the right) and the panel under the card carries the wooden frame, a grey header bar and two corner icons. The
port now draws the rows: `Organiser::gang_members` = `sim::informer::gang_walk` of the tab's gang, kept to hood-like
people and sorted by (surname, first name) — the drawn order matches the original's own names row for row (Ainsforth,
Amerosa, Ashworth, … Catlin) — and `gangs_rec` draws them at (124, 364) in ink 227 (`Frame::text` puts the ink 5 pixels
below its y; the original's first band is 369..379). 800 x 600: **101,503 -> 98,022 differing**. Not identified: the
list's *panel* (wooden frame + grey header + the arrow and the two icons). A template match of the dumped sprite banks
(files 1 / 10 / 12 / 22 / 24 / 25, `dump_org_sprites` in `organiser/pages.rs`) against the original's frame found no
panel sprite, so it is likely drawn from the window frame manager (global 0x80C818) rather than a `.spr` bank, or from a
bank not dumped. The original's list has more than 11 entries (the port's walk yields 10 for this save), so the 11th row
and the scroll are still open.

**Why the Options page was wrong at 640 only: a button's disabled face has no 640 record position.** `Records640` (the
640 twin of the 800 record set) is keyed by the first two faces of a button record; `draw_group` / `rec_btn` looked the
position up under the *drawn* face, so a button in its state-2 (disabled) face missed the map and fell back to the scaled
800 position. Measured on the Options page's Load panel at 640 x 480: the original draws that face at (501, 222), the
port at the scaled (524, 229) — 9 pixels right and 7 down. `OrgArt::draw_keyed` (the position looked up under the
record's first face, then the drawn one) and `rec_btn_rec` (the faces taken from the record of the resolution in use,
`Org_draw_button_rec` 0x629870 reads the record's own sprite bytes) fix it: **Options 640 17,935 -> 2,316**, and the same
lookup fixed one News page button at 640 (**35,303 -> 33,413**). The remaining 2,316 on Options 640 is the one top tab
whose picture differs (2,315 pixels, the same class the third round measured at 640).

**Totals** (`python tools/render_compare.py --suite <w10 suite> --no-oracle`, 13 organiser frames): **1,340,861 ->
1,291,897 differing of 6,507,264**. Options 800 x 600 and 1024 x 768 stay **0**; lawyer 26,483, accountant 23,395,
graphs 2,373, news 162,239 / 33,413 / 169,254, maps 358,915, gangs 98,022, lieutenants 177,638, resources 237,849.

**Also measured:** `Organiser_update` 0x58EFD0 (the game's per-frame page update) does not change a page's frame — the
Gangs page's list is drawn by the draw alone (oracle flag `RO_ORG_UPDATE`, two frames byte-identical).

### 2026-11-25 render-oracle, sixth round: the newspaper's SP text advance (the front page's body follows)

**The newspaper's texts were one pixel per glyph too narrow, and that was the whole front page.** The organiser's SP
fonts (masthead, headline, sub-headline, articles) go through the *same* pen walk as the CText font (`0x6A31E0` width /
`0x6A29A0` draw / `0x6A2F60` own-colours draw): a glyph advances by its width **+ 1**, a space by 4. The port passed
spacing 0 for the SP fonts. Consequence on the shipped save: the 70-character sub-headline measured just under its
579-pixel box and stayed on **one** line, where the original's wrap puts it on **two**; the printed article block under
it (record `+0x140`, sprite 19 #7) then sat one line too high and every text below it moved with it.

**Measured** (`python tools/render_compare.py --suite <w10 suite> --no-oracle`):

| Frame | Before | After |
|---|---:|---:|
| News 800 x 600 | 162,239 | **48,715** |
| News 1024 x 768 | 169,254 | **60,724** |
| News 640 x 480 | 33,413 | 52,825 (worse — see below) |
| 13 organiser frames | 1,291,897 | **1,089,255** |

**The 640 page is worse, and why.** The port draws the SP text at 640 *unscaled* (its own comment: the frame maps only
the text's start, then the glyphs advance at their 800-pixel size), while the original lays the text out in the virtual
800 x 600 grid and maps *every glyph's pen* into the 640 grid. With the extra pixel per glyph the port's 640 text is now
wider than the original's. Fixing it means mapping the pen per glyph at 640 (a change to `Frame::sp_text`'s small path
and to `SpText::draw`, which currently forces `small = false`), then re-measuring the News page and the Graphs title at
640. Open.

**The record the port drew as a "rule" is the printed article block.** `news_rule` draws sprite 19 #7 — which is
**509 x 384**, the article artwork (its own printed filler text), not a 3-pixel rule. The oracle shows the original
drawing it at **(128, 310)** at 800 x 600: the sub-headline record's y (`+0xFC` = 249) + 3 + the sub-headline's height
(30, two lines) — the port's formula, so nothing moved once the wrap was right; the record's own y (280) is its default.
Comments corrected, no code change.

**How the front page is actually drawn** (oracle probes, for the next round): `Organiser_open` lays the paper's texts
out (`0x6AECD0` / `0x6AEEB0`: the paper's name, headline, sub-headline 70 characters for this save, plus the section
pages' articles at open) and the draw `0x477910` draws *six* sprite records (`19 #12` the left page edge, `19 #11`,
`19 #13`, `19 #14` / `19 #15` the sub-headline's brackets, `19 #7` the article block) plus one 80 x 80 portrait blit
(`0x5CF560`). There is no body-text layout at draw time and no glyph drawing beyond the SP text objects: the printed
article is *artwork*, identical for every save (measured: two different saves give byte-identical body pixels in the
port, and the original's body geometry - four columns at x 133 / 261 / 386 / 512, 121 wide, 7 apart - is the artwork's).
`Organiser_update` `0x58EFD0` changes nothing (two frames byte-identical).

**Where the difference now sits** (`orgdiff.py` on News 800): the body block and the headline are equal; what differs is
the sub-headline's second line and the columns' small colour noise, i.e. the 640-style scaling question and the text
measure's residual.

### 2026-11-25 render-oracle, seventh round: the SP text objects' three spacings

The newspaper's SP text objects have three separate spacings in the original, and the port had them conflated. Measured
on the original's own frames (ink bounding boxes and the article block's position):

1. **The line breaks** (`Text_flow` 0x6A3380) walk the pen with the **+1** glyph advance. With 0, the shipped save's
   70-character sub-headline measures under its 579-pixel box and stays on one line where the original wraps it into
   two, which also moves the printed article block below it (record `+0x140`, at (128, 310) = 249 + 3 + 30) — and every
   line of every column with it.
2. **The draw** (`0x6A2F60`, the own-colours path) uses the SP fonts' own spacing, which the organiser sets to **0**
   (`0x6A3310` via `0x5FEDF0` — the port's own `Art::sp` note said so). Measured: the original's masthead ink is 358
   pixels wide where a +1 draw is 371, and its headline 424 where a +1 draw is 444.
3. **The centring offset** `+0x2C` follows the **drawn** width: with the +1 width the port's masthead and headline
   started 10 and 11 pixels left of the original's.

| Frame | Before | After |
|---|---:|---:|
| News 800 x 600 | 162,239 (sixth round: 48,715) | **29,958** |
| News 1024 x 768 | 169,254 (60,724) | **41,967** |
| News 640 x 480 | 33,413 (52,825) | **33,428** |
| 13 organiser frames | 1,291,897 (1,089,255) | **1,034,344** |

**The 640 pen mapping is refuted by measurement.** The brief's next step — map every glyph's pen into the 640 grid — was
implemented twice (with the +1 draw: 52,963; with the corrected draw: **53,438** against 33,428 unmapped) and reverted
both times: the original's 640 text is drawn at the record's own 640 position with its own size, not compressed. The 640
page's remaining difference is elsewhere (below).

**What is left on the News page at 800** (29,958, block map): a full-width strip at y 578..600 (about 13,000 pixels:
the original's paper reaches the frame's bottom, the port's shows the desk picture's wooden border there, although both
draw the page's bottom edge sprite 19 #11 at (57, 575) — `oa.draw` of that record leaves the desk pixels, unexplained
and recorded as the next probe: log the draw and the clip at that point), the sub-headline's rows (y 240..310, the
brackets and the second line), and two 16-pixel corners at the top.

**The wrapped sub-headline keeps the centred attempt's offset, computed in the wide box.** The original's centred
layout (`0x6AEEB0`) runs first and stores `+0x2C`; the left set (`0x6AECD0`) that follows for a wrapped sub-headline
keeps it. Measured on the original's frame: the second line ("CHARGES!") starts at x 72 = the wide box's 50 + 22, and
22 = (664 − 620) / 2 for the drawn width 620 — the 579 portrait box would give 0 (the text overflows it), which is what
the port drew. With `sub_headline`'s centred attempt in the wide box: News 800 12,444 → **11,789**, News 1024 38,947 →
**38,292**, News 640 unchanged (22,414). What remains at 800 (218 components) is the sub-headline's *words* one by one
(each 0.4-2.1 k pixels, mean colour delta ~100) — a word-spacing drift within the lines, not a misplaced block: a space
advance of 5 instead of 4 was tried and made it much worse (22,345), so the space advance stays 4 and the drift's cause
is open (`TODO(verify)`: the original's `Text_flow` word widths at 800).

**Totals after this round**: 13 organiser frames **1,291,897 → 1,000,796** differing of 6,507,264 (News 800 162,239 →
11,789, News 1024 169,254 → 38,292, News 640 33,413 → 22,414).

### 2026-11-25 render-oracle, eighth round: the Gangs list's artwork and the newspaper's sub-headline

**The Gangs member list's panel was found by tracing the original's own draw.** Hooks on the organiser's draw routines
(`Org_draw_spr` 0x629820, `Org_draw_group` 0x629B10, `Org_draw_button_rec` 0x629870, `Sprite_draw` 0x6A0820,
`Display_blit_surface` 0x5CF560, BltFast 0x5CF7C0, the fill 0x5CF350) over the Gangs page's frame list every record the
original draws and where. The member list's artwork is `ClipboardB.spr` (file 26) **sprite #244, 357 x 338**, drawn at
**(48, 272)** through `Org_draw_spr` with the record at 0x7AC8E0, followed by three plain `Sprite_draw` calls: **#241 at
(367, 430)**, **#247 at (355, 495)**, **#248 at (357, 504)** — the red-boxed gangsters icon and the grid icon with its
arrow. The port drew none of them. Also measured: the member names are *not* drawn by the list widget `0x53E610` (that
is the portrait draw: five calls at (59, 73) and (484, 56/142/228/314), one per portrait); the panel's 640 twin is the
first record at 0x7A7BF0.

**Measured** (`python tools/render_compare.py --suite <w10 suite> --no-oracle`):

| Frame | Before | After |
|---|---:|---:|
| Gangs 800 x 600 | 98,022 | **15,399** |
| 13 organiser frames | 1,000,796 | **908,624** |

The Gangs page also needed the page-bottom clip the Newspaper page got last round (its card and list reach the book's
bottom, y 577..600: two components of 8,411 and 5,721 pixels): both pages now clip to the book's height, the other pages
keep the measured 529.

**The newspaper's wrapped sub-headline** (the 218 word-sized components): measured on the original's frame, it is drawn
in the **portrait record** `+0x122` (both lines start at x 136 = its 135), **left-aligned and not justified** (the
original's words are separated by less than 12 pixels; the port ran `Text_flow`'s justification and spread them to
16-pixel gaps), laid out in the **wide box** (the original's line 1 is 565 pixels wide and ends with the `"TRUMPED UP"`
quote; with the portrait box the port's broke one word early at 502). News 800 11,789 → **9,743**, 640 22,414 →
**18,267**, 1024 38,292 → **36,246**. What is left at 800: the portrait (1,806 pixels, a state difference) and the
sub-headline's words drifting a few pixels (a leader-font advance of glyph width + 1 measured worse: 11,319).

## The whole comparison in one table (render-oracle lane, 2026-11-25)

Every number below is a pixel comparison between the original's own rendering (the oracle: `tools/oracle/render_oracle.py`
on the player's install, run at 800 / 640 / 1024 with the saved games' state) and the port's headless render
(`target/release/game.exe --png`). Counts only; each row names the command that reproduces it and the class of what is
left. Frames whose surfaces are stored by the suite are re-compared with
`python tools/render_compare.py --suite <suite> [--no-oracle]`.

| Frame set | Size(s) | Frames | Pixels compared | Differing | What is left / class |
|---|---|---:|---:|---:|---|
| Street view (saves A/B/C, default, scrolled, flipped, cut-away) | 800 | 9 | 4,320,000 | **0** | — |
| City Plan (saves A/B/C x 3 scrolls) | 800 | 9 | 3,833,928 | **0** | — |
| Street at 640 / 800 / 1024 / the real 792 x 551 client | 640-1024 | 8 | 2,260,072 | **0** | — |
| City Plan at 640 / 800 / 1024 / the client | 640-1024 | 8 | 3,112,056 | **0** | — |
| Street after 100 / 1,000 / 3,000 / 10,000 ticks, the draw-time `Civilian_tick_periodic` off | 800 | 6 | 2,880,000 | **0** | — (closed as a draw-time effect, `docs/decisions/render-oracle.md`) |
| Front end (13 pages, outside the GDI controls) | 640-1024 | 13 | 2,710,446 | **0** | the controls' and text pixels are GDI-drawn (item 5, open) |
| Person popup, frame + title + strip (the same hood, the same place) | 800 | 1 | 7,516 | 2,975 | the strip's 24 button rows (the oracle cannot set their state) |
| Person popup, street client (the same Civilian, the same place) | 800 | 1 | 16,244 | **0** | — |
| Building window (tile 102, 42, `Office`; the client's common area) | 800 / 640 / 1024 | 3 | 126, 42,336 each | **5,040** each | the header's portrait/name state and the body's vertical offset (the title and the line pitch are equal now) |
| Building window (tiles 102, 41 / 102, 43, `Tenement block`) | 800 | 2 | 49,056 each | **8,040** each | the same class |
| Graph Organiser page | 800 | 1 | 480,000 | 2,373 | text only: the title and the gang-tab labels |
| Game Options | 800 / 1024 | 2 | 1,266,432 | **0** | — |
| Game Options | 640 | 1 | 307,200 | 2,316 | one top tab's picture |
| Newspaper | 800 / 1024 | 2 | 1,266,432 | 46, 9,743 + 36,246 | the portrait (state), the sub-headline's residual word drift |
| Newspaper | 640 | 1 | 307,200 | 18,267 | the same classes, plus the 640 text sizing |
| Gangs | 800 | 1 | 480,000 | 15,399 | the right page's portraits and business icons (state), the card's name text |
| Lawyer | 800 | 1 | 480,000 | 26,483 | the staff card's picture and the 40 x 40 stat boxes (state) |
| Accountant | 800 | 1 | 480,000 | 23,395 | the sheet's values / the staff card (state) |
| Lieutenants | 800 | 1 | 480,000 | 177,638 | the City Plan *window* behind the page (its scroll state), not a page composition |
| City Maps | 800 | 1 | 480,000 | 358,915 | the same map-window state |
| Resources | 800 | 1 | 480,000 | 166,643 | the panels are now mode-gated (a bare entry shows none); left: the right page's paper record (158,112 px, delta 37), the card's stat boxes and small icons (state) |
| **Organiser, 13 frames (the suite's per-frame table)** | 640-1024 | 13 | **6,507,264** | **832,728** | the classes above, summed |
| **Organiser, 640 x 480, all nine pages (suite640)** | 640 | 9 | **2,764,800** | **524,484** | Options 0, Graphs 2,605, Accountant 14,593, News 15,893, Gangs 18,310, Lawyer 18,469, Resources 108,124, Lieutenants 114,469, City Maps 232,021 |

Reproduce: `python tools/render_compare.py --suite <suite file> --no-oracle --table out.md` for the organiser (13 frames,
one palette per screen size, the original's surfaces from the earlier oracle runs); the street / plan / front-end rows
are `render_compare.py --manifest` and `ui_measure.py --section menu` runs whose surfaces and pictures are in the lane's
private work folder. The oracle itself: `python tools/oracle/render_oracle.py --game <install> --snapshot <snap>
--script <script>`; `--suite` runs it once per save when the surfaces are missing.

**The last 640 tab (Game Options 640, 2,316 pixels).** Cropped and compared: the *selected* tab (the Options tab under
the Options page) is drawn with the original's red highlight, while the port draws it as an unlit tab. At 800 x 600 the
same page is pixel-identical, so the mechanism (the group's background carries the unlit tabs, the selected item is
overdrawn with `pressed + i`) is right and the difference is the 640 sprite bank's numbering: `Group::load` reads the
640 twin record (its own `pressed` byte) and `draw_group` uses it, so the index is taken from the 640 table but the
sprite it names in the 640 bank is the unlit one. Next probe: dump the 640 banks (`dump_org_sprites` after
`org_art::select(640, 480)`) and find which index in the 640 bank is the lit tab.

### 2026-11-25 render-oracle, tenth round: the person popup's street client, measured

**The popup's street client was missing one thing in the oracle and one in the port.**

- *Oracle:* the popup's own draw passes `StreetDraw_region` 0x5C5400 the rectangle (8, 68, 124, 155) but painted
  nothing until the game's drawing state held the street view's values — the cut rectangle's percentages
  (`+0x2538` / `+0x253C`), the two view flags (`+0x2534` the Remove Buildings key, `+0x984`), the eight region slots
  `+0x2EE8` and the DirectDraw clip rectangle. `Scene.street_state` now sets them for the popup too (the same values
  `Scene.street` set), and the popup's client draws: a Civilian object (type 0x10, vtable 0x7803C0) is the class the
  scroll reads a position from (`+4` = x low word, y high word, sub-tile `0x30 0x30` at `+8`) — the most-wanted slots
  hold hood objects whose `+4` is a code address, so `mwK` cannot drive the client. New script spelling `civK`.
- *Port:* the popup's client was `place + (4, 21 + 24)` tall `155 - 24` — the strip *shrinking* the client. The
  original's client is the whole square below the title bar, (8, 68, 124, 155), the strip drawn *over* its top rows.
  With the port's shorter client the same street picture sat **12 pixels lower** (a 1.000 match at dy = 12).

**Measured** at 800 x 600, both engines on the *same* person (`civ0`, both sides "A. Driver", the same place (4, 47)):

| Region | Pixels compared | Differing |
|---|---:|---:|
| The popup's client (the street view) | 16,244 | **0** |
| Its frame, title bar and strip's background | 7,516 | 2,975 |
| The whole popup | 23,760 | 2,975 |

The 2,975 are exactly the strip's 24 button rows (`(8, 68, 124, 24)` = 2,976 pixels): the port draws the five strip
buttons, the original's constructed popup draws the strip's dark band only because the buttons' state fields
(`+0x94` zones, `+0x40` strip) are set by the popup's *update* (0x4A8D20 / the click handlers), which the oracle does
not call — so that row is a tooling gap, not a port difference (`TODO(verify)` the states at open).

**The 640 tab highlight, measured.** Dumping *both* art sets (`dump_org_sprites` now writes `%TEMP%\orgspr` for 800 and
`%TEMP%\orgspr640` for 640; the 640 bank's file 2 sprites 1..4 are the four *lit* tabs at 67 x 37-38) and matching the
original's Options page at 640: its lit tab **is** sprite 4 of the 640 bank, drawn at **(531, 2)** (a 1.000 match). The
port draws it at (530, 0) — a 1-pixel x and 2-pixel y difference, which is why the whole 68 x 39 tile (2,316 pixels)
differs; the *sprite* is right. The 640 coordinate list of the nav group is **not** the source of that position: using
the group's `items.r640` and the 640 record's x moved the tab further (Options 640 2,316 → 4,306), so that change was
reverted. Next: the 640 record's own position for the pressed tab (`+0x13C8`-relative nav records) or a `virt_640` of
the 800 offset (`map(663) = 530` is what the port uses; the original's 531 needs virtual 664).

**The table's totals after the tenth round** (the same commands as above): the organiser's 13 frames are
**6,507,264 compared / 908,624 differing** — Options 800 and 1024 **0**, Game Options 640 2,316 (the lit tab's 1-pixel x
/ 2-pixel y offset), Graph Organiser 2,373 (text), Newspaper 800 9,743 / 640 18,267 / 1024 36,246, Gangs 15,399 (its
right page's portraits and business icons are state, the card's name text), Lawyer 26,483 and Accountant 23,395 (the
staff cards' pictures and stat boxes = state), Lieutenants 177,638 / City Maps 358,915 (the map *window* behind the page
and its scroll state), Resources 237,849 (the original enters this page only from a lieutenant's item). The person
popup's chrome and client are now **0 differing** (23,760 compared, the strip's 24 button rows excepted - the oracle
cannot set their state).

### 2026-11-25 render-oracle, eleventh round: the 640 tabs (fixed), the building window (measured)

**The 640 nav tabs are drawn at the 640 record's own positions (fixed).** At 640 the nav strip's record is (327, 0) and
its coordinate list (list 4) is (0, 68, 136, 204) with y 2 — so the fourth right tab is **(531, 2)**, which is exactly
what the original's own Options page draws (sprite 4 of the 640 bank, a 1.000 template match). The port used the 800
constants (408 + [0, 86, 171, 255]) mapped down to (530, 0): a 1-pixel x and 2-pixel y offset that made the whole
68 x 39 tile differ. **Game Options at 640: 2,316 → 0 differing** (the page is now pixel-identical at all three
sizes), Newspaper at 640 18,267 → 15,893.

**A 640 suite for all nine pages** (`suite640.txt`, one oracle run at 640): 2,764,800 pixels compared, **608,529
differing** — Options **0**, Graphs 2,605, Accountant 14,593, News 15,893, Lawyer 18,469, Gangs 59,945, Lieutenants
114,469, Resources 150,534, City Maps 232,021. The tab class is gone from every one of them.

**The building window is now reachable in both engines and measured.** Oracle: the type-10 window is opened the way the
game opens it — `Popups_add_location` 0x752BD0(popups manager = game `+0x14E0`, a label record whose bytes `+4` / `+5`
are the tile) — and drawn through its slot 5 (`building NAME tx ty` script line). Port: a new `--building X,Y` aid
(`BuildingWin::open` for the tile, with the tile selected so the window is not cleared). Both place the window at the
same spot: frame (4, 47), client width 224. Measured for tile (102, 42) at 800 x 600: the client's common area
(224 x 189) is **42,336 pixels compared, 7,989 differing**, and the differences are named:

- **the title**: the port's title (the tile's text record, phrase form 1) carries the phrase's article and a leading
  word the original's title does not have; the original's title is the business *type name* alone, which is none of the
  record's five phrase forms (measured: forms 0..4 of the tile's record printed at run time, none equal to it);
- **the header and the portrait**: the original draws the *owner's* name, centred, with **no** portrait, while the port
  draws a portrait plus another person's name — a state difference in which person the window takes as the
  controlling owner;
- **the client height**: the original's is 189, the port's 259 (its text fit did not shrink it).
The values (`Float: $9,478,377`, `Value: $192`, `Security: Very High`) are equal.

**The building window's title is the tile's name (fixed).** `BuildingWindow_refresh` 0x6B10A0 sets the title through
`Window_set_title` 0x7389C0 from the tile's name — virtual `+0xF8` 0x5268E0, the news text record's first string
([`sim::news::tile_name`]) — while the port took the record's *phrase* form 1 (with its article). The title bar now
compares **4,704 pixels with 118 differing** for tile (102, 42) at 800 (`Office`), and the port prints the type names
for five tiles of the save (`Office`, `Tenement block` x4).

**Sweep of the building window** (client's common area, the oracle's own `Popups_add_location` frame vs the port's
`--building`), after the title fix:

| Tile | Type | Size | Oracle client | Port client | Compared | Differing |
|---|---|---|---:|---|---:|---:|
| 102, 42 | Office | 800 | 224 x 189 | 224 x 259 | 42,336 | 7,989 |
| 102, 41 | Tenement block | 800 | 224 x 219 | 224 x 259 | 49,056 | 9,286 |
| 102, 43 | Tenement block | 800 | 224 x 219 | 224 x 259 | 49,056 | 9,286 |
| 102, 42 | Office | 640 | 224 x 189 | 224 x 259 | 42,336 | 6,063 |
| 102, 42 | Office | 1024 | 224 x 189 | 224 x 259 | 42,336 | 7,989 |

What remains is one class: **the client height and the header**. The original's client is 189 (office) / 219 (tenement),
the port's 259 for both — its text fit's body line count is larger than the original's, which counts the body's lines
only (the header beside the portrait is not counted). The header itself differs in *which person* it names and that it
draws a portrait: the original's `+0x170` (show person) is 0 when the tile's controller is the player's gang object —
then the header names the gang and no portrait is drawn — while the port's controller for the same tile is a hood, so it
draws his portrait and name. Recorded for the next round with that rule.

**The 640 Gangs page's member-list panel is now at its 640 record position (fixed).** The panel's record has a 640 twin
at 0x7A7BF0: **(45, 218)** — its 800 twin is (48, 272). The port mapped the 800 position down (`virt_640`), and then
`oa.draw`'s 640 path mapped it again. Drawn raw at the record's position (with the frame's `small` off, as the nav tabs
now are): **Gangs at 640 x 480 59,945 → 18,310 differing** (the 800 page unchanged at 15,399). The three icons beside
the panel are still mapped from the 800 positions (the original draws them with plain `Sprite_draw` calls, no record).

**The 640 pages' remaining classes** (the 640 suite, 2,764,800 compared / **566,894** differing after the two 640 fixes):

| Page | Differing | Class |
|---|---:|---|
| Game Options | **0** | — |
| Graphs | 2,605 | text only |
| Accountant | 14,593 | the sheet's values and the staff card (state) |
| Newspaper | 15,893 | the portrait (state) and the sub-headline's residual word drift |
| Gangs | 18,310 | the right page's portraits and business icons (state) |
| Lawyer | 18,469 | the staff card's picture and the stat boxes (state) |
| Lieutenants | 114,469 | the City Plan *window* behind the page (its scroll state; the oracle's page draw does not draw that window) |
| Resources | 150,534 | the mode group's state: the original's bare entry has no mode chosen, the port's had mode 0 (its auto-picked holder's panels). Removing the panels measured **worse** (800: 251,112 against 237,849), so the original draws part of the panel area after all — recorded, not changed |
| City Maps | 232,021 | the same map window: **one component of 231,308 pixels** at (44, 40) 553 x 419, the plan against blank paper |

### 2026-11-25 render-oracle, thirteenth round: the Resources page's mode group

**The Resources page's panels are gated by the mode group `+0x828` (fixed).** The original's bare
`Organiser_set_pages(10, 10)` draws the holder card and the page's records but **no** weapon / vehicle panel; the port's
`res_mode` started at 0 (vehicles) and drew the panels for an auto-picked first holder. The panels now need a chosen
item (the state the original is in when a lieutenant's Vehicles / Weapons item opens the page; the port's mode click
sets it): **Resources 800 x 600 237,849 → 166,643**, **640 x 480 150,534 → 108,124**. What is left at 800 is one
component of 158,112 pixels over the right page (409, 49) 338 x 526, mean colour delta 37: the original's right page is
a lighter paper than the port's there, i.e. a page-art record, with the card's stat boxes and the small icons beside it
(state).

**The City Maps / Lieutenants map window: the plan is drawn, the scroll is set by the window's update.** The oracle now
draws the map windows' own plan (`CityPlanView_draw` 0x4EE5B0 over the window list, after the page): the original's
frame then shows the plan, and the measured window state is (44, 40) 552 x 419 with scroll `+0x118` / `+0x11C` = (0, 0)
at 640 — but the *port* centres the view on the HQ, and the original's own update (0x5E5050, not called by the oracle)
is what centres it in the real game. Setting the port's scroll to the oracle's (0, 0) measured *worse* (231,576 →
237,037 at 640), so the centring stays and the class is recorded: the harness needs the map window's update, not a port
change.

**The building window's client height and header (fixed).** Measured on the original's own window (tile 102, 42, the
`Office`, at 800 x 600): its client is 224 x **189**, its body lines start at the client-relative 102 with a **15**-pixel
pitch (102, 117, 132, 147, 162 in the picture) and the height is the body's top plus one line per body line plus **one
more line** of bottom padding: 24 (strip) + 75 + 15 x (5 + 1) = 189; the tenement tiles give 219 = 24 + 75 + 15 x (7 + 1).
The port used a 14-pixel line and no bottom line (client 259 for both). Now: `LINE` = 15 with the extra line, and the
port's drawn client is 190 for the office (1 pixel from the original's) and its body block sits at the same pitch.
The **header** was keyed on `show_person` (virtual `+0x170`, the *portrait's* flag): for a gang-controlled tile that flag
is 0, so the port printed the nobody-running-it text where the original names the gang — the gang object's recorded boss
name (`+0x7F4` first / `+0x810` nick / `+0x802` second; measured: the original's header is that name, with no portrait).
`text::header` now names whoever runs the place whenever there is one, and `fields` fills the name from the gang record
for a gang controller (and clears `show_person`, so no portrait). Measured on the client's common area:

| Tile | Type | Size | Before | After |
|---|---|---|---:|---:|
| 102, 42 | Office | 800 | 7,989 | **1,322** |
| 102, 41 | Tenement block | 800 | 9,286 | **8,040** |
| 102, 43 | Tenement block | 800 | 9,286 | **8,040** |
| 102, 42 | Office | 640 | 6,063 | **1,322** |
| 102, 42 | Office | 1024 | 7,989 | **1,322** |

**The header's shop-front frame is for an unrun business only (fixed).** The original's own window for a
gang-controlled `Office` (tile 102, 42) has plain paper where the port drew the `BuildingWindow.spr` shop-front frame
(frame 9): measured ink in the header area 2,586 (port) against 546 (original). The frame now needs a tile with **no**
controller. Result on the client's common area: `Office` **5,040 → 1,322** at 800, 640 and 1024; the `Tenement block`
tiles stay at 8,040 (they have another header state - a shop front or a different name - still to identify).

### 2026-11-27 render-oracle, sixteenth round: the building window, pixel-identical outside the portrait

The highest open screen with measurable pixels from the previous round's list (the building window: 1,322 on the kind-2
office, 8,040 on each tenement tile) was measured with a new suite kind and reduced to **0** outside one square. The
suite: `frame building NAME SAVE RES at=X,Y [mask=portrait]` - the port's `--building X,Y` against the original's
`Popups_add_location` 0x752BD0 window, compared over the window's **client rect** (frame + (4, 21), the client size the
original's own log reports). Repro: `python tools/render_compare.py --suite W\suite_bld.txt --table OUT.md`.

| Tile (kind) | Size | Before | After, outside the portrait square | After, whole client |
|---|---|---:|---:|---:|
| 102, 42 (office, gang object) | 800 | 1,296 | **0** | 5,174 |
| 102, 42 | 640 | 1,296 | **0** | 1,766 |
| 102, 42 | 1024 | 1,296 | **0** | 5,174 |
| 102, 41 / 102, 43 (tenement, hood) | 800 | 7,913 each | **0** | 4,769 each |
| 102, 41 | 640 | 7,913 | **0** | 997 |
| 102, 41 | 1024 | 7,913 | **0** | 4,769 |

Four classes, each measured and fixed in the port (`docs/status/render-oracle.md`, sixteenth round, has the addresses):

- **the header's ink**: `BuildingWindow_build_text` 0x6B1840 passes each piece's colour to `Text_flow` 0x6A3380, and the
  header's 0x6B4BC0 is index **0x15** (red **0xB0** while underpaid) - the port drew 0. 546 pixels (office) / 647
  (tenement), plus the body's coloured pieces (the pay line's wage, 98 pixels).
- **the body's tab bytes**: five `\x01` per label move the pen to the **80**-pixel stop (0x6A31E0's counter); the port
  drew one space instead. 750 / 862 pixels.
- **the strip's shut down / sell states**: `BuildingWindow_refresh` 0x6B10A0's office test compares the block's centre
  tile with the **virtual** tile (window `+0x14C`, a linked part's anchor), not the clicked one. Measured: tile (102, 41)
  -> anchor (101, 42) -> office (102, 42) `+0x56/+0x58` = (101, 42) -> bytes `+0x122` / `+0x123` = 2. 776 pixels.
- **the portrait**: 0x6B09B0 calls `Portrait_draw` 0x53E610 when window `+0x114` and `+0x170` are set - `+0x170` is 1 for
  a gang-object controller too (the emulator's log), so the controller's own face is drawn where the port had none (the
  previous round's "no portrait" was the missing heads object in the harness).

**The portrait square (client 0, 24, 80, 80) is still a harness gap**, not a port difference, and is masked in the suite's
`mask=portrait` rows: the snapshot's heads object is the 64 x 64 set (a 640 organiser load wrote it) while the port draws
the 80 x 80 set at 800 / 1024, and the portrait's hat / clothes come from `rand()` picks whose `srand` the oracle does not
reproduce. At 640, where the sizes agree, the face matches and the random parts are the 1,766 pixels above.
`TODO(verify)`: a snapshot after an 800-wide organiser load, and a `srand` hook.

### 2026-11-27 render-oracle, seventeenth round: the Resources page's right page, and the portrait square's gaps

The highest open screen by pixel difference was the **Resources page**: 166,643 of 480,000 at 800 x 600, one
158,302-pixel component over the right page (409, 49, 338 x 526). The original's own draw list (hooks on the record
draws 0x629820 / 0x629870 / 0x629B10 and the blits) has **no right-page paper sprite** for page pair (0xA, 0xA), so
its right page is the book picture's printed page; the port's `page_art` laid `LT_RIGHT1` #0 there. Fixed
(`organiser.rs`), with the test `resources_page_leaves_the_right_page_to_the_book`:

| Frame | Before | After |
|---|---:|---:|
| Resources 800 x 600 | 166,643 | **8,341** |
| Resources 640 x 480 | 108,124 | **8,463** |
| 13 organiser frames | 832,728 | **674,426** |
| 640 suite (nine pages) | 524,484 | **424,823** |

Left at 800 (looked at, not split): the card's title line the port draws (~200 px), the card portrait's place and the
clipboard hand over it, and the left action column's icon faces (~1,500 px in (16..56, 384..576)).

The building window's portrait square (the previous round's harness gap): the CRT `_srand` 0x76B150 is hooked now, and
the organiser's own loader does build the 80-pixel heads at 800 - but the original's window then draws **no** portrait
(0 of 4,096 square pixels), because the face is built by the organiser's *page draws* into a per-person cache and the
window's own portrait object (window `+0x114`) is not built in the oracle's path. `TODO(verify)` its builder; the
square stays masked (7 building frames, 278,432 compared, 0 differing either way).

### 2026-11-27 render-oracle, eighteenth round: the Resources page's remainder

| Frame | Before | After |
|---|---:|---:|
| Resources 800 x 600 | 8,341 | **8,060** |
| Resources 640 x 480 | 8,463 | **8,207** |
| 13 organiser frames | 674,426 | **673,864** |
| 640 suite (nine pages) | 424,823 | **424,311** |

The fixed class: the Resources card no longer draws the holder's team name (record `+0x70`, (95, 50, 195 x 21)) — the
original's page has plain page there and the text's two writers are the *Lieutenants* left draw's calls. Test
`resources_card_draws_no_team_text`.

Named, not changed: the tab column's three unoccupied slots (5,012 px: 0x46FD00's head loop walks eight `+0x170`
records, the port's list has five), and the card portrait's clothes (~2,171 px: the seed and the clothes-set pick agree
with the original's - 11,243 and `rand()` 3985 % 4 = 1 - so the difference is inside the set's sprite mapping in
`Heads.dat`, which is the lawyer / accountant / gangs cards' class too).

### 2026-11-27 render-oracle, nineteenth round: the tab column's disabled faces

| Frame | Before | After |
|---|---:|---:|
| Resources 800 x 600 | 8,060 | **6,639** |
| Resources 640 x 480 | 8,207 | **7,309** |
| 13 organiser frames | 673,864 | **672,443** |
| 640 suite (nine pages) | 424,311 | **423,413** |

The Resources page paints the lieutenant tab group `+0x660` with the states in the organiser's array `+0x3B3C`
(`Organiser::res_tabs`), which its entries set (Weapons 0x531030, Vehicles 0x5312D0 and their jump buttons 0x531170 /
0x5315B0): each lieutenant slot plain, the empty slots disabled, the holder's slot pressed, a rank head on every tab
that is not disabled, as on the Lieutenants page. The measurement above reached the page without an entry, so the array
was still zero and the book picture's printed hoods stayed visible in the three empty slots; the port keeps that for a
bare entry only (corrected 2026-12-22 after an owner report). Tests `resources_tab_column_has_no_disabled_faces`,
`resources_entry_disables_the_empty_tabs`.

The clothes-set tables were decoded and the port's parse and picks verified (Heads_load 0x713950, the set reader
0x713360, `Portrait_build` 0x53D690): the set layout, the single `rand()` for the set and one per layer-0 part with
layer 1 copying them, and with the original's seed (11,243) the picks agree - so the card portrait's remaining garment
difference is inside the chosen set's sprite-index -> bank mapping (`TODO(verify)`).

### 2026-11-27 render-oracle, twentieth round: the four remaining pages split

No port change: the pages were split into connected components and each class named (Lawyer 26,483, Accountant 23,395,
Gangs 15,399, News 9,743, Graphs 2,373 at 800 x 600). The classes: the staff cards' portraits (seed quirk below), the
Lawyer's five 40 x 40 case boxes (the original has art in all five, the port one) and the Accountant's two (both
empty), the card's button row drawn in state 2 where the original's strip is empty (~2,529 lawyer, ~4,500 accountant),
the Gangs right page's six cards and left column (state), the News sub-headline's words (~7,580) and the Graphs labels
(text positions).

**The portrait question is settled**: `Portrait_blit_sprite` 0x53F770's arguments per build (hooks installed before
`Organiser_open`) show the organiser's card builds are seeded with the *heads objects' addresses* (0x33434FC0 /
0x334404A0), not with the person's id, so their garment picks follow the heap layout and cannot be reproduced; the
per-part draw order (photo, layer-0 parts, the five face sprites, layer-1 parts) is the port's. The portraits stay
recorded, not chased.

### 2026-11-27 render-oracle, twenty-first round: portraits masked by design, the lawyer's tabs verified

The card portraits are now **masked by design** in the organiser suite (`mask=x,y,w,h` on organiser frames), because the
original seeds them from heap addresses: Lawyer 26,483 -> **18,248**, Accountant 23,395 -> **15,116**, Gangs 15,399 ->
**11,847**, News 9,743 -> **7,936**, the 13 frames 672,443 -> **650,570** (6,478,443 compared).

The Lawyer's five 40 x 40 "case boxes" are the report tab group's printed background; the port covers four of them with
`disabled + i` tab sprites because its `law_states` computes `[0, 2, 2, 2, 0, 2]` - which is exactly `Lawyer_state`
0x600940's own branches applied to the emulator's fields (checked tab by tab in the status file). The oracle's frame
shows every tab enabled because it never runs 0x600940, so this is a harness gap, not a port difference
(`organiser::lawyer::tests::tab_states_match_the_builders_rule_week10` pins the states).

### 2026-11-27 render-oracle, twenty-second round: the state builder, and two text experiments refuted

The lawyer page's state builder `Lawyer_state` 0x600940, run from a probe, sets the tab bytes to
`[0, 2, 2, 2, 0, 2, 0, 0, 0, 2]` - exactly the port's states - but a frame drawn after it is broken over the whole
picture (203,032 differing against 26,483; cyan pixels in the title strip), so the harness cannot use it that way; its
callers are the page handlers, not `Organiser_update` 0x58EFD0.

The newspaper's sub-headline grows by exactly **4 pixels per space** in the original (word starts +4, +8, ... +32 across
the line; the SP fonts' space glyph is 8). Widening the drawn space alone measures 7,936 -> 20,640, the drawn plus
measured space 164,483, so both are refuted; the untried combination is a drawn/centring width of 8 with the wrap at 4.

The Gangs card's portrait (1,565 px at (63, 120)) joined the by-design masks: Gangs 800 11,847 -> **10,282**, the 13
organiser frames 650,570 -> **649,005**.

### 2026-11-27 render-oracle, twenty-third round: street and plan at several ticks, and the plan's overlays

Street and City Plan after 10 / 1,000 / 3,000 ticks at 640 / 800 / 1024: **7 frames, 3,221,616 pixels compared, 0
differing** (sprite calls all matched: 143 / 155 / 221 / 104 / 314), so people, vehicles, their animation frames, the
sprite order and the plan are equal at three tick counts; the lane's 23-frame street suite stays at 213 pixels, on the
one frame drawn with the original's draw-time periodic **on** (the documented draw-time turn).

The City Plan's overlays are measurable now (the oracle's `plan` line takes the window's `+0x1C8` flag word, the suite's
`overlay=<hex>`), and **Land Value and Crime Hot Spots are pixel-exact** (0 of 425,992); Security 157,703, Hostility
27,335 and Controlled Businesses 46,912 differ because the original's block overlay columns are uncomputed (its security
overlay is 175,053 pixels of the table's first colour, i.e. level 0 everywhere) - a harness gap, not a port difference.

The front end re-measured: 13 pages, backgrounds **0 differing** outside the port's control boxes (the dialogs' own
controls and text stay GDI-drawn, the long-standing blocker).

### 2026-11-27 render-oracle, twenty-fourth round: the plan overlays' derivation, and the popup update

The Security / Hostility block columns are derived **by the plan draw itself** (`CityPlanView_draw` 0x4EE5B0 calls
0x555F30 / 0x555C10 per visible block: 25 and 10 calls measured), *after* it has picked the colours from the
not-yet-derived bytes: one block reads `[0, 0]` at the call and `[0, 255]` after it, and drawing three times in a row
changes the frame by 6,491 then 6,373 bytes. So an overlay frame is a step of a sequence while the port draws the fixed
point - the last round's overlay comparison is apples to oranges, and the honest measurements are N frames on both
sides or the derived bytes (recorded for the owner: the port's eager derivation is a deliberate difference).

The week-end / quit boxes stay equal (frame, fill, buttons); the court / FBI / election boxes are the same `msgbox`
engine, whose texts need the original's `Week_end` path (no `week` step in the oracle yet). The person popup's strip
update `0x4A8D20` fails on a null call from `0x4A8D9B` (an object the harness does not build), so its 2,975 pixels stay
excluded; the `RO_POPUP_UPDATE=1` probe is kept for the next round.

### 2026-11-27 display quality audit (owner goal 3): what was missing, and the two new tests

The owner's decision on the plan overlays is recorded (`docs/decisions/render-oracle.md`): the port keeps its eager
derivation, the original's transient first frame stays a documented difference.

The audit of `crates/platform`: integer scale, aspect-correct letterbox, smooth-by-default, per-monitor DPI awareness
(V2 + `WM_DPICHANGED`), resizable window, F11 / Alt+Enter fullscreen with the `WINDOWPLACEMENT` save / restore and
16:9 / ultrawide centring were all present. Added: **`display::frame_to_client` / `frame_to_client_last`** (the reverse
of the mouse mapping, exact via `ceil` against `to_frame`'s `floor`), the module doc's wrong "nearest neighbour by
default" line (smooth is the default), two ultrawide clients in the test matrix, and two tests:
`ultrawide_and_wide_clients_stay_centred_and_shaped` (1920x1080 / 2560x1080 / 3440x1440 / 3840x1600 x 640x480 /
800x600 / 1024x768 x fit / integer / stretch; pinned: 2560x1080 fit shows the 800x600 frame as 1440x1080 at x 560,
1920x1080 fit the 640x480 frame as 1440x1080 at x 240, integer 800x600 at (560, 240)) and
`frame_pixels_map_both_ways` (every mode and client size; down-scaled frames skip pixels, so the inverse is checked on
the shown ones). The 640x480 / 800x600 / 1024x768 frame stays the render, so every parity measurement is untouched.
