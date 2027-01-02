// SPDX-License-Identifier: GPL-3.0-or-later
//! The building window (window type 10, `BuildingWindow_update` 0x6B3DE0, refresh 0x6B10A0, text 0x6B1840):
//! shown for the clicked map tile, with the texts of `sim::building_window` and the buttons of kinds 0x24..0x27
//! (`sim::buildings`): open / close, the construction switch, shut down and sell (both with the original's
//! "Do you really want …" confirmation, modes 2 / 3). `BuildingWindow.spr` art in the 0x736FA0 frame;
//! The header and body are the pieces of 0x6B1840 in its order (`sim::building_window::text::build`: the first piece
//! is the header, the rest the body). GU45 optionally adds the legal business's accounts
//! and GU55 a note on a shop that does not pay the player.

use crate::gfx::{Art, Frame};
use crate::session::Session;
use sim::building_window::{self as bwin, View};
use sim::buildings;

pub(crate) mod fronts;

/// The text surface's fill (`BuildingWindow_build_text` 0x6B1840: `Surface_fill` 0x738650 of the window's own
/// surface `+0x110`, client width x 0x1B8, with palette index 0xFF before the texts; 0x6B09B0 blits it at the client
/// origin in the client's size).
const PANEL_INDEX: usize = 0xFF;
const EDGE: u32 = 0x604020;
const BTN: u32 = 0x988058;
const BTN_OFF: u32 = 0xB0A080;
/// Client width of the first building window (`Popups_add_location` 0x752BD0: 0xDC + 2 x 4; a window shifted
/// right of another one gets 0xDC = 220, not ported).
pub const W: i32 = 224;
/// Client height of `Window_open` (0xB4 + 32 + 47 = 259; the text fit 0x6B57C0 resizes it at once, see
/// [`BuildingWin::draw`]) and the first window's frame top-left (4, 0x1A + 21).
const CLIENT_H: i32 = 259;
/// The client heights below the strip that 0x6B3DE0 / 0x6B1840 set with 0x738520: 0xCC on entering the pay
/// editor (zone 0x19A), 0x94 on leaving it and for the confirm modes 2 / 3 / 5.
const PAY_H: i32 = 0xCC;
const CONFIRM_H: i32 = 0x94;
/// 0x6B3DE0's hold delay of Increase / Decrease Pay: the first step at the press, the next one 300 ms later,
/// then one per update (frame).
const PAY_REPEAT_MS: u64 = 300;
const FRAME_X: i32 = 4;
const FRAME_Y: i32 = 0x1A + crate::winframe::TOP;
/// Header wrap width (text from x = 72 to the right edge 216) and body width (4..216).
const HEAD_W: i32 = 144;
const TEXT_W: i32 = 212;
const TEXT_Y: i32 = 75;
/// The body's line height: measured on the original's own window (tile 102, 42 at 800 x 600), its body lines start at
/// the client-relative 102 with a **15**-pixel pitch (102, 117, 132, 147, 162) where the port used 14.
const LINE: i32 = 15;
/// The original draws the control line (the player-controls-it line) directly after " a week." with no
/// break (0x6A3380 only breaks at `\n` and before a word that does not fit); true inserts one.
const FIX_GLUED_CONTROL_LINE: bool = false;
const NL: char = 10 as char;
/// The original's tab byte in the window texts.
const TAB: char = 1 as char;

/// The icon strip `+0x40` = 7 (`WindowIcons.spr` frame 6: Commence / Cease Trading, Repair Business (the
/// construction switch), Shutdown, Sell Business) below the title bar. `BuildingWindow_ctor` 0x6B0380 sets `+0x40`
/// = 0, but `BuildingWindow_refresh` 0x6B10A0 calls `Window_set_strip` 0x62EA80(window, 7) at 0x6B1570 when its
/// `+0x150` (virtual `+0x5C` 0x61FB40: the player's gang controls the tile) is set, else (window, 0) at 0x6B1806;
/// the setter stores through 0x7357C0 (window + 8) at `[EAX + 0x38]` = window `+0x40` and re-lays out the client
/// below the strip (`Window_client_rect` 0x736B90: the client keeps its height, its top moves down by the strip's
/// 24). Runs 35 N5 / 50 f searched for direct `+0x40` stores, found none and took the strip (and with it the round
/// buttons, the pay editor and the confirm buttons that `BuildingWindow_draw` 0x6B09B0 draws only for `+0x40` == 7)
/// for cut; run 70 h ports them. The special tiles (outside the city, municipal, alley) return before the setter
/// (the strip of a reused window would stay, not ported).
const STRIP: usize = 7;

/// `--building-buttons` (kept so old command lines still work): no effect since run 70 h, the window shows the
/// original's strip and buttons whenever the original does.
pub static SHOW_BUTTONS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Normal,
    /// Mode 2 (`+0x140`): confirm shut down (kind 0x26).
    ConfirmShutDown,
    /// Mode 3: confirm sell (kind 0x27).
    ConfirmSell,
    /// Mode 4: pay editor (zones 199 / 200 = +1 / -1 within 0..=999, window `+0x1C8`); leaving it sends kind 0x23
    /// when the wage was changed (`+0x1C4`).
    Pay,
    /// Mode 5: confirm sack (kind 0x28).
    ConfirmSack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Btn {
    Open,
    Works,
    ShutDown,
    Sell,
    Yes,
    No,
    Sack,
    Give,
    Pay,
    PayUp,
    PayDown,
    Fronts(fronts::Action),
}

/// The open building window: its tile, mode and the cached view (refreshed after every click and week end).
pub struct BuildingWin {
    pub x: i16,
    pub y: i16,
    mode: Mode,
    /// Window `+0x1C8` (edited wage) and `+0x1C4` (changed).
    wage: i32,
    wage_changed: bool,
    /// The pay editor's button bytes `+0x127` (Increase Pay) / `+0x128` (Decrease Pay): 0 up, 1 pressed, 2 disabled
    /// (0x6B3DE0: written only by the presses of zones 199 / 200 and their release; the ctor's 0 at first).
    pay_st: [u8; 2],
    /// The hold-repeat state of 0x6B3DE0: `+0x130` may step, `+0x134` the time of the next allowed step, `+0x144`
    /// the press's first step still to come (ctor 0x6B0380: 1, 0, 1).
    pay_rep: (bool, u64, bool),
    view: Option<View>,
    title: String,
    hits: Vec<(i32, i32, i32, i32, Btn)>,
    /// Tooltip zones of the last draw: rectangle, tooltip id, position (`BuildingWindow_hit_test` 0x6B0CF0).
    tips: Vec<((i32, i32, i32, i32), u16, (i32, i32))>,
    faces: crate::portrait::Cache,
    /// Fan edition (docs/fan_qol.md item 8, run 79 l): the header portrait from the 64 x 64 faces the window is laid
    /// out for (header text at x 0x48, body at y 0x4B), not the organiser's 80 x 80 ones that the original's
    /// shared heads object 0x7AFA00 gives it at 800 x 600 and above, which run under the name and the first line.
    pub fan: bool,
    /// The window rectangle of the last frame (x, y, w, h).
    rect: (i32, i32, i32, i32),
    /// The close box of the last frame (zone 400 of `Window_hit_test` 0x735820), x, y, w, h.
    close_box: (i32, i32, i32, i32),
    /// Set by a click on the close box (zone 400: `BuildingWindow_update` 0x6B3DE0 sets `+0x34` = 1 and tells the
    /// owner, message 1); the caller then drops the window.
    pub closed: bool,
    /// Frame top-left `+0x60/+0x64`, client size and drag limits (windrag.rs; the ctor 0x6B0380 sets `+0x2C` = 1
    /// draggable and `+0x30` = 1 resizable). Placed at the first draw (0x752BD0's place).
    pub geom: Option<crate::windrag::Geom>,
    /// The client was resized by its edges: its height no longer follows the text (front end growth).
    pub resized: bool,
    borders: crate::windrag::Borders,
    /// The strip sprite's size (`WindowIcons.spr` frame 6) of the last draw, for the hit test.
    strip_size: std::cell::Cell<(i32, i32)>,
    /// The windows open when this one was opened (`Popups_add_location` 0x752BD0 walks the building windows, then
    /// the person popups): its first place is found among them ([`crate::popups::place`]).
    pub opened_over: Vec<crate::popups::Place>,
    /// The place in the order of opening: the lowest is the window 0x752BD0 reuses.
    pub born: u32,
    /// The window's layer (window table byte `+6`, `Window_current_layer` 0x62ECF0 while it is refreshed): 0 = the
    /// city, 1 = the organiser. 0x6B10A0 ends by disabling the sack / give / pay buttons `+0x124..+0x126` when the
    /// layer is 0 (disassembly: `UI_enter_city` 0x738C50 sets layer 0, `UI_enter_organiser` 0x738AA0 layer 1; run 51
    /// d), so a hood can be sacked / paid only from the organiser's map windows.
    pub layer: u8,
    /// Its buttons do nothing: a window over a rival's plans (rival_view.rs, not in the original).
    pub look_only: bool,
    /// `--fix-bug GU20` (from `fixes::global()` at the opening): no undrawn round-button zones without the strip.
    fix_gu20: bool,
    /// GU55: say why a shop does not pay the player, and which orders can change that.
    show_trouble: bool,
    /// GU45: show the books of a known legal business run by the player.
    show_accounts: bool,
    front_table: Option<fronts::Page>,
    /// Run 78 e: the button pressed and waiting for its release (0x6B3DE0: Return to Base `+0x125`, Yes `+0x129`, No
    /// `+0x12A` = 1 on the press; the release over the same zone acts; while the window is hovered any other zone
    /// clears it).
    armed: Option<Btn>,
    /// Run 78 e: the round buttons' shapes (0x6B0CF0 -> 0x6A1420 with frames 0 / 3 / 6, the "up" frames, whatever
    /// the state): a hit box of `hits` / `tips` -> the frame's set pixels (row-major over the box).
    masks: Vec<((i32, i32, i32, i32), Vec<bool>)>,
    /// Run 78 g: the person a Sack Hood Yes just gave 0x686870 (its 0x50F510 runs before `Gang_remove_member`,
    /// found or not); the organiser takes it for the clipboard's visit lists (mapwins.rs `wins_release`).
    pub sacked: Option<sim::world::ObjId>,
}

/// The gang names in the window's lines (0x6B4D60, 0x6B4F20): each gang's short name `+0x2BC`, "F. Surname". A longer
/// name can wrap the line once more, and the window is as tall as its text.
fn short_gang_names(w: &sim::world::World) -> Vec<String> {
    (0..w.gang_count()).map(|g| crate::organiser::gang_header(&sim::week::gang_data(w, g).f_2bc)).collect()
}

impl BuildingWin {
    /// The window for map tile (x, y), or None when the tile has no window (off the map).
    pub fn open(s: &mut Session, x: i16, y: i16) -> Option<BuildingWin> {
        let mut b = BuildingWin { x, y, mode: Mode::Normal, wage: 0, wage_changed: false, pay_st: [0; 2], pay_rep: (true, 0, true), view: None, title: String::new(), hits: Vec::new(), tips: Vec::new(), faces: Default::default(), fan: crate::edition::running_fan(), rect: (0, 0, 0, 0), close_box: (0, 0, 0, 0), closed: false, geom: None, resized: false, borders: crate::windrag::Borders::DEFAULT, strip_size: std::cell::Cell::new((96, 24)), opened_over: Vec::new(), born: 0, layer: 0, look_only: false, fix_gu20: crate::fixes::global().has("GU20"),
            show_accounts: !crate::fixes::original_mode() && crate::fixes::global().has("GU45"),
            show_trouble: !crate::fixes::original_mode() && crate::fixes::global().has("GU55"),
            front_table: None,
            armed: None, masks: Vec::new(), sacked: None };

        b.refresh(s);
        b.view.is_some().then_some(b)
    }

    /// The window as a location popup for the person popups' placement walk (popups.rs): where it is (frame (4,
    /// 47), client 224 x 259 at the first place of 0x752BD0 until it is dragged / resized).
    pub fn place(&self) -> crate::popups::Place {
        match &self.geom {
            Some(g) => crate::popups::Place { x: g.x, y: g.y, w: g.w, h: g.h },
            None => crate::popups::Place { x: FRAME_X, y: FRAME_Y, w: W, h: CLIENT_H },
        }
    }

    /// `BuildingWindow_refresh` 0x6B10A0: re-read the tile.
    pub fn refresh(&mut self, s: &mut Session) {
        let player = s.player();
        self.view = bwin::view(&mut s.world, self.x, self.y, player);
        // 0x6B10A0: +0x1C8 = the controller's wage +0x7E (not while editing), only in its `+0x150` branch (the player's
        // gang controls the tile): on another tile the window keeps its old `+0x1C8` (the ctor's 0 in a new window),
        // which the undrawn pay editor of bug GU20 starts from (run 72 m).
        if self.mode != Mode::Pay && self.view.as_ref().is_some_and(|v| v.active) {
            self.wage = self.view.as_ref().and_then(|v| v.hood_wage).map_or(0, i32::from);
        }
        // The title (`BuildingWindow_title` 0x6B3C90 -> `Window_set_title` 0x7389C0): the tile's *name*, virtual `+0xF8`
        // 0x5268E0 ([`sim::news::tile_name`]), or the exe texts for unknown, alley and other tiles, and the front suffix
        // ([`bwin::title`]); the five phrase forms (`+0xFC`) are the header's and the body's, not the title's (measured:
        // the original's title carries no article, the phrases' form 1 does).
        self.title = self.view.as_ref().map_or_else(String::new, |v| bwin::title(&s.world, v, player));
    }

    /// The body text (a measuring/printing aid: the original's tab bytes are shown as spaces).
    pub fn body_text(&self, s: &Session) -> String {
        self.body(s).replace(TAB, " ")
    }

    /// The header text (a measuring/printing aid).
    pub fn header_text(&self, s: &Session) -> String {
        self.header(s).0
    }


    /// The window's title (0x6B10A0 writes it; a measuring/printing aid).
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The header text and its ink (0x6B4BC0 / the special texts' absence): drawn at (72, 4) beside the portrait,
    /// wrapped to `HEAD_W`. Empty for the special tiles (outside the city, municipal, alley: their text is the body).
    /// The ink is the first piece's colour of 0x6B1840's builder: 0x15 (25, 24, 0) for a person - 0xB0 red while he
    /// is underpaid (`+0x7E + 20 < +0x9A`) - and 0 for the nobody-running-it / unknown-controller lines. Measured on
    /// the original's own window (tiles 102, 42 / 41 / 43 at 800 x 600): every header pixel of its frame is palette
    /// index 0x15 where the port drew index 0.
    fn header(&self, s: &Session) -> (String, u8) {
        let Some(v) = &self.view else { return (String::new(), 0) };
        if v.special.is_some() || buildings::building_at(&s.world, v.x, v.y).is_none() {
            return (String::new(), 0);
        }
        let (fl, names) = self.fields(s, v);
        let pieces = bwin::text::build(&fl, s.player() as u8, &names);
        pieces.first().map_or((String::new(), 0), |p| (p.text.replace(TAB, " "), p.color))
    }

    fn fields(&self, s: &Session, v: &View) -> (bwin::text::Fields, Vec<String>) {
        let w = &s.world;
        let mut fl = bwin::fields(w, v, s.player());
        if let (Some(p), Some(id)) = (fl.person.as_mut(), v.ctrl.obj()) {
            // 0x6B19FD / 0x6B4C1D: a hood (0x1A..0x1F) whose home tile (`+0x3E` / `+0x3F`) game `+0x505` knows
            // (tile vt `+0x90`) gets `%s "%s" %s` (vt +0x70, +0x12C, +0x74), anyone else `%s %s` (+0x70, +0x74; the
            // gang argument 0xF is unused, 0x5A3A10 / 0x461A90); the pay line takes the surname (+0x74, 0x6B2B22).
            let o = w.obj(id);
            // The controller is the player's *gang object* itself (virtual `+0x170` = 0 then): the window names the
            // gang - its recorded boss name (the gang record's `+0x7F4` first / `+0x810` nick / `+0x802` second) -
            // and draws **no** portrait. Measured on the original's own window for tile (102, 42): the header is the
            // gang's boss name and there is no portrait, where the port named a hood reached through the gang object's
            // unused face fields.
            if o.class == sim::world::Class::Gang {
                if let Some(slot) = w.gangs.iter().position(|g| g.boss == id) {
                    let gd = sim::week::gang_data(w, slot);
                    let s_ = |v: &[u8; 14]| v.iter().take_while(|&&c| c != 0).map(|&c| c as char).collect::<String>();
                    p.name_line = format!("{} \"{}\" {}", s_(&gd.first_name), s_(&gd.nick_name), s_(&gd.second_name));
                    p.name = s_(&gd.second_name);
                    fl.show_person = false;
                    let names = short_gang_names(w);
                    return (fl, names);
                }
            }
            let hood = o.data.entity().is_some_and(|e| (0x1A..=0x1F).contains(&e.kind));
            let known = hood
                && o.data.actor().is_some_and(|a| crate::organiser::tile_known_here(w, s.player(), i32::from(a.f_3e), i32::from(a.f_3f)));
            let (first, last) = crate::names::first_last(w, id).unwrap_or_default();
            p.name_line = match crate::names::parts(w, id).filter(|_| known) {
                Some((f, n, l)) => format!("{f} \"{n}\" {l}"),
                None => format!("{first} {last}"),
            };
            p.name = last.to_string();
        }
        let names = short_gang_names(w);
        (fl, names)
    }

    /// The body text as 0x6B1840's calls build it, flowed like `Text_flow` 0x6A3380: starts at (4, 75), left margin 4,
    /// right edge 216; the pieces of the builder follow each other without a break (only their own newlines), and
    /// each carries its call's colour (the pieces of `sim::building_window::text::build`; index 0 in the measured
    /// frames except the pay line's wage (0x15, red 0xB0 while underpaid), a Loss line (0xB0) and a rival gang's
    /// control line (the gang colour)).
    /// The optional business id also gates the front table button on the very same readout.
    /// Its last part: where each text piece ends (bytes), for the line breaks ([`wrap`]).
    fn body_coloured(&self, s: &Session) -> (String, Vec<u8>, Option<usize>, Vec<usize>) {
        let plain = |t: String| {
            let n = t.chars().count();
            (t, vec![0u8; n], None, Vec::new())
        };
        let Some(v) = &self.view else { return plain(String::new()) };
        let w = &s.world;
        if let Some(sp) = v.special {
            return plain(sp.text().to_string());
        }
        match self.mode {
            Mode::ConfirmShutDown => return plain(bwin::confirm_shut_down().to_string()),
            Mode::ConfirmSell => return plain(bwin::confirm_sell(v.value)),
            Mode::ConfirmSack => {
                let (fl, _) = self.fields(s, v);
                let t = bwin::text::confirm_sack(&fl);
                let rest: String = t[1..].iter().map(|p| p.text.as_str()).collect();
                let out = t[0].text.clone() + &rest;
                let mut cols = vec![t[0].color; t[0].text.chars().count()];
                cols.extend(t[1..].iter().flat_map(|p| std::iter::repeat(p.color).take(p.text.chars().count())));
                let mut at = 0;
                let ends = t.iter().map(|p| { at += p.text.len(); at }).collect();
                return (out, cols, None, ends);
            }
            // The original's text builder 0x6B1840 has no pay-editor text: the editor 0x4765C0 (the organiser's
            // pay records `+0x13F8`, drawn over the text at client (0x14, 0x46)) shows the wage and its buttons. Only
            // without the organiser's art the front end's text and - / + / Done row stand in.
            Mode::Pay if crate::org_art::get().is_none() || crate::org_rec::bld_pay_recs().is_none() => {
                return plain(format!("New wage: ${} a week.{NL}Use - / + and Done.", self.wage));
            }
            Mode::Normal | Mode::Pay => {}
        }
        if buildings::building_at(w, v.x, v.y).is_none() {
            return plain("Nothing here to run, boss.".into()); // front-end text (street / plain tile)
        }
        let (fl, names) = self.fields(s, v);
        let mut pieces = bwin::text::build(&fl, s.player() as u8, &names);
        if self.show_trouble && !w.shared && self.mode == Mode::Normal {
            if let Some(t) = bwin::protection_trouble(w, v, s.player()) {
                add_trouble(&mut pieces, &fl, t);
            }
        }
        let (mut text, mut cols, mut ends) = (String::new(), Vec::new(), Vec::new());
        let mut shop = None;
        // Keep the stock table last: its pictures are positioned from the bottom of the text.
        if self.show_accounts && self.mode == Mode::Normal {
            let block = &w.game.city.blocks[v.vbi];
            let tile = &block.tiles[v.vk];
            if let Some((mut accounts, id)) = shop_accounts(&fl, &tile.body, block.b_68) {
                shop = Some(id);
                // Housing has its own reset rule, not a row of the pairing table.
                if tile.kind == 3 {
                    accounts.push_str(&fronts::summary(&w.tables, id));
                }
                if let Some((with, without)) = front_cover(s, v) {
                    accounts.push_str(&format!("Suspicion {with} ({without} without front)\n"));
                }
                // The large portrait extends below the original text origin.
                accounts.push(NL);
                cols.resize(accounts.chars().count(), 0);
                text.push_str(&accounts);
            }
        }
        for p in pieces.iter().skip(1) {
            let t = p.text.as_str();
            // 0x6B4D60 is drawn right after " a week." with no break in between (see FIX_GLUED_CONTROL_LINE).
            if FIX_GLUED_CONTROL_LINE && is_control_line(t) && !text.is_empty() && !text.ends_with(NL) {
                text.push(NL);
                cols.push(0);
            }
            text.push_str(t);
            cols.extend(std::iter::repeat(p.color).take(t.chars().count()));
            ends.push(text.len());
        }
        // Run 50 f2: no further lines. 0x6B1840 (ported call by call in `sim::building_window::text`) has no text for
        // a pending sale / shut-down (`+0x200` / shut-down flags) or the office; the front end's old notes for them
        // are gone.
        (text, cols, shop, ends)
    }

    /// The body text alone (the measuring aid and the tests).
    fn body(&self, s: &Session) -> String {
        self.body_coloured(s).0
    }

    fn button(&mut self, f: &mut Frame, art: &Art, x: i32, y: i32, label: &str, on: bool, what: Btn) -> i32 {
        let w = Frame::text_width(art, label) + 12;
        // front-end text button (the pay editor's stand-in, or a confirm button without Buttons.spr)
        f.fill(x, y, w, 18, if on { BTN } else { BTN_OFF });
        f.rect(x, y, w, 18, EDGE);
        f.text(art, x + 6, y + 3, label);
        if on {
            self.hits.push((x, y, w, 18, what));
        }
        // Tooltips: the pay editor's records (0x5916B0) Increase Pay 0x8F / Decrease Pay 0x90 only when enabled, at
        // the record's top-left (the strip buttons' tooltips are given in `draw`).
        let tip = match what {
            Btn::PayUp if on => Some((0x8F, (x, y))),
            Btn::PayDown if on => Some((0x90, (x, y))),
            _ => None,
        };
        if let Some((id, at)) = tip {
            self.tips.push(((x, y, w, 18), id, at));
        }
        x + w + 6
    }

    /// The strip `+0x40` is 7 ([`STRIP`]): 0x6B10A0 found the tile controlled by the player's gang (window `+0x150`).
    fn strip(&self) -> bool {
        self.view.as_ref().is_some_and(|v| v.buttons.is_some())
    }

    /// The strip's height (`WindowIcons.spr` frame 6, 24), 0 without the strip.
    fn strip_h(&self, art: &Art) -> i32 {
        match self.strip() {
            true => art.icons.get(STRIP - 1).map_or(24, |sp| i32::from(sp.h)),
            false => 0,
        }
    }

    /// The round buttons are usable: window bytes `+0x124..+0x126` not 2 (0x6B10A0 sets them to 2 on the player's HQ
    /// and, at its end, while the window's layer is 0, the city).
    fn staff_on(&self) -> bool {
        self.layer != 0 && self.view.as_ref().is_some_and(|v| v.staff && v.hood_wage.is_some())
    }

    /// Bug GU20 (run 72 m): no strip but window `+0x170` (a controller that is not the player's gang: a rival's hood or
    /// gang, or a neutral one). 0x6B09B0 draws the round buttons only with the strip, but the hit test 0x6B0CF0 tests
    /// `+0x170` alone: their tooltips 0x1A4..0x1A6 come up over the text, and in the organiser (layer 1, bytes
    /// `+0x124..+0x126` not 2) Sack Hood (mode 5, then the undrawn Yes 0x19B), Return to Base (kind 0x29: the business
    /// goes to the player's gang) and Hood Pay (mode 4, the undrawn pay editor, kind 0x23 on the rival's hood) work.
    /// `--fix-bug GU20` gives no zones there.
    fn ghost(&self) -> bool {
        !self.strip() && self.view.as_ref().is_some_and(|v| v.round) && !self.fix_gu20
    }

    /// The round buttons' zones act ([`Self::staff_on`], or the undrawn ones of bug GU20 outside the city).
    fn round_on(&self) -> bool {
        self.staff_on() || (self.layer != 0 && self.ghost())
    }

    /// The round buttons are drawn: the strip and window `+0x170` (the controller `+0x148` is set and is not the
    /// gang itself, i.e. one of the player's hoods; or the player's HQ, 0x6B10A0's kind-2 branch).
    fn round_shown(&self) -> bool {
        self.strip() && self.view.as_ref().is_some_and(|v| v.hood_wage.is_some() || v.hq)
    }

    /// The button bytes `+0x120..+0x126` of 0x6B10A0 / 0x6B3DE0 (0 up, 1 pressed in, 2 disabled): open (1 while the
    /// business trades, flag 0x100), works (1 while the construction runs, 0x529440), shut down / sell (1 while
    /// their confirmation is asked, modes 2 / 3), sack (1 in mode 5), give (0; 1 only while pressed), pay (1 in the
    /// pay editor, mode 4).
    pub fn states(&self) -> [u8; 7] {
        let mut st = [2u8; 7];
        if self.round_on() {
            st[4] = u8::from(self.mode == Mode::ConfirmSack);
            st[5] = 0;
            st[6] = u8::from(self.mode == Mode::Pay);
        }
        let Some(b) = self.view.as_ref().and_then(|v| v.buttons) else { return st };
        st[0] = b.open.map_or(2, u8::from);
        st[1] = b.works.map_or(2, u8::from);
        st[2] = if b.shut_down { u8::from(self.mode == Mode::ConfirmShutDown) } else { 2 };
        st[3] = if b.sell { u8::from(self.mode == Mode::ConfirmSell) } else { 2 };
        st
    }

    /// Draws the window, first at the place of `Popups_add_location` 0x752BD0 (frame at (4, 47), client 224 x 259
    /// from (8, 68)), then where a drag / resize put it (`geom`, windrag.rs; the texts keep their wrap widths, clipped
    /// to the client). The frame is 0x736FA0's `Sprites.spr` frame with the building window's corner style 2
    /// (winframe.rs). With the strip ([`STRIP`]) 0x736FA0 draws `WindowIcons.spr` frame 6 at the top of the client
    /// and the client's contents start 24 lower (`Window_client_rect` 0x736B90), the client keeping its height.
    /// Layout of `BuildingWindow_draw` 0x6B09B0 (offsets from the contents' top-left): portrait or shop-front frame
    /// 9 at (0, 0), header text at (72, 4), body text from (4, 75); only with the strip: the strip buttons' states
    /// (0x737990: byte 1 -> the zone-100+i frame, 2 -> the zone-0x68+i frame, in slot i), the three round buttons
    /// (`BuildingWindow.spr` frames 3i + state, 26x25, at (70 / 96 / 122, 49)) while `+0x170`, and in modes 2 / 3 / 5
    /// the confirm buttons (`Buttons.spr` Yes 6 at (10, 120), No 8 at (w - 64, 120), 0x6B05A0 / 0x5F9B10). The client
    /// background is the text surface `+0x110` (palette 0xFF, [`PANEL_INDEX`]). The client height follows the text
    /// fit 0x6B57C0 and the modes (run 72 e, see the height below).
    pub fn draw(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        self.draw_at(f, art, s, (0, 0));
    }

    /// Translate only the initial placement. Geometry, hit tests and drags then share UI-layer coordinates.
    pub(crate) fn draw_at(&mut self, f: &mut Frame, art: &Art, s: &Session, origin: (i32, i32)) {
        self.hits.clear();
        self.masks.clear();
        self.tips.clear();
        if self.front_table.is_some() {
            self.draw_front_table(f, art, &s.world.tables);
            return;
        }
        let (head, head_ink) = self.header(s);
        let (body, body_cols, shop, ends) = self.body_coloured(s);
        let head_lines = wrap(art, &head, &[], HEAD_W);
        let body_lines = wrap(art, &body, &ends, TEXT_W);
        let strip = self.strip();
        let sh = self.strip_h(art);
        if let Some(sp) = art.icons.get(STRIP - 1) {
            self.strip_size.set((i32::from(sp.w), i32::from(sp.h)));
        }
        let st = self.states();
        let ghost = self.ghost();
        let editor = if self.mode == Mode::Pay && (self.round_shown() || ghost) { crate::org_art::get().zip(crate::org_rec::bld_pay_recs()) } else { None };
        // The client height (0x738520(w, h): `+0x5C` = h + the strip's height). The text fit 0x6B57C0, which ends
        // every text of 0x6B1840 but the confirm ones, ends an open line (cursor x != 0) and sets h = the text
        // cursor's y (0x6A3360), i.e. the body's top 0x4B plus one line per body line (the header beside the
        // portrait is not counted); the confirm modes 2 / 3 / 5 set h = 0x94 (0x6B1840), entering the pay editor h =
        // 0xCC and leaving it 0x94 before the text fit runs again (0x6B3DE0 zone 0x19A). Without the organiser's art
        // the front end's pay text and its - / + / Done row (24 px) stand in for the editor.
        // The special places (outside the city, municipal, alley) have no header: their text starts at the client's top.
        // Measured on 75 windows of every kind in the original: 1 line 90, office 24 (strip) + 75 + 15 * 6 = 189, tenement
        // 99 + 15 * 8 = 219, a store 99 + 15 * 12 = 279, alley 15.
        let text_y = if self.view.as_ref().is_some_and(|v| v.special.is_some()) { 0 } else { TEXT_Y };
        let lines = text_lines(art, &body, &ends, TEXT_W);
        let text_bottom = text_y + LINE * lines;
        let h = sh
            + match self.mode {
                Mode::ConfirmShutDown | Mode::ConfirmSell | Mode::ConfirmSack => CONFIRM_H,
                Mode::Pay if editor.is_some() => PAY_H,
                Mode::Pay => text_bottom + 6 + 24,
                Mode::Normal => text_bottom,
            };
        // The place of `Popups_add_location` 0x752BD0 among the windows open when it opened (popups.rs): frame (4,
        // 47) for the first, right of / below the open ones for the next (client 0xDC wide when shifted); no place:
        // the first place (the original reuses its oldest window, main.rs `open_building`).
        let opened_over: Vec<Option<crate::popups::Place>> = self.opened_over.iter().copied().map(Some).collect();
        let g = self.geom.get_or_insert_with(|| {
            let d = crate::popups::Dims::from_sprites(&art.sprites, &art.icons);
            let p = crate::popups::place(crate::popups::Kind::Location, &opened_over, (f.w - origin.0, f.h - origin.1), d)
                .unwrap_or(crate::popups::Place { x: FRAME_X, y: FRAME_Y, w: W, h: CLIENT_H });
            crate::windrag::Geom::new(origin.0 + p.x, origin.1 + p.y, p.w, CLIENT_H, (f.w, f.h))
        });
        if !self.resized {
            g.h = h;
        }
        let (fx, fy, cw, h) = (g.x, g.y, g.w, g.h);
        self.borders = crate::windrag::Borders::of(art);
        // the client's contents start below the strip; `ch` is what is left of the client below it
        let top = fy + crate::winframe::TOP;
        let (x, y) = (fx + crate::winframe::LEFT, top + sh);
        let ch = h - sh;
        self.rect = (fx, fy, cw + 2 * crate::winframe::LEFT, h + crate::winframe::TOP + crate::winframe::LEFT);
        // 0x735820: below the top edge (height of Sprites.spr frame 7) and above the client (frame 2's height, 21),
        // x - frame x - left border (frame 3's width, 4) < 0x19 -> zone 400 (style `+0x44` != 3); the strip lies
        // below the title bar, so the close box is the same with it.
        let edge = art.sprites.get(7).map_or(4, |sp| i32::from(sp.h));
        self.close_box = (fx + crate::winframe::LEFT, fy + edge, 0x19, crate::winframe::TOP - edge);
        let paper = if art.print_ui { 0xFB } else { PANEL_INDEX };
        f.fill(x, top, cw, h, art.rgb[paper]);
        if art.sprites.len() > 0x12 {
            crate::winframe::draw(f, &art.rgb, &art.sprites, fx, fy, cw, h, 2);
        } else {
            f.rect(x, top, cw, h, EDGE);
        }
        // The title bar (0x736FA0 with the text of `Window_set_title` 0x7389C0(title, 3, 1) from 0x6B3C90): palette
        // colour 3, left-aligned. Player photos of the original show the place's name there; the port had stored the
        // title but never drawn it.
        crate::winframe::draw_title(f, art, fx, fy, cw, 2, &self.title, 3, 1);
        if strip {
            // 0x736FA0's strip, then 0x6B09B0's state frames (0x737990 with zone 100 + i for byte 1, 0x68 + i for 2)
            crate::winframe::draw_strip(f, &art.rgb, &art.icons, STRIP, fx, fy, cw, None);
            let saved = f.clip;
            f.clip = (saved.0, saved.1, saved.2.min(x + cw), saved.3);
            let whats = [Btn::Open, Btn::Works, Btn::ShutDown, Btn::Sell];
            for (i, what) in whats.into_iter().enumerate() {
                let zone = match st[i] {
                    1 => Some(100 + i as u32),
                    2 => Some(0x68 + i as u32),
                    _ => None,
                };
                if let Some((fr, slot)) = zone.and_then(|z| crate::winframe::strip_button(STRIP, z)) {
                    if let Some(sp) = art.icons.get(fr) {
                        f.sprite(&art.rgb, sp, x + 24 * slot, top);
                    }
                }
                // `Window_hit_test` 0x735820: zone 100 + (x - client x) / 24 inside the strip sprite's width;
                // 0x6B0CF0 asks for tooltip zone - 0x17 (77..80: Commence / Cease Trading, Repair Business,
                // Shutdown, Sell Business) at the 0x735820 position (`+0x104` / `+0x108`), then gives 0xB for a
                // disabled button (byte 2)
                let r = (x + 24 * i as i32, top, 24, sh);
                let at = crate::windrag::strip_tip_pos(fx, fy, self.borders, sh, 100 + i as u32);
                self.tips.push((r, 0x4D + i as u16, at));
                if st[i] != 2 {
                    self.hits.push((r.0, r.1, r.2, r.3, what));
                }
            }
            if let Some(id) = shop {
                self.button(f, art, x + 104, top + 3, "Front table", true, Btn::Fronts(fronts::Action::Open(id)));
            }
            f.clip = saved;
        }
        f.set_clip(x + 1, y + 1, x + cw - 1, y + ch - 1);
        let ctrl = self.view.as_ref().and_then(|v| v.ctrl.obj());
        let is_place = self.view.as_ref().is_some_and(|v| v.special.is_none())
            && self.view.as_ref().is_some_and(|v| buildings::building_at(&s.world, v.x, v.y).is_some());
        // The portrait (`Portrait_draw` 0x53E610(0, x, y, window + 0xA8)) shows the *controller*: 0x6B09B0 draws it
        // when window `+0x114` (the portrait record, set for an opened window) and `+0x170` are both set, else the
        // shop-front frame (sprite 9) while `+0x1C0`. `+0x170` is 1 for every controlled tile (it is 0 only when the
        // controller is the player's own gang object, which bug GX9's shifted game pointer never matches). Measured on
        // the original's own window: tile (102, 42), whose controller is the *gang* object (type 0x1E, the boss), draws
        // that object's face; tile (102, 41) its hood controller's. The port keyed the portrait on `+0x170` *and* the
        // header's person flag, which the gang branch clears - so the gang's own tile drew no portrait at all.
        let person = is_place.then_some(ctrl).flatten();
        if let Some(id) = person {
            // The printed name begins 72 pixels in. Use the existing small
            // bust rather than clipping an 80-pixel jacket under the type.
            if self.fan || art.print_ui {
                self.faces.draw_small(f, &art.rgb, &s.world, id, x, y);
            } else {
                self.faces.draw(f, &art.rgb, &s.world, id, x, y);
            }
        } else if is_place && ctrl.is_none() {
            // The shop-front frame is for a tile with no controller (a business nobody runs). Measured on the
            // original's own window for a *gang-controlled* Office (tile 102, 42): its header area is plain paper -
            // neither a portrait nor the shop front - where the port drew the frame (2,586 ink pixels against 546).
            if let Some(sp) = art.bw.get(9) {
                f.sprite(&art.rgb, sp, x, y);
            }
        }
        // 0x6B09B0: with a portrait, level / 2 stars (frame 10) from (70, 35) every 16 px, an odd level ends in a half star (11).
        if let (Some(_), Some(n)) = (person, self.view.as_ref().map(|v| v.stars)) {
            for i in 0..i32::from(n) / 2 {
                if let Some(sp) = art.bw.get(10) {
                    f.sprite(&art.rgb, sp, x + 70 + 16 * i, y + 35);
                }
            }
            if n & 1 == 1 {
                if let Some(sp) = art.bw.get(11) {
                    f.sprite(&art.rgb, sp, x + 70 + 16 * i32::from(n / 2), y + 35);
                }
            }
        }
        // 0x6B1840 calls `Text_flow` 0x6A3380 once per text piece with that piece's colour. 0x6B4BC0 draws the header
        // in its piece's colour (0x15, red 0xB0 while underpaid); the body's pieces keep theirs (measured on the
        // original's window for tiles 102, 41 / 43: the pay line's `$96` is index 0x15 where the port drew 0).
        let saved_ink = art.ink.replace(Some(art.rgb[usize::from(head_ink)]));
        for (i, l) in head_lines.iter().enumerate() {
            f.text(art, x + 72, y + 4 + LINE * i as i32, l);
        }
        // Draw each body line in runs of one colour: the pen carries over from run to run (the pen walk's tab stop
        // counter restarts per run, as each piece is its own 0x6A3380 call in the original).
        let body_chars: Vec<char> = body.chars().collect();
        let mut at = 0usize;
        for (i, l) in body_lines.iter().enumerate() {
            let line: Vec<char> = l.chars().collect();
            // the wrap drops the break character of a cut line: find the line in the text from `at`
            let start = (at..=body_chars.len()).find(|&s| body_chars[s..].starts_with(&line)).unwrap_or(at);
            at = start + line.len();
            let (mut k, mut pen) = (0usize, 0);
            while k < line.len() {
                let c = body_cols.get(start + k).copied().unwrap_or(0);
                let mut e = k + 1;
                while e < line.len() && body_cols.get(start + e).copied().unwrap_or(0) == c {
                    e += 1;
                }
                let run: String = line[k..e].iter().collect();
                art.ink.set(Some(art.rgb[usize::from(c)]));
                pen = f.text(art, x + 4 + pen, y + text_y + LINE * i as i32, &run) - (x + 4);
                k = e;
            }
        }
        art.ink.set(saved_ink);
        // 0x6B51C0: the goods' pictures above the stock table, which ends the text
        if let Some(v) = self.view.as_ref().filter(|v| v.special.is_none() && matches!(self.mode, Mode::Normal | Mode::Pay)) {
            let (fl, names) = self.fields(s, v);
            if let Some(goods) = fl.stock.filter(|_| bwin::text::build(&fl, s.player() as u8, &names).iter().any(|p| p.text.starts_with("\n\n\n"))) {
                let top = y + text_y + LINE * (lines - bwin::text::STOCK_LINES);
                for ((frame, dx, dy), _) in bwin::text::STOCK_PICTURES.into_iter().zip(goods).filter(|(_, g)| g.is_some()) {
                    if let Some(sp) = art.bw.get(frame) {
                        f.sprite(&art.rgb, sp, x + dx, top + dy);
                    }
                }
            }
        }
        if self.round_shown() || ghost {
            // Zones 0x198 (sack, mode 5), 0x199 (give the business to the gang, kind 0x29), 0x19A (pay, mode 4):
            // frames 3i + the button byte (0 up, 1 pressed in, 2 disabled). 0x6B0CF0 tests the sprite's shape
            // (0x6A1420), asks for tooltips 0x1A4..0x1A6 (Sack Hood, Return to Base, Hood Pay) at (x, client y + 0x54)
            // also for a disabled button, then gives 0xB for byte 2.
            for (i, what) in [Btn::Sack, Btn::Give, Btn::Pay].into_iter().enumerate() {
                let (bx2, by2) = (x + 70 + 26 * i as i32, y + 49);
                let state = usize::from(st[4 + i]);
                // bug GU20: not drawn without the strip (0x6B09B0), still hit-tested (0x6B0CF0)
                if let Some(sp) = art.bw.get(3 * i + state).filter(|_| !ghost) {
                    f.sprite(&art.rgb, sp, bx2, by2);
                }
                // run 78 e: the hit (and the tooltip request) is the up frame's shape (0x6A1420: its offset, size
                // and set pixels); without the sprite file a 26 x 25 box
                let r = match art.bw.get(3 * i) {
                    Some(sp) => {
                        let r = (bx2 + i32::from(sp.x), by2 + i32::from(sp.y), i32::from(sp.w), i32::from(sp.h));
                        self.masks.push((r, sp.pixels.iter().map(|&p| p != 0).collect()));
                        r
                    }
                    None => (bx2, by2, 26, 25),
                };
                self.tips.push((r, 0x1A4 + i as u16, (bx2, y + 0x54)));
                if state != 2 {
                    self.hits.push((r.0, r.1, r.2, r.3, what));
                }
            }
        }
        match self.mode {
            Mode::Pay if editor.is_some() => {
                let Some((oa, r)) = editor else { unreachable!() };
                // 0x6B09B0 (strip 7, `+0x170`, mode 4) -> 0x4765C0(client x + 0x14, client y + 0x46, wage `+0x1C8`,
                // `+0x127`, `+0x128`): the records `+0x13F8` shifted to that point, drawn over the text; the hit test
                // 0x5916B0 (from 0x6B0CF0 in mode 4) gives the buttons' zones 199 / 200 and their tooltips (Increase
                // / Decrease Pay) unless disabled
                let (ox, oy) = (x + 0x14, y + 0x46);
                // bug GU20: the editor of a window without the strip is not drawn (0x6B09B0) but hit-tested (0x6B0CF0
                // -> 0x5916B0): its boxes from a draw clipped to nothing
                let shown_clip = f.clip;
                if ghost {
                    f.set_clip(0, 0, 0, 0);
                }
                oa.draw(f, r.panel.file, u16::from(r.panel.sprite), ox + r.panel.x, oy + r.panel.y);
                for (b, st, what) in [(r.up, self.pay_st[0], Btn::PayUp), (r.down, self.pay_st[1], Btn::PayDown)] {
                    let bx = oa.draw(f, b.b4, u16::from(b.sprite_for(st)), ox + b.x, oy + b.y);
                    if st != 2 {
                        self.hits.push((bx.0, bx.1, bx.2, bx.3, what));
                        self.tips.push((bx, b.tip, (bx.0, bx.1)));
                    }
                }
                crate::org_rec::draw_money_at(f, oa, r.digits, r.pos, r.size, ox, oy, self.wage);
                oa.draw(f, r.cash_panel.file, u16::from(r.cash_panel.sprite), ox + r.cash_panel.x, oy + r.cash_panel.y);
                let cash = sim::week::gang_data(&s.world, s.player()).cash as i32;
                crate::org_rec::draw_money_at(f, oa, r.cash_digits, r.cash_pos, r.cash_size, ox, oy, cash);
                f.clip = shown_clip;
            }
            Mode::Pay => {
                // Without the organiser's art: the front end's - / + / Done row stands in for 0x4765C0.
                let mut bx = x + 6;
                let by = y + ch - 24;
                bx = self.button(f, art, bx, by, "-", self.wage > 0, Btn::PayDown);
                bx = self.button(f, art, bx, by, "+", self.wage < 999, Btn::PayUp);
                self.button(f, art, bx, by, "Done", true, Btn::Pay);
            }
            Mode::ConfirmShutDown | Mode::ConfirmSell | Mode::ConfirmSack => {
                // The buttons (28 px tall at 0x78) end at the 0x94 client's bottom edge: drawn to the client's edge.
                f.set_clip(x, y, x + cw, y + ch);
                // Zones 0x19B / 0x19C: the init's records at (10, 0x78) and (w - 0x40, 0x78), `Buttons.spr` Yes 6 /
                // No 8 (+1 while pressed); drawn only with the strip, hit-tested (0x5F9A80) without it too.
                for (bx, fr, label, what) in [(x + 10, 6, "Yes", Btn::Yes), (x + cw - 0x40, 8, "No", Btn::No)] {
                    match art.buttons.get(fr) {
                        Some(sp) => {
                            if strip {
                                f.sprite(&art.rgb, sp, bx, y + 0x78);
                            }
                            self.hits.push((bx, y + 0x78, i32::from(sp.w), i32::from(sp.h), what));
                        }
                        None => {
                            self.button(f, art, bx, y + 0x78, label, true, what);
                        }
                    }
                }
            }
            Mode::Normal => {}
        }
        f.reset_clip();
    }

    /// One update of `BuildingWindow_update` 0x6B3DE0 with the left button down (0x7B3B70) and `zone` = the pay
    /// button under the mouse (`+0x94`; None for any other place). First `+0x130` = 1 once the time `+0x134` is
    /// reached (GetTickCount); while `+0x130` is 0 nothing else happens. Zone 199 (byte `+0x127` not 2): `+0x127` =
    /// 1, `+0x128` = 0, wage `+0x1C8` + 1, `+0x127` = 2 when the new wage is exactly 999; zone 200 the other way
    /// round at exactly 0; both set the changed flag `+0x1C4`. Then (any zone) `+0x130` = 0 and `+0x134` = now + 300
    /// while `+0x144` (first step of the press) is set, clearing it, else now: the wage steps at the press, 300 ms
    /// later and from then on once per update. The original's limits are only the equality tests: a wage that
    /// enters the editor at 0 / 999 in a new window (bytes 0, ctor 0x6B0380) steps on past it (bug GU19;
    /// `--fix-bug GU19` keeps 0..=999).
    fn pay_update(&mut self, zone: Option<Btn>, now: u64) {
        self.pay_update_fix(zone, now, crate::fixes::global().has("GU19"));
    }

    fn pay_update_fix(&mut self, zone: Option<Btn>, now: u64, fix: bool) {
        if !self.pay_rep.0 && self.pay_rep.1 <= now {
            self.pay_rep.0 = true;
        }
        if !self.pay_rep.0 {
            return;
        }
        match zone {
            Some(Btn::PayUp) if self.pay_st[0] != 2 => {
                self.pay_st = [1, 0];
                if !fix || self.wage < 999 {
                    self.wage += 1;
                    self.wage_changed = true;
                }
                if self.wage == 999 || (fix && self.wage >= 999) {
                    self.pay_st[0] = 2;
                }
            }
            Some(Btn::PayDown) if self.pay_st[1] != 2 => {
                self.pay_st = [0, 1];
                if !fix || self.wage > 0 {
                    self.wage -= 1;
                    self.wage_changed = true;
                }
                if self.wage == 0 || (fix && self.wage <= 0) {
                    self.pay_st[1] = 2;
                }
            }
            _ => {}
        }
        self.pay_rep.0 = false;
        self.pay_rep.1 = if std::mem::take(&mut self.pay_rep.2) { now + PAY_REPEAT_MS } else { now };
    }

    /// The left button held at frame (fx, fy) at time `now` (ms): one update of 0x6B3DE0 ([`Self::pay_update`]);
    /// holding Increase / Decrease Pay repeats.
    pub fn held(&mut self, fx: i32, fy: i32, now: u64) {
        // 0x6B3DE0 (window hovered): any zone but the pressed one clears its byte
        if self.armed.is_some() && self.contains(fx, fy) && self.hit_at(fx, fy) != self.armed {
            self.armed = None;
        }
        let zone = self
            .hits
            .iter()
            .find(|&&(bx, by, bw, bh, w)| matches!(w, Btn::PayUp | Btn::PayDown) && fx >= bx && fy >= by && fx < bx + bw && fy < by + bh)
            .map(|h| h.4);
        self.pay_update(zone, now);
    }

    /// The left button released (0x6B3DE0's button-up path): `+0x130` = 1, `+0x144` = 1 and a pressed pay byte (1)
    /// back to 0.
    pub fn release(&mut self) {
        self.pay_rep.0 = true;
        self.pay_rep.2 = true;
        for b in &mut self.pay_st {
            if *b == 1 {
                *b = 0;
            }
        }
    }

    /// Leaving the pay editor: kind 0x23 with the edited wage when it changed (`+0x1C4`).
    fn commit_wage(&mut self, s: &mut Session, ctrl: Option<sim::world::ObjId>) {
        if self.mode == Mode::Pay && self.wage_changed {
            if let Some(id) = ctrl {
                crate::multiplayer::commands::emit(crate::multiplayer::commands::Org::Wage { who: id.0, wage: self.wage.max(0) as u16 });
                sim::actions::set_wage(&mut s.world, id, self.wage as i16);
            }
        }
        self.wage_changed = false;
    }

    /// The tooltip under frame (fx, fy) (`BuildingWindow_hit_test` 0x6B0CF0 / 0x5916B0 -> 0x42B4C0): id and position.
    pub fn tooltip(&self, fx: i32, fy: i32) -> Option<(u16, (i32, i32))> {
        self.tips.iter().rev().find(|&&(r, ..)| self.in_box(r, fx, fy)).map(|&(_, id, at)| (id, at))
    }

    /// Frame (fx, fy) on a hit / tooltip box, by the shape where the box has one (the round buttons, run 78 e).
    fn in_box(&self, r: (i32, i32, i32, i32), fx: i32, fy: i32) -> bool {
        let (x, y, w, h) = r;
        if !(fx >= x && fy >= y && fx < x + w && fy < y + h) {
            return false;
        }
        match self.masks.iter().find(|m| m.0 == r) {
            Some((_, px)) => px.get(((fy - y) * w + fx - x) as usize).copied().unwrap_or(false),
            None => true,
        }
    }

    /// Coordinates from the real draw records for headless input audits (never compiled into the game).
    #[cfg(test)]
    pub(crate) fn audit_yes_point(&self) -> Option<(i32, i32)> {
        self.hits.iter().rev().find(|h| h.4 == Btn::Yes).map(|h| (h.0 + h.2 / 2, h.1 + h.3 / 2))
    }

    /// The button at frame (fx, fy) (the last drawn first).
    fn hit_at(&self, fx: i32, fy: i32) -> Option<Btn> {
        self.hits.iter().rev().find(|&&(bx, by, bw, bh, _)| self.in_box((bx, by, bw, bh), fx, fy)).map(|h| h.4)
    }

    /// The help id of the zone at frame (fx, fy) (`BuildingWindow_help` 0x6B0FA0 of the zone of 0x6B0CF0), None off
    /// the window. The buttons stand for their zones: the strip's 100..0x67, the round 0x198..0x19A, the confirm
    /// 0x19B / 0x19C, the pay editor's 199 / 200 (no help id).
    pub fn help(&self, fx: i32, fy: i32) -> Option<i32> {
        let zone = self.zone(fx, fy)?;
        let hit = self.hit_at(fx, fy);
        let zone = match (zone, hit) {
            (100..=0x67, _) => zone,
            (0x198, Some(what)) => match what {
                Btn::Open => 100,
                Btn::Works => 0x65,
                Btn::ShutDown => 0x66,
                Btn::Sell => 0x67,
                Btn::Sack => 0x198,
                Btn::Give => 0x199,
                Btn::Pay => 0x19A,
                Btn::Yes => 0x19B,
                Btn::No => 0x19C,
                Btn::PayUp => 199,
                Btn::PayDown => 200,
                Btn::Fronts(_) => return None,
            },
            (z, _) => z,
        };
        Some(crate::help_win::building_help(zone))
    }

    /// The zone of `Window_hit_test` 0x735820 at frame (fx, fy) for the cursor (cursor.rs) and the drags
    /// (windrag.rs), None off the window: edges 1..8, the close box 400, the title bar 0x192, the client 9, where the
    /// buttons stand for their zones (0x198).
    pub fn zone(&self, fx: i32, fy: i32) -> Option<u32> {
        if self.front_table.is_some() {
            // The reference page has a fixed frame, not the shop's drag or resize handles.
            return self.contains(fx, fy).then_some(if self.hit_at(fx, fy).is_some() { 0x198 } else { 9 });
        }
        let g = self.geom?;
        // with the strip, `Window_hit_test` 0x735820 gives its zones 100.. (0xB right of the strip sprite) between the
        // title bar and the client; 0x6B0CF0 turns a disabled one (byte 2) into 0xB
        let z = match self.strip() {
            true => crate::windrag::hit_test_strip((g.x, g.y, g.w, g.h), self.borders, 2, self.strip_size.get(), fx, fy),
            false => g.hit(self.borders, 2, fx, fy),
        };
        match z {
            0 => None,
            100..=0x67 => Some(if self.states()[(z - 100) as usize] == 2 { 0xB } else { z }),
            9 if self.hit_at(fx, fy).is_some() => Some(0x198),
            0xB if matches!(self.hit_at(fx, fy), Some(Btn::Fronts(_))) => Some(0x198),
            z => Some(z),
        }
    }

    /// Whether frame point (fx, fy) is on the window (as drawn last).
    pub fn contains(&self, fx: i32, fy: i32) -> bool {
        let (x, y, w, h) = self.rect;
        fx >= x && fy >= y && fx < x + w && fy < y + h
    }

    /// The tile the window shows (the view's anchor), for "a tile that already has a window gets none".
    pub fn tile(&self) -> (i16, i16) {
        self.view.as_ref().map_or((self.x, self.y), |v| (v.x, v.y))
    }

    /// A click at frame (fx, fy): true when it hit the window (then the map does not get it).
    pub fn click(&mut self, s: &mut Session, fx: i32, fy: i32) -> bool {
        let (x, y, w, h) = self.rect;
        if !(fx >= x && fy >= y && fx < x + w && fy < y + h) {
            return false;
        }
        let (cx, cy, cw, ch) = self.close_box;
        if fx >= cx && fy >= cy && fx < cx + cw && fy < cy + ch {
            // Closing in the pay editor (mode 4) drops the edited wage: zone 400 of 0x6B3DE0 only sets `+0x34` = 1 and
            // tells the owner (message 1); the wage (`+0x1C8`, changed flag `+0x1C4`) is sent only by zone 0x198 (run 49 f5).
            self.closed = true;
            return true;
        }
        let Some(what) = self.hits.iter().find(|&&(bx, by, bw, bh, _)| self.in_box((bx, by, bw, bh), fx, fy)).map(|h| h.4) else {
            return true;
        };
        // run 78 e: Return to Base, Yes and No act on the release over the same button (0x6B3DE0)
        if matches!(what, Btn::Give | Btn::Yes | Btn::No) {
            self.armed = Some(what);
            return true;
        }
        self.act(s, what);
        true
    }

    /// The release at frame (fx, fy): [`Self::release`], then the armed button acts when the release is over it
    /// (0x6B3DE0's button-up path: zone 0x19B with `+0x129` = 1, 0x19C with `+0x12A`, 0x199 with `+0x125`; Return to
    /// Base then leaves its byte at 2).
    pub fn release_at(&mut self, s: &mut Session, fx: i32, fy: i32) {
        self.release();
        let Some(a) = self.armed.take() else { return };
        if self.contains(fx, fy) && self.hit_at(fx, fy) == Some(a) {
            self.act(s, a);
        }
    }

    /// A button's action (the press, or the release for [`Self::release_at`]'s buttons).
    fn act(&mut self, s: &mut Session, what: Btn) {
        if self.look_only {
            return;
        }
        let (tx, ty) = (self.x, self.y);
        let b = self.view.as_ref().and_then(|v| v.buttons);
        let ctrl = self.view.as_ref().and_then(|v| v.ctrl.obj());
        match what {
            Btn::Fronts(action) => {
                self.front_action(&s.world.tables, action);
                return;
            }
            // zone 100 (kind 0x24)
            Btn::Open => {
                if let Some(Some(open)) = b.map(|b| b.open) {
                    buildings::set_open(&mut s.world, tx, ty, !open);
                }
            }
            // zone 0x65 (kind 0x25)
            Btn::Works => {
                if let Some(Some(on)) = b.map(|b| b.works) {
                    buildings::set_works(&mut s.world, tx, ty, !on);
                }
            }
            // zones 0x66 / 0x67 (0x6B3DE0): byte 0 -> 1 and the confirm mode 2 / 3 (shut down leaves the pay editor
            // first, sending its wage); byte 1 (the confirmation shown) -> 0 and mode 1
            Btn::ShutDown if self.mode == Mode::ConfirmShutDown => self.mode = Mode::Normal,
            Btn::ShutDown => {
                self.commit_wage(s, ctrl);
                self.mode = Mode::ConfirmShutDown;
            }
            Btn::Sell if self.mode == Mode::ConfirmSell => self.mode = Mode::Normal,
            Btn::Sell => self.mode = Mode::ConfirmSell,
            // zone 0x19B confirms (2 -> 0x26, 3 -> 0x27), 0x19C cancels
            Btn::Yes => {
                match self.mode {
                    Mode::ConfirmShutDown => buildings::shut_down(&mut s.world, tx, ty),
                    Mode::ConfirmSell => buildings::sell(&mut s.world, tx, ty),
                    // 0x686870 -> Gang_remove_member 0x6D87A0 for the player's gang.
                    Mode::ConfirmSack => match ctrl {
                        Some(id) => {
                            self.sacked = Some(id);
                            let g = s.world.gangs[s.player()].boss;
                            sim::actions::sack(&mut s.world, g, id)
                        }
                        None => false,
                    },
                    Mode::Normal | Mode::Pay => false,
                };
                self.mode = Mode::Normal;
            }
            Btn::No => self.mode = Mode::Normal,
            // 0x198: byte 1 (mode 5 shown) -> 0 and mode 1; else leaving the pay editor first sends its wage, then mode 5.
            Btn::Sack if self.mode == Mode::ConfirmSack => self.mode = Mode::Normal,
            Btn::Sack => {
                self.commit_wage(s, ctrl);
                self.mode = Mode::ConfirmSack;
            }
            // 0x199: kind 0x29 (0x686960 -> Tile_set_controller 0x525710) with the player's gang (game +0x210).
            Btn::Give => {
                let g = s.world.gangs[s.player()].boss;
                sim::tile_controller::give_business(&mut s.world, tx, ty, g);
            }
            // 0x19A toggles the pay editor (mode 4); leaving it sends kind 0x23 (0x686220 -> Hood_set_wage).
            Btn::Pay => {
                if self.mode == Mode::Pay {
                    self.commit_wage(s, ctrl);
                    self.mode = Mode::Normal;
                } else {
                    self.mode = Mode::Pay;
                    // GU19 fixed: the editor starts with a button disabled at its limit (the original keeps the
                    // window's bytes, 0 in a new window, so a wage of 0 / 999 can step past it).
                    if crate::fixes::global().has("GU19") {
                        self.pay_st = [if self.wage >= 999 { 2 } else { 0 }, if self.wage <= 0 { 2 } else { 0 }];
                    }
                }
            }
            // Zones 199 / 200: the press is the first update of the hold ([`BuildingWin::held`]).
            Btn::PayUp | Btn::PayDown => self.pay_update(Some(what), crate::street_balloons::now_ms()),
        }
        self.refresh(s);
    }
}

/// GU55: the note after the business lines, before the stock table (whose pictures are placed from the end of the text).
/// The orders named are those the lieutenant's cards offer for such a shop. A rival's claim is only used where the
/// window already shows it.
fn add_trouble(pieces: &mut Vec<bwin::text::Piece>, fl: &bwin::text::Fields, t: bwin::Trouble) {
    use bwin::Trouble::*;
    let note = match t {
        NotAsked => "Your men never got here to ask.",
        NotPaying => "Still not paying you protection.",
        MissedPayment => "Missed a protection payment.",
        StoodUp => "Stood up to your men.",
    };
    let tip = match t {
        MissedPayment | StoodUp => "Try Intimidate or Assault.",
        _ if fl.known && fl.pay.is_some() => "Only Extort can win it from a rival.",
        NotAsked | NotPaying => "Try Extort, Intimidate or Assault.",
    };
    let at = pieces.iter().position(|p| p.text == bwin::text::STOCK_GAP).unwrap_or(pieces.len());
    let open = at > 1 && !pieces[at - 1].text.ends_with(NL);
    let lead = if open { "\n" } else { "" };
    let ink = if matches!(t, NotAsked | NotPaying) { bwin::text::COLOR_NORMAL } else { bwin::text::COLOR_RED };
    pieces.insert(at, bwin::text::Piece { text: format!("{lead}{note}\n"), color: ink });
    pieces.insert(at + 1, bwin::text::Piece { text: format!("{tip}\n"), color: bwin::text::COLOR_NORMAL });
}

/// The same visibility as the player's profit line, using the linked shop's anchor. Read the
/// saved books (0x626DC0), not a forecast: land and market may have changed since settlement.
fn shop_accounts(fl: &bwin::text::Fields, tile: &formats::save::city::TileBody, land: u8) -> Option<(String, usize)> {
    use formats::save::city::TileBody;
    if !fl.active || !fl.known || fl.empty || fl.bankrupt {
        return None;
    }
    let (TileBody::Kind3 { k3, .. } | TileBody::Kind9 { k3, .. }) = tile else { return None };
    if k3.b_44 == 0x96 {
        return None; // skipped by the legal weekly update
    }
    let income = bwin::text::money(i32::from(k3.w_58[2] as i16));
    let costs = bwin::text::money(i32::from(k3.w_58[3] as i16));
    let band = (land >> 4) + 1;
    let text = format!(
        "\nIncome {income}   Costs {costs}\nLand {band}/16   Market {}%\nEfficiency {}%\n",
        fl.market, k3.b_4c
    );
    Some((text, usize::from(k3.b_44)))
}

/// Base suspicion with and without this front, before gang adjustments. Use the same
/// calculation as 0x6EC950; reveal nothing about an unknown or rival operation.
fn front_cover(s: &Session, v: &View) -> Option<(u8, u8)> {
    use sim::illegal_suspicion::{front_anchor, front_of_xy, reset_value, Front};
    if !v.front {
        return None;
    }
    let w = &s.world;
    let (bi, k) = bwin::tile_index(w, v.vx / 5 * 5 + 2, v.vy / 5 * 5 + 2)?;
    let formats::save::city::TileBody::Kind2 { building, k2 } = &w.game.city.blocks[bi].tiles[k].body else { return None };
    if matches!(k2.b_54, 10 | 15..) || !sim::gang_bits::knows(w, bi, k, building.bits_28, s.player())
        || sim::week::tile_controller(w, bi, k).1 != Some(s.player())
    {
        return None;
    }
    w.tables.crimes.get(sim::illegal_suspicion::crime_index(k2.b_54))?;
    let (x, y) = front_anchor(w, k2);
    let base = |front| reset_value(&w.tables, k2.b_54, front);
    Some((base(front_of_xy(w, x, y))?, base(Front::None)?))
}

/// Word wrap of `Text_flow` 0x6A3380 (`gfx::flow`), trailing empty lines dropped.
fn wrap(art: &Art, text: &str, ends: &[usize], width: i32) -> Vec<String> {
    let mut out = piece_lines(art, text, ends, width);
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

/// The lines of a text whose pieces end at `ends`: 0x6B1840 calls `Text_flow` once for each.
fn piece_lines(art: &Art, text: &str, ends: &[usize], width: i32) -> Vec<String> {
    let mut at = 0;
    let pieces: Vec<&str> = ends.iter().copied().chain([text.len()]).map(|e| &text[std::mem::replace(&mut at, e)..e]).collect();
    crate::gfx::flow_pieces(art.glyphs(), &pieces, width)
}

/// The finished lines of the text as the cursor counts them (0x6A3360 after the text fit 0x6B57C0 has ended an open
/// line): also the empty ones at the end.
fn text_lines(art: &Art, text: &str, ends: &[usize], width: i32) -> i32 {
    let v = piece_lines(art, text, ends, width);
    (v.len() - usize::from(v.last().is_some_and(String::is_empty))).max(1) as i32
}

/// Whether a text piece is the control line of the building window (either wording of 0x6B4D60), by the install's text.
fn is_control_line(t: &str) -> bool {
    let e = formats::tables::exe::ExeTexts::install();
    let you = e.news(formats::tables::exe_news::News::WinControlYou).trim();
    let other = e.news(formats::tables::exe_news::News::WinControlOther).split_once("%s").map_or("", |x| x.1).trim();
    t.contains(you) || (!other.is_empty() && t.contains(other))
}

#[cfg(test)]
mod tests {
    use super::{BuildingWin, CLIENT_H, PANEL_INDEX, W};
    use crate::gfx::{Art, Frame};
    use crate::plan::{self, Selection};
    use sim::building_window::star_level;

    #[test]
    fn gu45_legal_front_books() {
        use formats::save::city::TileBody;
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        if !g.has_executable() {
            return;
        }
        let Some(mut s) = crate::testdata::session(&g, "Week 11.011") else { return };
        crate::names::init(&g);
        crate::portrait::init(&g);
        let art = Art::load(&g).unwrap();
        let mut doors: Vec<_> = s.world.game.city.blocks.iter().flat_map(|b| &b.tiles).filter_map(|t| {
            if let TileBody::Kind2 { k2, .. } = &t.body {
                Some((k2.b_54 == 10, k2.rec_56.a as i16, k2.rec_56.b as i16))
            } else {
                None
            }
        }).collect();
        doors.sort_by_key(|d| d.0); // prefer a working front over HQ
        for (hq, x, y) in doors {
            let Some(mut win) = BuildingWin::open(&mut s, x, y) else { continue };
            let view = win.view.as_ref().unwrap();
            let (mut fl, _) = win.fields(&s, view);
            if !view.front || !fl.known || fl.empty || fl.bankrupt {
                continue;
            }
            let block = &s.world.game.city.blocks[view.vbi];
            let body = &block.tiles[view.vk].body;
            let (TileBody::Kind3 { k3, .. } | TileBody::Kind9 { k3, .. }) = body else { continue };
            let [_, _, gross, cost] = k3.w_58;
            let money = |v: u16| sim::building_window::text::money(i32::from(v as i16));
            win.show_accounts = false;
            let original = win.body(&s);
            win.show_accounts = true;
            let (text, cols, shop, _) = win.body_coloured(&s);
            assert_eq!(shop, Some(usize::from(k3.b_44)));
            let extra = text.strip_suffix(&original).unwrap();
            assert!(extra.contains(&format!("Income {}   Costs {}", money(gross), money(cost))));
            assert!(extra.contains(&format!("Land {}/16", block.b_68 / 16 + 1)));
            assert!(extra.contains(&format!("Market {}%", fl.market)));
            assert!(extra.contains(&format!("Efficiency {}%", k3.b_4c)));
            assert_eq!(text.chars().count(), cols.len());
            if hq {
                assert!(!extra.contains("without front)"));
            } else if let Some((with, without)) = super::front_cover(&s, view) {
                assert!(extra.contains(&format!("Suspicion {with} ({without} without front)")));
            }
            fl.active = false;
            assert_eq!(super::shop_accounts(&fl, body, block.b_68), None);
            fl.active = true;
            fl.known = false;
            assert_eq!(super::shop_accounts(&fl, body, block.b_68), None);
            let mut f = Frame::new(800, 600);
            win.draw(&mut f, &art, &s);
            assert!(win.rect.1 + win.rect.3 <= f.h);
            if let Some(path) = std::env::var_os("OPENGOC_FRONT_PNG") {
                std::fs::write(path, platform::png::encode(&f.px, 800, 600)).unwrap();
            }
            if hq {
                // The reference save's front hides HQ. Give it a different operation in
                // memory to exercise the cover line, then conceal that operation.
                let (bi, k) = sim::building_window::tile_index(&s.world, x / 5 * 5 + 2, y / 5 * 5 + 2).unwrap();
                let TileBody::Kind2 { k2, .. } = &mut s.world.game.city.blocks[bi].tiles[k].body else { panic!() };
                k2.b_54 = 0;
                s.world.tables.crimes[sim::illegal_suspicion::crime_index(0)].suspicion = 7; // synthetic, no byte wrap
                let (with, without) = super::front_cover(&s, win.view.as_ref().unwrap()).unwrap();
                assert!(with < without);
                assert!(win.body(&s).contains(&format!("Suspicion {with} ({without} without front)")));
                if let Some(path) = std::env::var_os("OPENGOC_FRONT_PNG") {
                    let mut f = Frame::new(800, 600);
                    win.draw(&mut f, &art, &s);
                    let file = std::path::PathBuf::from(path).with_file_name("front-cover-synthetic.png");
                    std::fs::write(file, platform::png::encode(&f.px, 800, 600)).unwrap();
                }
                let player = s.player();
                let TileBody::Kind2 { building, .. } = &mut s.world.game.city.blocks[bi].tiles[k].body else { panic!() };
                building.bits_28 &= !(1 << player);
                assert!(!win.body(&s).contains("without front)"));
            }
            win.mode = super::Mode::ConfirmSell;
            assert_eq!(win.body(&s), sim::building_window::confirm_sell(win.view.as_ref().unwrap().value));
            return;
        }
        panic!("no known legal front in reference save");
    }

    /// GU55 on every shop of a real save: the note is the only change, and it stays above the stock table.
    #[test]
    fn gu55_note_on_a_shop_that_does_not_pay() {
        use sim::building_window::{text::STOCK_GAP, Trouble};
        let Some(g) = formats::test_game_dir() else { return };
        crate::names::init(&g);
        crate::portrait::init(&g);
        let art = Art::load(&g).unwrap();
        let mut s = crate::session::Session::new_game(&g, "Scene1.dat").unwrap();
        let me = s.player();
        let (bw, bh) = (s.world.game.city.blocks_w as i16, s.world.game.city.blocks_h as i16);
        let (mut scouted, mut unscouted) = (0, 0);
        for (x, y) in (0..bh * 5).flat_map(|y| (0..bw * 5).map(move |x| (x, y))) {
            if scouted > 3 && unscouted > 3 {
                break;
            }
            let Some((bi, k)) = sim::building_window::tile_index(&s.world, x, y) else { continue };
            let t = &s.world.game.city.blocks[bi].tiles[k];
            if t.kind != 3 || t.a != -1 {
                continue;
            }
            let Some(mut b) = BuildingWin::open(&mut s, x, y) else { continue };
            b.show_trouble = true;
            let plain = b.body(&s);
            let mark = |s: &mut crate::session::Session, v: u16| {
                let formats::save::city::TileBody::Kind3 { building, .. } = &mut s.world.game.city.blocks[bi].tiles[k].body else { panic!() };
                building.bits_40_hi = building.bits_40_hi & !(0xF << (4 * me)) | v << (4 * me);
            };
            assert_eq!(sim::building_window::protection_trouble(&s.world, b.view.as_ref().unwrap(), me), None, "no mark, no note");
            mark(&mut s, 2);
            let v = b.view.clone().unwrap();
            let Some(why) = sim::building_window::protection_trouble(&s.world, &v, me) else {
                mark(&mut s, 0);
                continue;
            };
            let (text, cols, _, ends) = b.body_coloured(&s);
            assert_eq!(text.chars().count(), cols.len());
            assert_eq!(ends.last(), Some(&text.len()));
            let (fl, _) = b.fields(&s, &v);
            *(if fl.known { &mut scouted } else { &mut unscouted }) += 1;
            let tip = text.find("Try ").or(text.find("Only Extort")).expect("a tip");
            assert!(why != Trouble::NotAsked || !fl.known);
            if why == Trouble::NotPaying {
                assert!(text[..tip].contains("Still not paying you protection."));
            }
            assert!(text.find(STOCK_GAP).is_none_or(|stock| tip < stock), "{text:?}");
            // the rest of the text is the original's
            let mut rest = text.clone();
            let start = text.bytes().zip(plain.bytes()).take_while(|(a, b)| a == b).count();
            rest.replace_range(start..start + text.len() - plain.len(), "");
            assert_eq!(rest, plain);
            let mut f = Frame::new(800, 600);
            b.draw(&mut f, &art, &s);
            assert!(b.rect.1 + b.rect.3 <= f.h);
            s.world.shared = true;
            assert_eq!(b.body(&s), plain, "single player only");
            s.world.shared = false;
            b.show_trouble = false;
            assert_eq!(b.body(&s), plain, "off: the original text");
            b.show_trouble = true;
            b.mode = super::Mode::ConfirmSell;
            assert!(!b.body(&s).contains("Try "));
            mark(&mut s, 0);
        }
        assert!(unscouted > 0 && scouted + unscouted > 3, "{scouted} scouted, {unscouted} not");
    }

    /// Headless render of the building window on Week 25.011 (writes `building_window_*.png` to the temp dir for a
    /// look): a City Plan click on tile (141, 41) (street view pick of the same home) and on the municipal building
    /// (127, 67). Checks the first place of `Popups_add_location` 0x752BD0 (frame (4, 47), client 224 x 259 from
    /// (8, 68)), the picture at the client origin and the text, and that the close box (zone 400 of 0x735820) closes
    /// the window while a click elsewhere in it does not. (141, 41) is a linked kind-9 part (block 348 tile 6, anchor
    /// tile 13): its controller virtual `+0xA8` forwards to the anchor (class 0x781260, VtDump run 15 orderbiz /
    /// run 51 d), whose controller is a person, so the window shows his portrait and name, not the shop front
    /// (run 51 j; the shop front was this tile's picture before the port followed the anchor).
    #[test]
    fn render_from_plan_click() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let art = Art::load(&g).unwrap();
        // the portrait and the names are process-wide tables (main.rs loads them at start)
        crate::portrait::init(&g);
        crate::names::init(&g);
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        for (tx, ty, name) in [(141, 41, "home"), (127, 67, "lot")] {
            // The plan pixel of the tile's centre maps back to the tile (plan::place_at, as a City Plan click).
            let (px, py) = ((tx * 96 + 48) * plan::BLOCK / 480, (ty * 96 + 48) * plan::BLOCK / 480);
            let Some(Selection::Place { tx: ptx, ty: pty, .. }) = plan::place_at(&s.world, px, py) else { panic!("no place at {px},{py}") };
            assert_eq!((ptx, pty), (tx, ty));
            let mut b = BuildingWin::open(&mut s, tx as i16, ty as i16).expect("window");
            let mut f = Frame::new(800, 600);
            b.draw(&mut f, &art, &s);
            let out = std::env::temp_dir().join(format!("building_window_{name}.png"));
            let _ = std::fs::write(&out, platform::png::encode(&f.px, 800, 600));
            let px_at = |x: i32, y: i32| f.px[(y * f.w + x) as usize];
            #[allow(non_snake_case)]
            let PANEL = art.rgb[PANEL_INDEX];
            // the client's background is the text surface's palette 0xFF
            // run 72 e: the text fit 0x6B57C0 sets the client height to the text cursor's y (body top 0x4B + one
            // line per body line), below the strip
            let ch = b.geom.unwrap().h;
            let lines = super::wrap(&art, &b.body(&s), &b.body_coloured(&s).3, super::TEXT_W).len() as i32;
            assert_eq!(ch, super::TEXT_Y + super::LINE * lines + b.strip_h(&art), "{name}");
            assert!(ch < CLIENT_H, "{name}: {ch}");
            assert_eq!(px_at(8 + W - 2, 68 + ch - 2), PANEL);
            let (fx, fy, fw, fh) = b.rect;
            assert_eq!((fx, fy), (4, 47));
            assert_eq!(fw, W + 8);
            assert_eq!(fh, ch + 25);
            // Frame pieces on the left side, panel inside, nothing right of the window.
            assert_ne!(px_at(fx + 1, fy + 100), PANEL);
            assert_ne!(px_at(fx + 1, fy + 100), 0);
            assert_eq!(px_at(fx + fw + 2, fy + 100), 0);
            let client = |x0: i32, y0: i32, x1: i32, y1: i32| (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| px_at(8 + x, 68 + y) != PANEL).count();
            // Body text from (4, 75).
            assert!(client(4, 75, W - 8, 75 + 28) > 50, "{name}: body text");
            if name == "home" {
                // The anchor's controller: his portrait at the client origin (not the shop front, BuildingWindow.spr
                // frame 9) and the header beside it.
                let v = b.view.as_ref().unwrap();
                assert_eq!((v.bi, v.k, v.vbi, v.vk), (348, 6, 348, 13));
                let (fl, _) = b.fields(&s, v);
                assert!(fl.show_person && fl.person.is_some() && v.ctrl.obj().is_some(), "anchor's controller shown");
                assert!(client(0, 0, 64, 64) > 2000, "portrait");
                assert!(client(72, 4, W - 8, 30) > 50, "header text");
            } else {
                // Municipal: no picture, the text is the body only.
                assert_eq!(client(0, 0, 64, 64), 0);
            }
            // A click on the client hits the window but keeps it open; the close box closes it.
            assert!(b.click(&mut s, 8 + 150, 68 + ch - 10));
            assert!(!b.closed);
            assert!(!b.click(&mut s, 400, 300));
            assert!(b.click(&mut s, fx + 4 + 8, fy + 12));
            assert!(b.closed);
        }
    }

    /// The header's ink and the body's tab stops, measured on the original's own window (tiles 102, 42 / 41 / 43 of
    /// Week 10.012 at 800 x 600): every header pixel is palette index 0x15 (0xB0 while the hood is underpaid) where
    /// the port drew 0, and the body's five tab bytes move the value to the 80-pixel stop (`+0x01` in 0x6A31E0's
    /// stop counter) where the port drew a single space.
    #[test]
    fn header_ink_and_body_tab_stops() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let art = Art::load(&g).unwrap();
        crate::portrait::init(&g);
        crate::names::init(&g);
        let Ok(mut s) = crate::session::Session::load(&g, "Week 10.012") else { return };
        let mut b = BuildingWin::open(&mut s, 102, 42).expect("window");
        // the tab bytes reach the drawing, and each label's tabs end at the 80-pixel stop
        let body = b.body(&s);
        let mut stops = 0;
        for line in body.lines() {
            let Some(last) = line.rfind(super::TAB) else { continue };
            let prefix: String = line[..=last].chars().collect();
            assert_eq!(Frame::text_width(&art, &prefix), 80, "the tabs end at the 80-pixel stop");
            stops += 1;
        }
        assert!(stops >= 3, "the info labels carry tab bytes: {stops}");
        let mut f = Frame::new(800, 600);
        b.draw(&mut f, &art, &s);
        let (fx, fy, ..) = b.rect;
        let (cx, cy) = (fx + crate::winframe::LEFT, fy + crate::winframe::TOP + b.strip_h(&art));
        let (h15, h0) = (art.rgb[0x15], art.rgb[0]);
        let (mut n15, mut n0) = (0, 0);
        for y in cy + 4..cy + 4 + 2 * super::LINE {
            for x in cx + 72..cx + 216 {
                let p = f.px[(y * f.w + x) as usize];
                n15 += usize::from(p == h15);
                n0 += usize::from(p == h0);
            }
        }
        assert!(n15 > 50, "the header is drawn in palette index 0x15: {n15}");
        assert_eq!(n0, 0, "no header pixel is drawn in index 0");
    }

    /// A tile whose controller is the *gang* object draws that object's portrait: 0x6B10A0 leaves `+0x170` = 1 for
    /// it too (only the player's own gang object would clear it, and bug GX9's shifted pointer never matches), so
    /// 0x6B09B0 calls `Portrait_draw` 0x53E610 at the client origin. Measured on the original's own window for tile
    /// (102, 42) at 800 x 600: its client origin holds a face where the port drew plain paper (the header's gang
    /// branch cleared the portrait's flag).
    #[test]
    fn gang_controller_draws_its_portrait() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let art = Art::load(&g).unwrap();
        crate::portrait::init(&g);
        crate::names::init(&g);
        let Ok(mut s) = crate::session::Session::load(&g, "Week 10.012") else { return };
        let mut b = BuildingWin::open(&mut s, 102, 42).expect("window");
        let ctrl = b.view.as_ref().and_then(|v| v.ctrl.obj()).expect("a controller");
        assert_eq!(s.world.obj(ctrl).class, sim::world::Class::Gang, "the gang object itself runs the office");
        let mut f = Frame::new(800, 600);
        b.draw(&mut f, &art, &s);
        let (fx, fy, ..) = b.rect;
        let (cx, cy) = (fx + crate::winframe::LEFT, fy + crate::winframe::TOP + b.strip_h(&art));
        let panel = art.rgb[super::PANEL_INDEX];
        let ink = (0..64).flat_map(|y| (0..64).map(move |x| (x, y)))
            .filter(|&(x, y)| f.px[((cy + y) * f.w + cx + x) as usize] != panel)
            .count();
        assert!(ink > 2000, "the portrait fills the client origin: {ink} pixels of 4,096");
    }

    /// Owner report (run 79 l, 2560 x 1440 at UI scale 2: a 1280 x 720 frame): the header portrait ran over the
    /// name and the first body line. The original's window lays its text out for a 64 x 64 face (header at x 0x48,
    /// body at y 0x4B) but draws the shared heads object 0x7AFA00, 80 x 80 at 800 x 600 and above (Legacy keeps
    /// that); the Fan window draws the 640 set's 64 x 64 face. Writes `building_window_face_{legacy,fan}.png`.
    #[test]
    #[cfg(feature = "fan-edition")]
    fn fan_header_portrait_64() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let art = Art::load(&g).unwrap();
        crate::portrait::init(&g);
        crate::names::init(&g);
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        #[allow(non_snake_case)]
        let PANEL = art.rgb[PANEL_INDEX];
        let mut shots = Vec::new();
        for fan in [false, true] {
            let mut b = BuildingWin::open(&mut s, 141, 41).expect("window");
            b.fan = fan;
            let mut f = Frame::new(1280, 720);
            b.draw(&mut f, &art, &s);
            let _ = std::fs::write(std::env::temp_dir().join(format!("building_window_face_{}.png", if fan { "fan" } else { "legacy" })), platform::png::encode(&f.px, 1280, 720));
            let px_at = |x: i32, y: i32| f.px[(y * f.w + x) as usize];
            let client = |x0: i32, y0: i32, x1: i32, y1: i32| (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| px_at(8 + x, 68 + y) != PANEL).count();
            // the face's own square, and the band right of / below a 64 x 64 face up to the 80 x 80 one
            shots.push((client(0, 0, 64, 64), client(64, 0, 72, 64) + client(0, 64, 64, 72)));
        }
        let ((l_in, l_band), (f_in, f_band)) = (shots[0], shots[1]);
        assert!(l_in > 2000 && f_in > 2000, "portraits drawn");
        assert!(l_band > 200, "Legacy: the 80 x 80 face reaches past 64 ({l_band})");
        assert_eq!(f_band, 0, "Fan: nothing of the face past 64 x 64");
    }

    /// Owner play-test 3 P5: a known business we do not run names the gang it pays protection to and the weekly
    /// fee (0x6B4F20, the rent line / the three-part rent line), on Week 25.011 tiles
    /// (166, 1) (paying us) and (92, 83) (paying another gang). Writes `building_window_pay_*.png` to the temp dir.
    #[test]
    fn protection_line_shown() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let art = Art::load(&g).unwrap();
        crate::portrait::init(&g);
        crate::names::init(&g);
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        for (tx, ty, name, want) in [(166, 1, "us", "is paying you $40 a week."), (92, 83, "rival", " $60 a week.")] {
            let mut b = BuildingWin::open(&mut s, tx as i16, ty as i16).expect("window");
            let body = b.body(&s);
            assert!(body.contains(want) && body.contains(" is paying "), "{name}: {body:?}");
            let mut f = Frame::new(800, 600);
            b.draw(&mut f, &art, &s);
            let _ = std::fs::write(std::env::temp_dir().join(format!("building_window_pay_{name}.png")), platform::png::encode(&f.px, 800, 600));
        }
    }

    /// 0x6B4F20 names the gang that takes the money by its short name (`+0x2BC`), the name on the Gangs page. The
    /// label "gang 1 (First Last)" was longer: a line more, and the taller window took the clicks on a lieutenant's tab.
    #[test]
    fn protection_line_uses_the_short_gang_name() {
        let Some(g) = formats::test_game_dir() else { return };
        crate::names::init(&g);
        let mut s = crate::session::Session::new_game(&g, "Scene1.dat").unwrap();
        let (bw, bh) = (s.world.game.city.blocks_w as i16, s.world.game.city.blocks_h as i16);
        let mut rivals = 0;
        for (x, y) in (0..bh * 5).flat_map(|y| (0..bw * 5).map(move |x| (x, y))) {
            if sim::buildings::building_at(&s.world, x, y).is_none() {
                continue;
            }
            let Some(b) = BuildingWin::open(&mut s, x, y) else { continue };
            let Some(v) = &b.view else { continue };
            let (mut fl, names) = b.fields(&s, v);
            let Some(pay) = fl.pay.clone().filter(|p| usize::from(p.gang) != s.player()) else { continue };
            // as the player sees it once the place is known
            fl.known = true;
            let text: String = sim::building_window::text::build(&fl, s.player() as u8, &names).into_iter().map(|p| p.text).collect();
            let gang = usize::from(pay.gang);
            let mut probe = names.clone();
            probe[gang] = "@@".into();
            let marked: String = sim::building_window::text::build(&fl, s.player() as u8, &probe).into_iter().map(|p| p.text).collect();
            if !marked.contains("@@") {
                continue;
            }
            let short = crate::organiser::gang_header(&sim::week::gang_data(&s.world, gang).f_2bc);
            assert_eq!(short.chars().nth(1), Some('.'));
            assert_eq!(text, marked.replace("@@", &short));
            rivals += 1;
        }
        assert!(rivals > 0, "no place pays a rival gang");
    }

    /// Tooltips of 0x6B0CF0 on a business of the player's run by a hood: Sack Hood / Return to Base / Hood Pay on
    /// the round buttons at (x, client y + 0x54); the pay editor's Increase / Decrease Pay (0x5916B0). Writes
    /// `building_window_tips.png` (the Hood Pay tooltip drawn) to the temp dir.
    #[test]
    fn tooltips_of_staff_buttons() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let art = Art::load(&g).unwrap();
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let mut found = None;
        'tiles: for ty in 0..160i16 {
            for tx in 0..160i16 {
                if let Some(b) = BuildingWin::open(&mut s, tx, ty).filter(|b| b.view.as_ref().is_some_and(|v| v.staff && v.hood_wage.is_some())) {
                    found = Some(b);
                    break 'tiles;
                }
            }
        }
        let Some(mut b) = found else { panic!("no staffed business of the player") };
        let mut f0 = Frame::new(800, 600);
        b.draw(&mut f0, &art, &s);
        // run 70 h: the player's business has the strip 7, which moves the contents 24 down
        let (cx, cy) = (b.rect.0 + crate::winframe::LEFT, b.rect.1 + crate::winframe::TOP + 24);
        // in the city (layer 0) the round buttons are drawn disabled (0x6B10A0's end, byte 2): 0x6B0CF0 still asks for
        // the tooltip, then gives 0xB, so a click does nothing
        assert_eq!(b.states()[4..], [2, 2, 2]);
        assert_eq!(b.tooltip(cx + 70 + 5, cy + 55).map(|t| t.0), Some(0x1A4));
        assert!(b.click(&mut s, cx + 70 + 5, cy + 55));
        assert_eq!(b.mode, super::Mode::Normal);
        b.layer = 1;
        let mut f = Frame::new(800, 600);
        b.draw(&mut f, &art, &s);
        assert_eq!(b.tooltip(cx + 70 + 5, cy + 55), Some((0x1A4, (cx + 0x46, cy + 0x54))));
        assert_eq!(b.tooltip(cx + 96 + 5, cy + 55).map(|t| t.0), Some(0x1A5));
        assert_eq!(b.tooltip(cx + 122 + 5, cy + 55), Some((0x1A6, (cx + 0x7A, cy + 0x54))));
        assert_eq!(b.tooltip(cx + 150, cy + 20), None);
        // the pay editor 0x4765C0 (run 71 a): the records `+0x13F8` at client (0x14, 0x46), Increase / Decrease Pay with
        // their tooltips (both enabled at first: the bytes `+0x127` / `+0x128` start 0), the wage and the gang's cash
        crate::org_art::init(&g);
        assert!(b.click(&mut s, cx + 122 + 5, cy + 55));
        assert_eq!(b.mode, super::Mode::Pay);
        let mut fp = Frame::new(800, 600);
        b.draw(&mut fp, &art, &s);
        let ids: Vec<u16> = b.tips.iter().map(|t| t.1).collect();
        assert!(ids.contains(&0x8F) && ids.contains(&0x90), "{ids:?}");
        let r = crate::org_rec::bld_pay_recs().expect("pay records");
        let oa = crate::org_art::get().expect("organiser art");
        let (ox, oy) = (cx + 0x14, cy + 0x46);
        let mut only = Frame::new(800, 600);
        let pr = oa.draw(&mut only, r.panel.file, u16::from(r.panel.sprite), ox + r.panel.x, oy + r.panel.y);
        assert!(pr.2 > 20 && pr.3 > 10, "panel {pr:?}");
        let same = (pr.0..pr.0 + pr.2).flat_map(|x| (pr.1..pr.1 + pr.3).map(move |y| (x, y))).filter(|&(x, y)| {
            let i = (y * 800 + x) as usize;
            only.px[i] != 0 && only.px[i] == fp.px[i]
        }).count();
        assert!(same > 50, "panel pixels {same}");
        eprintln!("pay records {r:?}");
        // the Increase Pay record's zone and tooltip; a press steps the wage, the text stays the business text
        assert_eq!((r.up.zone, r.up.tip, r.down.zone, r.down.tip), (199, 0x8F, 200, 0x90));
        let w0 = b.wage;
        let up = b.hits.iter().find(|h| h.4 == super::Btn::PayUp).copied().unwrap();
        assert!(b.click(&mut s, up.0 + up.2 / 2, up.1 + up.3 / 2));
        assert_eq!(b.wage, w0 + 1);
        // held: drawn pressed (byte 1) until the release
        assert_eq!(b.pay_st, [1, 0]);
        b.release();
        assert_eq!(b.pay_st, [0, 0]);
        assert!(!b.body(&s).contains("New wage"));
        let down = b.hits.iter().find(|h| h.4 == super::Btn::PayDown).copied().unwrap();
        for _ in 0..=b.wage {
            b.draw(&mut fp, &art, &s);
            if let Some(d) = b.hits.iter().find(|h| h.4 == super::Btn::PayDown) {
                assert!(b.click(&mut s, d.0 + d.2 / 2, d.1 + d.3 / 2));
                b.release();
            }
        }
        // at 0 Decrease Pay is disabled (byte 2): no zone, no tooltip
        assert_eq!((b.wage, b.pay_st), (0, [0, 2]));
        b.draw(&mut fp, &art, &s);
        assert!(!b.hits.iter().any(|h| h.4 == super::Btn::PayDown) && !b.tips.iter().any(|t| t.1 == 0x90));
        let _ = down;
        let _ = std::fs::write(std::env::temp_dir().join("building_window_pay.png"), platform::png::encode(&fp.px, 800, 600));
        b.draw(&mut f, &art, &s);
        let mut t = crate::tooltip::Tooltips::load(&g);
        let (id, at) = b.tooltip(cx + 122 + 5, cy + 55).unwrap();
        t.request(id, at);
        t.update(10_000);
        t.update(11_001);
        assert_eq!(t.boxed(), Some(formats::tables::ui_text::tip(422)));
        t.draw(&mut f, &art.rgb);
        let _ = std::fs::write(std::env::temp_dir().join("building_window_tips.png"), platform::png::encode(&f.px, 800, 600));
        pay_editor_hold_and_limits(&mut s, &art, b, (cx, cy));
    }

    /// Run 72 e, the pay editor of 0x6B3DE0 / 0x6B57C0 (called with the window above, in the pay editor at wage 0):
    /// the client height (0xCC below the strip in the editor, the text cursor's y after leaving it), the hold
    /// repeat (a step at the press, 300 ms later, then one per update) and bug GU19 (a new window's editor steps a
    /// wage of 0 to -1; `--fix-bug GU19` keeps it at 0 with Decrease disabled).
    fn pay_editor_hold_and_limits(s: &mut crate::session::Session, art: &Art, mut b: BuildingWin, (cx, cy): (i32, i32)) {
        let mut f = Frame::new(800, 600);
        b.draw(&mut f, art, s);
        let sh = b.strip_h(art);
        assert_eq!(sh, 24);
        assert_eq!(b.geom.unwrap().h, super::PAY_H + sh, "pay editor client height");
        // the hold: Increase Pay (enabled again by the last Decrease) at 1000 ms, then 300 ms later and per update
        let up = b.hits.iter().find(|h| h.4 == super::Btn::PayUp).copied().unwrap();
        let (ux, uy) = (up.0 + up.2 / 2, up.1 + up.3 / 2);
        let mut steps = Vec::new();
        for t in [1000, 1001, 1100, 1299, 1300, 1300, 1316, 1333] {
            let w = b.wage;
            b.held(ux, uy, t);
            steps.push(b.wage - w);
        }
        assert_eq!(steps, [1, 0, 0, 0, 1, 1, 1, 1]);
        // moving off the button keeps the timer running (any place: `+0x130` = 0, next = now)
        b.held(cx + 2, cy + 2, 1350);
        b.held(ux, uy, 1351);
        assert_eq!(b.wage, 6);
        // a new press after the release: a step at once, the next only 300 ms later
        b.release();
        b.held(ux, uy, 2000);
        b.held(ux, uy, 2299);
        assert_eq!(b.wage, 7);
        b.release();
        // leaving the editor (Hood Pay) sends the wage and the client goes back to the text's height
        assert!(b.click(s, cx + 122 + 5, cy + 55));
        assert_eq!(b.mode, super::Mode::Normal);
        b.draw(&mut f, art, s);
        let lines = super::text_lines(art, &b.body(s), &b.body_coloured(s).3, super::TEXT_W);
        assert_eq!(b.geom.unwrap().h, super::TEXT_Y + super::LINE * lines + sh, "text fit 0x6B57C0");
        eprintln!("client heights: pay {} text {} ({lines} lines)", super::PAY_H + sh, b.geom.unwrap().h);
        // GU19: put the hood's wage to 0 through the editor, then a new window's editor steps it to -1
        b.click(s, cx + 122 + 5, cy + 55);
        b.draw(&mut f, art, s);
        let down = b.hits.iter().find(|h| h.4 == super::Btn::PayDown).copied().unwrap();
        let (dx, dy) = (down.0 + down.2 / 2, down.1 + down.3 / 2);
        for t in 0..9 {
            b.held(dx, dy, 3000 + t * 400);
            b.release();
        }
        assert_eq!((b.wage, b.pay_st[1]), (0, 2));
        b.click(s, cx + 122 + 5, cy + 55);
        let (tx, ty) = (b.x, b.y);
        for fix in [false, true] {
            let mut n = BuildingWin::open(s, tx, ty).unwrap();
            n.layer = 1;
            n.draw(&mut f, art, s);
            assert!(n.click(s, cx + 122 + 5, cy + 55));
            assert_eq!(n.wage, 0);
            if fix {
                // what the GU19 fix does on entering: the byte at its limit disabled
                n.pay_st = [0, 2];
            }
            n.draw(&mut f, art, s);
            n.release();
            n.pay_update_fix(Some(super::Btn::PayDown), 10_000, fix);
            assert_eq!((n.wage, n.pay_st[1]), if fix { (0, 2) } else { (-1, 1) }, "fix {fix}");
            n.release();
            n.pay_update_fix(Some(super::Btn::PayDown), 11_000, fix);
            assert_eq!(n.wage, if fix { 0 } else { -2 });
        }
    }

    /// How many opaque pixels of sprite `sp` drawn at (x, y) equal frame `f` there, and how many it has.
    fn sprite_match(f: &Frame, art: &Art, sp: &formats::spr::Sprite, x: i32, y: i32) -> (usize, usize) {
        let mut one = Frame::new(f.w, f.h);
        one.sprite(&art.rgb, sp, x, y);
        let (mut same, mut all) = (0, 0);
        for (i, &p) in one.px.iter().enumerate() {
            if p != 0 {
                all += 1;
                same += usize::from(p == f.px[i]);
            }
        }
        (same, all)
    }

    /// Run 70 h: `BuildingWindow_refresh` 0x6B10A0 gives the window the icon strip 7 (`Window_set_strip` 0x62EA80 at
    /// 0x6B1570, which stores window `+0x40` through 0x7357C0 = window + 8) for a tile the player's gang controls:
    /// `WindowIcons.spr` frame 6 under the title bar with the button states of 0x6B10A0 (Commence / Cease Trading
    /// pressed in while open), the contents 24 lower; the toggles of 0x6B3DE0: Shutdown asks (mode 2, `Buttons.spr`
    /// Yes / No drawn), Shutdown again goes back, Commence / Cease Trading changes the open flag. A tile run by another
    /// gang has no strip. Writes `building_window_strip*.png` to the temp dir.
    #[test]
    fn strip_shown_and_acts() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let art = Art::load(&g).unwrap();
        crate::portrait::init(&g);
        crate::names::init(&g);
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let (mut mine, mut other) = (None, None);
        'tiles: for ty in 0..160i16 {
            for tx in 0..160i16 {
                let Some(b) = BuildingWin::open(&mut s, tx, ty) else { continue };
                let Some(v) = b.view.as_ref() else { continue };
                match v.buttons {
                    Some(bt) if mine.is_none() && bt.open.is_some() && bt.shut_down && bt.sell && v.hood_wage.is_some() => mine = Some(b),
                    None if other.is_none() && v.special.is_none() && v.ctrl_gang.is_some_and(|gg| gg != s.player()) => other = Some(b),
                    _ => {}
                }
                if mine.is_some() && other.is_some() {
                    break 'tiles;
                }
            }
        }
        let (Some(mut b), Some(mut o)) = (mine, other) else { panic!("no player business / rival business") };
        b.layer = 1;
        let mut f = Frame::new(800, 600);
        b.draw(&mut f, &art, &s);
        let _ = std::fs::write(std::env::temp_dir().join("building_window_strip.png"), platform::png::encode(&f.px, 800, 600));
        let (fx, fy) = (b.rect.0, b.rect.1);
        let (sx, sy) = (fx + crate::winframe::LEFT, fy + crate::winframe::TOP);
        let strip = &art.icons[super::STRIP - 1];
        assert_eq!(strip.h, 24);
        let open = b.view.as_ref().unwrap().buttons.unwrap().open.unwrap();
        let st = b.states();
        assert_eq!(st[..4], [u8::from(open), 2, 0, 0], "states {st:?}");
        // the strip's pixels in the slots without a state frame (Shutdown, Sell: byte 0)
        let mut one = Frame::new(800, 600);
        one.sprite(&art.rgb, strip, sx, sy);
        let slot = |x: i32| (sx + 48..sx + 96).contains(&x);
        let (mut same, mut all) = (0, 0);
        for y in sy..sy + 24 {
            for x in (sx..sx + i32::from(strip.w)).filter(|&x| slot(x)) {
                let p = one.px[(y * 800 + x) as usize];
                if p != 0 {
                    all += 1;
                    same += usize::from(p == f.px[(y * 800 + x) as usize]);
                }
            }
        }
        assert!(all > 500 && same == all, "strip pixels {same} / {all}");
        // Repair Business (the construction switch) disabled: frame of zone 0x69 in slot 1
        let (fr, sl) = crate::winframe::strip_button(super::STRIP, 0x69).unwrap();
        assert_eq!(sl, 1);
        let (same, all) = sprite_match(&f, &art, &art.icons[fr], sx + 24, sy);
        assert!(all > 50 && same == all, "disabled Repair Business {same} / {all}");
        // the portrait now starts below the strip; the round buttons at (70, 49) of the contents
        let (same, all) = sprite_match(&f, &art, &art.bw[0], sx + 70, sy + 24 + 49);
        assert!(all > 100 && same == all, "Sack Hood button {same} / {all}");
        // strip zones: 100.. on the enabled buttons, 0xB on the disabled one; tooltips 77..80 below the strip
        assert_eq!(b.zone(sx + 2 * 24 + 5, sy + 5), Some(0x66));
        assert_eq!(b.zone(sx + 24 + 5, sy + 5), Some(0xB));
        assert_eq!(b.tooltip(sx + 3 * 24 + 5, sy + 5), Some((0x50, (sx + 3 * 24, sy + 24 + 0xF))));
        assert_eq!(b.help(sx + 2 * 24 + 5, sy + 5), Some(0x201));
        // Shutdown: confirmation (mode 2, byte 1, Yes / No of Buttons.spr); Shutdown again: back to mode 1
        assert!(b.click(&mut s, sx + 2 * 24 + 5, sy + 5));
        assert_eq!((b.mode, b.states()[2]), (super::Mode::ConfirmShutDown, 1));
        b.draw(&mut f, &art, &s);
        let _ = std::fs::write(std::env::temp_dir().join("building_window_strip_confirm.png"), platform::png::encode(&f.px, 800, 600));
        let (same, all) = sprite_match(&f, &art, &art.buttons[6], sx + 10, sy + 24 + 0x78);
        // the button is 30 px tall at 0x78: its last 2 rows are below the 0x94 client (clipped here; whether the
        // original's draw clips them or paints over the frame's bottom edge is not checked)
        assert_eq!(art.buttons[6].h, 30);
        assert!(all > 100 && all - same <= 2 * art.buttons[6].w as usize, "Yes button {same} / {all}");
        let (fr, _) = crate::winframe::strip_button(super::STRIP, 0x66).unwrap();
        let (same, all) = sprite_match(&f, &art, &art.icons[fr], sx + 48, sy);
        assert!(all > 50 && same == all, "Shutdown pressed in {same} / {all}");
        assert!(b.click(&mut s, sx + 2 * 24 + 5, sy + 5));
        assert_eq!(b.mode, super::Mode::Normal);
        // Commence / Cease Trading toggles the open flag (kind 0x24)
        let (tx, ty) = (b.x, b.y);
        let before = sim::buildings::flags_at(&s.world, tx, ty).unwrap();
        b.draw(&mut f, &art, &s);
        assert!(b.click(&mut s, sx + 5, sy + 5));
        let after = sim::buildings::flags_at(&s.world, tx, ty).unwrap();
        assert_eq!(after & sim::buildings::OPEN != 0, !open, "flags {before:#x} -> {after:#x}");
        // a rival's business: no strip, the contents start right under the title bar
        let mut f2 = Frame::new(800, 600);
        o.draw(&mut f2, &art, &s);
        assert_eq!(o.states(), [2; 7]);
        let (ox, oy) = (o.rect.0 + crate::winframe::LEFT, o.rect.1 + crate::winframe::TOP);
        assert_eq!(o.zone(ox + 5, oy + 5), Some(9));
        let (same, all) = sprite_match(&f2, &art, strip, ox, oy);
        assert!(same * 4 < all, "no strip on a rival's business: {same} / {all}");
    }

    /// Run 72 m, bug GU20: a business run by a rival's hood (Week 25.011). 0x6B10A0 sets window `+0x170` (controller
    /// set, not the player's gang object) but not `+0x150`, so no strip: 0x6B09B0 draws no strip / round buttons /
    /// stars, but the hit test 0x6B0CF0 gives the round buttons' tooltips 0x1A4..0x1A6, and in the organiser (layer 1)
    /// their zones: Return to Base gives the rival's business to the player's gang, Hood Pay opens the undrawn pay
    /// editor (window height 0xCC) whose steps start from the window's `+0x1C8` (0, not the hood's wage) and set the
    /// rival hood's wage, Sack Hood asks (mode 5) with undrawn Yes / No. `--fix-bug GU20`: none of it. An empty
    /// business (no controller) has no zones either way.
    #[test]
    fn rival_business_buttons() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let art = Art::load(&g).unwrap();
        crate::portrait::init(&g);
        crate::names::init(&g);
        crate::org_art::init(&g);
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let player = s.player();
        let (mut rival, mut empty) = (None, None);
        'tiles: for ty in 0..160i16 {
            for tx in 0..160i16 {
                let Some(b) = BuildingWin::open(&mut s, tx, ty) else { continue };
                let Some(v) = b.view.as_ref() else { continue };
                if v.special.is_some() || sim::buildings::building_at(&s.world, tx, ty).is_none() {
                    continue;
                }
                if rival.is_none() && v.hood_wage.is_some_and(|w| w > 0) && v.ctrl_gang.is_some_and(|gg| gg != player) {
                    rival = Some((tx, ty));
                }
                if empty.is_none() && v.ctrl.obj().is_none() && (1..=7).contains(&v.kind) {
                    empty = Some((tx, ty));
                }
                if rival.is_some() && empty.is_some() {
                    break 'tiles;
                }
            }
        }
        let ((rx, ry), (ex, ey)) = (rival.expect("a rival's shop"), empty.expect("an empty shop"));
        let v = BuildingWin::open(&mut s, rx, ry).unwrap().view.unwrap();
        assert!(v.round && !v.active && v.buttons.is_none() && !v.staff, "{v:?}");
        // the port showed the rival hood's stars (`+0x1A8` is set only in the `+0x150` branch)
        assert_eq!(v.stars, 0);
        let ve = BuildingWin::open(&mut s, ex, ey).unwrap().view.unwrap();
        assert!(!ve.round && ve.buttons.is_none(), "{ve:?}");
        let rival_wage = v.hood_wage.unwrap();
        let ctrl = v.ctrl.obj().unwrap();
        for fix in [true, false] {
            for (tx, ty, has_ctrl) in [(ex, ey, false), (rx, ry, true)] {
                let mut b = BuildingWin::open(&mut s, tx, ty).unwrap();
                b.fix_gu20 = fix;
                let mut f = Frame::new(800, 600);
                // the city (layer 0): tooltips only, the zones give 0xB (bytes 2)
                b.draw(&mut f, &art, &s);
                let (cx, cy) = (b.rect.0 + crate::winframe::LEFT, b.rect.1 + crate::winframe::TOP);
                assert_eq!(b.strip_h(&art), 0);
                let ghost = has_ctrl && !fix;
                assert_eq!(b.tooltip(cx + 96 + 5, cy + 55).map(|t| t.0), ghost.then_some(0x1A5), "fix {fix} ctrl {has_ctrl}");
                assert_eq!(b.states()[4..], [2, 2, 2]);
                assert!(b.hits.is_empty());
                // nothing of the round buttons is drawn
                for i in 0..3 {
                    let (same, all) = sprite_match(&f, &art, &art.bw[3 * i], cx + 70 + 26 * i as i32, cy + 49);
                    assert!(same * 2 < all, "round button {i} drawn: {same} / {all}");
                }
                b.layer = 1;
                b.draw(&mut f, &art, &s);
                assert_eq!(b.states()[4..], if ghost { [0, 0, 0] } else { [2, 2, 2] });
                assert_eq!(b.hits.len(), if ghost { 3 } else { 0 }, "fix {fix} ctrl {has_ctrl}");
                if !ghost {
                    continue;
                }
                // Hood Pay: the undrawn editor (height 0xCC), Increase Pay from `+0x1C8` = 0; leaving sets the wage
                assert!(b.click(&mut s, cx + 122 + 5, cy + 55));
                assert_eq!(b.mode, super::Mode::Pay);
                let mut fp = Frame::new(800, 600);
                b.draw(&mut fp, &art, &s);
                assert_eq!(b.geom.unwrap().h, super::PAY_H);
                let up = b.hits.iter().find(|h| h.4 == super::Btn::PayUp).copied().expect("undrawn Increase Pay zone");
                // the panel 0x4765C0 would draw is not there
                let r = crate::org_rec::bld_pay_recs().expect("pay records");
                let oa = crate::org_art::get().expect("organiser art");
                let mut only = Frame::new(800, 600);
                let pr = oa.draw(&mut only, r.panel.file, u16::from(r.panel.sprite), cx + 0x14 + r.panel.x, cy + 0x46 + r.panel.y);
                let (same, all) = (pr.0..pr.0 + pr.2).flat_map(|x| (pr.1..pr.1 + pr.3).map(move |y| (x, y))).fold((0, 0), |(s0, a), (x, y)| {
                    let i = (y * 800 + x) as usize;
                    (s0 + usize::from(only.px[i] != 0 && only.px[i] == fp.px[i]), a + usize::from(only.px[i] != 0))
                });
                assert!(all > 100 && same * 4 < all, "pay panel drawn: {same} / {all}");
                assert!(b.click(&mut s, up.0 + up.2 / 2, up.1 + up.3 / 2));
                b.release();
                assert_eq!(b.wage, 1);
                assert!(b.click(&mut s, cx + 122 + 5, cy + 55));
                assert_eq!(BuildingWin::open(&mut s, rx, ry).unwrap().view.unwrap().hood_wage, Some(1), "rival hood paid {rival_wage} -> 1");
                // Sack Hood: mode 5 with the confirm text, the undrawn No / Yes
                b.draw(&mut f, &art, &s);
                assert!(b.click(&mut s, cx + 70 + 5, cy + 55));
                assert_eq!(b.mode, super::Mode::ConfirmSack);
                assert!(b.body(&s).contains("sack"), "{}", b.body(&s));
                b.draw(&mut f, &art, &s);
                let no = b.hits.iter().find(|h| h.4 == super::Btn::No).copied().expect("undrawn No");
                assert!(b.click(&mut s, no.0 + 2, no.1 + 2));
                assert_eq!(b.mode, super::Mode::ConfirmSack, "No acts on the release (run 78 e)");
                b.release_at(&mut s, no.0 + 2, no.1 + 2);
                assert_eq!(b.mode, super::Mode::Normal);
                // Return to Base: the rival's business goes to the player's gang (then the window has the strip)
                b.draw(&mut f, &art, &s);
                assert!(b.click(&mut s, cx + 96 + 5, cy + 55));
                b.release_at(&mut s, cx + 96 + 5, cy + 55);
                let after = b.view.as_ref().unwrap();
                assert_eq!((after.ctrl_gang, after.active, after.round), (Some(player), true, false));
                assert_ne!(after.ctrl.obj(), Some(ctrl));
            }
        }
    }

    /// Run 76 g, bug GU20 against the emulated original (EmuSteps, Week 25.011, a zeroed window with vtable 0x7811A8
    /// and `+0x14C` = the tile, layer byte 0x80C9E0 = 1 and game `+0x16E8` = 1 as in the organiser): 0x6B10A0 leaves
    /// `+0x170` = 1 (`+0x150` 0, `+0x1C8` 0, bytes `+0x124..+0x126` 0) on the rival hood's (76, 91), the rival gang's
    /// (106, 102) and the neutral controller's (16, 6) business; 0x6B0CF0 gives 0x198 / 0x199 / 0x19A with tooltips
    /// 0x1A4..0x1A6 at the three buttons (0xB in the city, tooltips still); `BuildingWindow_update` press + release
    /// of 0x199 calls `Org_give_business`(the player's gang, x, y) and the next refresh finds the player's gang in
    /// control (`+0x150` 1, `+0x170` 0), also as the owner (the rival gang's was replaced); Hood Pay opened, one
    /// Decrease Pay and left sets the rival hood's wage 96 -> -1 (Increase: 1; no step: unchanged).
    #[test]
    fn rival_business_buttons_emulator_cases() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let art = Art::load(&g).unwrap();
        crate::portrait::init(&g);
        crate::names::init(&g);
        crate::org_art::init(&g);
        let Some(s0) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let player = s0.player();
        let boss = s0.world.gangs[player].boss;
        for (tx, ty) in [(76i16, 91i16), (106, 102), (16, 6)] {
            for fix in [false, true] {
                let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
                let mut b = BuildingWin::open(&mut s, tx, ty).unwrap();
                let v = b.view.clone().unwrap();
                assert!(v.round && !v.active && v.stars == 0 && v.ctrl.obj().is_some_and(|c| c != boss), "({tx}, {ty}) {v:?}");
                b.fix_gu20 = fix;
                b.layer = 1;
                let mut f = Frame::new(800, 600);
                b.draw(&mut f, &art, &s);
                let (cx, cy) = (b.rect.0 + crate::winframe::LEFT, b.rect.1 + crate::winframe::TOP);
                for (i, tip) in [0x1A4u16, 0x1A5, 0x1A6].into_iter().enumerate() {
                    let bx = cx + 70 + 26 * i as i32;
                    assert_eq!(b.tooltip(bx + 5, cy + 55), (!fix).then_some((tip, (bx, cy + 0x54))), "({tx}, {ty}) fix {fix}");
                }
                assert_eq!(b.hits.len(), if fix { 0 } else { 3 });
                let _ = b.click(&mut s, cx + 96 + 5, cy + 55);
                b.release_at(&mut s, cx + 96 + 5, cy + 55);
                let after = BuildingWin::open(&mut s, tx, ty).unwrap().view.unwrap();
                if fix {
                    assert_eq!(after.ctrl.obj(), v.ctrl.obj());
                } else {
                    assert_eq!((after.ctrl.obj(), after.owner.obj(), after.active, after.round), (Some(boss), Some(boss), true, false), "({tx}, {ty})");
                }
            }
        }
        // Hood Pay on the rival hood (76, 91): Decrease Pay from the window's 0 and leave -> wage -1
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let mut b = BuildingWin::open(&mut s, 76, 91).unwrap();
        assert_eq!(b.view.as_ref().unwrap().hood_wage, Some(96));
        b.layer = 1;
        let mut f = Frame::new(800, 600);
        b.draw(&mut f, &art, &s);
        let (cx, cy) = (b.rect.0 + crate::winframe::LEFT, b.rect.1 + crate::winframe::TOP);
        assert!(b.click(&mut s, cx + 122 + 5, cy + 55));
        assert_eq!((b.mode, b.wage), (super::Mode::Pay, 0));
        b.draw(&mut f, &art, &s);
        let down = b.hits.iter().find(|h| h.4 == super::Btn::PayDown).copied().expect("undrawn Decrease Pay zone");
        assert!(b.click(&mut s, down.0 + down.2 / 2, down.1 + down.3 / 2));
        b.release();
        assert_eq!(b.wage, -1);
        assert!(b.click(&mut s, cx + 122 + 5, cy + 55));
        assert_eq!(BuildingWin::open(&mut s, 76, 91).unwrap().view.unwrap().hood_wage, Some(-1));
    }

    /// Run 78 e (GU20 follow-ups): 0x6B0CF0 hit-tests the round buttons by the shape of their up frame (0 / 3 / 6,
    /// 0x6A1420); the shipped `BuildingWindow.spr` frames are full 26 x 25 boxes at offset (0, 0) without a
    /// transparent pixel, so the shape is the box (the transparent-pixel check below has nothing to test); 0x6B3DE0 gives the business (Return to Base) and answers Yes / No on the
    /// release over the same button (press: byte 1; another zone under the held mouse clears it).
    #[test]
    fn round_buttons_shape_and_release() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let art = Art::load(&g).unwrap();
        crate::portrait::init(&g);
        crate::names::init(&g);
        crate::org_art::init(&g);
        if crate::fixes::global().has("GU20") || art.bw.len() < 7 {
            return;
        }
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let boss = s.world.gangs[s.player()].boss;
        let mut b = BuildingWin::open(&mut s, 106, 102).unwrap();
        b.layer = 1;
        let mut f = Frame::new(800, 600);
        b.draw(&mut f, &art, &s);
        let (cx, cy) = (b.rect.0 + crate::winframe::LEFT, b.rect.1 + crate::winframe::TOP);
        // the shapes: each button's box is its up frame's, and a transparent pixel of it is no hit
        for (i, what) in [super::Btn::Sack, super::Btn::Give, super::Btn::Pay].into_iter().enumerate() {
            let sp = &art.bw[3 * i];
            let (bx, by) = (cx + 70 + 26 * i as i32 + i32::from(sp.x), cy + 49 + i32::from(sp.y));
            let h = b.hits.iter().find(|h| h.4 == what).copied().unwrap();
            assert_eq!((h.0, h.1, h.2, h.3), (bx, by, i32::from(sp.w), i32::from(sp.h)), "{what:?}");
            let w = i32::from(sp.w);
            let clear = (0..sp.pixels.len()).find(|&k| sp.pixels[k] == 0).map(|k| (bx + k as i32 % w, by + k as i32 / w));
            let set = (0..sp.pixels.len()).find(|&k| sp.pixels[k] != 0).map(|k| (bx + k as i32 % w, by + k as i32 / w)).unwrap();
            assert_eq!(b.hit_at(set.0, set.1), Some(what));
            assert_eq!(b.tooltip(set.0, set.1).map(|t| t.0), Some(0x1A4 + i as u16));
            if let Some((x, y)) = clear {
                assert_ne!(b.hit_at(x, y), Some(what), "{what:?}: a transparent pixel at ({x}, {y})");
                assert_ne!(b.tooltip(x, y).map(|t| t.0), Some(0x1A4 + i as u16));
            }
        }
        let give = (cx + 96 + 5, cy + 55);
        let ctrl = b.view.as_ref().unwrap().ctrl.obj();
        // press, moved onto Hood Pay (another zone) while held, back, release: nothing (the byte was cleared)
        assert!(b.click(&mut s, give.0, give.1));
        b.held(cx + 122 + 5, cy + 55, 0);
        b.held(give.0, give.1, 0);
        b.release_at(&mut s, give.0, give.1);
        assert_eq!(BuildingWin::open(&mut s, 106, 102).unwrap().view.unwrap().ctrl.obj(), ctrl, "no give");
        // press and release elsewhere: nothing; press and release on it: the give
        assert!(b.click(&mut s, give.0, give.1));
        assert_eq!(BuildingWin::open(&mut s, 106, 102).unwrap().view.unwrap().ctrl.obj(), ctrl, "not on the press");
        b.release_at(&mut s, cx + 4, cy + 4);
        assert_eq!(BuildingWin::open(&mut s, 106, 102).unwrap().view.unwrap().ctrl.obj(), ctrl, "released off it");
        assert!(b.click(&mut s, give.0, give.1));
        b.release_at(&mut s, give.0, give.1);
        assert_eq!(BuildingWin::open(&mut s, 106, 102).unwrap().view.unwrap().ctrl.obj(), Some(boss));
    }

    /// `Window_draw_strip_button` 0x737990 case 7: zones 100..0x67 frame zone - 0x23 in slot zone - 100, 0x68..0x6B the
    /// same frame number in slot zone - 104.
    #[test]
    fn strip7_frames() {
        assert_eq!(crate::winframe::strip_button(7, 100), Some((0x40, 0)));
        assert_eq!(crate::winframe::strip_button(7, 0x67), Some((0x43, 3)));
        assert_eq!(crate::winframe::strip_button(7, 0x68), Some((0x44, 0)));
        assert_eq!(crate::winframe::strip_button(7, 0x6B), Some((0x47, 3)));
        assert_eq!(crate::winframe::strip_button(7, 0x6C), None);
    }

    /// 0x6B10A0: level table at ((af + b5) / 2) >> 2.
    #[test]
    fn star_levels() {
        assert_eq!(star_level(0, 0), 1);
        assert_eq!(star_level(8, 0), 2); // (8/2)>>2 = 1
        assert_eq!(star_level(16, 0), 2);
        assert_eq!(star_level(24, 0), 3);
        assert_eq!(star_level(40, 40), 8); // 40 >> 2 = 10
        assert_eq!(star_level(60, 60), 10); // 15
        assert_eq!(star_level(255, 255), 10); // 63: past the table, clamped
    }
}

#[cfg(test)]
mod run58c_tests {
    use super::*;
    use crate::session::Session;
    use formats::GameDir;

    /// Owner play-test 2026-11-10 T2 / T3: a warehouse (kind 6) the player runs showed "Don't know who's running this
    /// place, boss." on its non-anchor tiles. The window's controller is vt `+0xA8`, which kinds 6 / 7 / 8 forward
    /// to the anchor tile (`Tile_anchor` 0x5C4610 in 0x52D030 / 0x55ED70 / 0x6FDAD0). Every tile of the shipped
    /// saves that the overlays count as the player's (controller or owner) now has a window that knows its runner.
    #[test]
    fn claimed_tiles_show_their_runner() {
        let Ok(g) = GameDir::locate(&[]) else { return };
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return };
        let p = s.player();
        let w = BuildingWin::open(&mut s, 192, 77).expect("window");
        let v = w.view.clone().expect("view");
        assert_eq!((v.kind, v.ctrl_gang, v.active), (6, Some(p), true), "warehouse part (192, 77)");
        let ov = sim::plan_overlay::blocks(&s.world, p);
        let bw = s.world.game.city.blocks_w as usize;
        for (bi, b) in ov.iter().enumerate() {
            for (slot, t) in b.tiles.iter().enumerate().filter(|(_, t)| t.kind != 0 && (t.ctrl_gang == p as u8 || t.own_gang == p as u8)) {
                let (x, y) = ((bi % bw * 5 + 1 + slot % 3) as i16, (bi / bw * 5 + 1 + slot / 3) as i16);
                let Some(w) = BuildingWin::open(&mut s, x, y) else { continue };
                let v = w.view.clone().unwrap();
                let fl = bwin::fields(&s.world, &v, p);
                let head = bwin::text::build(&fl, p as u8, &[]).first().map(|q| q.text.clone()).unwrap_or_default();
                assert!(!head.starts_with("Don't know"), "({x}, {y}) kind {} claimed by the player: {head}", t.kind);
            }
        }
    }

    /// Player photos of the original (discussion #15 round 9) show each building window's title bar with the place's
    /// name; the port stored the title but never drew it. `BuildingWindow_title` 0x6B3C90 sets it with
    /// `Window_set_title` 0x7389C0(text, 3, 1): a known business shows its tile name, an alley tile the exe text at
    /// 0x7BC910, a kind-2 place the player's gang does not know the exe text at 0x7BC91C. The drawn title bar has the
    /// text's colour-3 pixels. Runs on any install save; skips without one.
    #[test]
    fn title_bar_shows_the_place_name() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        if !g.has_executable() {
            return;
        }
        let Some(name) = ["Week 11.011", "Scene1.dat", "Tutorial1.dat"].into_iter().find(|n| crate::testdata::has(&g, n)) else {
            let _ = crate::testdata::absent("no saved game or scenario in the install");
            return;
        };
        crate::names::init(&g);
        let art = Art::load(&g).unwrap();
        let Some(mut s) = crate::testdata::session(&g, name) else { return };
        let player = s.player();
        let city = &s.world.game.city;
        let (wd, ht) = (city.blocks_w as i16 * 5, city.blocks_h as i16 * 5);
        let (mut named, mut alleys, mut unknown, mut fronts) = (None, 0, 0, 0);
        for y in 0..ht {
            for x in 0..wd {
                let Some(v) = sim::building_window::view(&mut s.world, x, y, player) else { continue };
                let t = sim::building_window::title(&s.world, &v, player);
                let tail = if v.front { formats::tables::ui_text::exe(0x7BC92C) } else { "" };
                fronts += usize::from(v.front);
                match v.kind {
                    3 if named.is_none() && !v.front => named = Some((x, y, t.clone())),
                    12 => {
                        assert_eq!(t, format!("{}{tail}", formats::tables::ui_text::exe(0x7BC910)), "alley ({x}, {y})");
                        alleys += 1;
                    }
                    2 => {
                        let (bi, k) = sim::building_window::tile_index(&s.world, x, y).unwrap();
                        let b = &s.world.game.city.blocks[bi].tiles[k];
                        let known = match &b.body {
                            formats::save::city::TileBody::Kind2 { building, .. } => building.bits_28 >> player & 1 != 0,
                            _ => true,
                        };
                        if !known {
                            assert_eq!(t, formats::tables::ui_text::exe(0x7BC91C), "unknown kind 2 ({x}, {y})");
                            unknown += 1;
                        }
                    }
                    _ => {}
                }
            }
        }
        let (x, y, t) = named.expect("a kind-3 business");
        assert_eq!(t, sim::news::tile_name(&s.world, i32::from(x), i32::from(y)));
        let mut b = BuildingWin::open(&mut s, x, y).unwrap();
        assert_eq!(b.title(), t);
        let mut f = Frame::new(800, 600);
        b.draw(&mut f, &art, &s);
        // the same window without its title text: the title bar differs only by the text's colour-3 pixels
        let mut plain = Frame::new(800, 600);
        let mut c = BuildingWin::open(&mut s, x, y).unwrap();
        c.title.clear();
        c.draw(&mut plain, &art, &s);
        let at = b.place();
        let ink = art.rgb[3];
        let bar = (at.x..at.x + at.w + 8).flat_map(|xx| (at.y..at.y + crate::winframe::TOP).map(move |yy| ((yy * 800 + xx) as usize)));
        let (mut title_px, mut other) = (0, 0);
        for i in bar {
            if f.px[i] != plain.px[i] {
                if f.px[i] == ink { title_px += 1 } else { other += 1 }
            }
        }
        assert!(title_px > 20 && other == 0, "title bar: {title_px} colour-3 pixels, {other} other changes");
        eprintln!("{name}: title {t:?} at ({x}, {y}): {title_px} ink pixels; {alleys} alleys, {unknown} unknown kind-2 places, {fronts} fronts");
    }
}
