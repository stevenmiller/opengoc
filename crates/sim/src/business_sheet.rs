// SPDX-License-Identifier: GPL-3.0-or-later
//! Fan edition: the accountant's weekly business sheet (docs/fan_business_sheet.md). One row per business the
//! player's gang runs (controller = the gang or one of its gangsters), owns (owner `+0x30` = the gang) or gets
//! protection from (a shop run by its keeper whose owner is the gang: the `+0x21C` list of
//! `Gang_rebuild_property_lists` 0x6E0890), with the figures the week end left in the tiles.
//!
//! Read only: nothing here writes the World (no rule, random draw or saved byte changes). Every figure is a saved
//! tile / person field or a value the week end computes from the cost tables without random numbers:
//!
//! | Column | Kinds 3 / 5 / 9 (legal) | Kinds 2 / 4 (illegal) | Kinds 6 / 7 / 1 / 10 |
//! |--------|------------------------|-----------------------|----------------------|
//! | income | `+0x5C` (`LegalBusiness_income` 0x627A20) | – | – |
//! | illegal | – | `+0x64` (`IllegalBusiness_income` 0x6ED5C0) | – |
//! | protection | fee `+0x4E` (vt `+0x134` 0x626D10) when protected; arrears `+0x54` | – | – |
//! | costs | `+0x5E` (0x627C50) | `+0x66` (0x6ED7A0) | minus the profit of vt `+0x108` (0x52D6F0 / 0x55F540 / 0x529480) |
//! | wages | the running hood's pay `+0x7E` | same | – |
//! | skimmed | the running gangster's `+0x13C` (0x4C3AA0) | same | – |
//!
//! profit (to the gang) = income + illegal + protection − costs − wages − skimmed.

use crate::business_week::Controller;
use crate::legal_business;
use crate::world::{ObjId, Ref, World};
use formats::save::city::{Building, TileBody};

/// How the gang is tied to the business.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Relation {
    /// Controller `+0x2C` is the gang itself (the HQ, warehouses, own lots).
    Gang,
    /// Controller is one of the gang's gangsters (type 0x1C, `+0x74` = the gang).
    Hood,
    /// The gang is the owner `+0x30` and someone else (the shopkeeper) runs it: protection.
    Protected,
}

/// What the business is doing (tile bytes; the window's Status line plus the week-end states).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Trading,
    /// Flag 0x40: closed this week (NOT open, `City_property_flags_week` 0x6654C0).
    Closed,
    /// `+0x28` bit 4: no business in it.
    Empty,
    /// Bankrupt: `+0x34` weeks left closed (`LegalBusiness_week` 0x626DC0).
    Bankrupt(u8),
    /// State 4 (`+0x38 & 7`): being set up, `+0x35` weeks left.
    SettingUp(u8),
    /// Another non-zero state: under construction, `+0x35` weeks left; `false` = works stopped (`+0x40` bit 1).
    Building(u8, bool),
    /// Flag 0x200: sold at the week end.
    ForSale,
    /// Flag 0x80: shut down (removed at the week end).
    ShutDown,
}

impl Status {
    pub fn text(self) -> String {
        match self {
            Status::Trading => "Trading".into(),
            Status::Closed => "Closed".into(),
            Status::Empty => "Empty".into(),
            Status::Bankrupt(n) => format!("Bankrupt {n} wk"),
            Status::SettingUp(n) => format!("Setting up {n} wk"),
            Status::Building(n, true) => format!("Building {n} wk"),
            Status::Building(_, false) => "Works stopped".into(),
            Status::ForSale => "For sale".into(),
            Status::ShutDown => "Shut down".into(),
        }
    }

    /// Drawn in the "bad" ink.
    pub fn bad(self) -> bool {
        !matches!(self, Status::Trading | Status::SettingUp(_) | Status::Building(_, true))
    }
}

/// One business of the sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Map tile of the business (its anchor).
    pub x: i16,
    pub y: i16,
    pub kind: u8,
    /// Type byte: legal `+0x44` (kinds 3 / 5 / 9), illegal `+0x54` (2 / 4), charity `+0x44` (7); else 0.
    pub sub: u8,
    pub relation: Relation,
    /// The gangster running it (relation [`Relation::Hood`]).
    pub manager: Option<ObjId>,
    pub income: i32,
    pub illegal: i32,
    pub protection: i32,
    /// Protection owed (arrears `+0x54`).
    pub owed: i32,
    pub wages: i32,
    pub costs: i32,
    pub skimmed: i32,
    pub status: Status,
}

impl Row {
    pub fn profit(&self) -> i32 {
        self.income
            .wrapping_add(self.illegal)
            .wrapping_add(self.protection)
            .wrapping_sub(self.costs)
            .wrapping_sub(self.wages)
            .wrapping_sub(self.skimmed)
    }

    /// The player's headquarters (kind 2, type 10).
    pub fn hq(&self) -> bool {
        self.kind == 2 && self.sub == 10
    }
}

/// Column sums.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Totals {
    pub income: i32,
    pub illegal: i32,
    pub protection: i32,
    pub wages: i32,
    pub costs: i32,
    pub skimmed: i32,
    pub profit: i32,
}

pub fn totals(rows: &[Row]) -> Totals {
    let mut t = Totals::default();
    for r in rows {
        t.income = t.income.wrapping_add(r.income);
        t.illegal = t.illegal.wrapping_add(r.illegal);
        t.protection = t.protection.wrapping_add(r.protection);
        t.wages = t.wages.wrapping_add(r.wages);
        t.costs = t.costs.wrapping_add(r.costs);
        t.skimmed = t.skimmed.wrapping_add(r.skimmed);
        t.profit = t.profit.wrapping_add(r.profit());
    }
    t
}

fn building(b: &TileBody) -> Option<&Building> {
    use TileBody::*;
    match b {
        Kind1 { building } | Kind2 { building, .. } | Kind3 { building, .. } | Kind4 { building, .. } | Kind5 { building, .. }
        | Kind6 { building, .. } | Kind7 { building, .. } | Kind8 { building, .. } | Kind9 { building, .. } | Kind10 { building } => {
            Some(building)
        }
        _ => None,
    }
}

fn status(b: &Building) -> Status {
    let flags = b.bits_38_b;
    let state = b.bits_38_a & 7;
    if flags & crate::buildings::SHUT_DOWN != 0 {
        Status::ShutDown
    } else if flags & crate::buildings::FOR_SALE != 0 {
        Status::ForSale
    } else if b.b_34 != 0 {
        Status::Bankrupt(b.b_34)
    } else if state == 4 {
        Status::SettingUp(b.b_35)
    } else if state != 0 {
        Status::Building(b.b_35, b.bits_40_lo & 0x40 != 0)
    } else if b.bits_28 & 0x10 != 0 {
        Status::Empty
    } else if flags & crate::buildings::CLOSED != 0 {
        Status::Closed
    } else {
        Status::Trading
    }
}

/// The sheet's rows for gang slot `player`, in map order (x outer, y inner, as 0x6E0890 walks the map).
pub fn rows(w: &World, player: usize) -> Vec<Row> {
    let Some(slot) = w.gangs.get(player) else { return Vec::new() };
    let me = slot.boss;
    let bw = w.game.city.blocks_w as usize;
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for l in w.tile_links.iter() {
        let (bi, k) = (l.block as usize, usize::from(l.tile));
        let Some(block) = w.game.city.blocks.get(bi) else { continue };
        let Some(t) = block.tiles.get(k) else { continue };
        if (t.kind == 3 || t.kind == 9) && t.a != -1 {
            continue; // a linked part of a bigger business: its anchor holds the figures
        }
        if !(1..=10).contains(&t.kind) || t.kind == 8 {
            continue;
        }
        let Some(b) = building(&t.body) else { continue };
        if !seen.insert((bi, k)) {
            continue;
        }
        let ci = crate::week::ctrl_info(w, l.f_2c);
        let relation = match ci.ctrl {
            Controller::Gang if ci.obj == Some(me) => Relation::Gang,
            Controller::Hood { .. } if ci.gang == Some(player) => Relation::Hood,
            Controller::Hood { .. } | Controller::Gang => continue,
            // a shop run by its keeper (or nobody) with the gang as the owner
            _ if l.f_30 == Ref::To(me) && matches!(t.kind, 3 | 5 | 9) => Relation::Protected,
            _ => continue,
        };
        let x = ((bi % bw) * 5 + k % 5) as i16;
        let y = ((bi / bw) * 5 + k / 5) as i16;
        let manager = (relation == Relation::Hood).then_some(ci.obj).flatten();
        let mut r = Row {
            x,
            y,
            kind: t.kind,
            sub: 0,
            relation,
            manager,
            income: 0,
            illegal: 0,
            protection: 0,
            owed: 0,
            wages: 0,
            costs: 0,
            skimmed: 0,
            status: status(b),
        };
        let e = &w.game.economy;
        let band = usize::from(block.b_68 >> 4);
        match &t.body {
            TileBody::Kind3 { k3, .. } | TileBody::Kind5 { k3, .. } | TileBody::Kind9 { k3, .. } => {
                r.sub = k3.b_44;
                if relation == Relation::Protected {
                    r.protection = i32::from(k3.w_4e as i16);
                    r.owed = i32::from(k3.w_54 as i16);
                } else {
                    r.income = i32::from(k3.w_58[2] as i16);
                    r.costs = i32::from(k3.w_58[3] as i16);
                }
            }
            TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } => {
                r.sub = k2.b_54;
                r.illegal = i32::from(k2.w_62[1] as i16);
                r.costs = i32::from(k2.w_62[2] as i16);
            }
            TileBody::Kind6 { .. } => r.costs = -i32::from(legal_business::profit_kind6(&e.running_costs, band)),
            TileBody::Kind1 { .. } | TileBody::Kind10 { .. } => {
                r.costs = -i32::from(legal_business::profit_kind1(&e.running_costs, band));
            }
            TileBody::Kind7 { v_44, .. } => {
                r.sub = v_44[0] as u8;
                // virtual +0x108 0x55F540 with its record quirk (as sim::building_window::fields)
                let idx = e.group_first[5] as usize + v_44[0] as usize;
                if let Some(rec) = e.businesses.get(idx) {
                    let q = e.businesses.get(v_44[0] as usize);
                    let share = ci.gang.filter(|&g| g < crate::gang_slots::MAX_GANGS).zip(q).map_or(0, |(g, q)| i16::from_le_bytes([q.b_70[2 * g], q.b_70[2 * g + 1]]));
                    let extra = q.map_or(0, |q| q.b_3c[6]);
                    let p = legal_business::profit_kind7(ci.ctrl, l.f_30.obj().is_some(), &e.running_costs, band, rec.b_3c[9], extra, b.bits_38_a, share, &e.market_share);
                    r.costs = -p;
                }
            }
            _ => {}
        }
        if let Some(m) = manager {
            r.wages = crate::hoods::wage_state(w, m).map_or(0, |s| i32::from(s.paid));
            if let crate::world::ObjData::T1C(p) = &w.obj(m).data {
                r.skimmed = p.f_13c as i32;
            }
        }
        out.push(r);
    }
    out.sort_by_key(|r| (r.x, r.y));
    out
}

/// Sort keys of the sheet's columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortBy {
    Map,
    Income,
    Illegal,
    Protection,
    Wages,
    Costs,
    Profit,
    Status,
}

/// Sorts `rows` by `by` (numbers biggest first unless `ascending`; ties keep map order).
pub fn sort(rows: &mut [Row], by: SortBy, ascending: bool) {
    let key = |r: &Row| -> i64 {
        i64::from(match by {
            SortBy::Map => i32::from(r.x) * 1000 + i32::from(r.y),
            SortBy::Income => r.income,
            SortBy::Illegal => r.illegal,
            SortBy::Protection => r.protection,
            SortBy::Wages => r.wages,
            SortBy::Costs => r.costs,
            SortBy::Profit => r.profit(),
            SortBy::Status => match r.status {
                Status::Trading => 0,
                Status::SettingUp(_) => 1,
                Status::Building(..) => 2,
                Status::Closed => 3,
                Status::Empty => 4,
                Status::Bankrupt(_) => 5,
                Status::ForSale => 6,
                Status::ShutDown => 7,
            },
        })
    };
    // map order is the natural reading order: ascending by default; the money columns biggest first
    let up = ascending ^ matches!(by, SortBy::Map | SortBy::Status);
    rows.sort_by(|a, b| {
        let (ka, kb) = (key(a), key(b));
        let o = if up { ka.cmp(&kb) } else { kb.cmp(&ka) };
        o.then((a.x, a.y).cmp(&(b.x, b.y)))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(income: i32, costs: i32, wages: i32) -> Row {
        Row {
            x: 0,
            y: 0,
            kind: 3,
            sub: 0,
            relation: Relation::Hood,
            manager: None,
            income,
            illegal: 0,
            protection: 0,
            owed: 0,
            wages,
            costs,
            skimmed: 0,
            status: Status::Trading,
        }
    }

    #[test]
    fn profit_and_totals() {
        let mut a = row(1000, 300, 50);
        a.skimmed = 20;
        let b = Row { illegal: 700, kind: 2, ..row(0, 100, 40) };
        let c = Row { relation: Relation::Protected, protection: 60, owed: 120, ..row(0, 0, 0) };
        assert_eq!(a.profit(), 630);
        assert_eq!(b.profit(), 560);
        assert_eq!(c.profit(), 60);
        let t = totals(&[a, b, c]);
        assert_eq!((t.income, t.illegal, t.protection, t.wages, t.costs, t.skimmed, t.profit), (1000, 700, 60, 90, 400, 20, 1250));
    }

    #[test]
    fn sort_columns() {
        let mut v: Vec<Row> = (0..4).map(|i| Row { x: i as i16, ..row(i * 100, 0, 0) }).collect();
        v[3].status = Status::Closed;
        sort(&mut v, SortBy::Income, false);
        assert_eq!(v.iter().map(|r| r.x).collect::<Vec<_>>(), [3, 2, 1, 0]);
        sort(&mut v, SortBy::Income, true);
        assert_eq!(v.iter().map(|r| r.x).collect::<Vec<_>>(), [0, 1, 2, 3]);
        sort(&mut v, SortBy::Status, false);
        assert_eq!(v.iter().map(|r| r.x).collect::<Vec<_>>(), [0, 1, 2, 3]);
        sort(&mut v, SortBy::Status, true);
        assert_eq!(v[0].x, 3);
    }

    #[test]
    fn status_from_bytes() {
        let b = |bits_28: u8, b_34: u8, state: u8, flags: u16| Building {
            bits_28,
            b_34,
            b_35: 3,
            bits_40_hi: 0,
            bits_38_a: state,
            bits_38_b: flags,
            bits_38_c: 0,
            b_3c: 0,
            bits_40_lo: 0x40,
        };
        assert_eq!(status(&b(0, 0, 0, 0x100)), Status::Trading);
        assert_eq!(status(&b(0, 0, 0, 0x40)), Status::Closed);
        assert_eq!(status(&b(0x10, 0, 0, 0)), Status::Empty);
        assert_eq!(status(&b(0x10, 8, 0, 0)), Status::Bankrupt(8));
        assert_eq!(status(&b(0, 0, 4, 0)), Status::SettingUp(3));
        assert_eq!(status(&b(0, 0, 1, 0)), Status::Building(3, true));
        assert_eq!(status(&b(0, 0, 0, 0x280)), Status::ShutDown);
        assert_eq!(status(&b(0, 0, 0, 0x200)), Status::ForSale);
    }
}

#[cfg(test)]
mod saves {
    use super::*;

    fn load(file: &str) -> Option<World> {
        use formats::GameDir;
        let g = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let bytes = std::fs::read(g.path("Saved Games").join(file)).ok()?;
        let tables = formats::tables::Tables::load(&g).ok()?;
        Some(World::from_save(formats::save::parse(&bytes).ok()?, tables))
    }

    /// Week 25.011 (the player is gang 0): the rows and figures read from the saved tiles, and the World unchanged.
    #[test]
    fn week25_rows() {
        let Some(w) = load("Week 25.011") else { return };
        let before = format!("{:?}", w.game.city);
        let v = rows(&w, 0);
        assert_eq!(format!("{:?}", w.game.city), before);
        let n = |r: Relation| v.iter().filter(|x| x.relation == r).count();
        assert_eq!((v.len(), n(Relation::Gang), n(Relation::Hood), n(Relation::Protected)), (1025, 6, 52, 967));
        let t = totals(&v);
        assert_eq!((t.income, t.illegal, t.protection, t.wages, t.costs, t.profit), (31180, 47279, 43990, 6515, 15828, 100106));
        // a gangster-run illegal business: income +0x64, costs +0x66, his pay +0x7E
        let r = v.iter().find(|r| (r.x, r.y) == (47, 17)).unwrap();
        assert_eq!((r.kind, r.sub, r.relation, r.illegal, r.costs, r.wages, r.profit()), (2, 14, Relation::Hood, 9107, 255, 197, 8655));
        // legal ones: the saved weekly profit +0x58 is income - costs
        for r in v.iter().filter(|r| r.relation == Relation::Hood && matches!(r.kind, 3 | 9)) {
            let (bi, k) = crate::building_window::tile_index(&w, r.x, r.y).unwrap();
            if let TileBody::Kind3 { k3, .. } | TileBody::Kind9 { k3, .. } = &w.game.city.blocks[bi].tiles[k].body {
                assert_eq!(i32::from(k3.w_58[0] as i16), r.income - r.costs, "{r:?}");
            }
        }
        // the HQ is the gang's own (kind 2, type 10, at gang +0x2D0)
        let hq = &crate::week::gang_data(&w, 0).pos_2d0;
        assert!(v.iter().any(|r| r.hq() && (r.x, r.y) == (hq.x, hq.y) && r.relation == Relation::Gang));
    }
}
