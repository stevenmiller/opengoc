// SPDX-License-Identifier: GPL-3.0-or-later
use super::super::{audit_card::AuditCard, cardsel::Mode, reports::Panel};
use super::*;
use std::rc::Rc;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::organiser) struct Pick {
    pub tile: Option<(i16, i16)>,
    pub manager: usize,
}

pub(super) fn managers(s: &Session) -> Vec<(ObjId, [u8; 2])> {
    let w = &s.world;
    let g = super::super::player_gang(s);
    let pool = super::super::pool_hoods(w, g, 3);
    pool.into_iter()
        .chain(w.obj(g).child_list("t1c").iter().copied())
        .filter_map(|id| {
            let o = w.obj(id);
            if o.data.life_state()? != 0 || o.data.hood_base()?.flags & 0x180080 != 0 {
                return None;
            }
            let a = sim::hoods::abilities(w, id)?.1.skills?;
            Some((id, [a[3], a[9]]))
        })
        .collect()
}

fn fill_block(grid: &mut formats::save::objects::BitGrid, x: i32, y: i32) {
    for i in 1..=3 {
        for j in 1..=3 {
            sim::plans::gset(grid, x / 5 * 5 + i, y / 5 * 5 + j);
        }
    }
}

impl Organiser {
    pub(in crate::organiser) fn survey_open(&mut self, s: &Session) {
        let Some(acc) = accountant::accountant(s) else {
            return;
        };
        let w = &s.world;
        if !survey::enabled(w) || !survey::available(w, acc) {
            return;
        }
        self.clip.open = false;
        self.acc.right = accountant::RIGHT_MAP;
        self.acc.fin = false;
        self.rep.tab = None;
        self.ltmap.pick = None;
        let Some(mut selection) = self.staff_selection(s, sim::order_issue::AUDIT_CLASS) else {
            return;
        };
        let sel = Rc::make_mut(&mut selection);
        sel.mode = Mode::Location;
        sel.location = true;
        sel.person_mode = false;
        sel.person_needed = false;
        sel.table.clear();
        sel.layer1 = targets::tile_grid(w);
        let (tw, th) = targets::tile_dims(w);
        for y in (0..th).step_by(5) {
            for x in (0..tw).step_by(5) {
                if survey::target(w, x, y).is_some() {
                    fill_block(&mut sel.layer1, x, y);
                }
            }
        }
        self.acc.card = Some(AuditCard {
            acc,
            selection: Some(selection),
            survey: Some(Pick::default()),
            target: None,
            flags: 0,
            asked: false,
            msg: String::new(),
            view: None,
        });
    }

    pub(in crate::organiser) fn survey_pick(&mut self, s: &Session, x: i32, y: i32) -> bool {
        if !(self.page == Page::Accountant
            || (self.page == Page::Maps && self.prev_left == Page::Accountant))
        {
            return false;
        }
        let Some(c) = self.acc.card.as_mut() else {
            return false;
        };
        if c.view.is_some() {
            return false;
        }
        let (Some(pick), Some(sel)) = (&mut c.survey, &mut c.selection) else {
            return false;
        };
        let sel = Rc::make_mut(sel);
        sel.sel = targets::tile_grid(&s.world);
        pick.tile = survey::target(&s.world, x, y);
        if let Some((x, y)) = pick.tile {
            fill_block(&mut sel.sel, x.into(), y.into());
            c.msg.clear();
        } else {
            c.msg = "Pick a known block".into();
        }
        true
    }

    pub(in crate::organiser) fn survey_confirm(&mut self, s: &mut Session) {
        let Some(c) = self.acc.card.as_mut() else {
            return;
        };
        let Some(pick) = &c.survey else { return };
        let Some(tile) = pick.tile else { return };
        let skills = managers(s).get(pick.manager).map(|m| m.1);
        let acc = c.acc;
        let i = sim::order_issue::accountant_queue(&s.world, acc).len();
        if s.with_serial(|w, n| survey::issue(w, acc, tile, skills, n)) {
            self.acc.badge = accountant::rank_of_time(sim::plans::WEEK as u32);
            self.audit_view(s, i);
        } else {
            c.msg = "Edit current order first".into();
        }
    }

    pub(in crate::organiser) fn survey_manager(&mut self, s: &Session) {
        if let Some(pick) = self.acc.card.as_mut().and_then(|c| c.survey.as_mut()) {
            pick.manager = (pick.manager + 1) % managers(s).len().max(1);
        }
    }

    /// Keep the job card's own paper, navigation and confirmation controls.
    pub(in crate::organiser) fn survey_rows(&self, c: &AuditCard, rows: &mut [String; 4]) {
        let Some(pick) = &c.survey else { return };
        rows[1] = "Evaluate block".into();
        rows[2] = pick.tile.map_or_else(
            || "Pick a highlighted block".into(),
            |(x, y)| format!("Block {}, {}", x / 5 + 1, y / 5 + 1),
        );
        rows[3] = if !c.msg.is_empty() {
            c.msg.clone()
        } else {
            "One week including travel".into()
        };
    }

    fn survey_button(
        &mut self,
        f: &mut Frame,
        art: &Art,
        x: i32,
        y: i32,
        w: i32,
        label: &str,
        btn: AccBtn,
    ) {
        f.fill(x + 2, y + 2, w, 25, 0x75644b);
        f.fill(x, y, w, 25, 0xe5d5ae);
        f.rect(x, y, w, 25, 0x5a4228);
        f.rect(x + 1, y + 1, w - 2, 23, 0xfff1ca);
        let width = Frame::text_width(art, label);
        let width = if f.small {
            Frame::unmap(width, 0).0
        } else {
            width
        };
        f.text(art, x + (w - width) / 2, y + 5, label);
        self.buttons.push((x, y, w, 25, Btn::Acc(btn)));
    }

    pub(in crate::organiser) fn survey_draw(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        if self.page != Page::Accountant
            || !survey::enabled(&s.world)
            || crate::fixes::original_mode()
        {
            return;
        }
        let (x, y) = (self.ox + 66, self.oy);
        let old = art.ink.replace(Some(0x3f2a17));
        if self.rep.panel == Panel::Orders
            && accountant::accountant(s).is_some_and(|a| survey::available(&s.world, a))
        {
            if let Some(c) = self
                .acc
                .card
                .as_ref()
                .filter(|c| c.survey.is_some() && c.view.is_none())
            {
                let choices = managers(s);
                let m = c.survey.as_ref().unwrap().manager;
                if let Some(&(id, [a, b])) = choices.get(m) {
                    f.text(art, x, y + 345, "Compare with this manager:");
                    let name = crate::names::parts(&s.world, id)
                        .map_or(String::new(), |(_, _, last)| last.into_owned());
                    let label = format!("{name}   {a} / {b}    >");
                    self.survey_button(f, art, x, y + 366, 222, &label, AccBtn::Manager);
                    f.text(art, x, y + 401, "Business / Organisation");
                }
            } else if self.acc.card.is_none() {
                self.survey_button(f, art, x, y + 345, 222, "Evaluate block", AccBtn::Evaluate);
            }
        }
        let reports = &s.world.surveys.reports;
        if !reports.is_empty() && self.acc.card.is_none() && !self.acc.audit && !self.acc.tax {
            self.survey_button(
                f,
                art,
                x,
                y + 500,
                222,
                &format!("Block reports ({})", reports.len()),
                AccBtn::Report(Some(0)),
            );
        }
        if let Some(index) = self.acc.report {
            if let Some(r) = reports.get(index) {
                self.report_page(f, art, &s.world, index, r);
            }
        }
        art.ink.set(old);
    }

    fn report_page(&mut self, f: &mut Frame, art: &Art, w: &World, index: usize, r: &Report) {
        let (x, y) = (self.ox + 64, self.oy + 62);
        self.buttons.clear();
        f.fill(x + 5, y + 5, 672, 475, 0x473725);
        f.fill(x, y, 672, 475, 0xf4e8ca);
        f.rect(x + 5, y + 5, 662, 465, 0xa1895a);
        f.fill(x + 6, y + 6, 660, 32, 0x513426);
        let (bx, by) = block_xy(w, r.block);
        art.ink.set(Some(0xffedc2));
        f.text(
            art,
            x + 18,
            y + 14,
            &format!(
                "Accountant    /    Block {}, {}    /    Week {}",
                bx + 1,
                by + 1,
                r.week + 1
            ),
        );
        f.text(
            art,
            x + 554,
            y + 14,
            &format!("{} of {}", index + 1, w.surveys.reports.len()),
        );
        let mut line = y + 47;
        let mut rank = false;
        for row in r.text.lines() {
            if line > y + 413 {
                break;
            }
            art.ink.set(Some(0x382a1d));
            if let Some(title) = row.strip_prefix('#') {
                line += 5;
                f.fill(x + 15, line, 642, 19, 0xd9c8a1);
                art.ink.set(Some(0x662c1d));
                f.text(art, x + 19, line + 1, title);
                line += 5;
            } else if row.contains('\t') {
                if row.starts_with("Type") {
                    rank = row.starts_with("Type\t");
                    art.ink.set(Some(0x70421d));
                }
                let cols: &[i32] = if rank {
                    &[20, 205, 267, 422, 494, 655]
                } else {
                    &[20, 66, 218, 374, 446, 530, 655]
                };
                for (t, c) in row.split('\t').zip(cols.windows(2)) {
                    f.set_clip(x + c[0], line, x + c[1] - 3, line + 18);
                    f.text(art, x + c[0], line, t);
                    f.reset_clip();
                }
            } else {
                f.text(art, x + 20, line, row);
            }
            line += 17;
        }
        art.ink.set(Some(0x382a1d));
        if index > 0 {
            self.survey_button(
                f,
                art,
                x + 20,
                y + 431,
                112,
                "Newer",
                AccBtn::Report(Some(index - 1)),
            );
        }
        if index + 1 < w.surveys.reports.len() {
            self.survey_button(
                f,
                art,
                x + 148,
                y + 431,
                112,
                "Older",
                AccBtn::Report(Some(index + 1)),
            );
        }
        self.survey_button(f, art, x + 532, y + 431, 118, "Close", AccBtn::Report(None));
    }
}
