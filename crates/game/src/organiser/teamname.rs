// SPDX-License-Identifier: GPL-3.0-or-later
//! The lieutenant card's team name box (owner report 2026-11-15 "crew name edit", run 73 i).
//!
//! The lieutenant card of the Lieutenants left page (left page 3; the Recruit page keeps that left page, 0x418230
//! `Organiser_set_pages(0, 6)`) carries an edit box (window type 5) over the paper strip at the card's top: member
//! `+0x13C4` record `+0x84` = (95, 50), capacity 19, 195 wide, text colour 0x10, no fill (`Org_list_window`
//! 0x62A1D0 -> `EditBox_set_style` 0x5FADD0: margin 0, transparent background, case mode 0). The page build
//! 0x600EF0, the tab choice `Org_lt_select_tab` 0x5EE200 -> 0x687170 and the slot clamp 0x686D80 put the shown
//! lieutenant's team name `+0x160` in it (0x5FB5F0: cut to the capacity, the caret after it), or "No name"
//! (0x7AFEC8 / 0x7BA984) when `+0x160` is null.
//!
//! A left press on the box (0x5FAAF0: zone 9 under the mouse) drops any other box's focus (0x62EDC0), takes the
//! focus (`DAT_007B3B80`) and puts the caret at the first glyph boundary at or right of the press. Keys (0x765370
//! codes): Enter / Return drop the focus; Left / Right / Home / End move the caret; Backspace / Delete remove one
//! character; a character passes the mode-0 filter of 0x5FB7A0 (`a-z A-Z 0-9`, space, 0xC0..0xFF and
//! `,.?!"£$%&*()[]+-#></`, the list 0x7A5954) and is inserted unless the box is full. Esc is no character for the
//! box. The focus stays on a press elsewhere (only another edit box or Enter takes it).
//!
//! Backspace, Delete and every character that passed the filter send event 9; the organiser's handler 0x5F0000
//! case 9 then calls `Org_lt_commit_team_name` 0x687030(1): the box's text (0x5FB580, its typed length) becomes a
//! new heap copy at the lieutenant `+0x160` (the old one freed). The same commit runs before the box is reloaded
//! or destroyed: on leaving left page 3 (`Organiser_set_pages` 0x414BA0 case 3), on a tab choice (0x5EE200), Edit
//! Order (0x4AEC50) and the card actions (sack / kill / demote a lieutenant 0x67C390 / 0x67C7B0 / 0x67D3D0, kill a
//! hood 0x67CED0, the recruit actions 0x680980 / 0x680E40 / 0x681460 / 0x681980). So a lieutenant whose `+0x160` is
//! null gets "No name", and a name longer than 19 is cut, once his card was shown and one of these ran. Closing the
//! organiser does not commit (`Organiser_close` 0x5FDDB0 calls neither). The saver 0x498CB6 writes `strlen + 1`
//! and the bytes with the NUL (0 for a null pointer), the T1F `blob`.
//!
//! Drawing (`EditBox_draw` 0x5FA7B0): the text in colour 0x10 of the organiser font, the caret while focused: 2
//! pixels wide, the font's height, colour 0x10, at the caret's glyph offset − 2 (at x for the caret at 0), shown
//! 500 ms of every 1000 from the last key.
//!
//! The right page's twin (`+0x140`, box `+0x14B8`, 0x687030(0)) is never created in the shipped game.
//!
//! Run 73 k: checked against the emulated original (tools/teamnamecase.py, test `emulated_team_name_edit`): the
//! loaded text, every key batch (event posts, focus, caret, length, the space-filled buffer), the commit, the press
//! and the whole save after a rename / "No name" / the 19 cut (only the lieutenant's blob in chunk 6 changes; the
//! dead state-3 copy of the same lieutenant in chunk 15 keeps the old name). A change of the shown card reloads the
//! box without a commit (0x686D80 / 0x687170); the callers of 0x687030 commit first (`Organiser::act`). The box is a
//! window: drawn after the whole page (`team_draw_shown`). While it has the focus the clipboard opens without its
//! box's focus (0x5FBB70, `ClipUi::held`). The Resources page's card shows the name as a static text
//! (`Org_text_new` 0x629CF0 on the member's `+0x13C4` record `+0x70`).

use crate::gfx::{Art, Frame};
use sim::world::{Class, ObjData, ObjId, World};

/// Record `+0x84` word 2 (800 and 640).
pub(super) const CAP: usize = 19;
/// 0x7AFEC8: the text of a null `+0x160`.
pub(super) const NO_NAME: &[u8] = b"No name";

/// The box `+0x14B4` with the lieutenant it was loaded for (slot `+0x13C`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TeamEdit {
    pub lt: ObjId,
    /// `+0x124` without its space fill (`+0x148` bytes).
    pub text: Vec<u8>,
    /// `+0x128`.
    pub caret: usize,
    /// `+0x110`.
    pub focus: bool,
    /// The time (ms) of the last key or press (the caret shows at once).
    pub key_ms: u64,
    /// The box's rectangle (drawing coordinates) and glyph offsets of the last draw (the press hit test).
    pub rect: Option<(i32, i32, i32, i32)>,
    pub offs: Vec<i32>,
}

/// The lieutenant's `+0x160` (None for a null pointer: an empty blob).
pub fn stored(w: &World, lt: ObjId) -> Option<Vec<u8>> {
    match &w.objects.get(lt.index())?.data {
        ObjData::T1F(p) if !p.blob.0.is_empty() => Some(p.blob.0.iter().copied().take_while(|&b| b != 0).collect()),
        _ => None,
    }
}

/// 0x5FB5F0: the text the box shows for `lt`.
pub fn shown(w: &World, lt: ObjId) -> Vec<u8> {
    let mut t = stored(w, lt).unwrap_or_else(|| NO_NAME.to_vec());
    t.truncate(CAP);
    t
}

/// 0x5FB7A0 in case mode 0.
pub fn filter(c: u8) -> Option<u8> {
    crate::legend::ALLOWED.contains(&c).then_some(c)
}

impl TeamEdit {
    pub fn load(w: &World, lt: ObjId) -> TeamEdit {
        let text = shown(w, lt);
        TeamEdit { lt, caret: text.len(), text, focus: false, key_ms: 0, rect: None, offs: Vec::new() }
    }

    /// 0x687030: the text to `+0x160` (a new copy with its NUL), when the lieutenant is still one.
    pub fn commit(&self, w: &mut World) {
        let is_lt = w.objects.get(self.lt.index()).is_some_and(|o| o.class == Class::T1F);
        if !is_lt {
            return;
        }
        let mut b = self.text.clone();
        b.push(0);
        // a multiplayer view sends a changed name to the host (multiplayer::commands)
        if matches!(&w.obj(self.lt).data, ObjData::T1F(p) if p.blob.0 != b) {
            super::net(crate::multiplayer::commands::Org::TeamName { lt: self.lt.0, name: self.text.clone() });
        }
        if let ObjData::T1F(p) = &mut w.obj_mut(self.lt).data {
            p.blob.0 = b;
        }
    }

    /// One key code of 0x765370 (0x5FAAF0); true when it sends event 9 (the commit).
    pub fn key(&mut self, c: u32, now: u64) -> bool {
        if !self.focus {
            return false;
        }
        self.key_ms = now;
        match c {
            0x0A | 0x0D => self.focus = false,
            0x83 => self.caret = self.caret.saturating_sub(1),
            0x84 => {
                if self.caret < self.text.len() && self.caret < CAP {
                    self.caret += 1;
                }
            }
            0x80 => self.caret = 0,
            0x85 => self.caret = self.text.len(),
            // 0x5FB280: the character before the caret
            8 => {
                if self.caret > 0 {
                    self.caret -= 1;
                    self.text.remove(self.caret);
                }
                return true;
            }
            // 0x5FB400: the character at the caret
            0x89 => {
                if self.caret < self.text.len() {
                    self.text.remove(self.caret);
                }
                return true;
            }
            c if (0x20..0x100).contains(&c) => {
                let Some(ch) = filter(c as u8) else { return false };
                // 0x5FB110: nothing when full (the event is still sent)
                if self.text.len() < CAP {
                    self.text.insert(self.caret.min(self.text.len()), ch);
                    self.caret += 1;
                }
                return true;
            }
            _ => {}
        }
        false
    }

    /// Whether frame (mx, my) is on the box (its zone 9).
    pub fn hit(&self, mx: i32, my: i32) -> bool {
        self.rect.is_some_and(|(x, y, w, h)| mx >= x && my >= y && mx < x + w && my < y + h)
    }

    /// 0x5FAAF0's press: focus, the caret at the first boundary at or right of the press.
    pub fn press(&mut self, mx: i32, now: u64) {
        let Some((x0, ..)) = self.rect else { return };
        let x = mx - x0;
        self.focus = true;
        self.key_ms = now;
        let mut i = 0;
        if self.offs.first().copied().unwrap_or(0) < x {
            loop {
                if CAP <= i {
                    break;
                }
                i += 1;
                if self.offs.get(i).map_or(i32::MAX, |&v| v) >= x {
                    break;
                }
            }
        }
        self.caret = if i == CAP { self.text.len().min(CAP) } else { i.min(self.text.len()) };
    }

    /// 0x5FA7B0 at (x, y), `w` wide, in colour `ink` (organiser font); keeps the rectangle and offsets.
    pub fn draw(&mut self, f: &mut Frame, art: &Art, x: i32, y: i32, w: i32, ink: u32, now: u64) {
        // the box's surface height `+0x134` = 0x6A3260 of the font it draws with (the organiser font while the
        // organiser draws: its tallest glyph, descenders included). Run 82 m (player report "the squad name clips
        // on the Lieutenants screen"): the height of `TextFont.spr` cut the organiser font's descenders (g, j, p, y).
        let h = crate::msgbox::line_height(art.glyphs());
        let prev = art.ink.replace(Some(ink));
        let mut offs = vec![0];
        let mut acc = String::new();
        for &c in &self.text {
            acc.push(char::from(c));
            offs.push(Frame::text_width(art, &acc));
        }
        let t: String = self.text.iter().map(|&c| char::from(c)).collect();
        let saved = f.clip;
        f.set_clip(x, y, x + w, y + h);
        f.text(art, x, y, &t);
        if self.focus && now.saturating_sub(self.key_ms) / 500 % 2 == 0 {
            let cx = if self.caret == 0 { x } else { x + offs[self.caret.min(offs.len() - 1)] - 2 };
            f.fill(cx, y, 2, h, ink);
        }
        f.clip = saved;
        art.ink.set(prev);
        self.rect = Some((x, y, w, h));
        self.offs = offs;
    }
}

impl super::Organiser {
    /// The lieutenant whose card left page 3 shows (the Lieutenants page and the Recruit page, which keeps that left
    /// page), None without that card.
    fn team_lt(&self, s: &crate::session::Session) -> Option<ObjId> {
        if !matches!(self.page, super::Page::Lieutenants | super::Page::Recruit) || crate::org_art::get().is_none() || crate::org_rec::lt_card().is_none() {
            return None;
        }
        self.card_lt(s)
    }

    /// Keeps the box on the shown card: the shown one's name is loaded (0x687170 / 0x686D80 / 0x600EF0) without
    /// writing the box into the lieutenant it held before (the callers that commit first do so themselves: the tab
    /// choice 0x5EE200, Edit Order, the card actions, [`Self::team_commit`]); off left page 3 the box is committed
    /// and destroyed (0x414BA0 case 3); with no lieutenant to show it is destroyed (0x686D80 / 0x687170, no commit).
    /// The focus stays with a box that is reloaded (0x5FB5F0 leaves `+0x110`).
    pub(crate) fn team_sync(&mut self, s: &mut crate::session::Session) {
        let want = self.team_lt(s);
        if self.team.as_ref().map(|e| e.lt) == want {
            return;
        }
        let focus = self.team.as_ref().is_some_and(|e| e.focus);
        let off_page = !matches!(self.page, super::Page::Lieutenants | super::Page::Recruit);
        if let Some(e) = self.team.take().filter(|_| off_page) {
            e.commit(&mut s.world);
        }
        self.team = want.map(|lt| {
            let mut e = TeamEdit { focus, ..TeamEdit::load(&s.world, lt) };
            if let Some(d) = self.team_drawn.as_ref().filter(|d| d.lt == lt && d.text == e.text) {
                e.rect = d.rect;
                e.offs = d.offs.clone();
            }
            e
        });
    }

    /// The slot `+0x13C` of the shown card: its index in the lieutenant tabs (`Org_lt_slots_build` 0x5FF5E0: t1f_a
    /// then t1f_b, at most 8).
    pub(crate) fn team_slot(&self, s: &crate::session::Session) -> usize {
        let lts = slots(&s.world, super::player_gang(s));
        self.card_lt(s).and_then(|l| lts.iter().position(|&x| x == l)).unwrap_or(0)
    }

    /// The box over the card this frame's page drew (`team_card`): drawn after the whole page, as the window loop
    /// draws it after the organiser page (so over the job card too), before the dragged person.
    pub(super) fn team_draw_shown(&mut self, f: &mut Frame, art: &Art, s: &crate::session::Session) {
        if let Some(id) = self.team_card.take() {
            self.team_draw(f, art, s, id);
        }
    }

    /// 0x687030(1): the box's text to its lieutenant's `+0x160`.
    pub(crate) fn team_commit(&mut self, s: &mut crate::session::Session) {
        if let Some(e) = &self.team {
            e.commit(&mut s.world);
        }
    }

    /// The box has the focus (it takes the keys).
    pub(crate) fn team_focus(&self) -> bool {
        self.team.as_ref().is_some_and(|e| e.focus)
    }

    /// A key for the focused box; event 9 commits the text at once (0x5F0000 case 9 -> 0x687030(1)).
    pub(crate) fn team_key(&mut self, s: &mut crate::session::Session, c: u32) {
        let now = crate::street_balloons::now_ms();
        if let Some(e) = self.team.as_mut().filter(|e| e.focus) {
            if e.key(c, now) {
                e.commit(&mut s.world);
            }
        }
    }

    /// The box on the card of `lt` (record `+0x84`; drawn by the window loop after the organiser page).
    pub(super) fn team_draw(&mut self, f: &mut Frame, art: &Art, s: &crate::session::Session, lt: ObjId) {
        let (Some(oa), Some(rec)) = (crate::org_art::get(), team_rec()) else { return };
        let (x, y) = rec.at(f, self.ox, self.oy);
        let w = if f.small { crate::org_rec::virt_640(rec.r640.h) } else { rec.r800.h };
        // The pack keeps slot 0x10 white, for the titles on its dark card headers; this box stands on pale card.
        let ink = oa.ink(if art.print_ui { 0x15 } else { rec.r800.ink[0].0 });
        let now = crate::street_balloons::now_ms();
        match &mut self.team {
            Some(e) if e.lt == lt => e.draw(f, art, x, y, w, ink, now),
            _ => {
                let mut e = TeamEdit::load(&s.world, lt);
                e.draw(f, art, x, y, w, ink, now);
                self.team_drawn = Some(e);
            }
        }
    }
}

/// The organiser's lieutenant slots (`+0x158 + 0x214·k`, `Org_lt_slots_build` 0x5FF5E0): t1f_a then t1f_b, at most 8.
pub(super) fn slots(w: &World, g: ObjId) -> Vec<ObjId> {
    let go = w.obj(g);
    ["t1f_a", "t1f_b"].iter().flat_map(|l| go.child_list(l).iter().copied()).take(8).collect()
}

/// `Org_promote_pool_hood` 0x67F2F0 after the promotion (its commit ran before it): the slots are rebuilt (0x5FF5E0),
/// the slot clamp 0x686D80 reloads the box with the name of the lieutenant now at the card's slot `slot` (the last
/// one when fewer; "No name" for a null `+0x160`, cut to 19) without a commit, then the tab choice
/// `Org_lt_select_tab` 0x5EE200(`+0x138` - 1) commits the box into that lieutenant (0x687030) and loads the last
/// slot's, the card then shown. Returns that last lieutenant.
pub(super) fn promote_pool_reload(w: &mut World, g: ObjId, slot: usize) -> Option<ObjId> {
    let lts = slots(w, g);
    let at = *lts.get(slot.min(lts.len().checked_sub(1)?))?;
    TeamEdit::load(w, at).commit(w);
    lts.last().copied()
}

/// Member `+0x13C4` record `+0x70`.
pub(super) fn res_rec() -> Option<crate::org_rec::Pair<crate::org_rec::TextRec>> {
    static REC: std::sync::OnceLock<Option<crate::org_rec::Pair<crate::org_rec::TextRec>>> = std::sync::OnceLock::new();
    *REC.get_or_init(|| {
        let exe = crate::org_art::exe()?;
        crate::org_rec::read(&exe, crate::org_rec::lt::MEMBER800, 0x70, crate::org_rec::TextRec::parse)
    })
}

/// Member `+0x13C4` record `+0x84` (x, y, capacity in `w`, width in `h`, text colour `ink[0].0`).
pub(super) fn team_rec() -> Option<crate::org_rec::Pair<crate::org_rec::TextRec>> {
    static REC: std::sync::OnceLock<Option<crate::org_rec::Pair<crate::org_rec::TextRec>>> = std::sync::OnceLock::new();
    *REC.get_or_init(|| {
        let exe = crate::org_art::exe()?;
        crate::org_rec::read(&exe, crate::org_rec::lt::MEMBER800, 0x84, crate::org_rec::TextRec::parse)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::organiser::{Organiser, Page};
    use crate::session::Session;

    fn game() -> Option<formats::GameDir> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        g.has_executable().then_some(g)
    }

    fn lts(s: &Session) -> Vec<ObjId> {
        let go = s.world.obj(sim::actions::gang_of_player(&s.world, s.player()));
        go.child_list("t1f_a").iter().chain(go.child_list("t1f_b")).copied().collect()
    }

    /// The save's chunks unpacked, one after the other (id and bytes).
    fn plain(s: &mut Session) -> Vec<u8> {
        let save = s.world.game_save_with(s.raw.clone(), Some(&mut s.tick));
        let mut v = Vec::new();
        for c in formats::save::write_chunks::chunks(&save) {
            v.push(c.id);
            v.extend_from_slice(&c.data);
        }
        v
    }

    fn draw(g: &formats::GameDir, s: &Session, o: &mut Organiser) -> Option<Frame> {
        crate::org_art::init(g);
        crate::portrait::init(g);
        crate::names::init(g);
        crate::org_art::get()?;
        let art = Art::load(g).ok()?;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, s);
        Some(f)
    }

    /// Mode 0 keeps letters, digits, space, accents and the punctuation list; 19 characters at most; Backspace /
    /// Delete / characters send event 9 even when nothing changes; Enter drops the focus.
    #[test]
    fn typing_a_team_name() {
        let mut e = TeamEdit { lt: ObjId(0), text: b"No name".to_vec(), caret: 7, focus: true, key_ms: 0, rect: None, offs: Vec::new() };
        assert!(e.key(u32::from(b'!'), 0));
        assert!(!e.key(u32::from(b'\''), 0), "no apostrophe in 0x7A5954");
        assert!(!e.key(u32::from(b'_'), 0));
        assert!(!e.key(0x1B, 0), "Esc is no character for the box");
        for c in b"qwertyuiopasdfgh" {
            e.key(u32::from(*c), 0);
        }
        assert_eq!(e.text, b"No name!qwertyuiopa");
        assert!(e.key(u32::from(b'z'), 0), "full: the event is still sent");
        assert_eq!(e.text.len(), CAP);
        e.key(0x80, 0);
        assert!(e.key(0x89, 0));
        assert_eq!(&e.text[..3], b"o n");
        e.key(0x85, 0);
        e.key(8, 0);
        assert_eq!(e.text, b"o name!qwertyuiop");
        assert!(!e.key(0x0D, 0));
        assert!(!e.focus);
        assert!(!e.key(u32::from(b'a'), 0));
        assert_eq!(filter(0xE9), Some(0xE9));
        assert_eq!(filter(0xA3), Some(0xA3));
    }

    /// Owner report 2026-11-15: a press on the card's team name strip (record `+0x84`, (95, 50)) focuses the box,
    /// typing renames the team at once (0x687030 on event 9), Enter ends it; the save holds the new `+0x160`
    /// (`strlen + 1`, the bytes with the NUL) in the place of the old one and nothing else changes; the reloaded
    /// game shows the new name.
    #[test]
    fn rename_a_team_and_save() {
        let Some(g) = game() else { return };
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let l = lts(&s);
        let lt = l[0];
        let old = stored(&s.world, lt).unwrap();
        assert_eq!(old, b"Collector 1");
        let before = plain(&mut s);
        assert!(before == plain(&mut s), "the save is the same twice");
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.lt = Some(lt);
        if draw(&g, &s, &mut o).is_none() {
            return;
        }
        let (x, y, w, h) = o.team_drawn.as_ref().and_then(|d| d.rect).expect("the box is drawn");
        assert_eq!((x, y, w), (o.ox + 95, o.oy + 50, 195));
        assert!(h > 0);
        // a press right of the text: the caret at its end
        o.click(&mut s, x + w - 2, y + 2);
        assert!(o.wins_focus());
        assert_eq!(o.team.as_ref().map(|e| e.caret), Some(old.len()));
        for _ in 0..old.len() {
            o.wins_key(&mut s, 8);
        }
        assert_eq!(stored(&s.world, lt).as_deref(), Some(&b""[..]), "each key commits");
        for c in "Gang 7".chars() {
            o.wins_key(&mut s, c as u32);
        }
        o.wins_key(&mut s, 0x0D);
        assert!(!o.wins_focus());
        assert_eq!(stored(&s.world, lt).as_deref(), Some(&b"Gang 7"[..]));
        let after = plain(&mut s);
        let file = crate::save_out::file_bytes(&mut s).unwrap();
        let blob = |t: &[u8]| {
            let mut v = ((t.len() + 1) as u32).to_le_bytes().to_vec();
            v.extend_from_slice(t);
            v.push(0);
            v
        };
        let (ob, nb) = (blob(&old), blob(b"Gang 7"));
        // (the old name is in the save twice: the lieutenant's `+0x160` is the second)
        let at = after.windows(nb.len()).position(|win| win == nb.as_slice()).expect("the new name is saved");
        assert_eq!(&before[at..at + ob.len()], ob.as_slice());
        let mut want = before[..at].to_vec();
        want.extend_from_slice(&nb);
        want.extend_from_slice(&before[at + ob.len()..]);
        let diff = after.iter().zip(&want).position(|(a, b)| a != b);
        assert!(after.len() == want.len() && diff.is_none(), "only the team name changed in the save: lengths {} / {}, first difference at {diff:?} (team name at {at})", after.len(), want.len());
        let path = std::env::temp_dir().join("r73i_team_name.011");
        std::fs::write(&path, &file).unwrap();
        let s2 = Session::load(&g, path.to_str().unwrap()).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(stored(&s2.world, lts(&s2)[0]).as_deref(), Some(&b"Gang 7"[..]));
        let mut o2 = Organiser::new();
        o2.page = Page::Lieutenants;
        o2.lt = Some(lts(&s2)[0]);
        draw(&g, &s2, &mut o2);
        assert_eq!(o2.team_drawn.as_ref().map(|d| d.text.clone()), Some(b"Gang 7".to_vec()));
    }

    /// A null `+0x160` shows "No name", which the commit before a tab choice writes (0x5EE200 -> 0x687030); a name
    /// longer than 19 is cut the same way. Closing the organiser commits nothing.
    #[test]
    fn tab_choice_commits_the_shown_text() {
        let Some(g) = game() else { return };
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        crate::org_art::init(&g);
        if crate::org_art::get().is_none() || crate::org_rec::lt_card().is_none() {
            return;
        }
        let l = lts(&s);
        if let ObjData::T1F(p) = &mut s.world.obj_mut(l[0]).data {
            p.blob.0.clear();
        }
        if let ObjData::T1F(p) = &mut s.world.obj_mut(l[1]).data {
            p.blob.0 = b"A very long team name indeed\0".to_vec();
        }
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.lt = Some(l[0]);
        o.team_sync(&mut s);
        assert_eq!(o.team.as_ref().map(|e| e.text.clone()), Some(b"No name".to_vec()));
        assert_eq!(stored(&s.world, l[0]), None, "showing commits nothing");
        o.team_commit(&mut s);
        assert_eq!(stored(&s.world, l[0]).as_deref(), Some(&b"No name"[..]));
        o.lt = Some(l[1]);
        o.team_sync(&mut s);
        assert_eq!(o.team.as_ref().map(|e| e.text.len()), Some(CAP));
        assert_eq!(stored(&s.world, l[1]).as_deref(), Some(&b"A very long team name indeed"[..]));
        // leaving left page 3 commits and drops the box
        o.page = Page::Accountant;
        o.team_sync(&mut s);
        assert!(o.team.is_none());
        assert_eq!(stored(&s.world, l[1]).as_deref(), Some(&b"A very long team na"[..]));
    }

    /// The save's chunks unpacked (id, bytes).
    fn chunk_map(s: &mut Session) -> std::collections::BTreeMap<u8, Vec<u8>> {
        let save = s.world.game_save_with(s.raw.clone(), Some(&mut s.tick));
        formats::save::write_chunks::chunks(&save).into_iter().map(|c| (c.id, c.data)).collect()
    }

    /// As tools/teamnamecase.py `diff`: per changed chunk the first differing byte and the old / new bytes up to the
    /// last difference.
    fn save_diff(a: &std::collections::BTreeMap<u8, Vec<u8>>, b: &std::collections::BTreeMap<u8, Vec<u8>>) -> Vec<String> {
        let hex = |v: &[u8]| v.iter().map(|x| format!("{x:02x}")).collect::<String>();
        let mut out = Vec::new();
        let ids: std::collections::BTreeSet<u8> = a.keys().chain(b.keys()).copied().collect();
        for id in ids {
            let (x, y) = (a.get(&id).map_or(&[][..], |v| v), b.get(&id).map_or(&[][..], |v| v));
            if x == y {
                continue;
            }
            let n = x.len().min(y.len());
            let i = (0..n).find(|&k| x[k] != y[k]).unwrap_or(n);
            let j = (0..n - i).find(|&k| x[x.len() - 1 - k] != y[y.len() - 1 - k]).unwrap_or(n - i);
            out.push(format!("diff chunk={id} at={i} old={} new={}", hex(&x[i..x.len() - j]), hex(&y[i..y.len() - j])));
        }
        out
    }

    fn nums(line: &str) -> Vec<u32> {
        line.split(" = ").nth(1).unwrap().split_whitespace().map(|v| v.parse().unwrap()).collect()
    }

    fn word(line: &str) -> u32 {
        let b = nums(line);
        b[0] | b[1] << 8 | b[2] << 16 | b[3] << 24
    }

    /// The emulated original (tools/teamnamecase.py, tests/team_name/golden.txt: the box built by hand, the keys
    /// through the real input ring into 0x5FAAF0, `Org_commit_name_edit` 0x687030, `Game_save` 0x65D320 on "Week
    /// 25.011") against the port: the loaded text (0x5FB5F0, "No name", the 19 cut), after each batch of keys the
    /// event 9 posts (0x714070), the focus, caret, length and the space-filled buffer, the committed `+0x160`, the
    /// caret of a press (glyphs 8 wide), and the save: the original's save differs from the unchanged one only by the
    /// lieutenant's blob in chunk 6 (the dead copy of "Collector 1" in chunk 15 stays), exactly as the port's.
    #[test]
    fn emulated_team_name_edit() {
        const BS: u32 = 8;
        let golden = include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/team_name/golden.txt"));
        let mut cases: Vec<(String, Vec<&str>)> = Vec::new();
        let mut saves: Vec<(String, Vec<String>)> = Vec::new();
        for l in golden.lines() {
            if let Some(n) = l.strip_prefix("case ") {
                cases.push((n.to_string(), Vec::new()));
            } else if let Some(n) = l.strip_prefix("save ") {
                saves.push((n.to_string(), Vec::new()));
            } else if l.starts_with("diff ") {
                saves.last_mut().unwrap().1.push(l.to_string());
            } else {
                cases.last_mut().unwrap().1.push(l);
            }
        }
        let long = b"A very long team name indeed".to_vec();
        let mut batches: std::collections::HashMap<&str, Vec<Vec<u32>>> = std::collections::HashMap::new();
        let mut rename: Vec<u32> = vec![BS; 11];
        rename.extend("Gang 7".bytes().map(u32::from));
        rename.push(0x0D);
        batches.insert("tn_rename", vec![rename]);
        let mut k1: Vec<u32> = vec![0x80, 0x83, u32::from(b'\''), u32::from(b'_'), 0x1B, 0x89, 0x89, 0x85, BS];
        k1.extend([u32::from(b'!'), u32::from(b'x')]);
        let k2: Vec<u32> = (b'a'..=b'p').map(u32::from).collect();
        let k3: Vec<u32> = vec![0x80, 0x84, 0x84, u32::from(b'Z'), 0x85, 0x84, 0x83, BS, u32::from(b'e'), 0xE9, 0xA3, u32::from(b'a')];
        let k4: Vec<u32> = vec![0x0D, u32::from(b'q'), BS];
        batches.insert("tn_keys", vec![k1, k2, k3, k4]);
        let checked = |e: &TeamEdit, it: &mut std::slice::Iter<&str>| {
            assert_eq!(word(it.next().unwrap()) as usize, e.caret, "caret");
            assert_eq!(word(it.next().unwrap()) as usize, e.text.len(), "length");
            let buf = nums(it.next().unwrap());
            let mut want: Vec<u32> = e.text.iter().map(|&c| u32::from(c)).collect();
            want.resize(CAP, 0x20);
            want.push(0);
            assert_eq!(buf, want, "the space-filled buffer");
        };
        let Some(g) = game() else { return };
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let lt = lts(&s)[0];
        let base = chunk_map(&mut s);
        let mut n = 0;
        for (name, lines) in &cases {
            if name == "tn_base" {
                continue;
            }
            let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
            if let ObjData::T1F(p) = &mut s.world.obj_mut(lt).data {
                match name.as_str() {
                    "tn_null" => p.blob.0.clear(),
                    "tn_long" => p.blob.0 = [&long[..], b"\0"].concat(),
                    _ => {}
                }
            }
            let mut e = TeamEdit::load(&s.world, lt);
            let mut it = lines.iter();
            checked(&e, &mut it);
            if let Some(x) = name.strip_prefix("tn_press_") {
                let x: i32 = x.parse().unwrap();
                let (focus, caret, _mouse, offs) = (it.next().unwrap(), it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
                let o = nums(offs);
                e.offs = (0..=e.text.len()).map(|k| (o[2 * k] | o[2 * k + 1] << 8) as i32).collect();
                e.rect = Some((0, 0, 195, 16));
                e.press(x, 0);
                assert_eq!(word(focus), 1, "{name}");
                assert!(e.focus);
                assert_eq!(word(caret) as usize, e.caret, "{name}");
                n += 1;
                continue;
            }
            for keys in batches.get(name.as_str()).map_or(&[][..], |v| &v[..]) {
                e.focus = true;
                let events = keys.iter().filter(|&&c| e.key(c, 0)).count();
                let mut posts = 0;
                while it.as_slice().first().is_some_and(|l| l.starts_with("R 714070")) {
                    it.next();
                    posts += 1;
                }
                assert_eq!(posts, events, "{name}: the event 9 posts of a batch");
                assert_eq!(word(it.next().unwrap()) != 0, e.focus, "{name}: focus");
                checked(&e, &mut it);
            }
            let committed = nums(it.next().unwrap());
            e.commit(&mut s.world);
            let mut want: Vec<u32> = e.text.iter().map(|&c| u32::from(c)).collect();
            want.push(0);
            assert_eq!(&committed[..want.len()], &want[..], "{name}: +0x160");
            if let Some((_, diffs)) = saves.iter().find(|(k, _)| Some(k.as_str()) == name.strip_prefix("tn_")) {
                assert_eq!(it.next().copied(), Some("gamesave reached=true"));
                assert_eq!(&save_diff(&base, &chunk_map(&mut s)), diffs, "{name}: the save");
            }
            assert!(it.next().is_none(), "{name}: all lines read");
            n += 1;
        }
        assert_eq!(n, 12);
    }

    /// A session on "Week 25.011" whose first lieutenant's `+0x160` is null, the organiser on the Lieutenants page
    /// showing his card (the box loaded: "No name").
    fn null_name_card(g: &formats::GameDir) -> Option<(Session, Organiser, Vec<ObjId>)> {
        let Some(mut s) = crate::testdata::session(g, "Week 25.011") else { return None };
        crate::org_art::init(g);
        if crate::org_art::get().is_none() || crate::org_rec::lt_card().is_none() {
            return None;
        }
        let l = lts(&s);
        if let ObjData::T1F(p) = &mut s.world.obj_mut(l[0]).data {
            p.blob.0.clear();
        }
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.lt = Some(l[0]);
        o.team_sync(&mut s);
        assert_eq!(o.team.as_ref().map(|e| e.text.clone()), Some(NO_NAME.to_vec()));
        Some((s, o, l))
    }

    /// When the shown card changes otherwise than through a committing caller, the box is reloaded for the new card
    /// without writing it into the old lieutenant (0x686D80 / 0x687170 load, 0x5FB5F0); leaving left page 3 commits
    /// (0x414BA0 case 3).
    #[test]
    fn card_change_reloads_without_commit() {
        let Some(g) = game() else { return };
        let Some((mut s, mut o, l)) = null_name_card(&g) else { return };
        o.team.as_mut().unwrap().focus = true;
        o.lt = Some(l[1]);
        o.team_sync(&mut s);
        assert_eq!(stored(&s.world, l[0]), None, "the old lieutenant keeps his null name");
        assert_eq!(o.team.as_ref().map(|e| e.lt), Some(l[1]));
        assert!(o.team_focus(), "the reloaded box keeps the focus");
        // back to the first card: still no commit
        o.lt = Some(l[0]);
        o.team_sync(&mut s);
        assert_eq!(stored(&s.world, l[0]), None);
        o.page = Page::Accountant;
        o.team_sync(&mut s);
        assert!(o.team.is_none());
        assert_eq!(stored(&s.world, l[0]).as_deref(), Some(NO_NAME), "leaving the page commits the shown card's box");
    }

    /// The card actions that commit the box first (the callers of 0x687030, teamname.rs / `Organiser::act`) and the
    /// ones that do not.
    #[test]
    fn card_actions_commit_as_the_original() {
        use crate::organiser::Act;
        let Some(g) = game() else { return };
        let Some((s0, _, l)) = null_name_card(&g) else { return };
        let gang = sim::actions::gang_of_player(&s0.world, s0.player());
        let pool = crate::organiser::pool_hoods(&s0.world, gang, 0)[0];
        let squad = s0.world.obj(l[0]).child_list("hoods_a").iter().copied().find(|&h| s0.world.obj(h).class == sim::world::Class::Hood).unwrap();
        let cases = [
            ("send a squad hood to the pool 0x67E3F0", Act::ToPool, squad, true),
            ("give a pool hood 0x67ED30", Act::Give(l[0]), pool, true),
            ("sack a squad hood 0x67CBF0", Act::Sack, squad, true),
            ("kill a squad hood 0x67CED0", Act::Kill, squad, true),
            ("move a squad hood 0x67F9A0", Act::Give(l[1]), squad, false),
            ("sack on the hood list 0x6806C0", Act::Sack, pool, false),
            ("kill on the hood list 0x680730", Act::Kill, pool, false),
            ("pay", Act::Pay(1), squad, false),
        ];
        for (what, a, sel, commits) in cases {
            let (mut s, mut o, _) = null_name_card(&g).unwrap();
            o.sel = Some(sel);
            o.act(&mut s, a);
            assert_eq!(stored(&s.world, l[0]).is_some(), commits, "{what}");
        }
    }

    /// `Org_promote_pool_hood` 0x67F2F0: the box is committed first (the shown card's null name becomes "No name"),
    /// then after the promotion the box is reloaded for the card's slot (0x686D80), committed into that lieutenant by
    /// the tab choice 0x5EE200, which shows the last slot.
    #[test]
    fn promote_pool_hood_commits_and_shows_the_last_slot() {
        use crate::organiser::Act;
        let Some(g) = game() else { return };
        let Some((mut s, mut o, l)) = null_name_card(&g) else { return };
        let gang = sim::actions::gang_of_player(&s.world, s.player());
        // the slot reload: the lieutenant at slot 1 (null name) gets "No name"; a slot past the end is the last
        if let ObjData::T1F(p) = &mut s.world.obj_mut(l[1]).data {
            p.blob.0.clear();
        }
        let mut w = s.world.clone();
        assert_eq!(promote_pool_reload(&mut w, gang, 1), slots(&w, gang).last().copied());
        assert_eq!(stored(&w, l[1]).as_deref(), Some(NO_NAME));
        assert_eq!(stored(&w, l[0]), None);
        let mut w = s.world.clone();
        promote_pool_reload(&mut w, gang, 99);
        let last = *slots(&w, gang).last().unwrap();
        assert_eq!(stored(&w, last).as_deref(), Some(&shown(&s.world, last)[..]));
        // the whole action from the hood list
        let pool = crate::organiser::pool_hoods(&s.world, gang, 0)[0];
        o.sel = Some(pool);
        o.act(&mut s, Act::Promote);
        assert_eq!(stored(&s.world, l[0]).as_deref(), Some(NO_NAME), "committed before the promotion");
        assert_eq!(stored(&s.world, l[1]), None, "slot 1 is not the card's slot");
        let tabs = slots(&s.world, gang);
        assert_eq!(o.lt, tabs.last().copied(), "the last slot is shown");
        assert!(!tabs.contains(&pool) && tabs.len() == l.len().min(8) + 1);
    }

    /// 0x5FBB70: while the team name box has the focus (`DAT_007B3B80`) the clipboard opens without its box's focus;
    /// a click on the clipboard's box takes it (and the team box loses it, 0x62EDC0).
    #[test]
    fn clipboard_does_not_take_the_focus_from_the_team_box() {
        use crate::organiser::clipboard::ClipBtn;
        let Some(g) = game() else { return };
        let Some((mut s, mut o, _)) = null_name_card(&g) else { return };
        o.team.as_mut().unwrap().focus = true;
        o.clip_click(&mut s, ClipBtn::Open);
        assert!(o.clip.open, "the clipboard opens");
        assert!(!o.clip.focus, "its box stays without the focus");
        assert!(o.wins_focus(), "the keys still go to the team box");
        o.clip_click(&mut s, ClipBtn::Close);
        o.team.as_mut().unwrap().focus = false;
        o.clip_click(&mut s, ClipBtn::Open);
        assert!(o.clip.open && o.clip.focus, "without another focus the clipboard's box takes it");
    }

    /// The box is a window drawn after the whole Lieutenants page (over the job card too, which in the shipped records
    /// lies below the strip): with the job card open the box's text is drawn the same.
    #[test]
    fn team_box_is_drawn_over_the_job_card() {
        let Some(g) = game() else { return };
        let Some((s, mut o, _)) = null_name_card(&g) else { return };
        let Some(plain) = draw(&g, &s, &mut o) else { return };
        let (x, y, w, h) = o.team.as_ref().and_then(|e| e.rect).expect("the box is drawn");
        o.ord.open = true;
        let carded = draw(&g, &s, &mut o).unwrap();
        let px = |f: &Frame, i: i32, j: i32| f.px[(j * f.w + i) as usize];
        // the job card (0x4735E0, its background (55, 206) 257 x 124) is open and drawn
        assert!(o.buttons.iter().any(|b| matches!(b.4, crate::organiser::Btn::Ord(_))));
        let ink = crate::org_art::get().unwrap().ink(0x10);
        let text = |f: &Frame| (y..y + h).flat_map(|j| (x..x + w).map(move |i| (i, j))).filter(|&(i, j)| px(f, i, j) == ink).collect::<Vec<_>>();
        assert!(!text(&plain).is_empty());
        assert_eq!(text(&plain), text(&carded), "the box's text is drawn over the job card");
    }

    /// The Resources page's lieutenant card shows the team name as a static text (record `+0x70` at (95, 50), colour
    /// 0x15, 0x531030 / 0x531170); a null `+0x160` shows nothing.
    #[test]
    fn resources_card_shows_the_team_name() {
        let Some(g) = game() else { return };
        let Some((mut s, _, l)) = null_name_card(&g) else { return };
        let frame = |s: &Session| {
            let mut o = Organiser::new();
            o.page = Page::Resources;
            o.holder = Some(l[0]);
            draw(&g, s, &mut o).map(|f| (f, o.ox, o.oy))
        };
        let Some((empty, ox, oy)) = frame(&s) else { return };
        if let ObjData::T1F(p) = &mut s.world.obj_mut(l[0]).data {
            p.blob.0 = b"Collector 1\0".to_vec();
        }
        let (named, ..) = frame(&s).unwrap();
        let rec = res_rec().unwrap().r800;
        assert_eq!((rec.x, rec.y, rec.ink[0].0), (95, 50, 0x15));
        let ink = crate::org_art::get().unwrap().ink(0x15);
        let (x0, y0) = (ox + rec.x, oy + rec.y);
        let mut text = 0;
        for (k, (a, b)) in empty.px.iter().zip(&named.px).enumerate() {
            let (i, j) = (k as i32 % empty.w, k as i32 / empty.w);
            let inside = i >= x0 && j >= y0 && i < x0 + rec.w && j < y0 + rec.h;
            if a != b {
                assert!(inside, "only the team name's place changes ({i}, {j})");
                text += usize::from(*b == ink);
            }
        }
        assert!(text > 0, "the name is drawn in colour 0x15");
    }

    /// Run 82 m (player report "the squad name clips on the Lieutenants screen"): the box is as high as the font it
    /// draws with (0x6A3260 of the organiser font: its tallest glyph), so the descenders of a name show below the
    /// height of `TextFont.spr` (which cut them before). Writes `r82m_team_descenders.png`.
    #[test]
    fn team_name_descenders_are_drawn() {
        let Some(g) = game() else { return };
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let lt = lts(&s)[0];
        if let ObjData::T1F(p) = &mut s.world.obj_mut(lt).data {
            p.blob.0 = b"The Gypsy Jugglers! ".to_vec();
        }
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.lt = Some(lt);
        let Some(f) = draw(&g, &s, &mut o) else { return };
        let _ = std::fs::write(std::env::temp_dir().join("r82m_team_descenders.png"), platform::png::encode(&f.px, 800, 600));
        let art = Art::load(&g).unwrap();
        let (x, y, w, h) = o.team_drawn.as_ref().and_then(|d| d.rect).expect("the box is drawn");
        let font = if art.org_font.is_empty() { &art.font } else { &art.org_font };
        assert_eq!(h, crate::msgbox::line_height(font), "the organiser font's height");
        let short = crate::msgbox::line_height(&art.font);
        let ink = crate::org_art::get().unwrap().ink(team_rec().unwrap().r800.ink[0].0);
        let below = (y + short.min(h)..y + h).flat_map(|j| (x..x + w).map(move |i| (i, j))).filter(|&(i, j)| f.px[(j * 800 + i) as usize] == ink).count();
        assert!(h <= short || below > 0, "descender pixels below the TextFont height");
    }
}
