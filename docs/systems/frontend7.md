# Front end, run 8: street people sounds, popup placement, 640 faces / fonts / map record

Status: **code-read** (2026-10-28). No EmuCall goldens: the three pieces are either window / sound-manager code
with side effects (popups, scan) or table data read straight from the exe (records). Unit tests:
`ambient::tests::people_cries_and_shots`, `popups::tests::*`, `portrait::tests::faces_640_and_800`,
`org_art::tests::map_record_640`, `org_art::tests::fonts_640_and_800`. Names: `re/names_frontend7.csv`.

## 1. People sounds in the street view (`crates/game/src/ambient.rs`)

`Sound_object_count` 0x6A83D0 gives every person type 0x10..0x22 one sound part; `Sound_object_sample`
0x6A89D0 picks its sample (decomp `the project notes`):

- **There are no footsteps.** The samples 0x33..0x37 (men, `0x33 + rand % 5`) and 0x39 / 0x3A (women,
  `0x39 + (rand & 1)`, `+0x28` bit 0) play when the person's life state (bits 27–29 of `+0x24`) is **1 = dying**
  (`Person_begin_dying` / `Person_die` set it) and the animation frame `+0xF` < 5, once per candidate record
  (flag 0x10), not while the record holds a channel (flag 1). They have priority 3 (gunfire 2) and are the same
  samples `Sound_play_kind` 4 / 5 uses for the burst after shots: death cries. audio.md first called them
  footsteps; corrected there.
- **Combat noises** while the person's shot counter lasts; `Sound_candidate_part` 0x6AB330 returns 1 only for a
  heard record that holds no channel, and only then is the counter decremented:
  - 0x11, 0x13 (counter `+0x74`), action `+0x11` = 7: body set `+0x58` 1 → 0x3E, 2 → 0x2C, 9 → 0x2D, 10 → 0x29;
  - 0x19 (`+0x7B`), action 7 and body 6 (camera) → 0x3E;
  - 0x1C..0x1F (`+0xC5`): actions 7 / 8 / 9 by body: 1 → 0x3E, 2 → 0x2C, 3 → 0x3C (even CRT `rand`) / 0x2A and
    flag 0x20 (both samples loop: tommy-gun burst), 4 / 5 (only when not playing) → 0x32 (even) / 0x31,
    9 → 0x2D, 10 → 0x29; action 0xB → 0x30; 0xC → 0x44 (even) / 0x43; 0xE → 0x2D; 0xF / 0x10 with body 0 → 0x40
    (even) / 0x30, with body 11 → 0x42 (even) / 0x41. Any other action while flag 0x20 is set: the burst's channel
    is released and the tail plays, 0x2B after 0x2A, else 0x3D (both one-shots); flag 0x20 clears.
- The counters are incremented by the engine on each fire frame (`Shot_frame` 0x6AC6D0; the port's
  `World::shots`, bumped by the sim's ticks, run 50 f6); the scan keeps what it took (`ambient::Scan`).
- **Records and the rescan cycle** (run 51 f, 0x6A5E40 / 0x6A7F20 / 0x6A84B0 / 0x6A8580 / 0x6A86A0 code-read):
  `Sound_set_view` 0x6A5E10 sets the scan window to Sound.dat header words 0 / 1 = 20 × 20 cells (map tiles).
  While the listener stays in its cell, 0x6A5E40 collects the object records again, 4 rows a frame, 3 rows
  further each frame (7 frames, list `+0x34`); on the 8th the merge frees the old object and request records
  (`+0x28` != 0) and takes the fresh ones and the queue `+0x2784`. A record that held a voice (it is in the
  playing list `*g_sound`) gets its old state back (0x6A8580 copies the playing copy's `+8..+0x38` onto the
  fresh record of the same object / part), the others start with flags 0; a playing copy without a fresh record
  (the object left the window) has its channel released. So a cry flag 0x10 of a person lasts until the first
  merge after its voice has ended. A small listener move (within the window and 2 cells of the last rebuild)
  keeps the records and adds the objects of the strips that come in (0x6A7DB0 frees only map-tile records of the
  strips that leave); a farther move inside the window, or the flag `+0x2788` (set by `Sound_bomb` / `Sound_fire`
  / `Sound_marker`), rebuilds with the voices kept; a move beyond the window releases every voice first.
- A record the code does not touch keeps its priority / loudness / pan: a fired car one-shot or a dying cry
  plays on at the values of the frame it started (`Sound_apply_voice` 0x6AABD0 re-applies the record's values
  each frame), an ask while a voice plays (a shot during a shot) moves them. A standing car's part 1 and a police
  car without the siren condition are not touched either, so a voice they held plays on until it drops out.
- Types 0x20..0x22 (run 51 f): on the tile lists by their civilian part (the switch on `+0xA` and 0x6A83D0 see
  their type there; the `Garage` part at `+0` has its car list at `+8`), so 0x6A89D0 reads that part's
  `+0x24` / `+0x28` / `+0x0F` like a person's: the dying cry only. `every_nth` (sample `+0x20` against the 100-ms
  random `+0x27D8`) is not applied (none of these samples sets it in the shipped Sound.dat: word 4 = 0).
- The positional volume is the verified 0x6AA240 (`audio::positional`); 0x6A99B0 is its form for moving objects
  (position `+4 · 0x60 + +8`, `+6 · 0x60 + +9`, as `street::map_units`).
- The queued one-shots (`Sound_play_kind` 0x6ABCA0 and the kind-0 requests) are records of the same scan: see
  audio.md §3.

## 2. Popup placement (`crates/game/src/popups.rs`)

`Popups_add_person` 0x752820 (type-6 person popup) and `Popups_add_location` 0x752BD0 (type-10 building window)
share one algorithm; the popup manager keeps up to 10 of each (persons `+0x08 + 12 i`, count `+0xF8`; locations
`+0x80 + 12 i`, count `+0xFC`). A person (`+0x40` id) or tile (anchor, `Tile_anchor`) that already has a popup gets
none.

1. Candidate: frame top-left (w3, h2 + 0x1A), client size person (w3 + 0x78) × (h4 + 0x4C + h2 + 0x1A), location
   (w3 + 0xDC) × (h4 + 0xB4 + h2 + 0x1A). `Sprites.spr`: w3 = w4 = 4 (frames 3, 4), h2 = 21, h7 = 4; h4 is
   frame 4 of `WindowIcons.spr` (the button strip). So person 124 × 263 and location 224 × 367 at (4, 47).
2. Walk the open windows, own kind first: rectangle = virtual `+0x70` `Window_frame_rect` 0x737E70 = (x, y,
   x + client w + w3 + w4, y + client h + h7 + h2); a slot whose window is gone (0x62EE40 = 0) has left 9999.
   The first one that overlaps (all `<=`, edges touching count) moves the candidate to left = its right + 1,
   right = its right + 0x79 / 0xDD (a moved popup is 0x78 / 0xDC wide, 4 px narrower than the first); if that
   passes the screen width (0x7C0028) the candidate goes back to the first left / right, 10 px below the last
   row. Walk again (at most 1000 walks).
3. Placed when a walk finds no overlap and the bottom is within the screen height (0x7C002C); then
   `Window_open(x, y, w, h)` (frame top-left, client size; `Window_base_ctor` 0x736DA0). The window then rounds x and
   the client width down to a multiple of 4 (0x736B90).
4. Otherwise, or with 10 popups of the kind, the oldest popup of the kind is reused: its slot moves to the end, it
   gets the new person / tile and is brought to the front (0x62E830). Oldest means opened first: a press brings a
   window to the front, but its slot stays. With 10 popups an uninitialised stack local (`local_34` / `local_3c`) is
   tested first and may return 0 at once. For persons it always does after a click on the street (42 of 42 clicks in
   the original, three cities): the eleventh gets no popup. `TODO(verify)` buildings, and persons opened from Tagged
   Characters.

Rust: `popups::place(kind, open, screen, dims)`; the building window draws at the place with no other popup
(`building_win.rs`), which is (4, 47) at every resolution. The front end has one building window and its own
info panel instead of person popups, so the walk over several popups is ported and tested but not yet used.
Other fixed places: help text (100, 100, 300 × 200, `UI_open_help` 0x738F00), week-processing box (100, 100,
140 × 100, `Organiser_close`), notification popup type 0x14 at (100, 100) (ui.md).

## 3. 640×480: faces, fonts, map record

- **Interface folder**: `Organiser_init_dir` 0x5FC8F0 writes `+0x11EC` = `Graphics\Interface\640\` when the screen
  width (0x7C0028) is 640, `\800\` at 800 and 1024. Everything the organiser loads by name is relative to it.
- **Faces** (`portrait.rs`): 0x5FDF90 loads `<dir>Heads.dat` / `Hatless Heads.dat` with the faces folder
  `<dir>Faces` and the portrait size `(-(width == 640) & -16) + 0x50` = **64** at 640, else 80. The heads objects
  are statics (0x7AFA00 / 0x7AFA04) made once. The two `Heads.dat` files are identical; the 640 `Faces\*.spr` are
  the smaller drawings. Rust: both sets loaded, `portrait::set_small(w == 640)` from `--res`; the portrait keeps
  its size. `TODO(verify)`: the card positions at 640 are still the 800 record positions × 4/5.
- **Fonts**: `Organiser_load_fonts` 0x5FEDF0 loads `<dir>SP_HEADLINE_FONT.spr`, `SP_TITLE_FONT`, `SP_LEADER_FONT`
  (font objects 0x6A2770): the 640 and 800 files are **byte-identical**, so there is no 640 variant to port.
  0x5FC8F0 also loads **`<dir>Font.spr`** into `+0x45F4`: the 640 one is byte-identical to `Graphics\TextFont.spr`
  (what the Rust organiser uses everywhere), the 800 one is larger ('A' 9 × 11 in an 11 × 21 cell instead of
  9 × 9 in 11 × 15). **Which texts use it** (run 9, code read, decomp + call graph): `+0x45F4` is read only by
  `Org_text_new` 0x629CF0 (rec, string, colour; ~150 call sites: every organiser page 0x5FF5E0 / 0x601390 /
  0x601760 / 0x6004C0 / 0x600940, the 0x51F1A0..0x51FA90 pages, `Graph_prepare`, newspaper 0x6C7390 / 0x6C91A0,
  0x704A50, 0x750EF0 ...), `Org_text_new_rec` 0x629FC0 (35 static labels made in 0x5FC8F0, string at rec `+0x14`)
  and `Org_list_window` 0x62A1D0 (6 list windows: 0x5424B0, 0x50ED00, 0x600EF0, 0x686D80, 0x687170, 0x703E70,
  font set by `ListWin_set_font` 0x5FADD0). All three go through the text object ctor 0x6AEC40 (font given) /
  0x5FADD0. So **every organiser text** is in `Font.spr`, except the five header labels of 0x5FD8A0 (0x629E10 with
  the SP fonts `+0x141C` / `+0x1418` / `+0x1420`). The window font `TextFont.spr` (0x80C3CC, loaded by 0x62C6D0) is
  the default of the list window ctor 0x5FA5A0 and of the text ctor 0x6AEBB0 (used only by the window at 0x625880),
  i.e. the in-world windows. Both font files are 1-bit masks (TextFont pixels 1, Font.spr pixels 255) coloured
  per text record (bytes +8 / +9, `TODO(verify)` the colour mapping).
  Rust (`gfx::Art::org_font`, `use_org_font`): `Organiser::draw` switches all its text (and `text_width`) to
  `Interface/800/Font.spr` at 800 / 1024 and keeps TextFont at 640; glyphs are drawn as masks in palette colour 1.
  Test `gfx::tests::organiser_font_switch`. `TODO(verify)`: the text object's vertical placement in its record
  (the 800 glyphs sit 2 px lower in a taller cell); the SP-font header labels are not drawn by the Rust organiser.
- **Map records** (`org_art::map_records`, run 9 code read): `Organiser_init_dir` 0x5FC8F0 sets four record
  pointers (640 at 0x5FC47E.., 800 at 0x5FC63B..): `+0x13D0` right page only = 800 0x7AC7F0 (410, 51, 335 × 523) /
  640 0x7A7B00 (325, 40, 273 × 419); `+0x13D4` both pages = 800 0x7AC7A0 (56, 51, 689 × 523) / 640 0x7A7AB0
  (44, 40, 553 × 419); `+0x13D8` / `+0x13DC` (page 4) repeat those at 0x7AC890 / 0x7AC840 (x, y, w, h relative to
  `+0x45FC/+0x4600`). `Organiser_set_pages` 0x414BA0: left page becomes 2 → open the map view (0x62CC00) at
  `+0x13D4`, or move / resize an open one there (virtuals `+0x80` / `+0x7C`); right page becomes 2 → open it at
  `+0x13D0` unless the left page is already 2; left page leaves 2 → move it back to `+0x13D0`. City Maps sets
  (3, 2) then (2, 2), so the original shows the **two-page window (56, 51) 689 × 523** — what the Rust page uses
  (the "410 vs 56" question is settled: 410 is the right-page-only record). In 640 mode the Rust map window maps
  `+0x13D4` edges to the 640 record (left 56 → 44, top 51 → 40, right 745 → 597, bottom 574 → 459; was 598 with
  the right-page record).
