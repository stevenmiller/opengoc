// SPDX-License-Identifier: GPL-3.0-or-later
//! The lawyer's job card (card mode `+0x3170` = 3, classes 0x19..0x1E; run 30 piece K, docs/systems/ui.md
//! "Lawyer page").
//!
//! - **Opening** (0x5E8D70, Orders panel zones 0x2D9..0x2DC, `+0x14D8`): Bribe Officials → class 0x19; Employ
//!   Police → 0x1A with the crime kind `+0x3924` = the first of the eleven whose state `+0x3928 + k` is not 2
//!   (pressed, 1); Go Straight → 0x1E (Resume crime) when the gang's `+0x4E8` is set, else 0x1B; Run for Office →
//!   0x1D (Withdraw from campaign) for a candidate gang (0x4BCCC0), else 0x1C. Then the placement on (0x5B1B60(1))
//!   and the card (0x5B1D70): the job card overlay of the Lieutenants page (member `+0x13E4`), Private / Repeat 2,
//!   Priority / Wait off, manpower 1 (0x5B6900 mode 3), row 1 `"%s" %s` of the lawyer, row 2 the class name
//!   (0x5AA9B0). Class 0x19: asks for a person (0x5B6FB0), Confirm 2, the clipboard as the picker (0x5BB0F0: the
//!   template `+0x3265` of 0x5BC170 = People tabs 0 / 1 (officials, police) and Buildings tab 3 (Municipal), narrowed
//!   by 0x50BD30 to the targets `+0x3384` and their tiles `+0x3068`, [`clipboard::TEMPLATE_BRIBE`]: target list 0xE
//!   of `Org_build_target_lists` 0x5AB500 and its grid (targets.rs: municipal buildings of subtype 0 / 1 / 7 and the
//!   officials of types 0x15 / 0x16 / 0x20 / 0x21 on them; run 36 G4); a row's person → `+0x3164`, row 3
//!   "%s %s", row 4 "With $%i" (its price vt `+0x64(player gang)`, `+0x3144`, 0x5B8920), Confirm 0. Class 0x1A:
//!   the kind's place grid (`+0x2F98 + 0x10 · k` → `+0x2E18`, map message 0x20000001 / 0x1000: the allowed-area
//!   overlay, layer 0x1000 colour 0xD6), the selectable grid `+0x2E08` on layer 1 (message 3 / 1) set everywhere
//!   (0x411F60), the selection `+0x2DF8` cleared and on layer 4 with select mode 3 (0x5B6DA0: message 0x409 / 4,
//!   asks for a territory, `+0x2DD4` = 1), then the Buildings clipboard (0x5BB370: template `+0x32D5` = People tab 1,
//!   Buildings tabs 0..4 and 6, narrowed to `+0x33BC` / `+0x30D8` = target list 0x15 and its grid (every building
//!   anchor of kind 1..10, people of type 0x11 / 0x12 on an anchor tile; run 36 G4);
//!   opened in Buildings, [`clipboard::TEMPLATE_POLICE_BUILDINGS`]; a building row marks and centres, 0x50F050). A
//!   map click toggles a block (`CityPlan_paint_area` 0x4ED4F0, [`Organiser::law_map_pick`]), anywhere on the map;
//!   0x5B7AD0: territory picked and Confirm 0 with a selection, else asks for a territory and Confirm 2. Class
//!   0x1C: row 4 "Cost $%i" (0x6C6C60, [`sim::order_issue::campaign_cost`]). Classes 0x1B / 0x1D / 0x1E: Confirm 0
//!   at once.
//! - **The eleven kinds of Employ Police** (0x5BB630): per kind (Bribe 0x29, Extort, Intimidate, Kidnap, Raid,
//!   Ambush, Assault, Bomb, Kill, Smash Up, Torch) the places of this week's plans of the gang's lieutenants
//!   (`+0x200` of each slot `+0x158`): extort's grid `+0x28`, intimidate's target tile (or its grid), ambush's
//!   block grid as tiles (0x5B0E10), the others their position `+0x14` (kidnap / assault / kill only when set),
//!   bribe the target's tile; each grid grown to whole buildings (0x688BA0 → tile vt `+0x70`); state 0 for a kind
//!   with a place, else 2. Drawn over the right page's map with the crime kinds' group `+0x13F4 + 0xEA` (0x471280
//!   with `+0x14E0` != −1); a kind (zones 0x2E7..) → 0x5BBAA0: its grid becomes the overlay `+0x2E18`, the
//!   selectable grid is set everywhere again, the selection stays.
//! - **Confirm** (0x5B9C00 mode 3): the head of 0x5B8DC0 ([`sim::order_issue::lawyer_head`]) to `Lawyer_job_add`
//!   0x760A70 ([`sim::order_issue::lawyer_give`]); an equal job already listed → the repeat box (the job is
//!   listed; Yes = `+0x3174` = 1 and Confirm again without a second add, No keeps the card). Then
//!   `Lawyer_jobs_check` 0x760880 ([`sim::order_issue::lawyer_check`]): negative → the job removed again (0x760BF0)
//!   and 0x5BBEE0(code, sex) (the speech sample, [`Organiser::give_voice`]), the card stays; else the badge
//!   `+0x3910` = 0x602FE0(total) (the lawyer's `+0x120`), and Go straight (type 0x27) ends the game: palette fade
//!   0x5D0030(5) (not ported, as the quit box's), game `+0x16D0` = 4, 0x667D10 = `HallOfFame_add` 0x667DA0 for every
//!   human gang (`GangIsAi` 0x46C4B0 == 0) = [`crate::hof::week_end`] with code 4; program state 10 sees `+0x16D0`
//!   and goes to state 11 (0x72xxxx main loop; here `s.game_over`, main.rs → the front-end switch); any other type closes the placement part (map marks off, 0x50B660) and shows the card in viewing mode on
//!   the new job (0x5B3440(handle, 0)).
//! - **Viewing mode** (0x5B3440 with `+0x3170` = 3 / page 8): the lawyer's job list `+0xF0` (count `+0xFC`; none
//!   closes the card), the index `+0x2E3C` = the job with the given handle (else clamped to the count), the card on
//!   **that** job (unlike the accountant's, which stays on the first order); Previous / Next step the index; Edit
//!   (0x5B5340 mode 3: `+0x2E44` = the job's handle `+0x50`, 0x5BA550 → 0x5BA630) removes the job (0x760BF0), runs
//!   the check again and opens a new card of the same class. The Orders button (zone 0x77) opens it too.

use super::accountant::AccBtn;
use super::clipboard;
use super::{Btn, Organiser};
use crate::gfx::{Art, Frame};
use crate::org_art;
use crate::org_rec::{self, BtnRec, Pair};
use crate::session::Session;
use formats::save::objects::BitGrid;
use sim::order_issue as oi;
use sim::plans::{self, flag};
use sim::world::{ObjData, ObjId, World};

/// The lawyer's job card.
#[derive(Debug, Clone)]
pub(super) struct LawCard {
    pub law: ObjId,
    /// Bribe Officials in placement (0x5B3054): the same grid and people as the clipboard filter.
    pub selection: Option<std::rc::Rc<super::cardsel::CardSel>>,
    /// `+0x2DD0` (0x19..0x1E).
    pub class: u8,
    /// `+0x3164` the picked person (bribe officials).
    pub target: Option<ObjId>,
    /// `+0x3144` the price (bribe) or the campaign cost (run for office).
    pub price: i32,
    /// `+0x2DD8` the selected tiles (employ police).
    pub tiles: BitGrid,
    /// Priority (`+0x2DB5`) / Wait (`+0x2DB8`) as order flag bits.
    pub flags: u16,
    /// The repeat box is up (`+0x3178`), the listed job's handle (`DAT_007C5E30`).
    pub asked: Option<u32>,
    pub msg: String,
    /// Viewing mode (`+0x2E34` = 0) on the job at this index.
    pub view: Option<usize>,
}

/// The officials Bribe officials handles (`Lawyer_bribe_officials` 0x75F940 phase 0).
#[cfg(test)]
pub const BRIBE_TYPES: [u8; 6] = [0x11, 0x12, 0x15, 0x16, 0x20, 0x21];

/// The order kinds of the eleven Employ Police kinds (`+0x3928 + k`, 0x5BB630).
pub const POLICE_KINDS: [u8; 11] = [0x29, 0x12, 0x13, 0x14, 0x15, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C];

/// Whether the cost panel `+0x3141` is shown on the lawyer's card: Bribe Officials (0x19) being placed with a person
/// picked (0x5B8920).
pub(super) fn law_cost_shown(c: &LawCard) -> bool {
    c.class == 0x19 && c.view.is_none() && c.target.is_some()
}

/// The card's category (the Orders group item pressed, 0x475570): 0x19 → 0, 0x1A → 1, 0x1B / 0x1E → 2, 0x1C /
/// 0x1D → 3.
pub fn class_cat(class: u8) -> Option<u8> {
    match class {
        0x19 => Some(0),
        0x1A => Some(1),
        0x1B | 0x1E => Some(2),
        0x1C | 0x1D => Some(3),
        _ => None,
    }
}

/// The tile at (x, y) and the tiles tile vt `+0x70(grid, x, y)` adds (the callers 0x5B85F0 / 0x6C9640 / 0x688440
/// set the tile itself first, 0x411E80): [`building_vt70`].
pub fn building_tiles(w: &World, x: i32, y: i32) -> Vec<(i32, i32)> {
    let mut v = vec![(x, y)];
    for t in building_vt70(w, x, y) {
        if !v.contains(&t) {
            v.push(t);
        }
    }
    v
}

/// Tile vt `+0x70(grid, x, y)` (0x528660, the same function in every building vtable; the base tile's 0x6204F0
/// does nothing), by the kind of the tile at (x, y), within its 5 × 5 block:
/// - 3 / 5 / 9: the anchor A = vt `+0x11C` (a linked part's `+0x6C`, the tile at in-block offset (`a`, `b`); 0 for
///   the others, then A = the tile itself), every tile of kind 3 / 5 / 9 whose vt `+0x11C` is A, and A's position;
/// - 6 / 8 / 10: every tile of the same kind;
/// - 7: every kind-7 tile when the building's tile count (0x528500: economics record `+0x40` of type `+0x9D0` +
///   charity type `+0x44`) is 9, else nothing;
/// - 1 / 2 / 4 (one-tile buildings) and the rest: nothing.
pub fn building_vt70(w: &World, x: i32, y: i32) -> Vec<(i32, i32)> {
    use super::clipboard::tile_ref;
    use formats::save::city::TileBody;
    let Some(t) = tile_ref(w, x, y) else { return vec![] };
    let (bx, by) = (x / 5 * 5, y / 5 * 5);
    let block = || (by..by + 5).flat_map(move |ty| (bx..bx + 5).map(move |tx| (tx, ty)));
    // vt +0x11C: TileKind3_linked_anchor 0x626DB0 (0) for kinds 3 / 5 / 9 with `a` == −1, 0x6B7A20 (`+0x6C`) for a
    // linked part (class 0x781260, kinds 3 / 9 with `a` != −1)
    let linked = |x: i32, y: i32| -> Option<(i32, i32)> {
        let t = tile_ref(w, x, y)?;
        ((t.kind == 3 || t.kind == 9) && t.a != -1 && (0..5).contains(&t.a) && (0..5).contains(&t.b)).then_some((x / 5 * 5 + t.a, y / 5 * 5 + t.b))
    };
    let same_kind = |k: u8| block().filter(|&(tx, ty)| tile_ref(w, tx, ty).is_some_and(|t| t.kind == k)).collect::<Vec<_>>();
    match t.kind {
        3 | 5 | 9 => {
            let a = linked(x, y).unwrap_or((x, y));
            let mut v: Vec<(i32, i32)> =
                block().filter(|&(tx, ty)| tile_ref(w, tx, ty).is_some_and(|t| matches!(t.kind, 3 | 5 | 9)) && linked(tx, ty) == Some(a)).collect();
            v.push(a);
            v
        }
        6 | 8 | 10 => same_kind(t.kind),
        7 => {
            let TileBody::Kind7 { v_44, .. } = &t.body else { return vec![] };
            let e = &w.game.economy;
            let size = e.group_first.get(5).and_then(|&f| e.businesses.get(f as usize + v_44[0] as usize)).map(|r| r.b_3c[4]);
            if size == Some(9) {
                same_kind(7)
            } else {
                vec![]
            }
        }
        _ => vec![],
    }
}

/// 0x688BA0: every set tile of the grid gets its building's tiles (tile vt `+0x70`).
pub fn grow_buildings(w: &World, g: &mut BitGrid) {
    let mut add = Vec::new();
    for y in 0..g.h as i32 {
        for x in 0..g.w as i32 {
            if plans::gbit(g, x, y) {
                add.extend(building_tiles(w, x, y));
            }
        }
    }
    for (x, y) in add {
        plans::gset(g, x, y);
    }
}

fn tiles_grid(w: &World) -> BitGrid {
    let c = &w.game.city;
    let bw = c.blocks_w as i32;
    let bh = (c.blocks.len() as i32) / bw.max(1);
    plans::galloc(bw * 5, bh * 5)
}

/// 0x5B0E10: a block grid as a tile grid: each set block's inner 3 × 3 tiles (`bx·5 + 1 .. bx·5 + 4`, the same in
/// y; the street ring of the block stays clear).
fn blocks_to_tiles(w: &World, b: &BitGrid) -> BitGrid {
    let mut g = tiles_grid(w);
    for y in 0..b.h as i32 {
        for x in 0..b.w as i32 {
            if plans::gbit(b, x, y) {
                for ty in y * 5 + 1..y * 5 + 4 {
                    for tx in x * 5 + 1..x * 5 + 4 {
                        plans::gset(&mut g, tx, ty);
                    }
                }
            }
        }
    }
    g
}

fn or_into(dst: &mut BitGrid, src: &BitGrid) {
    for y in 0..src.h as i32 {
        for x in 0..src.w as i32 {
            if plans::gbit(src, x, y) {
                plans::gset(dst, x, y);
            }
        }
    }
}

/// 0x5BB630: the eleven Employ Police place grids and their states (0 with a place, else 2).
pub fn police_kinds(w: &World, g: ObjId) -> (Vec<BitGrid>, [u8; 11]) {
    let mut grids: Vec<BitGrid> = (0..11).map(|_| tiles_grid(w)).collect();
    let mut st = [2u8; 11];
    for lt in super::reports::lt_slots(w, g) {
        let ObjData::T1F(f) = &w.obj(lt).data else { continue };
        for (k, p) in f.plans_a.iter().enumerate() {
            let h = &p.head;
            let target = sim::plans::world::plan_link(w, lt, "plans_a.head", k);
            let tpos = |t: Option<ObjId>| t.and_then(|t| w.obj(t).data.entity().map(|e| (i32::from(e.pos.x), i32::from(e.pos.y))));
            let (x, y) = (i32::from(h.pos_14.x), i32::from(h.pos_14.y));
            let Some(i) = POLICE_KINDS.iter().position(|&c| c == h.f_10) else { continue };
            match h.f_10 {
                0x12 => or_into(&mut grids[i], &h.grid_28),
                0x13 => match tpos(target) {
                    Some((tx, ty)) => plans::gset(&mut grids[i], tx, ty),
                    None => or_into(&mut grids[i], &h.grid_28),
                },
                0x17 => {
                    let t = blocks_to_tiles(w, &h.grid_28);
                    or_into(&mut grids[i], &t);
                }
                0x14 | 0x18 | 0x1A => {
                    if h.pos_14.x == -1 {
                        continue;
                    }
                    plans::gset(&mut grids[i], x, y);
                }
                0x15 | 0x19 | 0x1B | 0x1C => plans::gset(&mut grids[i], x, y),
                0x29 => match tpos(target) {
                    Some((tx, ty)) => plans::gset(&mut grids[i], tx, ty),
                    None => continue,
                },
                _ => continue,
            }
            st[i] = 0;
        }
    }
    for g in &mut grids {
        grow_buildings(w, g);
    }
    (grids, st)
}

/// The set tiles of a grid.
pub fn grid_tiles(g: &BitGrid) -> Vec<(i32, i32)> {
    let mut v = Vec::new();
    for y in 0..g.h as i32 {
        for x in 0..g.w as i32 {
            if plans::gbit(g, x, y) {
                v.push((x, y));
            }
        }
    }
    v
}

pub(super) fn person_sex_female(w: &World, p: ObjId) -> bool {
    w.obj(p).data.actor().and_then(|a| sim::new_game::sex_and_group(w.layout, a)).is_some_and(|(x, _)| x == 1)
}

/// Go straight in a multiplayer game (law_card.rs, retry.rs).
pub(super) const STRAIGHT_MP: &str = "Your gang goes straight. Your game ends; the computer runs the gang from next week.";

impl Organiser {
    /// An Orders category (zones 0x2D9..0x2DC, 0x5E8D70): the class, then the card (0x5B1B60(1) / 0x5B1D70).
    pub(super) fn law_cat(&mut self, s: &Session, c: u8) {
        let Some(law) = super::lawyer::lawyer(s) else { return };
        let w = &s.world;
        let me = s.player();
        let class = match c {
            0 => 0x19,
            1 => 0x1A,
            2 => {
                if sim::week::gang_data(w, me).lawyer_weeks != 0 {
                    0x1E
                } else {
                    0x1B
                }
            }
            3 => {
                let g = super::player_gang(s);
                if sim::election_week::load(w).gangs.contains(&Some(g)) {
                    0x1D
                } else {
                    0x1C
                }
            }
            _ => return,
        };
        if class == 0x1A {
            let (grids, st) = police_kinds(w, super::player_gang(s));
            self.law.police = grids;
            self.law.police_st = st;
            // `+0x3924` = the first kind not disabled (0 when all are), pressed
            self.law.crime = st.iter().position(|&x| x != 2).unwrap_or(0);
        }
        self.law_card_open(s, law, class);
    }

    /// 0x5B1D70 for a lawyer class.
    pub(super) fn law_card_open(&mut self, s: &Session, law: ObjId, class: u8) {
        let w = &s.world;
        let me = s.player();
        let mut c = LawCard { law, class, selection: None, target: None, price: 0, tiles: tiles_grid(w), flags: 0, asked: None, msg: String::new(), view: None };
        // the card class `+0x2DD0` (run 35 N2, for 0x5B9C00's bomb test)
        self.card_class = class;
        self.law.marks.clear();
        let was_open = self.clip.open;
        self.clip.open = false;
        match class {
            0x19 | 0x1A => {
                // 0x5BB0F0 (Bribe): the template `+0x3265` narrowed by 0x50BD30 to the targets `+0x3384` and their
                // tiles `+0x3068`; 0x5BB370 (Employ Police): the template `+0x32D5` narrowed to `+0x33BC` / `+0x30D8`.
                // Those are the target lists 0xE / 0x15 of `Org_build_target_lists` 0x5AB500 and their own grids
                // (job card part `+0x2DAC` + 0x2BC / 0x32C, tools/ghidra_scripts/EmuTargets.java), targets.rs.
                // Bribe opens in People, Employ Police in Buildings (0x507DC0 / 0x508FD0); nothing listed -> closed
                // (0x50ED00(0)).
                let n = if class == 0x19 { 0xE } else { 0x15 };
                let t = self.targets_for(s);
                if class == 0x19 {
                    c.selection = self.staff_selection(s, class);
                }
                let people: std::collections::HashSet<ObjId> = t.lists[n].iter().copied().collect();
                let grid: std::collections::HashSet<(i32, i32)> = super::targets::cells(&t.grids[n]).into_iter().collect();
                let (mask, mode) = if class == 0x19 { (&clipboard::TEMPLATE_BRIBE, 0) } else { (&clipboard::TEMPLATE_POLICE_BUILDINGS, 1) };
                self.clip_hold();
                self.clip.open_template(s, mask, Some(&people), Some(&grid), mode);
                if class == 0x19 && s.opts.bribe_detective {
                    // GL11: a detective's row says which case he works on
                    let cases = sim::tick::lawyer_orders::gang_case_detectives(w, me)
                        .into_iter()
                        .map(|(d, e)| (d, super::legal::crime_name(w, me, e)))
                        .collect();
                    self.clip.note_cases(&cases);
                }
                if self.clip.open {
                    self.acc.marks.clear();
                }
                // run 80 g (emulator, re/notes/r80g/item2b.txt / item2c.txt): an open clipboard goes to the picker's
                // lists (Bribe People, Employ Police Buildings), a closed one stays closed until the clipboard button
                // (0x5ED8F0: People first)
                self.clip.keep_closed(was_open);
                // No list entry: 0x5BB0F0 only closes the clipboard (0x50ED00(0)) and the card keeps its person prompt
                // row (0x5B6FB0); the original has no "No one to bribe" text (run 38 F).
            }
            0x1C => c.price = oi::campaign_cost(w, me),
            _ => {}
        }
        self.law.card = Some(c);
    }

    /// A lawyer order as the player gives it: the card of `class`, for a bribe a row of its clipboard, for
    /// Employ Police some tiles, then Confirm. Returns the card's message ("" when the job was taken).
    #[cfg(test)]
    pub(crate) fn stress_lawyer(&mut self, s: &mut Session, class: u8, pick: usize) -> Option<String> {
        let law = s.world.obj(super::player_gang(s)).child_list("t1b").first().copied()?;
        self.page = super::Page::Lawyer;
        self.rep.tab = None;
        self.law_card_open(s, law, class);
        if class == 0x19 {
            let people = self.clip.stress_people(0);
            let p = *people.get(pick % people.len().max(1))?;
            self.law_row_pick(s, p);
        }
        if let Some(c) = self.law.card.as_mut().filter(|c| c.class == 0x1A) {
            let (w, h) = (c.tiles.w as i32, c.tiles.h as i32);
            for k in 0..4 {
                sim::plans::gset(&mut c.tiles, (pick as i32 / (k + 1)) % w.max(1), (pick as i32 / (k + 7)) % h.max(1));
            }
        }
        self.law_confirm(s);
        if self.law.card.as_ref().is_some_and(|c| c.asked.is_some()) {
            self.law_confirm(s);
        }
        let msg = self.law.card.as_ref().map(|c| c.msg.clone()).unwrap_or_default();
        self.law_card_close();
        Some(msg)
    }

    /// A clipboard row's person on the lawyer page with the bribe card in placement (0x5B85F0: `+0x3164`, its
    /// price 0x5B8920). Returns whether the row was taken.
    pub(super) fn law_row_pick(&mut self, s: &Session, p: ObjId) -> bool {
        if self.page != super::Page::Lawyer {
            return false;
        }
        match self.law.card.as_mut() {
            Some(c) if c.class == 0x19 && c.view.is_none() => {
                let Some(sel) = c.selection.as_mut().map(std::rc::Rc::make_mut) else { return false };
                sel.set_person(s, Some(p));
                c.target = sel.person;
                c.price = sel.price;
                c.asked = None;
                c.msg.clear();
                true
            }
            _ => false,
        }
    }

    /// BUGS.md GL11: a clipboard row's detective who works on a case of the player's gang, clicked on the lawyer page
    /// while no lawyer card is open (no Legal Proceedings / Squealers / Employed Police tab): the Bribe Officials card
    /// opens (0x5B1D70 class 0x19, its picker) and takes him as its person, so the card shows his price and Confirm is
    /// ready. In the original a detective on the clipboard does nothing there. Returns whether the click was taken.
    pub(super) fn law_detective_pick(&mut self, s: &Session, p: ObjId) -> bool {
        if !s.opts.bribe_detective || self.page != super::Page::Lawyer || self.law.card.is_some() || self.rep.tab.is_some() {
            return false;
        }
        let me = s.player();
        let Some(law) = super::lawyer::lawyer(s) else { return false };
        if sim::tick::lawyer_orders::gang_case_of_detective(&s.world, p, me).is_none() {
            return false;
        }
        self.law_card_open(s, law, 0x19);
        self.law_row_pick(s, p)
    }

    /// The right page's map click with the Employ Police card in placement: the City Plan view's select mode 3
    /// (map message 0x409 of 0x5B6DA0, view `+0x1D8` = 3) runs `CityPlan_paint_area` 0x4ED4F0 over the blocks of the
    /// dragged rectangle (a click: its block). Per block: when one of its tiles is in both the selectable grid
    /// (layer 1, view `+0x1C0` = card `+0x2E08`, all set by 0x411F60 for this class) and the selection (layer 4,
    /// `+0x1B8` = card `+0x2DF8`), every selectable tile of the block is cleared (0x411EC0), else every selectable
    /// tile is toggled (0x412180); then message 0xE → 0x5B7AD0 (territory picked / pick a territory, Confirm).
    /// The kind's place grid is only the overlay (layer 0x1000), not a limit. Returns whether the click was taken.
    #[cfg(test)]
    pub(super) fn law_map_pick(&mut self, s: &Session, tx: i32, ty: i32) -> bool {
        self.law_map_paint(s, (tx, ty), (tx, ty))
    }

    /// [`Self::law_map_pick`] over the blocks of the rectangle between two tiles (the drag's press and release).
    pub(super) fn law_map_paint(&mut self, s: &Session, from: (i32, i32), to: (i32, i32)) -> bool {
        let Some(c) = self.law.card.as_mut().filter(|c| c.class == 0x1A && c.view.is_none()) else { return false };
        let (w, h) = (c.tiles.w as i32, c.tiles.h as i32);
        // the block rectangle, clamped to the map (0x4ED4F0)
        let (nbw, nbh) = (w / 5, h / 5);
        let clamp = |v: i32, n: i32| v.div_euclid(5).clamp(0, (n - 1).max(0));
        let (bx0, bx1) = (clamp(from.0.min(to.0), nbw), clamp(from.0.max(to.0), nbw));
        let (by0, by1) = (clamp(from.1.min(to.1), nbh), clamp(from.1.max(to.1), nbh));
        for bby in by0..=by1 {
            for bbx in bx0..=bx1 {
                let (bx, by) = (bbx * 5, bby * 5);
                let tiles = || (by..(by + 5).min(h)).flat_map(move |y| (bx..(bx + 5).min(w)).map(move |x| (x, y)));
                let any = tiles().any(|(x, y)| plans::gbit(&c.tiles, x, y));
                for (x, y) in tiles() {
                    if any || plans::gbit(&c.tiles, x, y) {
                        plans::gclear(&mut c.tiles, x, y);
                    } else {
                        plans::gset(&mut c.tiles, x, y);
                    }
                }
            }
        }
        c.msg.clear();
        let _ = s;
        true
    }

    /// The Employ Police card is in placement (the map is in select mode 3).
    pub(super) fn law_placing_police(&self) -> bool {
        self.law.card.as_ref().is_some_and(|c| c.class == 0x1A && c.view.is_none())
    }

    /// The lawyer's card is the organiser's job card on the page shown: the lawyer page, or a map spread reached
    /// from it by a map window's enlarge button (run 77 f). Right page 2's / 4's map button (0x5E5690 / 0x5E5C40
    /// zone 0xAC: `Organiser_set_pages(2, 2)` / `(4, 4)`) does not close the card (`+0x2DCC`), and 0x414BA0 only
    /// moves the open map window to the spread's rectangle (vt `+0x7C` / `+0x80`: its layers 1 / 4 / 0x1000 and
    /// select mode 3 stay); on the spread 0x46FAD0 draws the card (0x4735E0, the other pages' layout), the hit test
    /// 0x590940 and the press / release handlers 0x5B10E0 / 0x5B1600 (`Organiser_update` cases 2 / 4) run for it,
    /// and the windows' select mode 3 still paints (0x4ED4F0) / toggles (0x755FF0), message 0xE → 0x5B7AD0 on any
    /// page (`Organiser_on_message`).
    pub(super) fn law_card_shown(&self) -> bool {
        self.law.card.is_some() && (self.page == super::Page::Lawyer || (self.page == super::Page::Maps && self.prev_left == super::Page::Lawyer))
    }

    /// The Employ Police card in placement on the page shown ([`Self::law_card_shown`]): the map windows are in
    /// select mode 3.
    pub(super) fn law_police_map(&self) -> bool {
        self.law_card_shown() && self.law_placing_police()
    }

    /// The release of a press on a City Plan window (right page 2 `spread` = false, the City Plan spread true) with
    /// the Employ Police card in placement: `CityPlan_paint_area` 0x4ED4F0 over the blocks from the press's
    /// (`anchor`) to the release's (fx, fy), frame pixels ([`Self::law_map_paint`]). Returns whether the card took
    /// the click.
    pub(super) fn law_plan_click(&mut self, s: &Session, fx: i32, fy: i32, anchor: Option<(i32, i32)>, spread: bool) -> bool {
        if !self.law_police_map() {
            return false;
        }
        let (ax, ay) = anchor.unwrap_or((fx, fy));
        if let Some(v) = self.pick_view(spread) {
            if let (Some(a), Some(b)) = (v.drag_anchor(ax, ay), v.drag_block(fx, fy)) {
                self.law_map_paint(s, (a.0 * 5, a.1 * 5), (b.0 * 5, b.1 * 5));
            }
        }
        true
    }

    /// An Employ Police kind (zones 0x2E7..0x2F1 with class 0x1A, 0x5BBAA0): its place grid `+0x2F98 + 0x10 k` is
    /// copied to `+0x2E18` and shown (map message 0x20000001 / 0x1000: the overlay layer), the selectable grid
    /// `+0x2E08` set everywhere again (0x411F60); the selection stays.
    pub(super) fn law_police_kind(&mut self, k: usize) {
        if self.law.police_st.get(k) == Some(&2) {
            return;
        }
        self.law.crime = k;
    }

    /// The card's buttons (the job card records of the accountant's card, [`AccBtn`]) on the lawyer page.
    pub(super) fn law_card_btn(&mut self, s: &mut Session, b: AccBtn) {
        if self.law.card.as_ref().is_some_and(|c| c.asked.is_some()) && !matches!(b, AccBtn::BoxYes | AccBtn::BoxNo) {
            return;
        }
        match b {
            AccBtn::BoxYes => self.law_confirm(s),
            AccBtn::BoxNo => {
                if let Some(c) = &mut self.law.card {
                    c.asked = None;
                }
            }
            // 0xBB: 0x5B1B60(0)
            AccBtn::CardCancel => self.law_card_close(),
            AccBtn::CardOption(bit) => {
                if let Some(c) = &mut self.law.card {
                    c.flags ^= bit;
                }
            }
            AccBtn::CardPick => {
                if let Some((law, class)) = self.law.card.as_ref().map(|c| (c.law, c.class)) {
                    if class == 0x19 {
                        let keep = self.law.card.clone();
                        self.law_card_open(s, law, class);
                        if let (Some(c), Some(k)) = (self.law.card.as_mut(), keep) {
                            c.flags = k.flags;
                        }
                    }
                }
            }
            AccBtn::CardConfirm => self.law_confirm(s),
            AccBtn::CardView(d) => {
                if self.law.card.as_ref().is_some_and(|c| c.view.is_some()) {
                    self.law_view(s, None, (self.card_index as i32 + d).max(0) as usize);
                }
            }
            AccBtn::CardEdit => self.law_edit(s),
            _ => {}
        }
    }

    /// 0x5B1B60(0): the placement off, the card and the clipboard closed, the marks gone.
    pub(super) fn law_card_close(&mut self) {
        if self.law.card.take().is_some() {
            self.clip.open = false;
            self.law.marks.clear();
        }
    }

    fn law_confirm(&mut self, s: &mut Session) {
        let Some(mut c) = self.law.card.clone() else { return };
        if c.view.is_some() {
            return;
        }
        let ready = match c.class {
            0x19 => c.target.is_some(),
            0x1A => c.tiles.data.iter().any(|&b| b != 0),
            _ => true,
        };
        if !ready {
            return;
        }
        let gi = s.player();
        let handle = match c.asked.take() {
            // the box's Yes (0x5BC030): `+0x3174` = 1, no second add
            Some(h) => {
                crate::organiser::net(crate::multiplayer::commands::Org::StaffYes { staff: c.law.0, law: true, handle: h, entry: None });
                h
            }
            None => {
                let mut head = s.with_serial(|w, n| oi::lawyer_head(w, c.class, c.price, Some(&c.tiles), c.flags, n));
                let r = s.with_serial(|w, n| oi::lawyer_give(w, c.law, &mut head, c.target.filter(|_| c.class == 0x19), n));
                let (law, class, price, flags) = (c.law.0, c.class, c.price, c.flags);
                let (tiles, target) = (Some((c.tiles.w, c.tiles.h, c.tiles.data.to_vec())), c.target.map(|t| t.0));
                if r.duplicate {
                    // the job is queued all the same; the box's Yes runs the check (`StaffYes`)
                    crate::organiser::net(crate::multiplayer::commands::Org::LawyerAdd { law, class, price, tiles, flags, target });
                    c.asked = Some(r.handle);
                    self.law.card = Some(c);
                    return;
                }
                crate::organiser::net(crate::multiplayer::commands::Org::Lawyer { law, class, price, tiles, flags, target });
                r.handle
            }
        };
        let code = oi::lawyer_check_player(&mut s.world, gi, c.law);
        if code < 0 {
            oi::lawyer_job_remove(&mut s.world, c.law, handle);
            let female = person_sex_female(&s.world, c.law);
            if let Some(n) = super::jobcard::give_sample(code) {
                self.voice = Some((n, female));
            }
            c.msg = match code {
                -1 => "Not enough time.",
                -7 => "Not enough money.",
                -8 => "Not enough land.",
                -11 => "Crimes pending.",
                _ => "The lawyer cannot do that.",
            }
            .into();
            self.law.card = Some(c);
            return;
        }
        if oi::lawyer_type(c.class) == 0x27 && crate::multiplayer::commands::capturing() {
            // a multiplayer game: this player's game ends and the computer takes the gang over from the next week
            // (multiplayer.rs `Driver::go_straight`); the other player plays on
            self.law.card = None;
            self.msg = STRAIGHT_MP.into();
            return;
        }
        if oi::lawyer_type(c.class) == 0x27 {
            // Go straight: game `+0x16D0` = 4 and 0x667D10 (`HallOfFame_add` for every human gang); state 10 → 11
            s.game_over = crate::gameover::week_end(&mut s.world, Some(4), &mut s.hof_rank);
            self.law.card = None;
            self.msg = "Your gang goes straight.".into();
            return;
        }
        self.clip.open = false;
        self.acc.marks.clear();
        self.law.card = Some(c);
        self.msg = "Lawyer order given.".into();
        self.law_view(s, Some(handle), self.card_index);
    }

    /// 0x5B3440(handle, 0) on the lawyer page: the card in viewing mode on the job at `+0x2E3C` (the job with
    /// `handle` when given); no job closes the card.
    pub(super) fn law_view(&mut self, s: &Session, handle: Option<u32>, i: usize) {
        let Some(law) = super::lawyer::lawyer(s) else { return };
        let jobs = oi::lawyer_jobs(&s.world, law);
        if jobs.is_empty() {
            self.law_card_close();
            return;
        }
        let mut i = i.min(jobs.len() - 1);
        if let Some(h) = handle {
            if let Some(k) = jobs.iter().position(|j| j.handle == h) {
                i = k;
            }
        }
        self.card_index = i;
        let j = &jobs[i];
        let class = super::reports::card_class(j.kind);
        let tiles = if j.kind == 0x26 { blocks_to_tiles(&s.world, &j.grid) } else { tiles_grid(&s.world) };
        self.law.marks = match j.kind {
            0x26 => grid_tiles(&tiles),
            0x29 => j.target.and_then(|t| s.world.obj(t).data.entity().map(|e| vec![(i32::from(e.pos.x), i32::from(e.pos.y))])).unwrap_or_default(),
            _ => vec![],
        };
        self.law.card = Some(LawCard {
            law,
            class,
            selection: None,
            target: j.target,
            price: j.money,
            tiles,
            flags: j.flags & (flag::PRIORITY | flag::WAIT),
            asked: None,
            msg: String::new(),
            view: Some(i),
        });
    }

    /// Edit Order (0x5B5340 mode 3 → 0x5BA630): the shown job removed (0x760BF0), the check run again, a new card
    /// of its class.
    pub(super) fn law_edit(&mut self, s: &mut Session) {
        let Some(c) = self.law.card.clone() else { return };
        let Some(i) = c.view else { return };
        let jobs = oi::lawyer_jobs(&s.world, c.law);
        crate::organiser::net(crate::multiplayer::commands::Org::LawyerEdit { law: c.law.0, job: i as u16 });
        if let Some(j) = jobs.get(i) {
            oi::lawyer_job_remove(&mut s.world, c.law, j.handle);
        }
        let gi = s.player();
        let _ = oi::lawyer_check_player(&mut s.world, gi, c.law);
        if c.class == 0x1A {
            let (grids, st) = police_kinds(&s.world, super::player_gang(s));
            self.law.police = grids;
            self.law.police_st = st;
        }
        self.law_card_open(s, c.law, c.class);
    }

    /// The card's rows (0x5B6900 mode 3, 0x5B1D70, 0x5B8920). Row 4 "With $%i" is written only for a non-zero
    /// price (0x5B8920; the vt `+0x64` prices of the listed officials have a positive base).
    pub(super) fn law_card_rows(&self, w: &World, c: &LawCard) -> [String; 4] {
        let name = crate::names::parts(w, c.law).map(|(_, n, l)| format!("\"{n}\" {l}")).unwrap_or_default();
        let mut r = [name, super::reports::class_name(c.class).to_string(), String::new(), String::new()];
        match c.class {
            0x19 => match c.target {
                Some(t) => {
                    r[2] = crate::names::person(w, t).unwrap_or_default();
                    if c.price != 0 {
                        r[3] = format!("With ${}", c.price);
                    }
                }
                None => r[2] = formats::tables::ui_text::exe(0x7A4078).into(),
            },
            // 0x5B6DA0 / 0x5B7AD0 (0x4125F0: the selection empty)
            0x1A if c.view.is_none() => r[2] = if c.tiles.data.iter().any(|&b| b != 0) { formats::tables::ui_text::exe(0x7A417C) } else { formats::tables::ui_text::exe(0x7A4014) }.into(),
            0x1C => r[3] = format!("Cost ${}", c.price),
            _ => {}
        }
        r
    }

    /// The cost panel `+0x3141` of the Bribe Officials card once a person is picked (0x5B85F0 → 0x5B8920 sets it for
    /// card class 0x19 as for the lieutenants' Bribe 0xD; `Org_draw_common_left` 0x471280 draws it after the right
    /// page, which on the lawyer page is 0x475DA0 or the map, never page 10). Run 47 J, code-read.
    pub(super) fn law_cost_panel(&mut self, f: &mut Frame, s: &Session) {
        let Some(price) = self.law.card.as_ref().filter(|c| law_cost_shown(c)).map(|c| c.price) else { return };
        self.cost_panel_draw(f, s, price);
    }

    /// The lawyer's job card over the left page (0x4735E0 with a class 0x19..0x1E card). `spread`: on a map spread
    /// (left page 2 / 4) in the other pages' layout ([`super::jobcard::other_recs`], the card at (76, 76) over the
    /// map, no clip); there the target row is not a pick (the clipboard's handlers 0x50E940 / 0x50E330 do not run on
    /// the spreads, `Organiser_update`).
    pub(super) fn law_card_draw(&mut self, f: &mut Frame, art: &Art, s: &Session, spread: bool) {
        let card_index = self.card_index;
        let recs = if spread { super::jobcard::other_recs() } else { super::jobcard::recs() };
        let (Some(oa), Some(r)) = (org_art::get(), recs) else { return };
        let Some(c) = self.law.card.clone() else { return };
        let (ox, oy) = (self.ox, self.oy);
        let w = &s.world;
        let bg = org_rec::draw_spr(f, oa, r.bg, 0, ox, oy);
        // run 77 g: on the spread only what 0x590940 tests is a button: not the card's sprite `+0x10A` (a press there
        // reaches the map window behind the organiser), in viewing mode only Edit / Next / Previous
        // run 77 h: the background, the target row and a viewed card's options are no zones of 0x590940 (Legacy)
        let port_zones = self.card_port_zones(spread);
        if port_zones {
            self.buttons.push((bg.0, bg.1, bg.2, bg.3, Btn::Acc(AccBtn::Card)));
        }
        let btn = |me: &mut Self, f: &mut Frame, b: Pair<BtnRec>, state: u8, what: AccBtn| {
            let bx = org_rec::draw_btn_b4(f, oa, b, state, ox, oy);
            if state != 2 && (port_zones || what != AccBtn::Card) {
                me.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Acc(what)));
            }
        };
        if let Some(i) = c.view.map(|_| card_index) {
            let n = oi::lawyer_jobs(w, c.law).len();
            btn(self, f, r.edit, 0, AccBtn::CardEdit);
            btn(self, f, r.priority, u8::from(c.flags & flag::PRIORITY != 0), AccBtn::Card);
            btn(self, f, r.repeat, 2, AccBtn::Card);
            btn(self, f, r.wait, u8::from(c.flags & flag::WAIT != 0), AccBtn::Card);
            btn(self, f, r.next, if i + 1 >= n { 2 } else { 0 }, AccBtn::CardView(1));
            btn(self, f, r.prev, if i == 0 { 2 } else { 0 }, AccBtn::CardView(-1));
        } else {
            let ready = match c.class {
                0x19 => c.target.is_some(),
                0x1A => c.tiles.data.iter().any(|&b| b != 0),
                _ => true,
            };
            btn(self, f, r.cancel, 0, AccBtn::CardCancel);
            btn(self, f, r.priority, u8::from(c.flags & flag::PRIORITY != 0), AccBtn::CardOption(flag::PRIORITY));
            btn(self, f, r.repeat, 2, AccBtn::Card);
            btn(self, f, r.wait, u8::from(c.flags & flag::WAIT != 0), AccBtn::CardOption(flag::WAIT));
            btn(self, f, r.confirm, if ready { 0 } else { 2 }, AccBtn::CardConfirm);
        }
        let mb = org_rec::draw_spr(f, oa, r.manpower, 0, ox, oy);
        if c.view.is_none() || port_zones {
            self.buttons.push((mb.0, mb.1, mb.2, mb.3, Btn::Acc(AccBtn::Card)));
        }
        let rows = self.law_card_rows(w, &c);
        let prev = art.ink.get();
        if self.skill_tips { crate::order_skills::Topic::Order(oi::lawyer_type(c.class)).label(f, r.rows[1], ox, oy); }
        for (i, (rec, t)) in r.rows.iter().zip(rows).enumerate() {
            art.ink.set(Some(oa.ink(rec.r800.ink[0].0)));
            let (x, y) = rec.at(f, ox, oy);
            f.text(art, x, y, &t);
            if i == 2 && c.view.is_none() && c.class == 0x19 && port_zones {
                let (rw, rh) = if f.small { (rec.r640.w, rec.r640.h) } else { (rec.r800.w, rec.r800.h) };
                self.buttons.push((x, y, rw, rh, Btn::Acc(AccBtn::CardPick)));
            }
        }
        art.ink.set(prev);
        if let Some(cl) = r.clip {
            org_rec::draw_spr(f, oa, cl, 0, ox, oy);
        }
        if c.asked.is_some() {
            self.again_box(f, art);
        }
        // No text answer on the card (owner play-test 2026-12-21, as the job card, run 50 f4): `c.msg` stays for the
        // tests; the refusal codes are answered by the lawyer's voice (`give_sample`, [`Organiser::voice`]), kept.
    }

    /// The Employ Police selection `+0x2DF8` (layer 4 of the right page's map).
    pub(super) fn law_card_marks(&self) -> Vec<(i32, i32)> {
        match &self.law.card {
            Some(c) if c.view.is_none() && c.class == 0x1A => grid_tiles(&c.tiles),
            _ => vec![],
        }
    }

    /// The map layers of the Employ Police card in placement (0x5B1D70 class 0x1A, 0x5B6DA0, 0x5BBAA0): layer 1 the
    /// selectable grid `+0x2E08` (every tile), layer 4 the selection `+0x2DF8`, layer 0x1000 the chosen kind's place
    /// grid `+0x2E18` (the allowed-area overlay).
    pub(super) fn law_card_layers(&self) -> crate::plan::Layers {
        match &self.law.card {
            Some(c) if c.view.is_none() && c.class == 0x1A => crate::plan::Layers {
                l1_all: true,
                l4: self.law_card_marks(),
                l1000: self.law.police.get(self.law.crime).map(grid_tiles).unwrap_or_default(),
                ..Default::default()
            },
            _ => crate::plan::Layers::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::organiser::lawyer::LawBtn;
    use crate::organiser::Page;

    fn setup() -> Option<(Art, Session)> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        if !g.has_executable() {
            return None;
        }
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        Some((Art::load(&g).ok()?, crate::testdata::session(&g, "Week 25.011")?))
    }

    fn find(o: &Organiser, b: Btn) -> Option<(i32, i32)> {
        o.buttons.iter().rev().find(|x| x.4 == b).map(|&(x, y, w, h, _)| (x + w / 2, y + h / 2))
    }

    fn draw(o: &mut Organiser, art: &Art, s: &Session, f: &mut Frame, name: &str) {
        o.draw(f, art, s);
        let _ = std::fs::write(std::env::temp_dir().join(format!("lawcard_{name}.png")), platform::png::encode(&f.px, 800, 600));
    }

    fn press(o: &mut Organiser, s: &mut Session, b: Btn) {
        let (x, y) = find(o, b).unwrap_or_else(|| panic!("{b:?} not drawn"));
        o.click(s, x, y);
        o.release(s, x, y);
    }

    /// Week 25: the Bribe officials picker (0x5BB0F0) holds exactly the people of target list 0xE and the buildings
    /// on its grid; the Employ Police picker (0x5BB370) the people of list 0x15 and the buildings on its grid.
    #[test]
    fn law_pickers_narrowed_week25() {
        let Some((_, s)) = setup() else { return };
        let Some(law) = super::super::lawyer::lawyer(&s) else { return };
        let t = super::super::targets::TargetLists::build(&s.world, s.player());
        for (class, n) in [(0x19u8, 0xEusize), (0x1A, 0x15)] {
            let mut o = Organiser::new();
            o.page = Page::Lawyer;
            // run 80 g: with the clipboard open the picker shows its lists (closed, it waits for the button)
            o.clip.open = true;
            o.law_card_open(&s, law, class);
            assert!(o.clip.open, "class {class:#x}");
            assert_eq!(o.clip.mode, if class == 0x19 { 0 } else { 1 });
            let (mut np, mut nb) = (0, 0);
            for m in 0..2 {
                for tg in o.clip.targets_of(m) {
                    match tg {
                        oi::Target::Person(p) => {
                            np += 1;
                            assert!(t.lists[n].contains(&p), "class {class:#x}: {p:?} not in list {n:#x}");
                        }
                        oi::Target::Building { x, y, .. } => {
                            nb += 1;
                            assert!(sim::plans::gbit(&t.grids[n], i32::from(x), i32::from(y)), "class {class:#x}: ({x}, {y})");
                        }
                        oi::Target::Block { .. } => panic!("block row"),
                    }
                }
            }
            assert!(np + nb > 0, "class {class:#x}");
            if class == 0x19 {
                assert!(np > 0 && t.lists[n].iter().all(|&p| BRIBE_TYPES.contains(&s.world.obj(p).class.type_id().unwrap_or(0))));
            } else {
                assert!(nb > 0);
            }
        }
    }

    /// Tile vt `+0x70` (0x528660) on every tile of Week 25: one-tile kinds 1 / 2 / 4 add nothing; kinds 6 / 8 / 10
    /// their block's tiles of the same kind; kinds 3 / 5 / 9 the anchor and its linked parts (the same set from
    /// every tile of the building); kind 7 all or nothing.
    #[test]
    fn building_vt70_week25() {
        let Some((_, s)) = setup() else { return };
        let w = &s.world;
        let c = &w.game.city;
        let kind = |x: i32, y: i32| super::super::clipboard::tile_kind(w, x, y);
        let mut seen = [0usize; 11];
        for y in 0..c.blocks_h as i32 * 5 {
            for x in 0..c.blocks_w as i32 * 5 {
                let Some(k) = kind(x, y) else { continue };
                let v = building_vt70(w, x, y);
                match k {
                    1 | 2 | 4 => assert!(v.is_empty()),
                    6 | 8 | 10 => {
                        assert!(v.contains(&(x, y)) && v.iter().all(|&(a, b)| kind(a, b) == Some(k) && a / 5 == x / 5 && b / 5 == y / 5));
                    }
                    3 | 5 | 9 => {
                        assert!(v.contains(&(x, y)), "({x}, {y}) kind {k}: {v:?}");
                        let mut a = v.clone();
                        a.sort_unstable();
                        for &(tx, ty) in &v {
                            let mut b = building_vt70(w, tx, ty);
                            b.sort_unstable();
                            assert_eq!(a, b, "the same building from ({tx}, {ty})");
                        }
                    }
                    7 => assert!(v.is_empty() || v.iter().all(|&(a, b)| kind(a, b) == Some(7))),
                    _ => assert!(v.is_empty()),
                }
                if usize::from(k) < seen.len() {
                    seen[usize::from(k)] = seen[usize::from(k)].max(v.len());
                }
            }
        }
        eprintln!("largest vt70 set by kind: {seen:?}");
        assert!(seen[3] > 1, "a multi-tile kind-3 building");
    }

    #[test]
    fn classes_and_cats() {
        assert_eq!(oi::lawyer_type(0x19), 0x29);
        assert_eq!(oi::lawyer_type(0x1E), 0x2A);
        assert_eq!(class_cat(0x1D), Some(3));
        assert_eq!(class_cat(0x1E), Some(2));
        for &(c, t) in &oi::LAWYER_CLASSES {
            assert_eq!(super::super::reports::card_class(t), c);
        }
    }

    /// Week 25 (the lawyer's bribe job removed first): Orders → Bribe Officials opens the card with the officials'
    /// picker; a row picks the target and its price ("With $%i"); Confirm lists the job (type 0x29, money = price)
    /// and shows the viewing card on it; Edit removes it and opens a new card; the same job twice asks "do it
    /// again?" (listed already), Yes runs the check: two week-long jobs (crime.txt order time 12000 each) are too
    /// much (−1): the second is removed again with the NotEnoughTime sample, the card stays; Run for Office shows
    /// the campaign cost; Employ Police's kinds and map pick; Cancel closes. Writes `lawcard_*.png`.
    #[test]
    fn lawyer_job_card() {
        let Some((art, mut s)) = setup() else { return };
        let Some(law) = super::super::lawyer::lawyer(&s) else { return };
        if super::super::lawyer::page_recs().is_none() || super::super::jobcard::recs().is_none() {
            return;
        }
        for j in oi::lawyer_jobs(&s.world, law) {
            oi::lawyer_job_remove(&mut s.world, law, j.handle);
        }
        let me = s.player();
        sim::week::gang_data_mut(&mut s.world, me).cash = 10_000_000;
        let mut o = Organiser::new();
        o.page = Page::Lawyer;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Law(LawBtn::Orders));
        assert!(o.law.card.is_none(), "no jobs: no viewing card");
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Law(LawBtn::Cat(0)));
        assert!(o.law.card.as_ref().is_some_and(|c| c.class == 0x19 && c.target.is_none()));
        // run 80 g: the picker leaves the clipboard closed; the clipboard button opens its lists (People first)
        assert!(!o.clip.open && o.clip.card_pending);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Clip(super::super::clipboard::ClipBtn::Open));
        assert!(o.clip.open, "the officials' picker");
        // template `+0x3265`: People tabs 0 / 1 only (Buildings: Municipal, with a target's tile)
        assert!(o.clip.mode == 0 && o.clip.tab_states()[2..].iter().all(|&x| x == 2), "{:?}", o.clip.tab_states());
        draw(&mut o, &art, &s, &mut f, "bribe");
        assert!(find(&o, Btn::Acc(AccBtn::CardConfirm)).is_none());
        assert!(!o.buttons.iter().any(|b| matches!(b.4, Btn::Biz(super::super::bizcard::BizBtn::PanelBg))));
        let row = o.buttons.iter().rev().find_map(|x| matches!(x.4, Btn::Clip(super::super::clipboard::ClipBtn::Row(_))).then_some(x.4)).expect("a row");
        press(&mut o, &mut s, row);
        let c = o.law.card.clone().unwrap();
        let t = c.target.expect("picked");
        assert!(BRIBE_TYPES.contains(&s.world.obj(t).class.type_id().unwrap()));
        assert_eq!(c.price, oi::bribe_price(&s.world, t, me as u8));
        assert!(o.law_card_rows(&s.world, &c)[3].starts_with("With $"));
        draw(&mut o, &art, &s, &mut f, "bribe_picked");
        // run 47 J: the cost panel `+0x3141` (0x5B8920) with the picked person
        assert!(law_cost_shown(&c));
        assert!(o.buttons.iter().any(|b| matches!(b.4, Btn::Biz(super::super::bizcard::BizBtn::PanelBg))));
        press(&mut o, &mut s, Btn::Acc(AccBtn::CardConfirm));
        let jobs = oi::lawyer_jobs(&s.world, law);
        assert_eq!(jobs.len(), 1, "{:?}", o.law.card.as_ref().map(|c| &c.msg));
        let j = &jobs[0];
        assert_eq!((j.kind, j.target, j.money), (0x29, Some(t), c.price));
        assert!(o.law.card.as_ref().is_some_and(|c| c.view == Some(0)));
        assert!(!o.clip.open);
        // the badge `+0x3910` is the rank of `+0x120` = the check's total (12000 → 12)
        assert_eq!(o.law_badge(&s), 12);
        draw(&mut o, &art, &s, &mut f, "view");
        // Edit: the job removed, a new bribe card
        press(&mut o, &mut s, Btn::Acc(AccBtn::CardEdit));
        assert!(oi::lawyer_jobs(&s.world, law).is_empty());
        assert!(o.law.card.as_ref().is_some_and(|c| c.view.is_none() && c.class == 0x19));
        o.law_row_pick(&s, t);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Acc(AccBtn::CardConfirm));
        assert_eq!(oi::lawyer_jobs(&s.world, law).len(), 1);
        // again: the box (listed already), Yes runs the check: too much time, removed, the sample
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Law(LawBtn::Cat(0)));
        o.law_row_pick(&s, t);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Acc(AccBtn::CardConfirm));
        assert!(o.law.card.as_ref().is_some_and(|c| c.asked.is_some()));
        assert_eq!(oi::lawyer_jobs(&s.world, law).len(), 2);
        draw(&mut o, &art, &s, &mut f, "again");
        assert!(o.box_up());
        press(&mut o, &mut s, Btn::Acc(AccBtn::BoxYes));
        assert_eq!(oi::lawyer_jobs(&s.world, law).len(), 1);
        assert!(o.law.card.as_ref().is_some_and(|c| c.view.is_none() && c.asked.is_none() && c.msg == "Not enough time."));
        assert_eq!(o.voice.map(|v| v.0), Some("NotEnoughTime"));
        draw(&mut o, &art, &s, &mut f, "refused");
        press(&mut o, &mut s, Btn::Acc(AccBtn::CardCancel));
        assert!(o.law.card.is_none() && !o.clip.open);
        // Run for Office: Launch / Withdraw, the cost row
        o.draw(&mut f, &art, &s);
        if find(&o, Btn::Law(LawBtn::Cat(3))).is_some() {
            press(&mut o, &mut s, Btn::Law(LawBtn::Cat(3)));
            let c = o.law.card.clone().unwrap();
            assert!(matches!(c.class, 0x1C | 0x1D));
            if c.class == 0x1C {
                assert_eq!(c.price, oi::campaign_cost(&s.world, me));
                assert!(o.law_card_rows(&s.world, &c)[3].starts_with("Cost $"));
            }
            draw(&mut o, &art, &s, &mut f, "run");
            press(&mut o, &mut s, Btn::Acc(AccBtn::CardCancel));
        }
        // Employ Police (the bribe job removed): the kinds over the map, a map pick selects a block of the kind's
        // places, Confirm lists type 0x26 with that block
        for j in oi::lawyer_jobs(&s.world, law) {
            oi::lawyer_job_remove(&mut s.world, law, j.handle);
        }
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Law(LawBtn::Cat(1)));
        assert!(o.law.card.as_ref().is_some_and(|c| c.class == 0x1A));
        // run 80 g (emulator): the closed clipboard stays closed; its button opens it in People (0x5ED8F0, tab 1)
        assert!(!o.clip.open && o.clip.card_pending);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Clip(super::super::clipboard::ClipBtn::Open));
        assert!(o.clip.open && o.clip.mode == 0 && o.clip.tab == 1, "People, the police tab");
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Clip(super::super::clipboard::ClipBtn::Mode(1)));
        // 0x5BB370: the Buildings clipboard (template `+0x32D5`: no Illegal tab, People only the police tab)
        assert!(o.clip.open && o.clip.mode == 1, "the Buildings clipboard");
        assert_eq!(o.clip.tab_states()[5], 2, "no Illegal tab");
        assert_eq!(o.law_card_rows(&s.world, o.law.card.as_ref().unwrap())[2], formats::tables::ui_text::exe(0x7A4014));
        draw(&mut o, &art, &s, &mut f, "police");
        // the whole map is selectable (layer 1 all set): a block far from every place toggles on and off
        let far = (0..s.world.game.city.blocks_w as i32 * 5).step_by(5).map(|x| (x, 0)).find(|&(x, y)| o.law.police.iter().all(|g| !sim::plans::gbit(g, x, y)));
        if let Some((x, y)) = far {
            assert!(o.law_map_pick(&s, x + 2, y + 1));
            assert!(sim::plans::gbit(&o.law.card.as_ref().unwrap().tiles, x + 4, y + 4));
            assert_eq!(o.law_card_rows(&s.world, o.law.card.as_ref().unwrap())[2], formats::tables::ui_text::exe(0x7A417C));
            assert!(o.law_map_pick(&s, x, y));
            assert!(o.law_card_marks().is_empty());
        }
        if let Some(k) = o.law.police_st.iter().position(|&x| x == 0) {
            o.law_police_kind(k);
            let (tx, ty) = grid_tiles(&o.law.police[k])[0];
            assert!(o.law_map_pick(&s, tx, ty));
            assert!(!o.law_card_marks().is_empty());
            // the kind's places are the 0x1000 overlay; a kind change keeps the selection (0x5BBAA0)
            let l = o.law_card_layers();
            assert!(l.l1_all && !l.l4.is_empty() && l.l1000.contains(&(tx, ty)));
            o.law_police_kind(k);
            assert!(!o.law_card_marks().is_empty());
            draw(&mut o, &art, &s, &mut f, "police_sel");
            press(&mut o, &mut s, Btn::Acc(AccBtn::CardConfirm));
            let jobs = oi::lawyer_jobs(&s.world, law);
            assert_eq!(jobs.len(), 1);
            assert_eq!(jobs[0].kind, 0x26);
            assert!(sim::plans::gbit(&jobs[0].grid, tx / 5, ty / 5));
            assert!(o.law.card.as_ref().is_some_and(|c| c.view == Some(0)));
            assert!(!o.law.marks.is_empty(), "the viewed job's blocks are marked");
        }
    }

    /// Week 25: the lawyer page's tabs Legal Proceedings (the card on the list's head, Next steps, a trial node's
    /// sub-panel), Crimes (the card's marks), and the pay editor (zone 0x6A opens with his wage paid, Increase
    /// steps the offer, other page buttons keep it, zone 0x6A again sets the wage). Writes `lawcard_legal.png`,
    /// `lawcard_pay.png`.
    #[test]
    fn legal_crimes_pay() {
        let Some((art, mut s)) = setup() else { return };
        let Some(law) = super::super::lawyer::lawyer(&s) else { return };
        if super::super::lawyer::page_recs().is_none() {
            return;
        }
        // the shipped saves have no court case: one is made for the first legal node's event (a trial node, the
        // sub-panel with its perpetrators), state 3 / verdict 2 (guilty)
        let first = super::super::legal::legal_list(&s.world, s.player()).first().map(|n| n.event);
        if let Some(e) = first {
            let ObjData::CrimeEvent(d) = &s.world.obj(e).data else { unreachable!() };
            let (id, police) = (d.event_id, d.owner == 0);
            s.world.game.chunk16.push(formats::save::misc::Chunk16Entry { b: [3, 4, u8::from(police), 2], b8: 0, v4: id });
        }
        let mut o = Organiser::new();
        o.page = Page::Lawyer;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let list = super::super::legal::legal_list(&s.world, s.player());
        assert_eq!(o.law.states[4] == 0, !list.is_empty());
        if first.is_some() {
            let t = list.last().unwrap();
            assert_eq!((t.status, t.event), (3, first.unwrap()));
            assert_eq!(super::super::legal::card_text(&s.world, s.player(), t).1.map(|x| x.2), Some(formats::tables::ui_text::exe(0x7BD0F0)));
        }
        if !list.is_empty() {
            press(&mut o, &mut s, Btn::Law(LawBtn::Tab(4)));
            assert!(o.law.legal_on && o.law.legal_cur == 0);
            draw(&mut o, &art, &s, &mut f, "legal");
            let (rows, panel) = o.legal_rows(&art, &s, 220);
            assert!(!rows[0].is_empty());
            assert_eq!(panel.is_some(), list[0].status == 3);
            for k in 1..list.len() {
                o.draw(&mut f, &art, &s);
                press(&mut o, &mut s, Btn::Law(LawBtn::Next));
                assert_eq!(o.law.legal_cur, k);
                if list[k].status == 3 {
                    o.draw(&mut f, &art, &s);
                    let (rows, panel) = o.legal_rows(&art, &s, 220);
                    assert!(rows[0].starts_with("For ") && rows[4] == formats::tables::ui_text::exe(0x7BD0F0));
                    assert!(panel.is_some_and(|p| !p.0.is_empty()));
                    draw(&mut o, &art, &s, &mut f, "trial");
                    let n = sim::court_week::linked(&s.world, list[k].event, "+0x10").len();
                    if n > 1 {
                        press(&mut o, &mut s, Btn::Law(LawBtn::WhoNext));
                        assert_eq!(o.law.legal_who, 1);
                        o.draw(&mut f, &art, &s);
                    }
                }
            }
            o.draw(&mut f, &art, &s);
            assert!(find(&o, Btn::Law(LawBtn::Next)).is_none(), "Next off at the end");
            press(&mut o, &mut s, Btn::Law(LawBtn::Tab(4)));
            assert!(!o.law.legal_on && o.law.marks.is_empty());
        }
        // the crime cards' marks: at least one card of Week 25 marks a place
        let me = s.player();
        let any = super::super::lawyer::CRIME_KINDS.iter().flat_map(|&k| super::super::lawyer::crime_entries(&s.world, k)).any(|e| !super::super::lawyer::crime_marks(&s.world, me, e).is_empty());
        assert!(any);
        // the pay editor
        o.draw(&mut f, &art, &s);
        let paid = sim::hoods::wage_state(&s.world, law).unwrap().paid;
        press(&mut o, &mut s, Btn::Law(LawBtn::Pay));
        assert!(o.law.pay && o.pay_edit == Some((law, i32::from(paid))));
        draw(&mut o, &art, &s, &mut f, "pay");
        press(&mut o, &mut s, Btn::PayStep(1));
        press(&mut o, &mut s, Btn::PayStep(1));
        assert_eq!(o.pay_edit.map(|p| p.1), Some(i32::from(paid) + 2));
        // a report tab keeps the editor open
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Law(LawBtn::Tab(0)));
        assert!(o.law.pay);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Law(LawBtn::Pay));
        assert!(!o.law.pay && o.pay_edit.is_none());
        assert_eq!(sim::hoods::wage_state(&s.world, law).unwrap().paid, paid + 2);
    }

    /// The job list API: add / duplicate / check / remove (0x760A70 / 0x760880 / 0x760BF0).
    #[test]
    fn lawyer_job_api() {
        let Some((_, mut s)) = setup() else { return };
        let Some(law) = super::super::lawyer::lawyer(&s) else { return };
        let gi = s.player();
        let n = oi::lawyer_jobs(&s.world, law).len();
        let mut h = oi::lawyer_head(&s.world, 0x1E, 0, None, flag::PRIORITY | flag::PRIVATE, &mut s.tick.next_order_id);
        assert_eq!((h.f_10, h.f_11), (0x2A, 1));
        assert_eq!(sim::tick::people::order_flags(&h), flag::PRIORITY);
        let r1 = oi::lawyer_give(&mut s.world, law, &mut h.clone(), None, &mut s.tick.next_order_id);
        assert!(!r1.duplicate || n > 0);
        let r2 = oi::lawyer_give(&mut s.world, law, &mut h, None, &mut s.tick.next_order_id);
        assert!(r2.duplicate && r2.handle == r1.handle + 1);
        assert_eq!(sim::tick::people::order_flags(&h) & 0x20, 0x20);
        let total = oi::lawyer_check(&mut s.world, gi, law);
        let time = s.world.tables.crimes.get(0x2A).map_or(0, |c| c.order_time);
        assert!(total < 0 || total >= 2 * time, "{total}");
        assert!(oi::lawyer_job_remove(&mut s.world, law, r1.handle));
        assert!(!oi::lawyer_job_remove(&mut s.world, law, r1.handle));
        assert_eq!(oi::lawyer_jobs(&s.world, law).len(), n + 1);
        // an unknown type is refused (−1)
        let mut h = oi::lawyer_head(&s.world, 0x18, 0, None, 0, &mut s.tick.next_order_id);
        h.f_10 = 0x24;
        oi::lawyer_give(&mut s.world, law, &mut h, None, &mut s.tick.next_order_id);
        assert_eq!(oi::lawyer_check(&mut s.world, gi, law), -1);
    }
    /// Run 82 m (Fan, docs/fan_orders_qol.md): the original takes one Bribe officials / Employ police job a week
    /// (each takes the whole week, 12000: the second gives -1 "Not enough time"); the Fan rule takes several: one
    /// week's time for all of them, the bribes' money together against the cash (-7), and the week processing
    /// (0x760E00) gives each its share of the week.
    #[test]
    #[cfg(feature = "fan-edition")]
    fn fan_lawyer_takes_several_week_long_jobs() {
        let Some((_, mut s)) = setup() else { return };
        let Some(law) = super::super::lawyer::lawyer(&s) else { return };
        let gi = s.player();
        for j in oi::lawyer_jobs(&s.world, law) {
            oi::lawyer_job_remove(&mut s.world, law, j.handle);
        }
        let mut give = |s: &mut Session, class: u8, price: i32| {
            let mut tiles = tiles_grid(&s.world);
            if class == 0x1A {
                sim::plans::gset(&mut tiles, 7, 7);
            }
            let mut h = oi::lawyer_head(&s.world, class, price, Some(&tiles), 0, &mut s.tick.next_order_id);
            oi::lawyer_give(&mut s.world, law, &mut h, None, &mut s.tick.next_order_id)
        };
        let week = s.world.tables.crimes.get(0x29).map_or(0, |c| c.order_time);
        assert_eq!(week, sim::plans::WEEK, "a bribe takes the whole week");
        give(&mut s, 0x19, 10);
        assert_eq!(oi::lawyer_check_with(&mut s.world, gi, law, false), week);
        give(&mut s, 0x19, 20);
        assert_eq!(oi::lawyer_check_with(&mut s.world, gi, law, false), -1, "the original: not enough time");
        assert_eq!(oi::lawyer_check_with(&mut s.world, gi, law, true), week, "Fan: one week for both");
        give(&mut s, 0x1A, 0);
        assert_eq!(oi::lawyer_check_with(&mut s.world, gi, law, true), week, "Fan: Employ police shares it too");
        // the bribes together against the cash
        let cash = sim::week::gang_data(&s.world, gi).cash as i32;
        let r = give(&mut s, 0x19, cash - 25);
        assert_eq!(oi::lawyer_check_with(&mut s.world, gi, law, false), -1);
        assert_eq!(oi::lawyer_check_with(&mut s.world, gi, law, true), -7, "10 + 20 + cash - 25 > cash");
        oi::lawyer_job_remove(&mut s.world, law, r.handle);
        assert_eq!(oi::lawyer_check_with(&mut s.world, gi, law, true), week);
        // the week processing: three week-long jobs, each a third of the week
        let before = s.world.obj(law).data.hood_base().map_or(0, |h| h.routes.len());
        sim::human_turn::lawyer_week(&mut s.world, law);
        let routes = &s.world.obj(law).data.hood_base().unwrap().routes;
        let shares: Vec<(u8, i16)> = routes[before..].iter().map(|r| (r.head.f_10, r.head.f_08)).collect();
        let third = (week / 3) as i16;
        assert_eq!(shares, [(0x29, third), (0x29, third), (0x26, third)]);
    }

    /// Run 77 f: the Employ Police card taken to the map spreads by the right page's map button (0x5E5690 zone 0xAC,
    /// `Organiser_set_pages(2, 2)`, the card not closed): drawn in the other pages' layout at (76, 76) over the map
    /// (0x46FAD0 → 0x4735E0), the window's layers 1 / 4 / 0x1000 kept, a City Plan drag paints the blocks
    /// (0x4ED4F0), the Rooftop spread (Space) keeps the card and toggles tiles (0x755FF0), Confirm lists the job and
    /// shows it (0x5B3440 on the lawyer's list, `+0x3170` = 3), Close Page goes back to the lawyer with the card; a
    /// nav tab of the spread closes the card (0x5E52D0 / 0x5E5920: 0x5B1B60(0)). Writes `lawcard_spread*.png`.
    #[test]
    fn police_card_on_map_spread() {
        use super::super::ltmap::MapBtn;
        use super::super::pages::PgBtn;
        let Some((art, mut s)) = setup() else { return };
        let Some(law) = super::super::lawyer::lawyer(&s) else { return };
        if super::super::lawyer::page_recs().is_none() || super::super::jobcard::other_recs().is_none() {
            return;
        }
        for j in oi::lawyer_jobs(&s.world, law) {
            oi::lawyer_job_remove(&mut s.world, law, j.handle);
        }
        let mut o = Organiser::new();
        o.page = Page::Lawyer;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Law(LawBtn::Orders));
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Law(LawBtn::Cat(1)));
        assert!(o.law_placing_police());
        o.set_right(super::super::lawyer::RIGHT_MAP);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Acc(AccBtn::MapExpand));
        assert_eq!((o.page, o.ltmap.spread, o.prev_left), (Page::Maps, false, Page::Lawyer));
        assert!(o.law_police_map(), "the card stays in placement on the spread");
        draw(&mut o, &art, &s, &mut f, "spread");
        // the other pages' layout: the card at (76, 76), Cancel at (295, 76); Confirm off until a selection
        let (ox, oy) = (o.ox, o.oy);
        // run 77 g: the card's sprite `+0x10A` at (76, 76) is no zone (0x590940 tests only its buttons): a press on
        // its text reaches the City Plan behind the organiser
        let r = super::super::jobcard::other_recs().unwrap();
        assert_eq!((r.bg.r800.x, r.bg.r800.y), (76, 76));
        let (rx, ry) = r.rows[1].at(&f, ox, oy);
        assert_eq!(o.hit(rx + 4, ry + 4), Some(Btn::Pg(PgBtn::MapClick)));
        let cancel = o.buttons.iter().find(|b| b.4 == Btn::Acc(AccBtn::CardCancel)).copied().expect("Cancel on the spread");
        assert_eq!((cancel.0 - ox, cancel.1 - oy), (295, 76));
        assert!(find(&o, Btn::Acc(AccBtn::CardConfirm)).is_none());
        assert!(find(&o, Btn::Acc(AccBtn::CardPick)).is_none(), "no target-row pick on the spread");
        // the window's layers: the selectable grid everywhere (layer 1), a kind's places (layer 0x1000)
        let l = o.map_layers(&s.world);
        assert!(l.l1_all && l.l4.is_empty());
        if let Some(k) = o.law.police_st.iter().position(|&x| x == 0) {
            o.law_police_kind(k);
            assert!(!o.map_layers(&s.world).l1000.is_empty());
        }
        // a click on the City Plan spread paints its block (select mode 3, on the release)
        let (mx, my) = find(&o, Btn::Pg(PgBtn::MapClick)).expect("the spread's City Plan");
        press(&mut o, &mut s, Btn::Pg(PgBtn::MapClick));
        let v = o.map.view.expect("the spread's view");
        let (px, py) = v.to_plan(mx, my).expect("on the plan");
        let (bx, by) = (px / crate::plan::BLOCK * 5, py / crate::plan::BLOCK * 5);
        let c = o.law.card.clone().unwrap();
        assert!(sim::plans::gbit(&c.tiles, bx, by) && sim::plans::gbit(&c.tiles, bx + 4, by + 4));
        assert_eq!(o.law_card_rows(&s.world, &c)[2], formats::tables::ui_text::exe(0x7A417C));
        assert_eq!(o.map_layers(&s.world).l4.len(), 25, "layer 4: the selected block");
        draw(&mut o, &art, &s, &mut f, "spread_sel");
        assert!(find(&o, Btn::Acc(AccBtn::CardConfirm)).is_some());
        // Space: the Rooftop spread, the card kept; a click there toggles the tile under it (0x755FF0)
        o.space();
        assert!(o.ltmap.spread && o.law_police_map());
        draw(&mut o, &art, &s, &mut f, "spread_roof");
        assert!(find(&o, Btn::Acc(AccBtn::CardCancel)).is_some(), "the card on the Rooftop spread");
        if let Some((rx, ry)) = find(&o, Btn::LtMap(MapBtn::Client)) {
            let before = o.law_card_marks().len();
            o.click(&mut s, rx, ry);
            o.release(&mut s, rx, ry);
            assert_ne!(o.law_card_marks().len(), before, "the Rooftop spread toggles tiles");
        }
        o.space();
        assert!(!o.ltmap.spread);
        o.draw(&mut f, &art, &s);
        // Confirm on the spread: the job listed, the card in viewing mode on it (still on the spread)
        press(&mut o, &mut s, Btn::Acc(AccBtn::CardConfirm));
        let jobs = oi::lawyer_jobs(&s.world, law);
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].kind, 0x26);
        assert_eq!(o.page, Page::Maps);
        assert!(o.law.card.as_ref().is_some_and(|c| c.view == Some(0)));
        draw(&mut o, &art, &s, &mut f, "spread_view");
        assert!(find(&o, Btn::Acc(AccBtn::CardEdit)).is_some(), "Edit on the spread");
        assert!(!o.law_police_map() && o.map_layers(&s.world).l1000.is_empty());
        // Close Page: back to the lawyer, the card kept
        press(&mut o, &mut s, Btn::Pg(PgBtn::ClosePage));
        assert_eq!((o.page, o.law.right), (Page::Lawyer, super::super::lawyer::RIGHT_MAP));
        assert!(o.law.card.as_ref().is_some_and(|c| c.view == Some(0)));
        // a new Employ Police card to the spread again, then a nav tab of the spread (F1, zone 700): closed
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Law(LawBtn::Cat(1)));
        o.set_right(super::super::lawyer::RIGHT_MAP);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Acc(AccBtn::MapExpand));
        assert!(o.page == Page::Maps && o.law_police_map());
        o.draw(&mut f, &art, &s);
        o.hot_key(&mut s, 0x70, false, false);
        assert_eq!(o.page, Page::Lieutenants);
        assert!(o.law.card.is_none(), "0x5B1B60(0) on the spread's nav tab");
    }
}

/// Owner play-test 2026-12-21: the lawyer's and accountant's job cards print no refusal ("Not enough money.", "The
/// lawyer cannot do that."); the card draws the same pixels with and without one.
#[cfg(test)]
mod refusal_tests {
    use super::*;

    #[test]
    fn cards_draw_no_refusal_text() {
        let Some(g) = formats::test_game_dir() else { return };
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        if org_art::get().is_none() || super::super::jobcard::recs().is_none() {
            return;
        }
        let art = Art::load(&g).unwrap();
        let s = Session::new_game(&g, "Scene1.dat").unwrap();
        let blank = Frame::new(800, 600).px;
        let mut drawn = 0;
        if let Some(law) = super::super::lawyer::lawyer(&s) {
            for class in [0x19u8, 0x1A] {
                let mut o = Organiser::new();
                o.law_card_open(&s, law, class);
                let mut a = Frame::new(800, 600);
                o.law_card_draw(&mut a, &art, &s, false);
                assert!(a.px != blank, "the lawyer's card {class:#x} was drawn");
                o.law.card.as_mut().unwrap().msg = "Not enough money.".into();
                let mut b = Frame::new(800, 600);
                o.law_card_draw(&mut b, &art, &s, false);
                assert!(a.px == b.px, "the lawyer's card {class:#x} printed its refusal");
                drawn += 1;
            }
        }
        if super::super::accountant::accountant(&s).is_some() {
            let mut o = Organiser::new();
            o.audit_open(&s);
            let mut a = Frame::new(800, 600);
            o.audit_card_draw(&mut a, &art, &s, false);
            assert!(a.px != blank, "the audit card was drawn");
            o.acc.card.as_mut().unwrap().msg = "The accountant cannot do that.".into();
            let mut b = Frame::new(800, 600);
            o.audit_card_draw(&mut b, &art, &s, false);
            assert!(a.px == b.px, "the audit card printed its refusal");
            drawn += 1;
        }
        eprintln!("refusal_tests: {drawn} card(s) compared");
    }
}
