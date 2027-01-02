// SPDX-License-Identifier: GPL-3.0-or-later
//! Modal routing is shared by the live loop, headless screenshots and play scripts.
use super::{art::{BRASS, GREEN, LEATHER, PAPER, RED}, live, view::{Action, Data, Rect, State}, Journal, Place};
use crate::{gfx::{Art, Frame}, plan, Session, Ui};

#[derive(Default)]
pub(crate) struct Panel {
    view: State,
    map: Option<Sheet>,
    pub(crate) mouse: Place,
    wheel: i32,
}

/// The map laid over the open book. Every address of the report is on it, one of them picked out.
struct Sheet {
    places: Vec<Place>,
    at: usize,
    // Written while drawing.
    area: Rect,
    buttons: Vec<(Rect, Press)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Press { Back, Go, Step(i32), Pin(usize) }

impl Journal {
    fn data(&self) -> Data<'_> {
        let allow_full = crate::fixes::global().has(fix_registry::FULL_INTELLIGENCE);
        Data { entries: &self.entries, read: self.read, rivals: &self.rivals, sources: &self.sources, allow_full }
    }
}

impl Panel {
    pub(crate) fn is_open(&self) -> bool { self.view.is_open() }

    fn available(s: &Session, ui: &Ui) -> bool {
        if s.journal.is_none() || s.world.shared { return false; }
        if ui.notes.is_open() { return true; }
        if s.game_over.is_some() || s.week_box.is_some()
            || ui.rival.is_some() || ui.book.is_open() || ui.merger.is_some() || ui.quit.is_some()
            || ui.week_proc.is_some() || ui.picking.is_some() || ui.help_win.is_some()
            || ui.organiser.as_ref().is_some_and(|o| o.incident_blocked()) {
            return false;
        }
        #[cfg(feature = "mods")]
        if crate::mods_glue::blocks_input() { return false; }
        true
    }

    /// A text box has the keyboard, so N is a letter. The tab stays on show and can still be clicked.
    fn typing(ui: &Ui) -> bool {
        ui.organiser.as_ref().is_some_and(|o| o.edit_focus()) || ui.legend.as_ref().is_some_and(|l| l.has_focus())
    }

    // The organiser's envelope would cover a pager or a shop name in GU45.
    // Hide its hit box too. N can still open the book over the table.
    fn visible(s: &Session, ui: &Ui) -> bool {
        Self::available(s, ui) && (ui.notes.is_open() || !ui.organiser.as_ref().is_some_and(|o| o.front_table_open()))
    }

    pub(crate) fn hit(s: &Session, ui: &Ui, x: i32, y: i32) -> bool {
        Self::visible(s, ui) && ui.notes.view.hit(x, y)
    }

    pub(crate) fn draw(f: &mut Frame, art: &Art, s: &Session, ui: &mut Ui) {
        if !Self::visible(s, ui) { return; }
        let Some(book) = &s.journal else { return };
        let planning = ui.organiser.is_some();
        let panel = &mut ui.notes;
        panel.view.draw(f, art, book.data(), panel.mouse, planning);
        if let Some(map) = &mut panel.map {
            let small = std::mem::replace(&mut f.small, false);
            map.draw(f, art, s, !planning, panel.mouse, panel.view.is_full());
            f.small = small;
        }
    }

    fn act(&mut self, s: &mut Session, action: Action) {
        match action {
            Action::Opened => {
                if let Some(book) = &mut s.journal { book.read = book.entries.len(); }
                (self.wheel, self.map) = (0, None);
            }
            Action::Locate(mut places) => {
                // The book is a file that can hold anything.
                places.retain(|&p| live::on_map(&s.world, p));
                self.map = (!places.is_empty()).then(|| Sheet { places, at: 0, area: Rect::default(), buttons: Vec::new() });
            }
            Action::Close => self.view.close(),
            Action::None => {}
        }
    }

    fn open(s: &mut Session, ui: &mut Ui) {
        let me = s.player();
        let Some(book) = &mut s.journal else { return };
        book.survey(&s.world, me);
        let action = ui.notes.view.open(book.data());
        ui.notes.act(s, action);
    }

    pub(crate) fn key(s: &mut Session, ui: &mut Ui, key: u32) -> bool {
        let vk = key & 0xffff;
        if !ui.notes.is_open() {
            if vk != 0x4E || key & platform::KEY_CTRL != 0 || !Self::available(s, ui) || Self::typing(ui) || crate::cheats::expects_letter(vk)
                || crate::captured(ui) || ui.left_held { return false; }
            if key & platform::KEY_REPEAT == 0 { Self::open(s, ui); }
            return true;
        }
        if key & platform::KEY_REPEAT != 0 && !matches!(vk, 0x21..=0x28) { return true; }
        if ui.notes.map.is_some() {
            match vk {
                0x0D => Self::press(s, ui, Press::Go),
                0x25 | 0x26 => Self::press(s, ui, Press::Step(-1)),
                0x27 | 0x28 => Self::press(s, ui, Press::Step(1)),
                0x1b | 0x08 | 0x4E => Self::press(s, ui, Press::Back),
                _ => {}
            }
        } else if let Some(book) = &s.journal {
            let action = ui.notes.view.key(vk, book.data());
            ui.notes.act(s, action);
        }
        true
    }

    fn press(s: &Session, ui: &mut Ui, press: Press) {
        let Some(map) = &mut ui.notes.map else { return };
        match press {
            Press::Step(n) => map.step(n),
            Press::Pin(i) => map.at = i,
            Press::Back => ui.notes.map = None,
            // The organiser has its own maps, and its page stays as it is.
            Press::Go if ui.organiser.is_some() => {}
            Press::Go => {
                let (x, y) = map.places[map.at];
                ui.notes.map = None;
                ui.notes.view.close();
                crate::centre_main(s, ui, x * 96 + 48, y * 96 + 48);
            }
        }
    }

    pub(crate) fn click(s: &mut Session, ui: &mut Ui, x: i32, y: i32) -> bool {
        if !Self::hit(s, ui, x, y) { return false; }
        if !ui.notes.is_open() {
            Self::open(s, ui);
        } else if let Some(map) = &ui.notes.map {
            let button = map.buttons.iter().find(|(r, _)| r.has((x, y))).map(|b| b.1);
            if let Some(press) = button.or((!map.area.has((x, y))).then_some(Press::Back)) { Self::press(s, ui, press); }
        } else if let Some(book) = &s.journal {
            let action = ui.notes.view.click(x, y, book.data());
            ui.notes.act(s, action);
        }
        true
    }

    /// Where a pin was drawn.
    #[cfg(test)]
    pub(super) fn pick_pin(&self, i: usize) -> Option<Place> {
        self.map.as_ref()?.buttons.iter().find(|b| b.1 == Press::Pin(i)).map(|b| (b.0.0 + b.0.2/2, b.0.1 + b.0.3/2))
    }

    pub(crate) fn scroll(&mut self, s: &Session, d: i32) {
        let Some(book) = &s.journal else { return };
        self.wheel = self.wheel.saturating_add(d);
        let n = self.wheel / 120;
        self.wheel %= 120;
        match &mut self.map {
            _ if n == 0 => {}
            Some(map) => map.step(n.saturating_neg()),
            None => { self.view.wheel(n, book.data()); }
        }
    }
}

impl Sheet {
    fn step(&mut self, n: i32) { self.at = self.at.saturating_add_signed(n as isize).min(self.places.len() - 1); }

    fn button(&mut self, f: &mut Frame, art: &Art, r: Rect, label: &str, ink: u32, mouse: Place, press: Press) {
        f.fill(r.0, r.1, r.2, r.3, if r.has(mouse) { LEATHER } else { ink });
        f.rect(r.0+2, r.1+2, r.2-4, r.3-4, BRASS);
        f.ctext(&art.font, PAPER, r.0 + (r.2 - Frame::ctext_width(&art.font, label))/2, r.1+6, label);
        self.buttons.push((r, press));
    }

    /// A loose sheet. The player's current page, selection and order card stay as they are.
    fn draw(&mut self, f: &mut Frame, art: &Art, s: &Session, jump: bool, mouse: Place, full: bool) {
        self.buttons.clear();
        let (x, y) = self.places[self.at];
        let (width, height) = ((f.w - 52).min(664), (f.h - 54).min(466));
        let (left, top) = ((f.w-width)/2, (f.h-height)/2);
        let right = left + width - 12;
        self.area = Rect(left, top, width, height);
        f.fill(left+4, top+6, width, height, 0x281b14);
        f.fill(left, top, width, height, PAPER);
        f.rect(left, top, width, height, LEATHER);
        f.rect(left+4, top+4, width-8, height-8, BRASS);
        if full {
            f.rect(right-113, top+9, 111, 23, RED);
            f.rect(right-111, top+11, 107, 19, RED);
            f.ctext(&art.font, RED, right-57-Frame::ctext_width(&art.font, "CHEAT MODE")/2, top+14, "CHEAT MODE");
        }
        f.set_clip(left+12, top+6, right - if full { 118 } else { 0 }, top+36);
        f.fill(left+14, top+10, 88, 21, LEATHER);
        f.ctext(&art.font, PAPER, left+23, top+14, "MAP FILE");
        let street = live::address(&s.world, (x, y));
        let title = match live::building(&s.world, (x, y)) { Some(name) => format!("{name}.  {street}"), None => street };
        f.text(art, left+114, top+14, &title);
        f.reset_clip();

        let point = |(x, y): Place| (plan::plan_px(x as i16, 48), plan::plan_px(y as i16, 48));
        let (px, py) = point((x, y));
        let mut v = plan::View { x: left+14, y: top+38, w: width-28, h: height-82, sx: 0, sy: 0 };
        v.centre(px, py, &s.world);
        // Keep the whole sheet on the printed plan, including a margin for a pin near the edge.
        let offset = |n: i32, blocks: i32, extent: i32| n.clamp(-22, (blocks * plan::BLOCK - extent + 22).max(-22));
        v.sx = offset(v.sx, s.world.game.city.blocks_w as i32, v.w);
        v.sy = offset(v.sy, s.world.game.city.blocks_h as i32, v.h);
        plan::draw(f, art, &s.world, &v, plan::Overlay::None, None, None);
        f.rect(v.x-1, v.y-1, v.w+2, v.h+2, LEATHER);
        f.set_clip(v.x, v.y, v.x+v.w, v.y+v.h);
        for (i, &pin) in self.places.iter().enumerate() {
            let (x, y) = point(pin);
            let (x, y) = (v.x+x-v.sx, v.y+y-v.sy);
            for (size, ink) in [(4, PAPER), (3, RED), (2, RED), (1, PAPER)] { f.rect(x-size, y-size, size*2+1, size*2+1, ink); }
            if Rect(v.x, v.y, v.w, v.h).has((x, y)) { self.buttons.push((Rect(x-5, y-5, 11, 11), Press::Pin(i))); }
        }
        let (cx, cy) = (v.x+px-v.sx, v.y+py-v.sy);
        for (size, ink) in [(8, PAPER), (7, RED), (6, RED), (5, PAPER)] { f.rect(cx-size, cy-size, size*2+1, size*2+1, ink); }
        for (dx, dy) in [(0,-1), (0,1), (-1,0), (1,0)] {
            for n in 10..=22 { f.fill(cx+dx*n-1, cy+dy*n-1, 3, 3, PAPER); }
            for n in 10..=22 { f.fill(cx+dx*n, cy+dy*n, 1, 1, RED); }
        }
        f.reset_clip();

        let bottom = top+height-36;
        self.button(f, art, Rect(left+14, bottom, 184, 25), "Back to the book  [Esc]", GREEN, mouse, Press::Back);
        if jump { self.button(f, art, Rect(left+width-182, bottom, 168, 25), "Go there  [Enter]", RED, mouse, Press::Go); }
        let (middle, count) = (f.w/2, self.places.len());
        let label = if count == 1 { format!("Map ref. {x}, {y}") } else { format!("{} of {count}", self.at+1) };
        f.text(art, middle - Frame::ctext_width(&art.font, &label)/2, bottom+6, &label);
        if count > 1 {
            for (dx, label, step) in [(-62, "<", -1), (36, ">", 1)] {
                self.button(f, art, Rect(middle+dx, bottom, 26, 25), label, LEATHER, mouse, Press::Step(step));
            }
        }
    }
}
