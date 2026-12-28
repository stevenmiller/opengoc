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
#[derive(canonical::Encode)]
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
#[derive(canonical::Encode)]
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
#[derive(canonical::Encode)]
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

// ---- pack-supplied ECONOMICS (stage 5 step 8, docs/status/stage5-step8.md) ----------------------------------------

/// Record numbers the code names (docs/status/stage5-step6.md section 1.3): the commercial landmark records with
/// their own 3 x 3 builders, the industrial landmark records (block types 4, 7 and 9), and the commercial records
/// whose buildings are three tiles wide (each needs a part table in the location data under its number).
pub const PACK_LANDMARKS_COMMERCIAL: [usize; 3] = [0x1F, 0x43, 0x44];
pub const PACK_LANDMARKS_INDUSTRIAL: [usize; 3] = [0x7C, 0x8B, 0x8E];
pub const PACK_SIZE3: [usize; 14] = [0x4, 0x5, 0xF, 0x13, 0x1A, 0x30, 0x47, 0x49, 0x4F, 0x5F, 0x60, 0x66, 0x67, 0x6E];
/// Most records of a group the code can address (the type is a byte added to the group's first record).
pub const PACK_MAX_GROUP: i32 = 255;
/// Longest name or phrase of a pack record.
pub const PACK_MAX_NAME: usize = 31;
/// Largest money number of a record (set-up cost, float, capacities): well inside 32 bits and the 16-bit sums the
/// weekly rules keep.
pub const PACK_MAX_MONEY: i32 = 1_000_000;

impl Business {
    /// Strict read of one pack record (the install syntax): every number range-checked, nothing wrapped.
    fn parse_pack(r: &mut TextReader, at: &str) -> Result<Business> {
        let name = r.string()?;
        pack_text(&format!("{at}: the name"), &name, PACK_MAX_NAME)?;
        let mut b = Business { name, ..Default::default() };
        let mut byte = |r: &mut TextReader, what: &str| pack_num(r, &format!("{at}: {what}"), 0, 255).map(|v| v as u8);
        b.profit_group = byte(r, "profit_group")?;
        b.city_capacity = pack_num(r, &format!("{at}: city_capacity"), 0, PACK_MAX_MONEY)?;
        b.city_capacity_min = pack_num(r, &format!("{at}: city_capacity_min"), 0, PACK_MAX_MONEY)?;
        b.city_capacity_max = pack_num(r, &format!("{at}: city_capacity_max"), 0, PACK_MAX_MONEY)?;
        b.number_present = pack_num(r, &format!("{at}: number_present"), 0, 0)?;
        b.running_cost_group = byte(r, "running_cost_group")?;
        b.land_value_min = byte(r, "land_value_min")?;
        b.land_value_max = byte(r, "land_value_max")?;
        b.setup_time = byte(r, "setup_time")?;
        b.float_max = pack_num(r, &format!("{at}: float_max"), 0, PACK_MAX_MONEY)?;
        b.protection = pack_num(r, &format!("{at}: protection"), 0, 32767)? as i16;
        b.contents = pack_num(r, &format!("{at}: contents_kind"), 0, 4)? as u8;
        b.populace = byte(r, "populace_kind")?;
        b.produce = pack_num(r, &format!("{at}: produce_kind"), 0, 14)? as u8;
        b.kind = pack_num(r, &format!("{at}: business_kind"), 0, 12)? as u8;
        b.size = pack_num(r, &format!("{at}: size_tiles"), 0, 9)? as u8;
        b.clothes = byte(r, "clothes_kind")?;
        b.inherent_costs = byte(r, "inherent_costs")?;
        b.stock_value = byte(r, "stock_value")?;
        b.inherent_profit = byte(r, "inherent_profit")?;
        b.building_ref = byte(r, "building_ref")?;
        b.setup_cost = pack_num(r, &format!("{at}: setup_cost"), 0, PACK_MAX_MONEY)?;
        b.union = pack_num(r, &format!("{at}: union_kind"), 0, 3)? as u8;
        b.police_guard_min = byte(r, "police_guard_min")?;
        b.police_guard_max = byte(r, "police_guard_max")?;
        b.police_patrol_min = byte(r, "police_patrol_min")?;
        b.police_patrol_max = byte(r, "police_patrol_max")?;
        b.fbi_guard = byte(r, "fbi_guard")?;
        b.capacity = byte(r, "capacity_value")?;
        for (f, what) in [(&mut b.liquor, "liquor_flag"), (&mut b.stolen, "stolen_flag"), (&mut b.counterfeit, "counterfeit_flag"), (&mut b.supplier, "supplier_flag"), (&mut b.consumer, "consumer_flag")] {
            *f = pack_num(r, &format!("{at}: {what}"), 0, 1)? as u8;
        }
        b.p_out_min = byte(r, "police_out_min")?;
        b.p_out_max = byte(r, "police_out_max")?;
        for (k, p) in b.phrases.iter_mut().enumerate() {
            *p = r.string()?;
            pack_text(&format!("{at}: phrase {k}"), p, PACK_MAX_NAME)?;
        }
        if b.land_value_min > b.land_value_max {
            return invalid(format!("{at}: land_value_min {} is above land_value_max {}", b.land_value_min, b.land_value_max));
        }
        if !(b.city_capacity_min <= b.city_capacity && b.city_capacity <= b.city_capacity_max) {
            return invalid(format!("{at}: city capacity {} is outside its minimum {} and maximum {}", b.city_capacity, b.city_capacity_min, b.city_capacity_max));
        }
        if b.police_guard_min > b.police_guard_max || b.police_patrol_min > b.police_patrol_max || b.p_out_min > b.p_out_max {
            return invalid(format!("{at}: a police minimum is above its maximum"));
        }
        Ok(b)
    }

    /// The numbers of this record that a pack sets in a game's economy chunk: profit group, running cost group,
    /// land value range, set-up time, protection, inherent costs, stock value, inherent profit, building reference,
    /// the three capacities, float maximum and set-up cost. The structural columns (kinds, size, contents, goods
    /// flags, police numbers) stay the scenario's; the number present is the game's own.
    pub fn apply_numbers(&self, r: &mut crate::save::economy::Business) {
        r.profit_group = self.profit_group;
        r.running_cost_group = self.running_cost_group;
        r.lv_min = self.land_value_min;
        r.lv_max = self.land_value_max;
        r.time = self.setup_time;
        r.protection = self.protection as u16;
        r.b_3c[6] = self.inherent_costs;
        r.b_3c[7] = self.stock_value;
        r.b_3c[8] = self.inherent_profit;
        r.b_3c[9] = self.building_ref;
        r.i_58[0] = self.city_capacity as u32;
        r.i_58[1] = self.city_capacity_min as u32;
        r.i_58[2] = self.city_capacity_max as u32;
        r.i_58[4] = self.float_max as u32;
        r.i_58[5] = self.setup_cost as u32;
    }
}

impl Economics {
    /// Strict parse of a pack-supplied `ECONOMICS` (the install syntax: `total`, `groups`, then per group `count id`
    /// and its records): exactly 8 groups with the ids 0 to 7 in that order (the code's slots follow the order),
    /// `total` equal to the sum of the counts, at most 255 records per group, the single-record groups (empty land,
    /// the two residential kinds, the warehouse) with exactly one record, the charity and municipal groups with at
    /// least three (the generator addresses their sub-types 0 to 2), the commercial and industrial groups big enough
    /// to hold the landmark and three-tile records the code names by number ([`PACK_LANDMARKS_COMMERCIAL`],
    /// [`PACK_LANDMARKS_INDUSTRIAL`], [`PACK_SIZE3`]), and every record range-checked. Errors name the record and
    /// field. Cross-references to other tables are [`Economics::cross_check_pack`].
    pub fn parse_pack(data: &[u8]) -> Result<Economics> {
        let mut r = TextReader::new(data);
        let total = pack_num(&mut r, "economics total", 1, 4096)?;
        let ngroups = pack_num(&mut r, "economics groups", 8, 8)?;
        let mut businesses = Vec::new();
        let mut groups = Vec::new();
        for want in 0..ngroups {
            let count = pack_num(&mut r, &format!("economics group {want} count"), 1, PACK_MAX_GROUP)?;
            let id = pack_num(&mut r, &format!("economics group {want} id"), want, want)?;
            groups.push(BusinessGroup { id, first: businesses.len(), count });
            for k in 0..count {
                let at = format!("economics group {id} record {k}");
                let mut b = Business::parse_pack(&mut r, &at)?;
                b.group = id as u8;
                businesses.push(b);
            }
        }
        if !r.only_blanks_left() {
            return invalid("economics has data after its last record".into());
        }
        if businesses.len() != total as usize {
            return invalid(format!("economics: the groups hold {} records but total is {total}", businesses.len()));
        }
        let count = |id: i32| groups[id as usize].count;
        for id in [2, 3, 4, 7] {
            if count(id) != 1 {
                return invalid(format!("economics group {id} must have exactly 1 record, it has {}", count(id)));
            }
        }
        for id in [5, 6] {
            if count(id) < 3 {
                return invalid(format!("economics group {id} must have at least 3 records, it has {}", count(id)));
            }
        }
        let (c0, c1) = (count(0) as usize, count(1) as usize);
        if let Some(m) = PACK_LANDMARKS_COMMERCIAL.iter().chain(&PACK_SIZE3).find(|&&m| m >= c0) {
            return invalid(format!("economics: commercial group has {c0} records but the code names record {m:#x} in it"));
        }
        if let Some(m) = PACK_LANDMARKS_INDUSTRIAL.iter().find(|&&m| m < c0 || m >= c0 + c1) {
            return invalid(format!("economics: the industrial group (records {c0} to {}) must hold the landmark record {m:#x} the code names", c0 + c1 - 1));
        }
        Ok(Economics { total, groups, businesses })
    }

    /// Cross-references of a pack-supplied list: every profit group has a column of the income table, every building
    /// reference a column of the running costs table (the weekly rules read both), and the
    /// business suspicion table has a row for every commercial and industrial record.
    pub fn cross_check_pack(&self, income_columns: u8, running_columns: u8, suspicion_rows: usize) -> Result<()> {
        for (i, b) in self.businesses.iter().enumerate() {
            if b.profit_group >= income_columns {
                return invalid(format!("economics record {i} has profit group {} but the income groups table has {income_columns} columns", b.profit_group));
            }
            // the weekly cost reads the running-cost column of the building reference (the running cost group byte
            // has no reader in this port)
            if b.building_ref >= running_columns {
                return invalid(format!("economics record {i} has building reference {} but the running costs table has {running_columns} columns", b.building_ref));
            }
        }
        let legal = (self.groups[0].count + self.groups[1].count) as usize;
        if legal > suspicion_rows {
            return invalid(format!("economics has {legal} commercial and industrial records but the business suspicion table has {suspicion_rows} rows"));
        }
        Ok(())
    }
}

/// `RunningCosts.txt`, `Income Groups.txt` and `Empty Land Cost.txt` (loaders `0x46EA10`, `0x46EB10`,
/// `0x46EC10`): a byte column count (`+0x4C` / `+0x54` / `+0x5C`), then **16 rows** (land value / 16) of
/// `columns` shorts each (pointer to 16 row pointers at `+0x50` / `+0x58` / `+0x60`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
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
    /// Strict parse of a pack-supplied `INCOME_GROUPS`: a column count of 1 to [`PACK_MAX_COLUMNS`], then
    /// [`ROWS`] rows of that many cells, each 0 to [`PACK_MAX_CELL`], nothing after the last cell. A cell is read two
    /// ways: as the weekly income of a profit group at a land value band (the economy chunk's income table) and, by the
    /// new-city HQ search, as an income class, where 15 to 17 marks a business an HQ may take over.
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
                if !(0..=Self::PACK_MAX_CELL).contains(&v) {
                    return invalid(format!("income groups row {row} column {col} is {v}, expected 0 to {}", Self::PACK_MAX_CELL));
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

    /// Largest cell a pack-supplied running-cost or empty-land table may have (the cells are 16 bits).
    pub const PACK_MAX_CELL: i32 = 32767;

    /// Strict parse of a pack-supplied `RUNNING_COSTS` (`EMPTY_LAND_COST` with `exact_columns == Some(1)`): a column
    /// count of 1 to 64, [`ROWS`] rows of that many cells, each 0 to [`PACK_MAX_CELL`], nothing after the last cell.
    pub fn parse_pack_cost(data: &[u8], what: &str, exact_columns: Option<i32>) -> Result<LandValueTable> {
        let mut r = TextReader::new(data);
        let (lo, hi) = exact_columns.map_or((1, 64), |c| (c, c));
        let columns = pack_num(&mut r, &format!("{what} columns"), lo, hi)?;
        let mut rows = Vec::with_capacity(Self::ROWS);
        for row in 0..Self::ROWS {
            let mut cells = Vec::with_capacity(columns as usize);
            for col in 0..columns {
                cells.push(pack_num(&mut r, &format!("{what} row {row} column {col}"), 0, Self::PACK_MAX_CELL)? as i16);
            }
            rows.push(cells);
        }
        if !r.only_blanks_left() {
            return invalid(format!("{what} has data after its last row"));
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
#[derive(canonical::Encode)]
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

impl MarketShare {
    /// Most entries a pack-supplied table may have (the owner counts it covers; the lookup caps at the last entry).
    pub const PACK_MAX_ENTRIES: i32 = 64;

    /// Strict parse of a pack-supplied `MARKET_SHARE`: an entry count of 1 to [`PACK_MAX_ENTRIES`], then that many
    /// lines `number factor`. The number is the count of businesses owned and must be 1, 2, 3, ... in order (the
    /// install reader ignores the column; the pack makes it a checked label); the factor is a percentage of the
    /// full cost, 1 to 255. Nothing may follow the last line. Errors name the entry.
    pub fn parse_pack(data: &[u8]) -> Result<MarketShare> {
        let mut r = TextReader::new(data);
        let n = pack_num(&mut r, "market share entries", 1, Self::PACK_MAX_ENTRIES)?;
        let (mut factors, mut numbers) = (Vec::new(), Vec::new());
        for i in 0..n {
            let number = pack_num(&mut r, &format!("market share entry {i} number owned"), i + 1, i + 1)?;
            let factor = pack_num(&mut r, &format!("market share entry {i} factor"), 1, 255)?;
            numbers.push(number);
            factors.push(factor as u8);
        }
        if !r.only_blanks_left() {
            return invalid("market share has data after its last entry".into());
        }
        Ok(MarketShare { factors, numbers })
    }
}

/// `Land Value Reductions.txt` (loader `0x46EDF0`): 5 bytes at `+0x6D..+0x71`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[derive(canonical::Encode)]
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
#[derive(canonical::Encode)]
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
#[derive(canonical::Encode)]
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

/// A number of a pack-supplied table, range-checked (the install parsers wrap to a byte instead).
pub(crate) fn pack_num(r: &mut TextReader, what: &str, lo: i32, hi: i32) -> Result<i32> {
    let v = r.int()?;
    if !(lo..=hi).contains(&v) {
        return invalid(format!("{what} is {v}, expected {lo} to {hi}"));
    }
    Ok(v)
}

/// A text of a pack-supplied table: 1 to `max` printable ASCII characters, no leading space or `#` (the reader
/// would drop or skip them), no trailing space.
pub(crate) fn pack_text(what: &str, s: &str, max: usize) -> Result<()> {
    if !(1..=max).contains(&s.len()) || !s.bytes().all(|b| (0x20..0x7F).contains(&b)) || s.starts_with([' ', '#']) || s.ends_with(' ') {
        return invalid(format!("{what} is not 1 to {max} printable ASCII characters (no leading space or `#`, no trailing space)"));
    }
    Ok(())
}

impl IllegalBusiness {
    /// Longest name or phrase of a pack record (the record's name buffer holds 0x41 bytes with its terminator; the
    /// pack keeps well inside it, as the screens that print the name are only known to work with short ones).
    pub const PACK_MAX_TEXT: usize = 40;
    /// Largest set-up cost: the save record stores it in 16 bits.
    pub const PACK_MAX_SETUP_COST: i32 = 65535;

    /// Strict parse of a pack-supplied `ILLEGAL_ECONOMICS`: exactly [`COUNT`] records in the table syntax (name,
    /// 13 bytes, set-up cost, 7 bytes, five phrases), each number in its field's range with no wrapping, land value
    /// minimum not above the maximum, the five goods flags 0 or 1, set-up cost 0 to [`PACK_MAX_SETUP_COST`], plain
    /// short text, nothing after the last record. Errors name the record and field. The groups that index other
    /// tables are checked by [`IllegalBusiness::cross_check_pack`].
    pub fn parse_pack_all(data: &[u8]) -> Result<Vec<IllegalBusiness>> {
        let mut r = TextReader::new(data);
        let mut out = Vec::with_capacity(Self::COUNT);
        for i in 0..Self::COUNT {
            let at = |what: &str| format!("illegal economics record {i}: {what}");
            let name = r.string()?;
            pack_text(&at("the name"), &name, Self::PACK_MAX_TEXT)?;
            let mut b = IllegalBusiness { name, ..Default::default() };
            {
                let mut byte = |what: &str, hi: i32| pack_num(&mut r, &at(what), 0, hi).map(|v| v as u8);
                b.profit_group = byte("profit_group", 255)?;
                b.city_capacity_group = byte("capacity_group", 255)?;
                b.running_cost_group = byte("running_cost_group", 255)?;
                b.land_value_min = byte("land_value_min", 255)?;
                b.land_value_max = byte("land_value_max", 255)?;
                b.setup_time = byte("setup_time", 255)?;
                b.contents = byte("contents_kind", 4)?;
                b.populace = byte("populace_kind", 255)?;
                b.inherent_costs = byte("inherent_costs", 255)?;
                b.stock_value = byte("stock_value", 255)?;
                b.size = byte("size_tiles", 255)?;
                b.inherent_profit = byte("inherent_profit", 255)?;
                b.building_ref = byte("building_ref", 255)?;
            }
            b.setup_cost = pack_num(&mut r, &at("setup_cost"), 0, Self::PACK_MAX_SETUP_COST)?;
            {
                let mut byte = |what: &str, hi: i32| pack_num(&mut r, &at(what), 0, hi).map(|v| v as u8);
                b.union = byte("union_kind", 255)?;
                b.capacity = byte("capacity_value", 255)?;
                b.liquor = byte("liquor_flag", 1)?;
                b.stolen = byte("stolen_flag", 1)?;
                b.counterfeit = byte("counterfeit_flag", 1)?;
                b.supplier = byte("supplier_flag", 1)?;
                b.consumer = byte("consumer_flag", 1)?;
            }
            if b.land_value_min > b.land_value_max {
                return invalid(at(&format!("land_value_min {} is above land_value_max {}", b.land_value_min, b.land_value_max)));
            }
            for (k, p) in b.phrases.iter_mut().enumerate() {
                *p = r.string()?;
                pack_text(&at(&format!("phrase {k}")), p, Self::PACK_MAX_TEXT)?;
            }
            out.push(b);
        }
        if !r.only_blanks_left() {
            return invalid("illegal economics has data after its last record".into());
        }
        Ok(out)
    }

    /// Cross-check of a pack-supplied record list against the tables its groups index: the profit group needs a
    /// column of the income-groups table, the building reference a column of the running-costs table (both read by
    /// the weekly income and cost of an illegal business) and the capacity group a column of the illegal profit
    /// table. A group past the end would be read as 0 or out of range.
    pub fn cross_check_pack(list: &[IllegalBusiness], income_columns: u8, running_columns: u8, profit_cols: i32) -> Result<()> {
        for (i, b) in list.iter().enumerate() {
            if b.profit_group >= income_columns {
                return invalid(format!("illegal economics record {i} has profit group {} but the income groups table has {income_columns} columns", b.profit_group));
            }
            if b.building_ref >= running_columns {
                return invalid(format!("illegal economics record {i} has building reference {} but the running costs table has {running_columns} columns", b.building_ref));
            }
            if i32::from(b.city_capacity_group) >= profit_cols {
                return invalid(format!("illegal economics record {i} has capacity group {} but the illegal profit table has {profit_cols} columns", b.city_capacity_group));
            }
        }
        Ok(())
    }
}

impl IllegalProfit {
    /// Rows a pack-supplied table may have (businesses present) and columns (capacity groups).
    pub const PACK_MAX_ROWS: i32 = 64;
    pub const PACK_MAX_COLS: i32 = 32;
    /// Largest cell (profit ratio times 100). The weekly income multiplies it into a 16-bit result, so the pack keeps
    /// it small; no consumer needs more.
    pub const PACK_MAX_VALUE: i32 = 1000;

    /// Strict parse of a pack-supplied `ILLEGAL_PROFIT`: `rows cols` (1 to [`PACK_MAX_ROWS`], 1 to
    /// [`PACK_MAX_COLS`]), then `rows` lines of `cols` cells, each 0 to [`PACK_MAX_VALUE`], nothing after the last
    /// cell. The layout and the transposed storage are the install parser's.
    pub fn parse_pack(data: &[u8]) -> Result<IllegalProfit> {
        let mut r = TextReader::new(data);
        let rows = pack_num(&mut r, "illegal profit rows", 1, Self::PACK_MAX_ROWS)?;
        let cols = pack_num(&mut r, "illegal profit columns", 1, Self::PACK_MAX_COLS)?;
        let (nr, nc) = (rows as usize, cols as usize);
        let mut values = vec![0; nr * nc];
        for row in 0..nr {
            for col in 0..nc {
                values[col * nr + row] = pack_num(&mut r, &format!("illegal profit row {row} column {col}"), 0, Self::PACK_MAX_VALUE)?;
            }
        }
        if !r.only_blanks_left() {
            return invalid("illegal profit has data after its last cell".into());
        }
        Ok(IllegalProfit { rows, cols, values })
    }
}

impl LandValueReductions {
    /// Strict parse of a pack-supplied `LAND_VALUE_REDUCTIONS`: five numbers (fires, bombs, kills, kidnaps,
    /// robberies), each 0 to 255 with no wrapping, nothing after the fifth. Nothing in this port reads the values
    /// (`TODO(verify)`: their unit), so the limit is the byte the save keeps.
    pub fn parse_pack(data: &[u8]) -> Result<LandValueReductions> {
        let mut r = TextReader::new(data);
        let mut v = [0u8; 5];
        for (b, what) in v.iter_mut().zip(["fire", "bomb", "kill", "kidnap", "robbery"]) {
            *b = pack_num(&mut r, &format!("land value reduction for {what}"), 0, 255)? as u8;
        }
        if !r.only_blanks_left() {
            return invalid("land value reductions has data after its fifth number".into());
        }
        Ok(LandValueReductions { fires: v[0], bombs: v[1], kills: v[2], kidnaps: v[3], robberies: v[4] })
    }
}

#[cfg(test)]
mod tests {
    use super::super::{files, load};
    use super::*;

    fn data(name: &str) -> Option<Vec<u8>> {
        crate::test_game_dir().map(|g| load(&g, name).unwrap())
    }

    fn illegal_text(edit: &dyn Fn(usize, &mut Vec<String>)) -> String {
        (0..IllegalBusiness::COUNT)
            .map(|i| {
                let mut l = vec![
                    format!("Venture {i}"),
                    format!("{} 1 2 20 90 3 1 2 4 5 1 1 {}", i % 5, i % 3),
                    "1500".to_string(),
                    "1 8 1 0 0 0 1".to_string(),
                ];
                l.extend(["a", "The", "At the", "Of the", "On the"].map(String::from));
                edit(i, &mut l);
                l.join("\n") + "\n"
            })
            .collect()
    }

    #[test]
    fn pack_illegal_economics_accepts_a_valid_table_and_rejects_each_fault() {
        let good = illegal_text(&|_, _| {});
        let t = IllegalBusiness::parse_pack_all(good.as_bytes()).unwrap();
        assert_eq!((t.len(), t[4].name.as_str(), t[4].profit_group, t[4].setup_cost, t[4].capacity, t[4].liquor, t[4].phrases[2].as_str()), (15, "Venture 4", 4, 1500, 8, 1, "At the"));
        assert_eq!(IllegalBusiness::parse_all(good.as_bytes()).unwrap(), t);
        let err = |s: &str| IllegalBusiness::parse_pack_all(s.as_bytes()).unwrap_err().to_string();
        let line = |n: usize, v: &'static str| illegal_text(&move |i, l| if i == 6 { l[n] = v.to_string() });
        assert!(err(&line(1, "1 1 2 20 90 3 5 2 4 5 1 1 0")).contains("record 6: contents_kind is 5, expected 0 to 4"));
        assert!(err(&line(1, "1 1 2 20 90 3 1 2 4 5 1 1 256")).contains("building_ref is 256"));
        assert!(err(&line(1, "1 1 2 90 20 3 1 2 4 5 1 1 0")).contains("land_value_min 90 is above land_value_max 20"));
        assert!(err(&line(1, "1 1 2 20 90 3 1 2 4 5 1 -1 0")).contains("inherent_profit is -1"));
        assert!(err(&line(2, "65536")).contains("setup_cost is 65536"));
        assert!(err(&line(3, "1 8 2 0 0 0 1")).contains("liquor_flag is 2") && err(&line(3, "1 8 1 2 0 0 1")).contains("stolen_flag is 2"));
        assert!(err(&line(0, "Bad\u{e9}")).contains("record 6: the name"));
        assert!(err(&line(0, "Trailing ")).contains("record 6: the name"));
        assert!(err(&illegal_text(&|i, l| if i == 6 { l[4] = "x".repeat(41) })).contains("record 6: phrase 0"));
        assert!(err(&good.lines().take(9 * 14).collect::<Vec<_>>().join("\n")).contains("expected"));
        assert!(err(&(good + "1\n")).contains("after its last record"));
    }

    #[test]
    fn pack_illegal_economics_groups_must_fit_the_tables_they_index() {
        let t = IllegalBusiness::parse_pack_all(illegal_text(&|_, _| {}).as_bytes()).unwrap();
        // the sample has profit groups 0 to 4, building references 0 to 2, capacity groups 1 (always)
        assert!(IllegalBusiness::cross_check_pack(&t, 5, 3, 2).is_ok());
        assert!(IllegalBusiness::cross_check_pack(&t, 4, 3, 2).unwrap_err().to_string().contains("record 4 has profit group 4 but the income groups table has 4 columns"));
        assert!(IllegalBusiness::cross_check_pack(&t, 5, 2, 2).unwrap_err().to_string().contains("record 2 has building reference 2 but the running costs table has 2 columns"));
        assert!(IllegalBusiness::cross_check_pack(&t, 5, 3, 1).unwrap_err().to_string().contains("capacity group 1 but the illegal profit table has 1 columns"));
    }

    #[test]
    fn pack_illegal_profit_accepts_a_valid_table_and_rejects_each_fault() {
        let text = |rows: i32, cols: i32, f: &dyn Fn(i32, i32) -> i32| {
            format!("{rows} {cols}\n") + &(0..rows).map(|r| (0..cols).map(|c| f(r, c).to_string()).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n") + "\n"
        };
        let good = text(3, 4, &|r, c| 10 * r + c);
        let t = IllegalProfit::parse_pack(good.as_bytes()).unwrap();
        assert_eq!((t.rows, t.cols, t.get(2, 3), t.values[1]), (3, 4, 23, 10));
        assert_eq!(IllegalProfit::parse(good.as_bytes()).unwrap(), t);
        let err = |s: &str| IllegalProfit::parse_pack(s.as_bytes()).unwrap_err().to_string();
        assert!(err(&text(0, 4, &|_, _| 0)).contains("rows is 0"));
        assert!(err(&text(65, 4, &|_, _| 0)).contains("rows is 65"));
        assert!(err(&text(3, 33, &|_, _| 0)).contains("columns is 33"));
        assert!(err(&text(3, 4, &|r, c| if (r, c) == (1, 2) { 1001 } else { 0 })).contains("row 1 column 2 is 1001"));
        assert!(err(&text(3, 4, &|r, c| if (r, c) == (1, 2) { -5 } else { 0 })).contains("row 1 column 2 is -5"));
        assert!(err(&good.lines().take(3).collect::<Vec<_>>().join("\n")).contains("expected"));
        assert!(err(&(good + "1\n")).contains("after its last cell"));
    }

    #[test]
    fn pack_market_share_accepts_a_valid_table_and_rejects_each_fault() {
        let text = |n: i32, f: &dyn Fn(i32) -> (i32, i32)| {
            format!("{n}\n") + &(0..n).map(|i| { let (a, b) = f(i); format!("{a} {b}\n") }).collect::<String>()
        };
        let good = text(5, &|i| (i + 1, 100 - i));
        let t = MarketShare::parse_pack(good.as_bytes()).unwrap();
        assert_eq!((t.factors.clone(), t.numbers.clone()), (vec![100, 99, 98, 97, 96], vec![1, 2, 3, 4, 5]));
        assert_eq!(MarketShare::parse(good.as_bytes()).unwrap(), t);
        let err = |s: &str| MarketShare::parse_pack(s.as_bytes()).unwrap_err().to_string();
        assert!(err("0\n").contains("entries is 0"));
        assert!(err(&text(65, &|i| (i + 1, 50))).contains("entries is 65"));
        assert!(MarketShare::parse_pack(text(64, &|i| (i + 1, 255)).as_bytes()).is_ok());
        assert!(err(&text(5, &|i| (i + 1, if i == 2 { 0 } else { 9 }))).contains("entry 2 factor is 0"));
        assert!(err(&text(5, &|i| (i + 1, if i == 2 { 256 } else { 9 }))).contains("entry 2 factor is 256"));
        assert!(err(&text(5, &|i| (if i == 3 { 9 } else { i + 1 }, 9))).contains("entry 3 number owned is 9, expected 4 to 4"));
        assert!(err(&good.lines().take(4).collect::<Vec<_>>().join("\n")).contains("expected a number"));
        assert!(err(&(good + "1 1\n")).contains("after its last entry"));
    }

    #[test]
    fn pack_land_value_reductions_accepts_a_valid_table_and_rejects_each_fault() {
        let t = LandValueReductions::parse_pack(b"1\n2\n3\n4\n255\n").unwrap();
        assert_eq!((t.fires, t.bombs, t.kills, t.kidnaps, t.robberies), (1, 2, 3, 4, 255));
        assert_eq!(LandValueReductions::parse(b"1 2 3 4 255").unwrap(), t);
        let err = |s: &str| LandValueReductions::parse_pack(s.as_bytes()).unwrap_err().to_string();
        assert!(err("1 2 3 256 5").contains("for kidnap is 256"));
        assert!(err("1 2 -3 4 5").contains("for kill is -3"));
        assert!(err("1 2 3 4").contains("expected a number"));
        assert!(err("1 2 3 4 5 6").contains("after its fifth number"));
    }

    /// A pack economics text with `counts` records per group; `edit(group, k, record_text)` may change a record.
    fn eco_text(counts: [i32; 8], edit: &dyn Fn(i32, i32, String) -> String) -> String {
        let total: i32 = counts.iter().sum();
        let mut out = format!("{total}\n8\n");
        for (g, &n) in counts.iter().enumerate() {
            out += &format!("{n} {g}\n");
            for k in 0..n {
                let rec = format!("Trade {g} {k}\n3 100 70 130 0\n2 10 130 2 50 5\n0 0 0 0 1 0 1 5 20 3\n300\n0 0 0 0 0 0 0\n0 0 0 0 0\n0 0\nA\nThe\nAt the\nOf the\nOn the\n");
                out += &edit(g as i32, k, rec);
            }
        }
        out
    }

    const SHAPE: [i32; 8] = [117, 33, 1, 1, 1, 3, 14, 1];

    #[test]
    fn pack_economics_accepts_a_valid_list_and_rejects_each_fault() {
        let good = eco_text(SHAPE, &|_, _, r| r);
        let e = Economics::parse_pack(good.as_bytes()).unwrap();
        assert_eq!((e.total, e.businesses.len(), e.groups.len(), e.groups[1].first, e.businesses[117].group), (171, 171, 8, 117, 1));
        assert_eq!((e.businesses[0].name.as_str(), e.businesses[0].profit_group, e.businesses[0].city_capacity_max, e.businesses[0].setup_cost, e.businesses[0].inherent_profit), ("Trade 0 0", 3, 130, 300, 20));
        assert_eq!(Economics::parse(good.as_bytes()).unwrap(), e);
        let err = |s: &str| match Economics::parse_pack(s.as_bytes()) {
            Err(e) => e.to_string(),
            Ok(_) => panic!("accepted; first line that differs from the good text: {:?}", s.lines().zip(good.lines()).find(|(a, b)| a != b)),
        };
        let with = |g: i32, k: i32, from: &'static str, to: &'static str| eco_text(SHAPE, &move |gg, kk, r| if (gg, kk) == (g, k) { r.replacen(from, to, 1) } else { r });
        // structure
        assert!(err(&good.replacen("171\n", "170\n", 1)).contains("the groups hold 171 records but total is 170"));
        assert!(err(&good.replacen("\n8\n", "\n7\n", 1)).contains("economics groups is 7, expected 8 to 8"));
        assert!(err(&good.replacen("33 1\n", "33 2\n", 1)).contains("economics group 1 id is 2, expected 1 to 1"));
        assert!(err(&eco_text([117, 33, 2, 1, 1, 3, 14, 1], &|_, _, r| r)).contains("group 2 must have exactly 1 record, it has 2"));
        assert!(err(&eco_text([117, 33, 1, 1, 1, 2, 14, 1], &|_, _, r| r)).contains("group 5 must have at least 3 records, it has 2"));
        assert!(err(&eco_text([68, 33, 1, 1, 1, 3, 14, 1], &|_, _, r| r)).contains("code names record 0x44"));
        assert!(err(&eco_text([117, 20, 1, 1, 1, 3, 14, 1], &|_, _, r| r)).contains("industrial group (records 117 to 136) must hold the landmark record 0x8b"));
        assert!(err(&eco_text([130, 33, 1, 1, 1, 3, 14, 1], &|_, _, r| r)).contains("landmark record 0x7c"));
        assert!(err(&(good.clone() + "1\n")).contains("after its last record"));
        assert!(err(&good.lines().take(40).collect::<Vec<_>>().join("\n")).contains("expected"));
        // fields
        assert!(err(&with(0, 5, "0 0 0 0 1 0 1 5 20 3", "5 0 0 0 1 0 1 5 20 3")).contains("group 0 record 5: contents_kind is 5, expected 0 to 4"));
        assert!(err(&with(1, 2, "3 100 70 130 0", "3 100 70 130 4")).contains("group 1 record 2: number_present is 4, expected 0 to 0"));
        assert!(err(&with(0, 0, "2 10 130 2 50 5", "2 200 130 2 50 5")).contains("land_value_min 200 is above land_value_max 130"));
        assert!(err(&with(0, 0, "3 100 70 130 0", "3 200 70 130 0")).contains("city capacity 200 is outside its minimum 70 and maximum 130"));
        assert!(err(&with(0, 0, "3 100 70 130 0", "256 100 70 130 0")).contains("profit_group is 256"));
        assert!(err(&with(0, 0, "300\n", "-1\n")).contains("setup_cost is -1"));
        assert!(err(&with(0, 0, "300\n", "1000001\n")).contains("setup_cost is 1000001"));
        assert!(err(&with(0, 0, "\n0 0 0 0 0\n0 0\n", "\n0 0 0 2 0\n0 0\n")).contains("supplier_flag is 2"));
        assert!(err(&with(0, 0, "Trade 0 0", "Bad\u{e9}")).contains("group 0 record 0: the name"));
        assert!(Economics::parse_pack(with(0, 0, "At the", "x").as_bytes()).is_ok()); // a one-letter phrase is a phrase
        assert!(err(&with(0, 0, "0 0\nA", "3 1\nA")).contains("a police minimum is above its maximum"));
    }

    #[test]
    fn pack_economics_cross_references_other_tables() {
        let e = Economics::parse_pack(eco_text(SHAPE, &|_, _, r| r).as_bytes()).unwrap();
        // profit group 3, building reference 3 everywhere; 150 commercial and industrial records
        assert!(e.cross_check_pack(4, 4, 150).is_ok());
        assert!(e.cross_check_pack(3, 4, 150).unwrap_err().to_string().contains("record 0 has profit group 3 but the income groups table has 3 columns"));
        assert!(e.cross_check_pack(4, 3, 150).unwrap_err().to_string().contains("record 0 has building reference 3 but the running costs table has 3 columns"));
        assert!(e.cross_check_pack(4, 4, 149).unwrap_err().to_string().contains("150 commercial and industrial records but the business suspicion table has 149 rows"));
    }

    #[test]
    fn pack_cost_tables_accept_a_valid_table_and_reject_each_fault() {
        let text = |cols: i32, f: &dyn Fn(i32, i32) -> i32| {
            format!("{cols}\n") + &(0..16).map(|r| (0..cols).map(|c| f(r, c).to_string()).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n") + "\n"
        };
        let good = text(8, &|r, c| r * 10 + c);
        let t = LandValueTable::parse_pack_cost(good.as_bytes(), "running costs", None).unwrap();
        assert_eq!((t.columns, t.rows.len(), t.rows[15][7]), (8, 16, 157));
        assert_eq!(LandValueTable::parse(good.as_bytes()).unwrap(), t);
        let err = |s: &str, exact: Option<i32>| LandValueTable::parse_pack_cost(s.as_bytes(), "running costs", exact).unwrap_err().to_string();
        assert!(err(&text(0, &|_, _| 0), None).contains("columns is 0, expected 1 to 64"));
        assert!(err(&text(65, &|_, _| 0), None).contains("columns is 65"));
        assert!(err(&text(8, &|r, c| if (r, c) == (3, 2) { 32768 } else { 0 }), None).contains("row 3 column 2 is 32768, expected 0 to 32767"));
        assert!(err(&text(8, &|r, c| if (r, c) == (3, 2) { -1 } else { 0 }), None).contains("row 3 column 2 is -1"));
        assert!(err(&good, Some(1)).contains("columns is 8, expected 1 to 1"));
        assert!(LandValueTable::parse_pack_cost(text(1, &|r, _| 40 * (r + 1)).as_bytes(), "empty_land_cost", Some(1)).is_ok());
        assert!(err(&good.lines().take(10).collect::<Vec<_>>().join("\n"), None).contains("expected a number"));
        assert!(err(&(good + "1\n"), None).contains("after its last row"));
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
        assert!(err(&text(4, &|r, c| if (r, c) == (3, 2) { 32768 } else { 0 })).contains("row 3 column 2 is 32768"));
        assert!(LandValueTable::parse_pack_income(text(4, &|r, c| if (r, c) == (3, 2) { 32767 } else { 0 }).as_bytes()).is_ok());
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
