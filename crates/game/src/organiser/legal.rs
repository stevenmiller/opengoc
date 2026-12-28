// SPDX-License-Identifier: GPL-3.0-or-later
//! The lawyer page's Legal Proceedings (report tab 4; run 30 piece K, docs/systems/ui.md "Lawyer page").
//!
//! - **The list** `+0x3AB8` (0x6C6D00, nodes of 0x1C bytes added by 0x6C70A0; count `+0x3ABC`, cursor `+0x3AC0`
//!   = the head after the build): the police's crime events (game `+0x29C`, list `+0xF8`), then the FBI's (game
//!   `+0x2A0`, list `+0x138`), each one not in state 5 / 6 / 7, with one of the player gang's people
//!   (`CrimeEvent_has_gang` 0x724D50) and at least one perpetrator (`+0xC`): one node per perpetrator, status
//!   `+8` = 2 for an event in state 3 ("dropped"), else 1 when the person is arrested (`+0x84` bit 7), else 0
//!   ("wanted"); the FBI byte `+9` = 0 for the police and, for the FBI, **state != 3** (so a case the FBI dropped
//!   reads "the police", as the original). Then the court cases (`CourtCases_first` 0x485B40 .. 0x485B60, count
//!   0x4857F0): a case whose event has one of our people and perpetrators → a node with status 3, the event and the
//!   case (its person `+0xC` is whatever the last event node left on the stack; no reader on the card, so not
//!   kept here). 0x6C70A0: a wanted / arrested node equal to one already listed (same status, person and crime type,
//!   the type 7, 0x12 or 0x13: the multi-place crimes) is not added; the listed node's grid `+0x18` (made on first
//!   use, the map's size) gets the new event's tile (its `+0`, or the victim's `+0x44` home tile `+0x3E/+0x3F`
//!   when −1) unless that tile is a kind-2 building the player does not know (tile vt `+0x20` = 2 and vt
//!   `+0x90(+0x505)` = 0), with its building's tiles (vt `+0x70`).
//! - **The card** (0x6C7D50 on the cursor, the crime card's records: rows `+0x1F6 + 0x14 i`, wrapped by 0x6C8350 to
//!   the row width): status 0, a wanted line with the person and the crime (the person 0x595CC0: name, nickname and surname for a hood type
//!   0x1A..0x1F, else name and surname; the police / the FBI as agency; the crime 0x596160), 1 an arrested line, 2
//!   a case-dropped line (first letter upper-cased, 0x595E50); the marks (0x6C81D0): the
//!   node's grid and the event's tile (or the victim's home tile) with its building (0x5B0FA0), mark layer 4 (map
//!   message (9, 4) with `+0x2DF8`). Status 3: the sub-panel `+0x39E5` (records `+0x44E` panel, `+0x454` /
//!   `+0x462` Previous / Next zones 0xE2 / 0xE3, texts `+0x470` / `+0x484` / `+0x498`): the event `+0x3954`,
//!   perpetrator `+0x3958` = 0 (0x6C8570: first and second name of perpetrator k, Previous 2 at 0, Next 2 at the last; none →
//!   "" and both 2); the judge line (event `+0x30`) or "", the attorney line (event `+0x34`) or ""; the two "for" rows;
//!   row 5 the case status (case `+0`: 0 interrogating, 1 part read, 2 adjourned, 3
//!   by `+3`: 0 no verdict, 1 not guilty, 2 guilty, 3 case dropped);
//!   marks as above without a grid. Previous / Next (zones 0xDF / 0xE0, on the release with tab 4: 0x6C86D0 /
//!   0x6C86B0) step the cursor along the list (2 at its ends); 0xE2 / 0xE3 (on the release: 0x6C86F0 / 0x6C8700)
//!   step the perpetrator.
//!
//! The crime names of 0x596160: 0x12 extortion, 0x13 intimidation, 0x19 the bombing with a phrase, 0x1B the trashing
//! with a phrase, 0x1C an arson attack with a phrase (the building's phrase 0x5954E0(pos, form): form 3 a plural possessive phrase for 0x19 / 0x1B, 4
//! an "on" phrase for 0x1C; a text record of game list `+0x25EC` keyed `x << 16 | y` first (0x668A30), else tile vt
//! `+0xFC` = the economics record's phrase, an unknown illegal business described by its front tile `+0x56`;
//! `sim::news::Ctx::building_phrase`), 0x1A the death of the victim (the victim 0x724DC0), 0x25 the alleged evasion of
//! taxes, 0x29 the alleged corruption of officials, 0x2C..0x3A illegal activities, any other a
//! line naming the community.

use super::Organiser;
use crate::gfx::Art;
use crate::session::Session;
use formats::save::objects::BitGrid;
use sim::plans;
use sim::world::{ObjData, ObjId, World};

/// A node of the legal list (0x1C bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegalNode {
    /// `+8`: 0 wanted, 1 arrested, 2 dropped, 3 trial.
    pub status: u8,
    /// `+9`: "the FBI" (see the module notes).
    pub fbi: bool,
    /// `+0xC` the person.
    pub person: Option<ObjId>,
    /// `+0x10` the crime event.
    pub event: ObjId,
    /// `+0x14` the court case (index into the case list).
    pub case: Option<usize>,
    /// `+0x18` the other places of a merged multi-place crime.
    pub grid: Option<BitGrid>,
}

fn event_data(w: &World, e: ObjId) -> Option<&formats::save::objects::person::CrimeEvent> {
    match &w.obj(e).data {
        ObjData::CrimeEvent(d) => Some(d),
        _ => None,
    }
}

/// The event's tile (`+0`), or the victim's (0x724DC0, `+0x44`) home tile `+0x3E/+0x3F` when it is −1.
fn event_tile(w: &World, e: ObjId) -> Option<(i32, i32)> {
    let d = event_data(w, e)?;
    if d.pos.x != -1 && d.pos.y != -1 {
        return Some((i32::from(d.pos.x), i32::from(d.pos.y)));
    }
    let v = w.obj(e).link("+0x44").and_then(|r| r.obj())?;
    w.obj(v).data.actor().map(|a| (i32::from(a.f_3e), i32::from(a.f_3f)))
}

/// The tile may be marked: not a kind-2 building the player does not know (tile vt `+0x20` = 2, vt `+0x90(+0x505)`).
fn tile_shown(w: &World, me: usize, x: i32, y: i32) -> bool {
    super::clipboard::tile_kind(w, x, y) != Some(2) || super::clipboard::tile_known_here(w, me, x, y)
}

fn add(w: &World, me: usize, list: &mut Vec<LegalNode>, n: LegalNode) {
    if n.status < 2 {
        let ty = event_data(w, n.event).map_or(0, |d| d.crime_type);
        let hit = list.iter_mut().find(|o| {
            o.status == n.status && o.person == n.person && event_data(w, o.event).is_some_and(|d| d.crime_type == ty) && (ty == 7 || ty == 0x12 || ty == 0x13)
        });
        if let Some(o) = hit {
            let c = &w.game.city;
            let g = o.grid.get_or_insert_with(|| plans::galloc(c.blocks_w as i32 * 5, c.blocks_h as i32 * 5));
            if let Some((x, y)) = event_tile(w, n.event) {
                if tile_shown(w, me, x, y) {
                    for (tx, ty) in super::law_card::building_tiles(w, x, y) {
                        plans::gset(g, tx, ty);
                    }
                }
            }
            return;
        }
    }
    list.push(n);
}

/// 0x6C6D00: the legal list of gang slot `me`.
pub fn legal_list(w: &World, me: usize) -> Vec<LegalNode> {
    let mut list = Vec::new();
    for (owner, fbi_list) in [(w.lists.t21, false), (w.lists.t22, true)] {
        let Some(o) = owner else { continue };
        for &e in w.obj(o).child_list("events") {
            if w.is_removed(e) {
                continue;
            }
            let Some(d) = event_data(w, e) else { continue };
            let state = d.bits_14a & 0x1F;
            if matches!(state, 5..=7) || !sim::gang_ai_handlers2::event_has_gang(w, e, me) {
                continue;
            }
            for p in sim::court_week::linked(w, e, "+0x10") {
                let status = if state == 3 { 2 } else { u8::from(w.obj(p).data.hood_base().is_some_and(|h| h.flags & 0x80 != 0)) };
                let fbi = fbi_list && state != 3;
                add(w, me, &mut list, LegalNode { status, fbi, person: Some(p), event: e, case: None, grid: None });
            }
        }
    }
    for k in 0..sim::court_week::court_cases(w).len() {
        let Some(e) = sim::court_week::case_event(w, k) else { continue };
        if !sim::gang_ai_handlers2::event_has_gang(w, e, me) || sim::court_week::linked(w, e, "+0x10").is_empty() {
            continue;
        }
        add(w, me, &mut list, LegalNode { status: 3, fbi: false, person: None, event: e, case: Some(k), grid: None });
    }
    list
}

/// 0x595CC0: "%s `%s' %s" for a hood type 0x1A..0x1F, else "%s %s".
pub fn person_name(w: &World, p: ObjId) -> String {
    let ty = w.obj(p).class.type_id().unwrap_or(0);
    if (0x1A..=0x1F).contains(&ty) {
        if let Some((a, n, l)) = crate::names::parts(w, p) {
            return format!("{a} `{n}' {l}");
        }
    }
    crate::names::person(w, p).unwrap_or_default()
}

/// 0x596160: the crime of an event.
pub fn crime_name(w: &World, me: usize, e: ObjId) -> String {
    let Some(d) = event_data(w, e) else { return String::new() };
    // 0x5954E0(pos, form): the building's phrase (sim::news; form 3 "of the …", 4 "on the …")
    let place = |form: usize| {
        let (x, y) = (i32::from(d.pos.x), i32::from(d.pos.y));
        let mut c = sim::news::Ctx::new(w, None);
        c.player = me as u8;
        c.building_phrase(x, y, form)
    };
    match d.crime_type {
        0x12 => formats::tables::ui_text::exe(0x7A297C).into(),
        0x13 => formats::tables::ui_text::exe(0x7A2988).into(),
        0x19 => format!("the bombing {}", place(3)),
        0x1B => format!("the trashing {}", place(3)),
        0x1C => format!("an arson attack {}", place(4)),
        0x1A => {
            let v = w.obj(e).link("+0x44").and_then(|r| r.obj());
            format!("the death of {}", v.map(|v| person_name(w, v)).unwrap_or_default())
        }
        0x25 => crate::org_art::exe_text_at(0x7A_2884, 64).unwrap_or("").into(),
        0x29 => crate::org_art::exe_text_at(0x7A_2860, 64).unwrap_or("").into(),
        0x2C..=0x3A => formats::tables::ui_text::exe(0x7A2998).into(),
        _ => crate::org_art::exe_text_at(0x7A_2804, 64).unwrap_or("").into(),
    }
}

/// 0x595E50: the first letter upper-cased (a..z, 0xE0..0xF6, 0xF8..0xFE).
fn upper_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// The court case status row of 0x6C7D50 (case `+0`, `+3`).
pub fn case_status(state: u8, verdict: u8) -> &'static str {
    match (state, verdict) {
        (0, _) => formats::tables::ui_text::exe(0x7BD088),
        (1, _) => formats::tables::ui_text::exe(0x7BD0A0),
        (2, _) => formats::tables::ui_text::exe(0x7BD0B4),
        (3, 0) => formats::tables::ui_text::exe(0x7BD0C8),
        (3, 1) => formats::tables::ui_text::exe(0x7BD0DC),
        (3, 2) => formats::tables::ui_text::exe(0x7BD0F0),
        (3, 3) => formats::tables::ui_text::exe(0x7BD100),
        _ => "",
    }
}

/// GU42: custody is a property of the person. A report or investigation
/// alone doesn't show that he is wanted or was arrested for this crime.
fn open_case_text(name: &str, who: &str, crime: &str, state: u8, held: bool, fix: bool) -> String {
    use sim::crime_events::state;
    let custody = if held { " (held)" } else { "" };
    match state {
        // A case can come from a routine check, with no informant.
        state::PENDING if fix => format!("{name}{custody}: {crime} pending with {who}"),
        state::INVESTIGATING if fix => format!("{name}{custody}: {crime} under investigation by {who}"),
        _ if held => format!("{name} arrested by {who} for {crime}"),
        _ => format!("{name} wanted by {who} for {crime}"),
    }
}

/// The card's texts of node `n`: the sentence (wrapped into the five rows by the caller), the trial's judge /
/// attorney rows and the status row (status 3 only).
pub fn card_text(w: &World, me: usize, n: &LegalNode) -> (String, Option<(String, String, &'static str)>) {
    let who = if n.fbi { "the FBI" } else { formats::tables::ui_text::exe(0x7BCFC0) };
    let name = n.person.map(|p| person_name(w, p)).unwrap_or_default();
    let crime = crime_name(w, me, n.event);
    match n.status {
        0 | 1 => {
            let state = event_data(w, n.event).map_or(0, |d| d.bits_14a & 0x1F);
            (open_case_text(&name, who, &crime, state, n.status == 1, crate::fixes::global().has("GU42")), None)
        }
        2 => (upper_first(&format!("{who} have dropped the case against {name} for {crime}")), None),
        _ => {
            let one = |f: &str| w.obj(n.event).link(f).and_then(|r| r.obj());
            let judge = one("+0x30").map(|j| format!("Judge: {}", person_name(w, j))).unwrap_or_default();
            let att = one("+0x34").map(|a| format!("Attorney: {}", person_name(w, a))).unwrap_or_default();
            let st = n.case.and_then(|k| sim::court_week::court_cases(w).get(k).map(|c| case_status(c.0.state, c.0.verdict))).unwrap_or("");
            (format!("For {crime}."), Some((judge, att, st)))
        }
    }
}

/// The marks of node `n` (0x6C81D0 / the status-3 part of 0x6C7D50): its grid's tiles and the event's tile with
/// its building, unless hidden.
pub fn node_marks(w: &World, me: usize, n: &LegalNode) -> Vec<(i32, i32)> {
    let mut v = n.grid.as_ref().map(super::law_card::grid_tiles).unwrap_or_default();
    if let Some((x, y)) = event_tile(w, n.event) {
        if tile_shown(w, me, x, y) {
            v.extend(super::law_card::building_tiles(w, x, y));
        }
    }
    v
}

impl Organiser {
    /// Tab 4 (0x5E8D70 case 4: `+0x39E4` = 1, 0x6C7D50 on the list's head).
    pub(super) fn legal_open(&mut self, s: &Session) {
        self.law.legal = legal_list(&s.world, s.player());
        self.law.legal_cur = 0;
        self.law.legal_who = 0;
        self.law.legal_on = true;
        self.legal_marks(s);
    }

    /// The marks of the shown node (layer 4).
    pub(super) fn legal_marks(&mut self, s: &Session) {
        self.law.marks = self.law.legal.get(self.law.legal_cur).map(|n| node_marks(&s.world, s.player(), n)).unwrap_or_default();
    }

    /// 0x6C86D0 / 0x6C86B0: the cursor's previous / next node.
    pub(super) fn legal_step(&mut self, s: &Session, d: i32) {
        let n = self.law.legal.len();
        let c = self.law.legal_cur as i32 + d;
        if c >= 0 && (c as usize) < n {
            self.law.legal_cur = c as usize;
            self.law.legal_who = 0;
            self.legal_marks(s);
        }
    }

    /// 0x6C86F0 / 0x6C8700: the shown perpetrator `+0x3958`.
    pub(super) fn legal_who_step(&mut self, s: &Session, d: i32) {
        let Some(n) = self.law.legal.get(self.law.legal_cur) else { return };
        let k = sim::court_week::linked(&s.world, n.event, "+0x10").len() as i32;
        let c = self.law.legal_who as i32 + d;
        if c >= 0 && c < k {
            self.law.legal_who = c as usize;
        }
    }

    /// The card's five rows: the wrapped sentence, row 5 the status for a trial.
    pub(super) fn legal_rows(&self, art: &Art, s: &Session, width: i32) -> ([String; 5], Option<(String, String, String)>) {
        let mut rows: [String; 5] = Default::default();
        let Some(n) = self.law.legal.get(self.law.legal_cur) else { return (rows, None) };
        let w = &s.world;
        let (text, trial) = card_text(w, s.player(), n);
        for (r, line) in rows.iter_mut().zip(super::pages::wrap(art, &text, width)) {
            *r = line;
        }
        let panel = trial.map(|(judge, att, st)| {
            rows[4] = st.to_string();
            let ps = sim::court_week::linked(w, n.event, "+0x10");
            let who = ps.get(self.law.legal_who).and_then(|&p| crate::names::person(w, p)).unwrap_or_default();
            (who, judge, att)
        });
        (rows, panel)
    }

    /// The legal card (0x475570 with `+0x39E4` / `+0x39E5`): the crime card's records, Previous / Next along the
    /// list, the five rows; a trial's sub-panel with its Previous / Next perpetrator and three texts.
    pub(super) fn legal_draw(&mut self, f: &mut crate::gfx::Frame, art: &Art, s: &Session) {
        use super::lawyer::LawBtn;
        use super::Btn;
        let (Some(oa), Some(r)) = (crate::org_art::get(), super::lawyer::page_recs()) else { return };
        let (ox, oy) = (self.ox, self.oy);
        crate::org_rec::draw_spr(f, oa, r.card_bg, 0, ox, oy);
        let n = self.law.legal.len();
        let cur = self.law.legal_cur.min(n.saturating_sub(1));
        self.law.legal_cur = cur;
        let st = |b: LawBtn, off: bool, me: &Self| if off { 2 } else { u8::from(me.armed == Some(Btn::Law(b))) };
        let prev = st(LawBtn::Prev, cur == 0, self);
        let next = st(LawBtn::Next, cur + 1 >= n, self);
        for (k, (b, st, what)) in [(r.prev, prev, LawBtn::Prev), (r.next, next, LawBtn::Next)].into_iter().enumerate() {
            let bx = crate::org_rec::draw_btn_b4(f, oa, b, st, ox, oy);
            if st != 2 {
                self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Law(what)));
            }
            self.tip_btn(f, b, r.tip_btn[3 + k], bx);
        }
        // 0x6C8350 wraps to the row record's width (`+0x1FA`)
        let width = if f.small && art.print_ui { r.rows[0].r640.w } else { r.rows[0].r800.w };
        let (rows, panel) = self.legal_rows(art, s, width);
        for (rec, t) in r.rows.iter().zip(rows.iter()) {
            super::lawyer::text(f, art, oa, *rec, 0, ox, oy, t);
        }
        if let Some((who, judge, att)) = panel {
            crate::org_rec::draw_spr(f, oa, r.legal_panel, 0, ox, oy);
            let k = self.legal_who_count(s);
            let w = self.law.legal_who;
            let p = st(LawBtn::WhoPrev, k == 0 || w == 0, self);
            let q = st(LawBtn::WhoNext, k == 0 || w + 1 >= k, self);
            for (b, st, what) in [(r.who_prev, p, LawBtn::WhoPrev), (r.who_next, q, LawBtn::WhoNext)] {
                let bx = crate::org_rec::draw_btn_b4(f, oa, b, st, ox, oy);
                if st != 2 {
                    self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Law(what)));
                }
            }
            for (rec, t) in r.legal_texts.iter().zip([who, judge, att]) {
                super::lawyer::text(f, art, oa, *rec, 0, ox, oy, &t);
            }
        }
    }

    /// The perpetrator count of the shown trial node (the sub-panel's Previous / Next states).
    pub(super) fn legal_who_count(&self, s: &Session) -> usize {
        self.law.legal.get(self.law.legal_cur).filter(|n| n.status == 3).map_or(0, |n| sim::court_week::linked(&s.world, n.event, "+0x10").len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chosen_boss_names_reach_person_presentations_after_reload() {
        let Some(game) = formats::test_game_dir() else { eprintln!("skip: needs a game install"); return };
        crate::names::init(&game);
        let mut s = Session::new_game(&game, "Scene2.dat").unwrap();
        let me = s.player();
        let g = sim::week::gang_data_mut(&mut s.world, me);
        g.first_name.fill(0);
        g.nick_name.fill(0);
        g.second_name.fill(0);
        g.first_name[..3].copy_from_slice(b"Zed");
        g.nick_name[..3].copy_from_slice(b"Zip");
        g.second_name[..3].copy_from_slice(b"D\xEDx");
        let check = |w: &World| {
            let boss = w.gangs[me].boss;
            assert_eq!(crate::names::person(w, boss).as_deref(), Some("Zed Díx"));
            let (first, nick, last) = crate::names::parts(w, boss).unwrap();
            assert_eq!((&*first, &*nick, &*last), ("Zed", "Zip", "Díx"));
            assert_eq!(person_name(w, boss), "Zed `Zip' Díx");
            assert_eq!(super::super::first_last(w, boss), ("Zed".into(), "Díx".into()));
            assert_eq!(crate::street_balloons::names(w, boss), ("Zed".into(), "Díx".into()));
            assert_eq!(super::super::clipboard::row_name(w, boss).as_deref(), Some("Díx, Zed"));
            let news = sim::news::Ctx::new(w, crate::names::all());
            assert!(news.person_name(boss).contains("Zed"));
            assert!(news.person_name(boss).contains("Díx"));
        };
        check(&s.world);
        let bytes = crate::save_out::file_bytes(&mut s).unwrap();
        check(&World::from_save(formats::save::parse(&bytes).unwrap(), s.world.tables.clone()));
    }

    #[test]
    #[ignore = "requires copied installation and D15_SAVE; does not write the supplied save"]
    fn external_save_boss_name_audit() {
        let game = formats::test_game_dir().expect("copied installation");
        crate::names::init(&game);
        let s = Session::load(&game, &std::env::var("D15_SAVE").expect("D15_SAVE")).unwrap();
        let w = &s.world;
        let boss = w.gangs[s.player()].boss;
        let g = sim::week::gang_data(w, s.player());
        let first = super::super::gang_header(&g.first_name);
        let nick = super::super::gang_header(&g.nick_name);
        let last = super::super::gang_header(&g.second_name);
        let full = format!("{first} `{nick}' {last}");
        assert_eq!(person_name(w, boss), full);
        assert_eq!(crate::names::person(w, boss).unwrap(), format!("{first} {last}"));
        assert_eq!(crate::street_balloons::names(w, boss), (first.clone(), last.clone()));
        assert_eq!(super::super::first_last(w, boss), (first.clone(), last.clone()));
        assert_eq!(super::super::clipboard::row_name(w, boss).unwrap(), format!("{last}, {first}"));
        let mut cards = 0;
        let art = Art::load(&game).unwrap();
        let mut o = Organiser::new();
        o.page = super::super::Page::Lawyer;
        o.legal_open(&s);
        for k in 0..o.law.legal.len() {
            let n = &o.law.legal[k];
            if n.person == Some(boss) {
                let text = card_text(w, s.player(), n).0;
                assert!(text.contains(&full), "{text}");
                eprintln!("boss case: {text}");
                cards += 1;
            } else if n.status == 3 {
                let people = sim::court_week::linked(w, n.event, "+0x10");
                if let Some(i) = people.iter().position(|&p| p == boss) {
                    o.law.legal_cur = k;
                    o.law.legal_who = i;
                    let (_, panel) = o.legal_rows(&art, &s, 300);
                    assert_eq!(panel.unwrap().0, format!("{first} {last}"));
                    cards += 1;
                }
            }
        }
        eprintln!("legal nodes={}", o.law.legal.len());
        eprintln!("boss presentations use {full}; case cards checked={cards}");
    }

    #[test]
    fn investigation_is_not_a_second_wanted_notice() {
        use sim::crime_events::state;
        let row = |s, fix| open_case_text("A", "B", "C", s, false, fix);
        let held = |s, fix| open_case_text("A", "B", "C", s, true, fix);
        let wanted = row(state::SOLVED, false);
        assert_eq!(row(state::SOLVED, true), wanted);
        assert_eq!(row(state::INVESTIGATING, false), wanted);
        assert_eq!(row(state::PENDING, false), wanted);
        assert_eq!(row(state::INVESTIGATING, true), "A: C under investigation by B");
        assert_eq!(row(state::PENDING, true), "A: C pending with B");
        assert_eq!(held(state::PENDING, true), "A (held): C pending with B");
        assert_eq!(held(state::PENDING, false), held(state::SOLVED, false));
        assert_eq!(held(state::INVESTIGATING, false), held(state::SOLVED, true));
        assert_eq!(held(state::INVESTIGATING, true), "A (held): C under investigation by B");
    }

    #[test]
    fn texts() {
        assert_eq!(case_status(3, 2), formats::tables::ui_text::exe(0x7BD0F0));
        assert_eq!(case_status(0, 9), formats::tables::ui_text::exe(0x7BD088));
        assert_eq!(upper_first("our own sample"), "Our own sample");
    }

    /// Week 25: every node's event is the police's or the FBI's and has one of the player's people; the card text
    /// of each starts with the person or "For ".
    #[test]
    fn legal_list_week25() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        crate::names::init(&g);
        let Some(s) = crate::testdata::session(&g, "Week 25.011") else { return };
        let w = &s.world;
        let me = s.player();
        for n in legal_list(w, me) {
            assert!(sim::gang_ai_handlers2::event_has_gang(w, n.event, me));
            let (t, trial) = card_text(w, me, &n);
            assert_eq!(trial.is_some(), n.status == 3);
            assert!(!t.is_empty());
        }
    }
}
