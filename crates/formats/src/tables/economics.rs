// SPDX-License-Identifier: GPL-3.0-or-later
//! Economy tables: `economics.txt`, `RunningCosts.txt`, `Income Groups.txt`, `Empty Land Cost.txt`,
//! `Market Share.txt`, `Land Value Reductions.txt` (one object at game `+0x998`), `illegal economics.txt` and
//! `illegal profit.txt` (object at game `+0xA2C`). Loaded by `Game_load` 0x450F80 and by the new-game setup
//! 0x5330C0 (via 0x654C50). Spec: `docs/formats/tables.md`.

use super::{i16_, invalid, u8_};
use crate::xtx::TextReader;
use crate::Result;

/// One legal business type (0x84-byte record, reader `0x46DA80`). Offsets are in the game's record.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Business {
    /// `+0x00` char[32] (no length check in the game: longer names overwrite the pointers at `+0x20`).
    pub name: String,
    /// `+0x34` Gp: profit group.
    pub profit_group: u8,
    /// `+0x58` CC: city capacity.
    pub city_capacity: i32,
    /// `+0x5C` CC Min.
    pub city_capacity_min: i32,
    /// `+0x60` CC Max.
    pub city_capacity_max: i32,
    /// NP: number present. Read into `+0x64` and then **overwritten with 0** at the end of the record reader,
    /// so the game never uses the file value.
    pub number_present: i32,
    /// `+0x35` RC: running cost group.
    pub running_cost_group: u8,
    /// `+0x36` LV Min.
    pub land_value_min: u8,
    /// `+0x37` LV Max.
    pub land_value_max: u8,
    /// `+0x38` Time: set-up time factor.
    pub setup_time: u8,
    /// `+0x68` Ft Max: float max.
    pub float_max: i32,
    /// `+0x3A` (i16) PR: protection (0 = cannot be protected).
    pub protection: i16,
    /// `+0x3C` CT: contents (0 nothing, 1 cars, 2 goods, 3 trucks, 4 guns).
    pub contents: u8,
    /// `+0x3D` Pop: populace.
    pub populace: u8,
    /// `+0x3E` Prod: produce (0 nothing … 14 charity, see the file header).
    pub produce: u8,
    /// `+0x3F` Type (0 commercial, 1 industrial, 2 residential, 3 department store … 12 all).
    pub kind: u8,
    /// `+0x40` Size: number of locations occupied.
    pub size: u8,
    /// `+0x41` Clothes.
    pub clothes: u8,
    /// `+0x42` IC: inherent costs.
    pub inherent_costs: u8,
    /// `+0x43` SV: stock value.
    pub stock_value: u8,
    /// `+0x44` IP: inherent profit.
    pub inherent_profit: u8,
    /// `+0x45` bref: building reference.
    pub building_ref: u8,
    /// `+0x6C` Set up: set-up cost.
    pub setup_cost: i32,
    /// `+0x46` Union (0 no, 1 manufacturing & dockers, 2 service & dockers, 3 food & dockers).
    pub union: u8,
    /// `+0x47` mn Pl G: min police guard.
    pub police_guard_min: u8,
    /// `+0x48` mx Pl G.
    pub police_guard_max: u8,
    /// `+0x49` mn Pl P: min police patrol.
    pub police_patrol_min: u8,
    /// `+0x4A` mx Pl P.
    pub police_patrol_max: u8,
    /// `+0x4B` FBI Grd.
    pub fbi_guard: u8,
    /// `+0x4C` Capacit: capacity.
    pub capacity: u8,
    /// `+0x4E` Liquor.
    pub liquor: u8,
    /// `+0x4F` Stolen.
    pub stolen: u8,
    /// `+0x50` C.feit: counterfeit.
    pub counterfeit: u8,
    /// `+0x51` S.plier: supplier.
    pub supplier: u8,
    /// `+0x52` Consumer.
    pub consumer: u8,
    /// `+0x80` Mn POut: police squads formed at each building of this type (police stations, kind 3 / 8 records)
    /// by `Police_allocate_stations` 0x574DF0 (docs/systems/police_stations.md).
    pub p_out_min: u8,
    /// `+0x81` Mx POut: loaded and saved only (text loader 0x46D1D0, save reader 0x46D6E0 / 0x46DA80, writer
    /// 0x46D310, legacy 0x445C40); no rule reads it (run 47 V4, every `+0x81` access of the exe).
    pub p_out_max: u8,
    /// Pointers `+0x20,+0x24,+0x28,+0x2C,+0x30`: the "An", "The", "At the", "Of the", "On the" phrases.
    pub phrases: [String; 5],
    /// `+0x4D`: set by the table loader to the id of the group the record was listed under.
    pub group: u8,
}

impl Business {
    /// Reader `0x46DA80`, field order as in the file.
    pub fn parse(r: &mut TextReader) -> Result<Business> {
        let mut b = Business { name: r.string()?, profit_group: u8_(r)?, ..Default::default() };
        b.city_capacity = r.int()?;
        b.city_capacity_min = r.int()?;
        b.city_capacity_max = r.int()?;
        b.number_present = r.int()?;
        b.running_cost_group = u8_(r)?;
        b.land_value_min = u8_(r)?;
        b.land_value_max = u8_(r)?;
        b.setup_time = u8_(r)?;
        b.float_max = r.int()?;
        b.protection = i16_(r)?;
        b.contents = u8_(r)?;
        b.populace = u8_(r)?;
        b.produce = u8_(r)?;
        b.kind = u8_(r)?;
        b.size = u8_(r)?;
        b.clothes = u8_(r)?;
        b.inherent_costs = u8_(r)?;
        b.stock_value = u8_(r)?;
        b.inherent_profit = u8_(r)?;
        b.building_ref = u8_(r)?;
        b.setup_cost = r.int()?;
        b.union = u8_(r)?;
        b.police_guard_min = u8_(r)?;
        b.police_guard_max = u8_(r)?;
        b.police_patrol_min = u8_(r)?;
        b.police_patrol_max = u8_(r)?;
        b.fbi_guard = u8_(r)?;
        b.capacity = u8_(r)?;
        b.liquor = u8_(r)?;
        b.stolen = u8_(r)?;
        b.counterfeit = u8_(r)?;
        b.supplier = u8_(r)?;
        b.consumer = u8_(r)?;
        b.p_out_min = u8_(r)?;
        b.p_out_max = u8_(r)?;
        for p in b.phrases.iter_mut() {
            *p = r.string()?;
        }
        Ok(b)
    }
}

/// One group header of `economics.txt`: `count id`, followed by `count` businesses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusinessGroup {
    /// Group id as written in the file (0 commercial, 1 industrial, 2 empty land, 3 residential, 4 warehouse,
    /// 5 charity, 6 municipal, 7 interactive residential).
    pub id: i32,
    /// Index of the group's first record (the running record counter when the header was read).
    pub first: usize,
    pub count: i32,
}

impl BusinessGroup {
    /// Slot of this group in the object's count array `+0x04` / first-index array `+0x24` (`0x46E7D0`'s switch):
    /// ids 3 and 4 are swapped, i.e. the code numbers warehouse 3 and residential 4.
    pub fn slot(&self) -> usize {
        match self.id {
            3 => 4,
            4 => 3,
            n => n as usize,
        }
    }
}

/// `Data\economics.txt` (loader `0x46E7D0`, object game `+0x998`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Economics {
    /// `+0x00`: total number of records (size of the array allocated at `+0x48`).
    pub total: i32,
    /// Group headers in file order (the game keeps only start/count per slot; a repeated id overwrites).
    pub groups: Vec<BusinessGroup>,
    /// The record array (`+0x48`), `total` entries; entries past the last record read stay default.
    pub businesses: Vec<Business>,
}

impl Economics {
    pub fn parse(data: &[u8]) -> Result<Economics> {
        let mut r = TextReader::new(data);
        let total = r.int()?;
        let ngroups = r.int()?;
        let mut businesses: Vec<Business> = Vec::new();
        let mut groups = Vec::new();
        for _ in 0..ngroups.max(0) {
            let count = r.int()?;
            let id = r.int()?;
            if !(0..=7).contains(&id) {
                // the game's switch has no case: the loader returns failure
                return invalid(format!("economics: group id {id} not in 0..=7"));
            }
            groups.push(BusinessGroup { id, first: businesses.len(), count });
            for _ in 0..count.max(0) {
                let mut b = Business::parse(&mut r)?;
                b.group = id as u8;
                businesses.push(b);
            }
        }
        if businesses.len() > total.max(0) as usize {
            // the game writes past the end of its array here
            return invalid(format!("economics: {} records but total is {total}", businesses.len()));
        }
        businesses.resize(total.max(0) as usize, Business::default());
        Ok(Economics { total, groups, businesses })
    }

    /// Records of one group (by the id used in the file).
    pub fn group(&self, id: i32) -> &[Business] {
        match self.groups.iter().rev().find(|g| g.id == id) {
            Some(g) => &self.businesses[g.first..g.first + g.count.max(0) as usize],
            None => &[],
        }
    }
}

/// `RunningCosts.txt`, `Income Groups.txt` and `Empty Land Cost.txt` (loaders `0x46EA10`, `0x46EB10`,
/// `0x46EC10`): a byte column count (`+0x4C` / `+0x54` / `+0x5C`), then **16 rows** (land value / 16) of
/// `columns` shorts each (pointer to 16 row pointers at `+0x50` / `+0x58` / `+0x60`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LandValueTable {
    /// Read with `read_byte`, so it wraps at 256.
    pub columns: u8,
    /// `rows[land_value / 16][column]`.
    pub rows: Vec<Vec<i16>>,
}

impl LandValueTable {
    pub const ROWS: usize = 16;

    pub fn parse(data: &[u8]) -> Result<LandValueTable> {
        let mut r = TextReader::new(data);
        let columns = u8_(&mut r)?;
        let mut rows = Vec::with_capacity(Self::ROWS);
        for _ in 0..Self::ROWS {
            rows.push((0..columns).map(|_| i16_(&mut r)).collect::<Result<Vec<_>>>()?);
        }
        Ok(LandValueTable { columns, rows })
    }

    /// Columns a pack-supplied income-group table may have (one per profit group; the loader's byte column
    /// count allows more, but the profit group of a business is checked against this at load).
    pub const PACK_MAX_COLUMNS: u8 = 64;
    /// Largest income group a pack-supplied cell may have. The only reader that acts on the value (the new-city
    /// HQ search, sim `new_city::hq`) names groups 15 to 17; anything above is outside what any consumer handles.
    /// TODO(verify): what the other values mean to the economy.
    pub const PACK_MAX_GROUP: i16 = 17;

    /// Strict parse of a pack-supplied `INCOME_GROUPS`: a column count of 1 to [`PACK_MAX_COLUMNS`], then
    /// [`ROWS`] rows of that many cells, each 0 to [`PACK_MAX_GROUP`], nothing after the last cell.
    pub fn parse_pack_income(data: &[u8]) -> Result<LandValueTable> {
        let mut r = TextReader::new(data);
        let columns = r.int()?;
        if !(1..=Self::PACK_MAX_COLUMNS as i32).contains(&columns) {
            return invalid(format!("income groups has {columns} columns, expected 1 to {}", Self::PACK_MAX_COLUMNS));
        }
        let mut rows = Vec::with_capacity(Self::ROWS);
        for row in 0..Self::ROWS {
            let mut cells = Vec::with_capacity(columns as usize);
            for col in 0..columns {
                let v = r.int()?;
                if !(0..=Self::PACK_MAX_GROUP as i32).contains(&v) {
                    return invalid(format!("income groups row {row} column {col} is {v}, expected 0 to {}", Self::PACK_MAX_GROUP));
                }
                cells.push(v as i16);
            }
            rows.push(cells);
        }
        if !r.only_blanks_left() {
            return invalid("income groups has data after its last row".into());
        }
        Ok(LandValueTable { columns: columns as u8, rows })
    }

    /// Cross-check against the economics table the pack will be used with: every business's profit group
    /// must have a column, otherwise the lookup silently returns group 0.
    pub fn cross_check_income(&self, economics: &Economics) -> Result<()> {
        if let Some((i, b)) = economics.businesses.iter().enumerate().find(|(_, b)| b.profit_group >= self.columns) {
            return invalid(format!("income groups has {} columns but business {i} has profit group {}", self.columns, b.profit_group));
        }
        Ok(())
    }
}

/// `Market Share.txt` (loader `0x46ED10`): byte count at `+0x64`, byte array at `+0x68`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketShare {
    /// `factors[n - 1]` = factor (%) when a player owns `n` businesses of a type. The number-owned column is
    /// read and ignored; entries are stored in file order.
    pub factors: Vec<u8>,
    /// The ignored first column, kept for checking.
    pub numbers: Vec<i32>,
}

impl MarketShare {
    pub fn parse(data: &[u8]) -> Result<MarketShare> {
        let mut r = TextReader::new(data);
        let n = u8_(&mut r)?;
        let (mut factors, mut numbers) = (Vec::new(), Vec::new());
        for _ in 0..n {
            numbers.push(r.int()?);
            factors.push(u8_(&mut r)?);
        }
        Ok(MarketShare { factors, numbers })
    }
}

/// `Land Value Reductions.txt` (loader `0x46EDF0`): 5 bytes at `+0x6D..+0x71`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LandValueReductions {
    pub fires: u8,
    pub bombs: u8,
    pub kills: u8,
    pub kidnaps: u8,
    pub robberies: u8,
}

impl LandValueReductions {
    pub fn parse(data: &[u8]) -> Result<LandValueReductions> {
        let mut r = TextReader::new(data);
        Ok(LandValueReductions {
            fires: u8_(&mut r)?,
            bombs: u8_(&mut r)?,
            kills: u8_(&mut r)?,
            kidnaps: u8_(&mut r)?,
            robberies: u8_(&mut r)?,
        })
    }
}

/// One illegal business type (0x84-byte record at game `+0xA2C + i * 0x84`, reader `0x4FB0E0`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IllegalBusiness {
    /// `+0x00` char[0x41] (no length check).
    pub name: String,
    /// `+0x41` PG: profit group.
    pub profit_group: u8,
    /// `+0x42` CC Grp: the row of the `illegal profit.txt` table this type uses (`IllegalProfit_lookup` 0x4FB880:
    /// `table[row × rows + min(r+0x6C >> 6, rows − 1)]`, `sim::business_week::illegal_profit`).
    pub city_capacity_group: u8,
    /// `+0x43` RCG: running cost group.
    pub running_cost_group: u8,
    /// `+0x44` Lvmin.
    pub land_value_min: u8,
    /// `+0x45` Lvmax.
    pub land_value_max: u8,
    /// `+0x46` Time.
    pub setup_time: u8,
    /// `+0x47` Content.
    pub contents: u8,
    /// `+0x48` Popul.
    pub populace: u8,
    /// `+0x49` IC.
    pub inherent_costs: u8,
    /// `+0x4A` SV.
    pub stock_value: u8,
    /// `+0x4B` Size.
    pub size: u8,
    /// `+0x4C` IP.
    pub inherent_profit: u8,
    /// `+0x4D` bref.
    pub building_ref: u8,
    /// `+0x68` Set up.
    pub setup_cost: i32,
    /// `+0x4E` Union.
    pub union: u8,
    /// `+0x4F` Capacit.
    pub capacity: u8,
    /// `+0x50` Liquor.
    pub liquor: u8,
    /// `+0x51` Stolen.
    pub stolen: u8,
    /// `+0x52` C.feit.
    pub counterfeit: u8,
    /// `+0x53` S.plier.
    pub supplier: u8,
    /// `+0x54` Consumer.
    pub consumer: u8,
    /// Pointers `+0x70..+0x80`: "a", "The", "At the", "Of the", "On the" phrases.
    pub phrases: [String; 5],
}

impl IllegalBusiness {
    /// The loader `0x4FB6A0` always reads exactly 15 records (no count in the file).
    pub const COUNT: usize = 15;

    pub fn parse(r: &mut TextReader) -> Result<IllegalBusiness> {
        let mut b = IllegalBusiness { name: r.string()?, ..Default::default() };
        b.profit_group = u8_(r)?;
        b.city_capacity_group = u8_(r)?;
        b.running_cost_group = u8_(r)?;
        b.land_value_min = u8_(r)?;
        b.land_value_max = u8_(r)?;
        b.setup_time = u8_(r)?;
        b.contents = u8_(r)?;
        b.populace = u8_(r)?;
        b.inherent_costs = u8_(r)?;
        b.stock_value = u8_(r)?;
        b.size = u8_(r)?;
        b.inherent_profit = u8_(r)?;
        b.building_ref = u8_(r)?;
        b.setup_cost = r.int()?;
        b.union = u8_(r)?;
        b.capacity = u8_(r)?;
        b.liquor = u8_(r)?;
        b.stolen = u8_(r)?;
        b.counterfeit = u8_(r)?;
        b.supplier = u8_(r)?;
        b.consumer = u8_(r)?;
        for p in b.phrases.iter_mut() {
            *p = r.string()?;
        }
        Ok(b)
    }

    pub fn parse_all(data: &[u8]) -> Result<Vec<IllegalBusiness>> {
        let mut r = TextReader::new(data);
        (0..Self::COUNT).map(|_| Self::parse(&mut r)).collect()
    }

    /// The save record (chunk 1, `formats::save::economy::IllegalBusiness`) of this table record, as the loader
    /// `0x4FB0E0` leaves the game's `+0xA2C + i * 0x84` after `Game_new_city`'s table load: the `+0x41` bytes, the
    /// set-up cost `+0x68` and the `+0x50` bytes come from the file, `+0x6C` is **zeroed** by the loader (the rackets'
    /// column, which `Block_set_type`'s contracts add 0x40 to) and the tallies `+0x56` / `+0x5E` are weekly counts
    /// (0 for a new city). The name and the five phrases stay the caller's (they equal the table's, test
    /// `saved_game_strings_are_the_tables`).
    pub fn to_save(&self) -> crate::save::economy::IllegalBusiness {
        crate::save::economy::IllegalBusiness {
            name: None,
            b_41: [
                self.profit_group,
                self.city_capacity_group,
                self.running_cost_group,
                self.land_value_min,
                self.land_value_max,
                self.setup_time,
                self.contents,
                self.populace,
                self.inherent_costs,
                self.stock_value,
                self.size,
                self.inherent_profit,
                self.building_ref,
                self.union,
                self.capacity,
            ],
            b_56: Default::default(),
            b_5e: Default::default(),
            u_68: self.setup_cost as u16,
            u_6c: 0,
            b_50: [self.liquor, self.stolen, self.counterfeit, self.supplier, self.consumer],
            phrases: None,
        }
    }
}

/// `illegal profit.txt` (loader `0x4FB740`): `rows cols` at `+0x7BC`/`+0x7C0`, then `rows` lines of `cols`
/// ints stored **transposed** in the array at `+0x7C4`: file value (row, col) goes to `[col * rows + row]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IllegalProfit {
    /// Row `i` = `i + 1` businesses of the type present.
    pub rows: i32,
    pub cols: i32,
    /// The game's array, column-major: `values[col * rows + row]`; profit ratio × 100.
    pub values: Vec<i32>,
}

impl IllegalProfit {
    pub fn parse(data: &[u8]) -> Result<IllegalProfit> {
        let mut r = TextReader::new(data);
        let rows = r.int()?;
        let cols = r.int()?;
        let (nr, nc) = (rows.max(0) as usize, cols.max(0) as usize);
        let mut values = vec![0; nr * nc];
        for row in 0..nr {
            for col in 0..nc {
                values[col * nr + row] = r.int()?;
            }
        }
        Ok(IllegalProfit { rows, cols, values })
    }

    pub fn get(&self, row: usize, col: usize) -> i32 {
        self.values[col * self.rows as usize + row]
    }
}

#[cfg(test)]
mod tests {
    use super::super::{files, load};
    use super::*;

    fn data(name: &str) -> Option<Vec<u8>> {
        crate::test_game_dir().map(|g| load(&g, name).unwrap())
    }

    #[test]
    fn pack_income_groups_accepts_a_valid_table_and_rejects_each_fault() {
        let text = |cols: i32, f: &dyn Fn(i32, i32) -> i32| {
            format!("{cols}\n") + &(0..16).map(|r| (0..cols).map(|c| f(r, c).to_string()).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n") + "\n"
        };
        let good = text(4, &|r, c| (r + c) % 18);
        let t = LandValueTable::parse_pack_income(good.as_bytes()).unwrap();
        assert_eq!((t.columns, t.rows.len(), t.rows[15][3]), (4, 16, 0));
        assert_eq!(LandValueTable::parse(good.as_bytes()).unwrap(), t);
        let err = |s: &str| LandValueTable::parse_pack_income(s.as_bytes()).unwrap_err().to_string();
        assert!(err(&text(0, &|_, _| 0)).contains("0 columns"));
        assert!(err(&text(65, &|_, _| 0)).contains("65 columns"));
        assert!(err(&text(4, &|r, c| if (r, c) == (3, 2) { 18 } else { 0 })).contains("row 3 column 2 is 18"));
        assert!(err(&text(4, &|r, c| if (r, c) == (3, 2) { -1 } else { 0 })).contains("row 3 column 2 is -1"));
        assert!(err(&good.lines().take(15).collect::<Vec<_>>().join("\n")).contains("expected a number"));
        assert!(err(&(good + "1\n")).contains("after its last row"));
    }

    #[test]
    fn pack_income_groups_are_checked_against_the_economics_profit_groups() {
        let eco = |g: u8| Economics { total: 1, groups: vec![], businesses: vec![Business { profit_group: g, ..Default::default() }] };
        let t = LandValueTable { columns: 4, rows: vec![vec![0; 4]; 16] };
        assert!(t.cross_check_income(&eco(3)).is_ok());
        let e = t.cross_check_income(&eco(4)).unwrap_err().to_string();
        assert!(e.contains("4 columns") && e.contains("business 0") && e.contains("profit group 4"), "{e}");
    }

    #[test]
    fn economics() {
        let Some(d) = data(files::ECONOMICS) else { return };
        let e = Economics::parse(&d).unwrap();
        assert_eq!(e.total, 171);
        let counts: Vec<_> = e.groups.iter().map(|g| (g.id, g.count)).collect();
        assert_eq!(counts.len(), 8);
        let a = &e.businesses[0];
        assert!(!a.name.is_empty());
        assert!(a.city_capacity_min <= a.city_capacity_max);
        assert_eq!(a.phrases.len(), 5);
        let ab = &e.group(1)[0];
        assert_eq!(ab.group, 1);
        assert!(!ab.name.is_empty());
        assert_eq!(e.businesses.last().unwrap().phrases.len(), 5);
        // every name fits the game's 32-byte buffer (with NUL)
        assert!(e.businesses.iter().all(|b| b.name.len() < 32));
    }

    #[test]
    fn small_economy_tables() {
        let Some(d) = data(files::RUNNING_COSTS) else { return };
        let rc = LandValueTable::parse(&d).unwrap();
        assert_eq!(rc.columns, 8);
        assert!(rc.rows.iter().all(|row| row.len() == 8));
        let ig = LandValueTable::parse(&data(files::INCOME_GROUPS).unwrap()).unwrap();
        assert_eq!(ig.columns, 41);
        let el = LandValueTable::parse(&data(files::EMPTY_LAND_COST).unwrap()).unwrap();
        assert_eq!((el.columns, el.rows[0][0], el.rows[15][0]), (1, 40, 640));
        let ms = MarketShare::parse(&data(files::MARKET_SHARE).unwrap()).unwrap();
        assert_eq!(ms.factors.len(), 40);
        let lv = LandValueReductions::parse(&data(files::LAND_VALUE_REDUCTIONS).unwrap()).unwrap();
        assert_eq!((lv.fires, lv.bombs, lv.kills, lv.kidnaps, lv.robberies), (16, 32, 32, 16, 16));
    }

    #[test]
    fn illegal_tables() {
        let Some(d) = data(files::ILLEGAL_ECONOMICS) else { return };
        let ie = IllegalBusiness::parse_all(&d).unwrap();
        assert!(!ie[0].name.is_empty());
        assert_eq!(ie[14].phrases.len(), 5);
        assert!(ie.iter().all(|b| b.name.len() < 0x41));
        let ip = IllegalProfit::parse(&data(files::ILLEGAL_PROFIT).unwrap()).unwrap();
        assert_eq!((ip.rows, ip.cols), (27, 5));
        assert_eq!((ip.get(0, 0), ip.get(0, 1), ip.get(0, 4)), (100, 270, 150));
        assert_eq!(ip.values[1], 100); // row 1 col 0: the game's array is column-major
    }
}
