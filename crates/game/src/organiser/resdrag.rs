// SPDX-License-Identifier: GPL-3.0-or-later
//! Resources page drag and drop (run 35 N2; `Org_resources_left_update` 0x5E9FD0, `Org_resources_right_update`
//! 0x5EAB70, `Drag_start` 0x5ED2E0, the global drag object 0x62F800..0x62F860).
//!
//! The pictures of the page are hit-tested by 0x62B220 while their state byte is 1 (zones 0xE9 + 2k on the left
//! page, 0xF5 + 2k on the right): left `+0x3AF3 + k` / `+0x3B1C + m` = the holder has one and the pool holds at most
//! 199 (0x5306E0 / 0x5308F0), right `+0x3AE7 + k` / `+0x3B16 + m` = the pool has one (0x5304D0 / 0x5312D0; a weapon
//! the holder has 200 of: 0). They are drawn as frame + state (0x629C20), so an empty row is grey. Run 35 N3: the
//! hit is by the pixels of the record's own frame (0x6A1420: the frame's 1-bit mask at `+0x14`), not the box
//! (`Organiser::pic_pixel`); a transparent pixel falls through to the records below.
//!
//! A drag starts in the per-frame update when the left button is held away from the point it was pressed at
//! (`Input_poll_mouse` 0x765760 flag `+0xA64` -> `DAT_0080C3BC`, read by 0x62F820), no drag is active and the mouse
//! is over a lit picture (or a market item); `Drag_start` puts item 7..0x21 on the drag object with the record's
//! sprite, frame + 1, which the mouse code (0x62F470) draws under the cursor:
//!
//! | item | from | when |
//! |------|------|------|
//! | 7 + k | holder's weapon k (left) | weapon pool or market; in the market it also presses the holder's arrow and opens the sell panel (0x532670, `OrgRes_price_sell` 0x530EC0) |
//! | 0x19 + m | holder's vehicle m (left) | vehicle pool or purchase screen; in the latter the sell panel (0x532740) |
//! | 0xD + k | pool weapon k (right) | weapon pool |
//! | 0x13 + k | black-market weapon k (zones 0x104, 0x101, 0x103, 0x102, 0x106, 0x105) | Accept Price not disabled (`+0x3B01` != 2) |
//! | 0x1C + m | pool vehicle m (right) | vehicle pool |
//! | 0x1F + m | purchase-screen vehicle m (zones 0x101..0x103) | Accept Price not disabled |
//!
//! The drop comes on the first update with the button up (0x62F830 returns the item; 0x62F860 clears it, and
//! `UI_frame` 0x62DCF3 clears it on every mouse-up): over the left page (x between the lieutenant tab group
//! `+0x13C4 + 0x660` and the right nav group `+0x13C8`, i.e. 11 < x < 408) pool weapon -> Give (0x6831E0, kind
//! 0x1B), market weapon -> buy (0x683760, 0x1D), pool vehicle -> Give (0x683E20, 0x1F), purchase vehicle -> buy
//! (0x684560, 0x21); over the right page (x > `+0x13C8 + 0xEE` = 410) a holder's weapon / vehicle -> back to the
//! pool (0x6834A0 / 0x6841C0) or, in the market, sold at the panel's price (0x683AA0 / 0x685BC0). Anything else
//! is dropped without effect.

use super::{player_gang, Btn, Class, Organiser, Page, Res, Session};
use crate::gfx::Frame;
use crate::org_art;
use crate::org_rec::{self, BtnRec, Pair};
use sim::resources as res;
use std::sync::OnceLock;

/// One weapon / vehicle message of the page (kinds 0x1B..0x22).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ResOp {
    GiveWeapon,
    TakeWeapon,
    BuyWeapon,
    SellWeapon,
    GiveVehicle,
    TakeVehicle,
    BuyVehicle,
    SellVehicle,
}

/// The picture records (`x, y, file, frame, _, _, zone`; read with [`BtnRec::parse`], `sprite[0]` = the frame) and
/// the drop bounds.
pub(super) struct Pics {
    pub left_w: [Pair<BtnRec>; 6],
    pub left_v: [Pair<BtnRec>; 3],
    pub right_w: [Pair<BtnRec>; 6],
    pub right_v: [Pair<BtnRec>; 3],
    /// x of the lieutenant tab group `+0x13C4 + 0x660`, the right nav group `+0x13C8` and `+0x13C8 + 0xEE`.
    pub bounds: Pair<(i32, i32, i32)>,
}

impl Pics {
    pub fn load(exe: &[u8]) -> Option<Pics> {
        let b = |m: u32, o: u32| org_rec::read(exe, m, o, BtnRec::parse);
        let arr = |m: u32, offs: &[u32]| offs.iter().map(|&o| b(m, o)).collect::<Option<Vec<_>>>();
        let (l, r) = (org_rec::RES_LEFT800, org_rec::RES_RIGHT800);
        let tabs = b(org_rec::lt::MEMBER800, 0x660)?;
        let nav = b(org_rec::COMMON800, 0)?;
        let edge = b(org_rec::COMMON800, 0xEE)?;
        Some(Pics {
            left_w: arr(l, &[6, 0x22, 0x3E, 0x5A, 0x76, 0x92])?.try_into().ok()?,
            left_v: arr(l, &[0xF2, 0x100, 0x10E])?.try_into().ok()?,
            right_w: arr(r, &[0xC, 0x28, 0x44, 0x60, 0x7C, 0x98])?.try_into().ok()?,
            right_v: arr(r, &[0x1F2, 0x200, 0x20E])?.try_into().ok()?,
            bounds: Pair { r800: (tabs.r800.x, nav.r800.x, edge.r800.x), r640: (tabs.r640.x, nav.r640.x, edge.r640.x) },
        })
    }

    /// The sprite record of a dragged item (0x5ED2E0's second argument).
    pub fn of_item(&self, item: u8) -> Option<Pair<BtnRec>> {
        let i = usize::from(item);
        Some(match item {
            7..=0xC => self.left_w[i - 7],
            0xD..=0x12 => self.right_w[i - 0xD],
            0x13..=0x18 => self.right_w[i - 0x13],
            0x19..=0x1B => self.left_v[i - 0x19],
            0x1C..=0x1E => self.right_v[i - 0x1C],
            0x1F..=0x21 => self.right_v[i - 0x1F],
            _ => return None,
        })
    }
}

static PICS: OnceLock<Option<Pics>> = OnceLock::new();

pub(super) fn pics() -> Option<&'static Pics> {
    PICS.get_or_init(|| org_art::exe().and_then(|e| Pics::load(&e))).as_ref()
}

/// What a drop does: the operation and its row, by the item and the side (0x5E9FD0 left, 0x5EAB70 right).
pub(super) fn drop_op(item: u8, left: bool, right: bool, market: bool, weapons: bool) -> Option<(ResOp, usize)> {
    let i = usize::from(item);
    if left {
        let op = match item {
            0xD..=0x12 => (ResOp::GiveWeapon, i - 0xD),
            0x13..=0x18 => (ResOp::BuyWeapon, i - 0x13),
            0x1C..=0x1E => (ResOp::GiveVehicle, i - 0x1C),
            0x1F..=0x21 => (ResOp::BuyVehicle, i - 0x1F),
            _ => return None,
        };
        return Some(op);
    }
    if !right {
        return None;
    }
    match (item, weapons, market) {
        (7..=0xC, true, false) => Some((ResOp::TakeWeapon, i - 7)),
        (7..=0xC, true, true) => Some((ResOp::SellWeapon, i - 7)),
        (0x19..=0x1B, false, false) => Some((ResOp::TakeVehicle, i - 0x19)),
        (0x19..=0x1B, false, true) => Some((ResOp::SellVehicle, i - 0x19)),
        _ => None,
    }
}

impl Organiser {
    /// The weapons panel and the holder (Resources page with a holder), else None.
    fn res_panel(&self, s: &Session) -> Option<bool> {
        let h = self.holder.filter(|_| self.page == Page::Resources)?;
        Some(self.res_weapons(s.world.obj(h).class == Class::T1F))
    }

    /// `OrgRes_price_buy` 0x530E00: the market item k pressed, the panel at the full price, Accept Price disabled
    /// when the cash is short.
    pub(super) fn price_buy(&mut self, s: &Session, weapons: bool, k: usize) {
        self.buy = Some(k);
        self.sell = false;
        let price = if weapons { res::WEAPON_PRICES[k] } else { res::VEHICLE_PRICES[k] };
        self.accept_off = s.cash() < price;
    }

    /// `OrgRes_price_sell` 0x530EC0: the holder's item k for sale at half the price; Accept Price enabled.
    pub(super) fn price_sell(&mut self, k: usize) {
        self.buy = Some(k);
        self.sell = true;
        self.accept_off = false;
    }

    /// Accept Price disabled (`+0x3B01` = 2): with an open buy panel the cash decides.
    pub(super) fn accept_disabled(&self, s: &Session, weapons: bool) -> bool {
        match (self.buy, self.sell) {
            (Some(k), false) => s.cash() < if weapons { res::WEAPON_PRICES[k] } else { res::VEHICLE_PRICES[k] },
            (Some(_), true) => false,
            (None, _) => self.accept_off,
        }
    }

    /// One weapon / vehicle message for the holder (kinds 0x1B..0x22, `sim::resources`), with the page's note.
    pub(super) fn res_do(&mut self, s: &mut Session, op: ResOp, k: usize) {
        let g = player_gang(s);
        let Some(h) = self.holder else { return };
        {
            use crate::multiplayer::commands::{Org, Res as R};
            let (weapon, op) = match op {
                ResOp::GiveWeapon => (true, R::Give),
                ResOp::BuyWeapon => (true, R::Buy),
                ResOp::TakeWeapon => (true, R::Take),
                ResOp::SellWeapon => (true, R::Sell),
                ResOp::GiveVehicle => (false, R::Give),
                ResOp::BuyVehicle => (false, R::Buy),
                ResOp::TakeVehicle => (false, R::Take),
                ResOp::SellVehicle => (false, R::Sell),
            };
            super::net(if weapon { Org::Weapon { holder: h.0, row: k as u8, op } } else { Org::Vehicle { holder: h.0, model: k as u8, op } });
        }
        let w = &mut s.world;
        let (what, out) = match op {
            ResOp::GiveWeapon => (res::WEAPON_NAMES[k], res::give_weapon(w, g, h, k)),
            ResOp::BuyWeapon => (res::WEAPON_NAMES[k], res::buy_weapon(w, g, h, k)),
            ResOp::TakeWeapon => (res::WEAPON_NAMES[k], res::take_weapon(w, g, h, k)),
            ResOp::SellWeapon => (res::WEAPON_NAMES[k], res::sell_weapon(w, g, h, k)),
            ResOp::GiveVehicle => (res::VEHICLE_NAMES[k], res::give_vehicle(w, g, h, k)),
            ResOp::BuyVehicle => (res::VEHICLE_NAMES[k], res::buy_vehicle(w, g, h, k)),
            ResOp::TakeVehicle => (res::VEHICLE_NAMES[k], res::take_vehicle(w, g, h, k)),
            ResOp::SellVehicle => (res::VEHICLE_NAMES[k], res::sell_vehicle(w, g, h, k)),
        };
        // a sale down to none closes the panel (0x683B40 / 0x685CC0: `+0x3B01` / `+0x3B02` 2, `+0x3B28` = 0)
        if matches!(op, ResOp::SellWeapon | ResOp::SellVehicle) && self.sell && self.buy == Some(k) {
            let left = if op == ResOp::SellWeapon { res::held(w, h, k) as usize } else { res::count_vehicles(w, h, k) };
            if left == 0 {
                self.buy = None;
                self.sell = false;
                self.accept_off = true;
            }
        }
        let verb = match op {
            ResOp::GiveWeapon | ResOp::GiveVehicle => "given",
            ResOp::BuyWeapon | ResOp::BuyVehicle => "bought",
            ResOp::TakeWeapon | ResOp::TakeVehicle => "returned",
            ResOp::SellWeapon | ResOp::SellVehicle => "sold",
        };
        let done = out.is_ok();
        self.msg = match out {
            Ok(()) => format!("{what} {verb}."),
            Err(e) => format!("{what}: {e:?}"),
        };
        // run 58 h: every local weapon / vehicle message (give 0x683270, take, buy, sell 0x683B40, vehicles
        // 0x683F10 / 0x6842B0 / 0x684660 / 0x685CC0) ends with `Org_recheck_plans` 0x5BBB30(holder, 1) and the
        // badge refresh 0x5BBE60: the holder's plans are checked again (a lieutenant's time / weapons may change);
        // the accountant / lawyer hold no plans
        if done && !s.world.is_removed(h) && matches!(s.world.obj(h).data, sim::world::ObjData::T1F(_)) {
            self.recheck(s, h);
        }
    }

    /// The held mouse (once per frame and per playscript drag step): a drag starts from the hovered picture or
    /// market item once the mouse is away from the press point (0x5E9FD0 / 0x5EAB70 -> `Drag_start` 0x5ED2E0).
    pub(super) fn res_held(&mut self, hit: Option<Btn>, x: i32, y: i32) {
        self.res_mouse = (x, y);
        if self.page != Page::Resources || self.res_drag.is_some() || self.res_press.is_none_or(|p| p == (x, y)) {
            return;
        }
        if self.holder.is_none() {
            return;
        }
        // the panel kind and Accept Price's state of the last draw (the update runs before the draw)
        let (weapons, accept_off) = self.res_view;
        let Some(Btn::Res(r)) = hit else { return };
        let item = match r {
            // left pictures 0xE9 + 2k, right 0xF5 + 2k
            Res::Pic(z @ 0xE9..=0xF3) => {
                let k = usize::from((z - 0xE9) / 2);
                // in the market the item is also put up for sale (0x532670 / 0x532740 + `OrgRes_price_sell`)
                if self.market {
                    self.price_sell(k);
                }
                if weapons { 7 + k as u8 } else { 0x19 + k as u8 }
            }
            Res::Pic(z @ 0xF5..=0xFF) => {
                let k = (z - 0xF5) as u8 / 2;
                if weapons { 0xD + k } else { 0x1C + k }
            }
            // the market items: only while Accept Price is not disabled (`+0x3B01` != 2)
            Res::Pick(k) if !accept_off => {
                if weapons { 0x13 + k as u8 } else { 0x1F + k as u8 }
            }
            _ => return,
        };
        self.res_drag = Some(item);
    }

    /// Left button up: a dragged item is dropped (0x62F830 in 0x5E9FD0, then 0x5EAB70), and the drag ends.
    pub(super) fn res_drop(&mut self, s: &mut Session, x: i32, y: i32) {
        self.res_press = None;
        self.res_mouse = (x, y);
        let Some(item) = self.res_drag.take() else { return };
        let (Some(weapons), Some(p)) = (self.res_panel(s), pics()) else { return };
        let (vx, _) = if self.small { Frame::unmap(x, y) } else { (x, y) };
        let (tabs, nav, edge) = p.bounds.r800;
        let x = vx - self.ox;
        let (left, right) = (tabs < x && x < nav, x > edge);
        if let Some((op, k)) = drop_op(item, left, !left && right, self.market, weapons) {
            self.res_do(s, op, k);
        }
    }

    /// The dragged item's sprite (frame + 1) at the mouse, drawn last (0x62F470 draws it before the cursor).
    pub(super) fn draw_drag(&self, f: &mut Frame) {
        let (Some(item), Some(p), Some(oa)) = (self.res_drag, pics(), org_art::get()) else { return };
        let Some(r) = p.of_item(item) else { return };
        let r = if f.small { r.r640 } else { r.r800 };
        let small = std::mem::replace(&mut f.small, false);
        f.reset_clip();
        oa.draw(f, r.b4, u16::from(r.sprite[0]) + 1, self.res_mouse.0, self.res_mouse.1);
        f.small = small;
    }
}

/// Market pictures can overlap and have transparent centres (0x6A1420).
/// Choose the closest point the organiser accepts for this item.
#[cfg(test)]
pub(super) fn centre(o: &Organiser, b: Btn) -> Option<(i32, i32)> {
    let r = o.buttons.iter().rev().find(|r| r.4 == b)?;
    let c = (r.0 + r.2 / 2, r.1 + r.3 / 2);
    if o.hit(c.0, c.1) == Some(b) {
        return Some(c);
    }
    (r.1..r.1 + r.3)
        .flat_map(|y| (r.0..r.0 + r.2).map(move |x| (x, y)))
        .filter(|&(x, y)| o.hit(x, y) == Some(b))
        .min_by_key(|&(x, y)| (x - c.0).pow(2) + (y - c.1).pow(2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Art;

    fn setup() -> Option<(Art, Session)> {
        setup_save("Week 25.011")
    }

    fn setup_save(save: &str) -> Option<(Art, Session)> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        if !g.has_executable() {
            return None;
        }
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        Some((Art::load(&g).ok()?, crate::testdata::session(&g, save)?))
    }

    /// A press at `a`, the held mouse moved to `b` in 2-pixel steps (a draw before each step, as the window loop
    /// and the playscript `drag`), the release at `b`.
    fn drag(o: &mut Organiser, f: &mut Frame, art: &Art, s: &mut Session, a: (i32, i32), b: (i32, i32)) -> Option<u8> {
        o.draw(f, art, s);
        o.click(s, a.0, a.1);
        let steps = ((b.0 - a.0).abs().max((b.1 - a.1).abs()) / 2).max(1);
        let mut item = None;
        for i in 1..=steps {
            o.draw(f, art, s);
            o.held(a.0 + (b.0 - a.0) * i / steps, a.1 + (b.1 - a.1) * i / steps);
            item = item.or(o.res_drag);
        }
        o.release(s, b.0, b.1);
        o.draw(f, art, s);
        item
    }

    /// The exe's records: the pictures' zones (0xE9 + 2k left, 0xF5 + 2k right) and the drop bounds.
    #[test]
    fn picture_records_from_exe() {
        let Some(game) = formats::test_game_dir() else { return };
        let Ok(exe) = game.read_executable() else { return };
        let p = Pics::load(&exe).unwrap();
        assert_eq!(p.left_w.map(|r| r.r800.zone), [0xE9, 0xEB, 0xED, 0xEF, 0xF1, 0xF3]);
        assert_eq!(p.left_v.map(|r| r.r800.zone), [0xE9, 0xEB, 0xED]);
        assert_eq!(p.right_w.map(|r| r.r800.zone), [0xF5, 0xF7, 0xF9, 0xFB, 0xFD, 0xFF]);
        assert_eq!(p.right_v.map(|r| r.r800.zone), [0xF5, 0xF7, 0xF9]);
        assert_eq!((p.left_w[0].r800.x, p.left_w[0].r800.y, p.left_w[0].r800.b4, p.left_w[0].r800.sprite[0]), (68, 225, 16, 37));
        assert_eq!(p.bounds.r800, (11, 408, 410));
        // the drops of 0x5E9FD0 / 0x5EAB70
        assert_eq!(drop_op(0xD, true, false, false, true), Some((ResOp::GiveWeapon, 0)));
        assert_eq!(drop_op(0x18, true, false, true, true), Some((ResOp::BuyWeapon, 5)));
        assert_eq!(drop_op(0x1E, true, false, false, false), Some((ResOp::GiveVehicle, 2)));
        assert_eq!(drop_op(0x1F, true, false, true, false), Some((ResOp::BuyVehicle, 0)));
        assert_eq!(drop_op(7, true, false, false, true), None, "a holder's own item back on the left");
        assert_eq!(drop_op(9, false, true, false, true), Some((ResOp::TakeWeapon, 2)));
        assert_eq!(drop_op(9, false, true, true, true), Some((ResOp::SellWeapon, 2)));
        assert_eq!(drop_op(0x1A, false, true, true, false), Some((ResOp::SellVehicle, 1)));
        assert_eq!(drop_op(0xD, false, true, false, true), None, "a pool item back on the right");
        assert_eq!(drop_op(9, false, false, false, true), None, "between the pages");
    }

    /// Run 35 N3: the pictures are hit by their sprite's pixels (0x62B220 -> 0x6A1420), not their box: a transparent
    /// pixel inside a lit picture's box does not give the picture, a set one does.
    #[test]
    fn picture_pixel_hit() {
        let Some((art, s)) = setup() else { return };
        let mut o = Organiser::new();
        o.page = Page::Resources;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let oa = org_art::get().unwrap();
        let (mut hits, mut misses) = (0, 0);
        for &(b, file, fr, px, py) in &o.pic_px.clone() {
            let sp = oa.sprite(file, fr).unwrap();
            let (bx, by) = (px + i32::from(sp.x), py + i32::from(sp.y));
            for cy in 0..i32::from(sp.h) {
                for cx in 0..i32::from(sp.w) {
                    let set = sp.pixels[(cy * i32::from(sp.w) + cx) as usize] != 0;
                    let got = o.hit(bx + cx, by + cy) == Some(b);
                    if set {
                        assert!(got, "{b:?} at a set pixel");
                        hits += 1;
                    } else if !got {
                        misses += 1;
                    }
                }
            }
        }
        assert!(hits > 0 && misses > 0, "{hits} {misses}");
    }

    /// The black market's weapons are hit by their pictures' pixels (0x62B170 -> 0x6A1420) too. Their boxes overlap, so
    /// with boxes alone a click on one weapon opened the price of its neighbour. Every set pixel gives the first weapon
    /// in 0x591B10's order (the array's) whose picture is set there, in both frames.
    #[test]
    fn market_weapon_pixel_hit() {
        let Some((art, s)) = setup() else { return };
        let oa = org_art::get().unwrap();
        for (w, h) in [(800, 600), (640, 480)] {
            let mut o = Organiser::new();
            o.page = Page::Resources;
            o.market = true;
            let mut f = Frame::new(w, h);
            f.small = w == 640;
            o.draw(&mut f, &art, &s);
            let items: Vec<_> = o.pic_px.iter().copied().filter(|p| matches!(p.0, Btn::Res(Res::Pick(_)))).collect();
            assert_eq!(items.len(), 6, "{w}");
            let set = |&(_, file, fr, px, py): &(Btn, u8, u16, i32, i32), x: i32, y: i32| {
                let sp = oa.sprite(file, fr).unwrap();
                let (cx, cy) = (x - px - i32::from(sp.x), y - py - i32::from(sp.y));
                let inside = (0..i32::from(sp.w)).contains(&cx) && (0..i32::from(sp.h)).contains(&cy);
                (inside, inside && sp.pixels[(cy * i32::from(sp.w) + cx) as usize] != 0)
            };
            let mut neighbour = 0;
            for y in 0..h {
                for x in 0..w {
                    let Some(first) = items.iter().find(|i| set(i, x, y).1) else { continue };
                    assert_eq!(o.hit(x, y), Some(first.0), "{w}: ({x}, {y})");
                    neighbour += usize::from(items.iter().find(|i| set(i, x, y).0).unwrap().0 != first.0);
                }
            }
            assert!(neighbour > 0, "{w}: the boxes overlap");
        }
    }

    /// Run 35 N2: drag and drop on the Resources page (Week 25.011, the first lieutenant, weapons): a pool weapon
    /// dragged onto the left page is given, the holder's weapon dragged onto the right page goes back; a press
    /// without a move or a drop between the pages does nothing; in the black market an item dragged to the left is
    /// bought, the holder's weapon dragged right is sold at half the price (its sell panel opens with the drag),
    /// and the holder's arrow opens the sell panel whose Accept Price sells.
    #[test]
    fn drag_and_drop_weapons() {
        let Some((art, mut s)) = setup() else { return };
        let mut o = Organiser::new();
        o.page = Page::Resources;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let h = o.holder.unwrap();
        let g = player_gang(&s);
        let k = (0..6).find(|&k| res::stock(&s.world, g, k) > 0 && res::held(&s.world, h, k) > 0 && res::held(&s.world, h, k) < 200).expect("a weapon in both");
        let (held, stock) = (res::held(&s.world, h, k), res::stock(&s.world, g, k));
        let right = centre(&o, Btn::Res(Res::Pic(0xF5 + 2 * k as u16))).expect("the pool picture");
        let left = centre(&o, Btn::Res(Res::Pic(0xE9 + 2 * k as u16))).expect("the holder's picture");
        // pool -> holder
        assert_eq!(drag(&mut o, &mut f, &art, &mut s, right, left), Some(0xD + k as u8));
        assert_eq!((res::held(&s.world, h, k), res::stock(&s.world, g, k)), (held + 1, stock - 1));
        assert_eq!(o.res_drag, None);
        // holder -> pool
        assert_eq!(drag(&mut o, &mut f, &art, &mut s, left, right), Some(7 + k as u8));
        assert_eq!((res::held(&s.world, h, k), res::stock(&s.world, g, k)), (held, stock));
        // no move: no drag; a drop at x = 409 (between 408 and 410): nothing
        assert_eq!(drag(&mut o, &mut f, &art, &mut s, left, left), None);
        assert_eq!(drag(&mut o, &mut f, &art, &mut s, left, (409, 300)), Some(7 + k as u8));
        assert_eq!((res::held(&s.world, h, k), res::stock(&s.world, g, k)), (held, stock));
        // a pool item dropped back on the right page: nothing
        drag(&mut o, &mut f, &art, &mut s, right, (600, 300));
        assert_eq!((res::held(&s.world, h, k), res::stock(&s.world, g, k)), (held, stock));

        // the illicit-market toggle
        let m = centre(&o, Btn::Market(true)).unwrap();
        o.click(&mut s, m.0, m.1);
        o.release(&mut s, m.0, m.1);
        assert!(o.market);
        o.draw(&mut f, &art, &s);
        let cash = s.cash();
        let item = centre(&o, Btn::Res(Res::Pick(4))).expect("the pistol ($100)");
        // the press selects it (buy panel), the drag to the left buys one
        assert_eq!(drag(&mut o, &mut f, &art, &mut s, item, left), Some(0x13 + 4));
        assert_eq!((s.cash(), (o.buy, o.sell)), (cash - 100, (Some(4), false)));
        // the holder's weapon dragged right: put up for sale (half the price) and sold
        let cash = s.cash();
        let held = res::held(&s.world, h, k);
        let left = centre(&o, Btn::Res(Res::Pic(0xE9 + 2 * k as u16))).unwrap();
        assert_eq!(drag(&mut o, &mut f, &art, &mut s, left, (600, 200)), Some(7 + k as u8));
        assert_eq!((s.cash(), res::held(&s.world, h, k)), (cash + res::WEAPON_PRICES[k] / 2, held - 1));
        if held > 1 {
            assert_eq!((o.buy, o.sell), (Some(k), true), "the sell panel stays while he has one");
        }
        // the holder's arrow in the market: the sell panel; Accept Price sells
        let k2 = (0..6).find(|&j| res::held(&s.world, h, j) > 0).unwrap();
        let arrow = centre(&o, Btn::Res(Res::WeaponOut(k2))).unwrap();
        let (cash, held2) = (s.cash(), res::held(&s.world, h, k2));
        o.click(&mut s, arrow.0, arrow.1);
        o.release(&mut s, arrow.0, arrow.1);
        assert_eq!((o.buy, o.sell, s.cash()), (Some(k2), true, cash), "the press only opens the panel");
        o.draw(&mut f, &art, &s);
        let acc = centre(&o, Btn::Res(Res::Accept)).unwrap();
        o.click(&mut s, acc.0, acc.1);
        o.release(&mut s, acc.0, acc.1);
        assert_eq!((s.cash(), res::held(&s.world, h, k2)), (cash + res::WEAPON_PRICES[k2] / 2, held2 - 1));
    }

    /// Real hit-test and press/release routing for both purchase cards. The vehicle card used to be covered by
    /// overlapping resource-page hit regions; confirm buys, while X closes without buying. Same controls are checked
    /// for the gun card. No bug-fix switch participates in this UI path, so it is identical in original-behavior mode.
    #[test]
    fn purchase_cards_confirm_and_cancel_through_their_button_rects() {
        let Some((art, mut s)) = setup_save("Week 10.012") else { return };
        let mut o = Organiser::new();
        o.page = Page::Resources;
        o.res_mode = 1;
        o.res_mode_set = true;
        o.market = true;
        let player = s.player();
        sim::week::gang_data_mut(&mut s.world, player).cash = 1_000_000;
        let mut f = Frame::new(800, 600);

        // Open the car purchase card, then use the card's actual Reject / Accept hit rectangles.
        o.draw(&mut f, &art, &s);
        let car_cancel = centre(&o, Btn::Res(Res::Pick(1))).expect("vehicle purchase row");
        let cars = res::count_vehicles(&s.world, o.holder.unwrap(), 1);
        let cash = s.cash();
        o.click(&mut s, car_cancel.0, car_cancel.1);
        assert_eq!((o.buy, o.sell), (Some(1), false));
        o.draw(&mut f, &art, &s);
        let reject = centre(&o, Btn::Res(Res::Reject)).expect("vehicle-card X hit region");
        assert_eq!(o.hit(reject.0, reject.1), Some(Btn::Res(Res::Reject)));
        o.click(&mut s, reject.0, reject.1);
        o.release(&mut s, reject.0, reject.1);
        assert_eq!(o.buy, None, "vehicle-card X closes the panel");
        assert_eq!(res::count_vehicles(&s.world, o.holder.unwrap(), 1), cars, "cancel does not buy");
        assert_eq!(s.cash(), cash, "cancel does not spend cash");

        o.draw(&mut f, &art, &s);
        let car_confirm = centre(&o, Btn::Res(Res::Pick(0))).expect("vehicle purchase row");
        o.click(&mut s, car_confirm.0, car_confirm.1);
        o.draw(&mut f, &art, &s);
        let accept = centre(&o, Btn::Res(Res::Accept)).expect("vehicle-card check hit region");
        assert_eq!(o.hit(accept.0, accept.1), Some(Btn::Res(Res::Accept)));
        let (cash, cars) = (s.cash(), res::count_vehicles(&s.world, o.holder.unwrap(), 0));
        o.click(&mut s, accept.0, accept.1);
        o.release(&mut s, accept.0, accept.1);
        assert_eq!(res::count_vehicles(&s.world, o.holder.unwrap(), 0), cars + 1, "check buys the car");
        assert_eq!(s.cash(), cash - res::VEHICLE_PRICES[0]);
        o.draw(&mut f, &art, &s);
        let pool = centre(&o, Btn::Market(false)).expect("vehicle pool switch outside the card");
        o.click(&mut s, pool.0, pool.1);
        o.release(&mut s, pool.0, pool.1);
        assert_eq!(o.buy, None, "pool switch closes the vehicle card");

        // The weapon/gun purchase card uses the same X/check controls and must remain covered as well.
        o.res_mode = 0;
        o.draw(&mut f, &art, &s);
        let market = centre(&o, Btn::Market(true)).expect("weapon-market switch");
        o.click(&mut s, market.0, market.1);
        o.release(&mut s, market.0, market.1);
        o.draw(&mut f, &art, &s);
        let gun = (0..6).find(|&k| res::held(&s.world, o.holder.unwrap(), k) < 200).expect("gun below holder limit");
        let pick = centre(&o, Btn::Res(Res::Pick(gun))).expect("weapon purchase row");
        o.click(&mut s, pick.0, pick.1);
        o.draw(&mut f, &art, &s);
        let reject = centre(&o, Btn::Res(Res::Reject)).expect("gun-card X hit region");
        assert_eq!(o.hit(reject.0, reject.1), Some(Btn::Res(Res::Reject)));
        let (cash, held) = (s.cash(), res::held(&s.world, o.holder.unwrap(), gun));
        o.click(&mut s, reject.0, reject.1);
        o.release(&mut s, reject.0, reject.1);
        assert_eq!(o.buy, None);
        assert_eq!((s.cash(), res::held(&s.world, o.holder.unwrap(), gun)), (cash, held));

        o.draw(&mut f, &art, &s);
        let pick = centre(&o, Btn::Res(Res::Pick(gun))).expect("weapon purchase row");
        o.click(&mut s, pick.0, pick.1);
        o.draw(&mut f, &art, &s);
        let accept = centre(&o, Btn::Res(Res::Accept)).expect("gun-card check hit region");
        assert_eq!(o.hit(accept.0, accept.1), Some(Btn::Res(Res::Accept)));
        let (cash, held) = (s.cash(), res::held(&s.world, o.holder.unwrap(), gun));
        o.click(&mut s, accept.0, accept.1);
        o.release(&mut s, accept.0, accept.1);
        assert_eq!(res::held(&s.world, o.holder.unwrap(), gun), held + 1, "check buys the gun");
        assert_eq!(s.cash(), cash - res::WEAPON_PRICES[gun]);
    }

    /// Owner play test 2026-12-18: with a price panel open, another gun or car can be chosen at once. 0x591B10 tests
    /// the market items with the panel open (weapons before the panel, vehicles after it) and a press on one opens
    /// the panel on it (0x5EAB70 -> `OrgRes_price_buy` 0x530E00); nothing is bought until Accept Price.
    #[test]
    fn another_item_while_the_price_panel_is_open() {
        let Some((art, mut s)) = setup_save("Week 10.012") else { return };
        let mut o = Organiser::new();
        o.page = Page::Resources;
        o.res_mode_set = true;
        o.market = true;
        let player = s.player();
        sim::week::gang_data_mut(&mut s.world, player).cash = 1_000_000;
        let mut f = Frame::new(800, 600);
        for (mode, n) in [(0u8, 6usize), (1, 3)] {
            o.res_mode = mode;
            o.buy = None;
            o.draw(&mut f, &art, &s);
            let cash = s.cash();
            let first = centre(&o, Btn::Res(Res::Pick(0))).expect("first market item");
            o.click(&mut s, first.0, first.1);
            o.release(&mut s, first.0, first.1);
            assert_eq!((o.buy, o.sell), (Some(0), false));
            let mut moved = 0;
            for k in 1..n {
                o.draw(&mut f, &art, &s);
                // a model wholly under the open panel is not reachable (the vehicle panel is tested first)
                let Some(p) = centre(&o, Btn::Res(Res::Pick(k))) else { continue };
                moved += 1;
                assert_eq!(o.hit(p.0, p.1), Some(Btn::Res(Res::Pick(k))), "mode {mode} item {k} is pressable");
                o.click(&mut s, p.0, p.1);
                o.release(&mut s, p.0, p.1);
                assert_eq!((o.buy, o.sell), (Some(k), false), "mode {mode}: the panel moves to item {k}");
            }
            assert!(moved >= 1, "mode {mode}: another item can be chosen with the panel open");
            assert_eq!(s.cash(), cash, "choosing does not buy");
            // the panel's own buttons still answer where they are
            o.draw(&mut f, &art, &s);
            let reject = centre(&o, Btn::Res(Res::Reject)).expect("the panel's reject button");
            assert_eq!(o.hit(reject.0, reject.1), Some(Btn::Res(Res::Reject)));
        }
    }

    /// Vehicles: a pool vehicle dragged left goes to the lieutenant (kind 0x1F), back right to the pool (0x20).
    #[test]
    fn drag_and_drop_vehicles() {
        let Some((art, mut s)) = setup() else { return };
        let mut o = Organiser::new();
        o.page = Page::Resources;
        o.res_mode = 1;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let h = o.holder.unwrap();
        let g = player_gang(&s);
        let Some(m) = (0..3).find(|&m| res::count_vehicles(&s.world, g, m) > 0) else { return };
        let (has, pool) = (res::count_vehicles(&s.world, h, m), res::count_vehicles(&s.world, g, m));
        let right = centre(&o, Btn::Res(Res::Pic(0xF5 + 2 * m as u16))).expect("the pool picture");
        assert_eq!(drag(&mut o, &mut f, &art, &mut s, right, (200, 300)), Some(0x1C + m as u8));
        assert_eq!((res::count_vehicles(&s.world, h, m), res::count_vehicles(&s.world, g, m)), (has + 1, pool - 1));
        let left = centre(&o, Btn::Res(Res::Pic(0xE9 + 2 * m as u16))).expect("the holder's picture");
        assert_eq!(drag(&mut o, &mut f, &art, &mut s, left, right), Some(0x19 + m as u8));
        assert_eq!((res::count_vehicles(&s.world, h, m), res::count_vehicles(&s.world, g, m)), (has, pool));
    }
}
