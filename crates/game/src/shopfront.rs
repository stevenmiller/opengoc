// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional art pack: ground-floor pictures chosen by the business a building shows on the street
//! (docs/design/art-recipe.md "Shopfronts").
//!
//! Draw only. Nothing here changes the simulation, draws a random number or touches a save. A pack without
//! `shopfront-variants.tsv` draws exactly as before.
//!
//! What a building may show is what a player could see on the street in the original:
//! - A legal business (tile kind 3) gets its look from its business type when it is set up (`Business_setup`
//!   0x6268D0: `Look_generate` category 3, index = type; docs/systems/new_business.md), so its front tells the
//!   trade. Here the type is the anchor tile's byte `+0x44`.
//! - An illegal business is a kind-2 / 4 tile (most often the block's centre tile) whose `+0x56` / `+0x58` names
//!   its front, an ordinary legal business of the block. When it is set up the tile keeps the look of the
//!   building it replaced (`Building_construct` 0x556110 copies the old look over the one `TileKind2_set_type`
//!   0x6EC500 made; crates/sim/src/building_construct.rs). So the front shows its own legal trade, and the
//!   kind-2 / 4 tile shows nothing: it keeps the ordinary address choice. The illegal type, the owner, the
//!   controller and any protection are never read here.
//! - Houses (kind 9), lots (kind 1) and the other kinds have no trade to show.

use crate::street::PieceVariants;
use formats::save::city::{Tile, TileBody};
use formats::tyl::LocationTile;
use sim::world::World;

/// The pack file, next to `street-variants.tsv`.
pub const FILE: &str = "Graphics/Map Graphics/shopfront-variants.tsv";

/// The trades a shopfront can show. The names are the pack file's words; their order is fixed (index = `as usize`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ShopCategory {
    Bakery,
    Grocer,
    Diner,
    Clothier,
    Jewels,
    Pawnshop,
    Garage,
    Barber,
    Drugstore,
    Hardware,
    Office,
    Bank,
    Hotel,
    Leisure,
    Undertaker,
    Laundry,
    General,
}

impl ShopCategory {
    pub const ALL: [ShopCategory; 17] = [
        ShopCategory::Bakery,
        ShopCategory::Grocer,
        ShopCategory::Diner,
        ShopCategory::Clothier,
        ShopCategory::Jewels,
        ShopCategory::Pawnshop,
        ShopCategory::Garage,
        ShopCategory::Barber,
        ShopCategory::Drugstore,
        ShopCategory::Hardware,
        ShopCategory::Office,
        ShopCategory::Bank,
        ShopCategory::Hotel,
        ShopCategory::Leisure,
        ShopCategory::Undertaker,
        ShopCategory::Laundry,
        ShopCategory::General,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ShopCategory::Bakery => "bakery",
            ShopCategory::Grocer => "grocer",
            ShopCategory::Diner => "diner",
            ShopCategory::Clothier => "clothier",
            ShopCategory::Jewels => "jewels",
            ShopCategory::Pawnshop => "pawnshop",
            ShopCategory::Garage => "garage",
            ShopCategory::Barber => "barber",
            ShopCategory::Drugstore => "drugstore",
            ShopCategory::Hardware => "hardware",
            ShopCategory::Office => "office",
            ShopCategory::Bank => "bank",
            ShopCategory::Hotel => "hotel",
            ShopCategory::Leisure => "leisure",
            ShopCategory::Undertaker => "undertaker",
            ShopCategory::Laundry => "laundry",
            ShopCategory::General => "general",
        }
    }

    pub fn from_name(name: &str) -> Option<ShopCategory> {
        ShopCategory::ALL.into_iter().find(|c| c.name() == name)
    }
}

/// The install's commercial business types (economics group 0, ids 0..117) by category. Type ids only; the
/// industrial types (117..150) and the other groups have no shopfront.
const BUILT_IN: [(ShopCategory, &[u8]); 17] = [
    (ShopCategory::Bakery, &[7, 17, 18]),
    (ShopCategory::Grocer, &[14, 20, 21, 26, 29, 41, 45, 55, 63, 73]),
    (ShopCategory::Diner, &[12, 16, 64, 77, 96, 101]),
    (ShopCategory::Clothier, &[13, 24, 35, 39, 47, 58, 66, 72, 78, 98, 99, 107]),
    (ShopCategory::Jewels, &[33, 52, 65, 105, 115]),
    (ShopCategory::Pawnshop, &[2, 4, 84]),
    (ShopCategory::Garage, &[5, 15, 50, 95]),
    (ShopCategory::Barber, &[8, 9, 27, 59, 60, 76, 85, 108]),
    (ShopCategory::Drugstore, &[1, 23, 30, 34, 36, 62, 83]),
    (ShopCategory::Hardware, &[10, 37, 38, 44, 49, 61, 74, 75, 86, 90, 92, 97, 100, 114, 116]),
    (ShopCategory::Office, &[0, 6, 32, 40, 70, 93, 109, 113]),
    (ShopCategory::Bank, &[67, 102]),
    (ShopCategory::Hotel, &[68, 103]),
    (ShopCategory::Leisure, &[28, 43, 57, 71, 79, 91, 110]),
    (ShopCategory::Undertaker, &[25, 46]),
    (ShopCategory::Laundry, &[69]),
    (ShopCategory::General, &[3, 11, 19, 22, 31, 42, 48, 51, 53, 54, 56, 80, 81, 82, 87, 88, 89, 94, 104, 106, 111, 112]),
];

/// Number of commercial types in the install's economics table: the built-in table is used only for a table of
/// this shape (a pack with its own business table lists its own `type` rows).
pub const COMMERCIAL_TYPES: u32 = 117;

/// The built-in category of legal business type `ty`.
pub fn built_in(ty: u8) -> Option<ShopCategory> {
    BUILT_IN.iter().find(|(_, ids)| ids.contains(&ty)).map(|&(c, _)| c)
}

/// The legal business type the street front of the building at its address tile `t` shows, or `None` when it shows
/// none: not a legal business (kind 3 anchor), empty, bankrupt, closed, shut down, for sale, or not in its normal
/// state (being set up, raided, damaged).
pub fn shown_type(t: &Tile) -> Option<u8> {
    let TileBody::Kind3 { building: b, k3 } = &t.body else { return None };
    // A linked part (a != -1) forwards to its anchor; the caller passes the anchor's tile.
    if t.kind != 3 || t.a != -1 {
        return None;
    }
    // `+0x28` bit 4 empty (virtual +0xDC), `+0x34` bankrupt (+0xB8), `+0x38 & 7` state (+0xC8), flag word (+0x88):
    // 0x40 closed this week, 0x80 shut down, 0x200 for sale (sim::buildings).
    let flags = b.bits_38_b;
    let hidden = sim::buildings::CLOSED | sim::buildings::SHUT_DOWN | sim::buildings::FOR_SALE;
    if b.bits_28 & 0x10 != 0 || b.b_34 != 0 || b.bits_38_a & 7 != 0 || flags & hidden != 0 {
        return None;
    }
    Some(k3.b_44)
}

/// The saved tile at map position (x, y) (`Map_tile_at` order: block `(y / 5) * blocks_w + x / 5`, slot
/// `(y % 5) * 5 + x % 5`).
fn saved_tile(w: &World, x: i32, y: i32) -> Option<&Tile> {
    let c = &w.game.city;
    let (bw, bh) = (c.blocks_w as i32, c.blocks_h as i32);
    if x < 0 || y < 0 || x >= bw * 5 || y >= bh * 5 {
        return None;
    }
    let b = c.blocks.get(((y / 5) * bw + x / 5) as usize)?;
    b.tiles.get(..b.tiles.len().min(25))?.get(((y % 5) * 5 + x % 5) as usize)
}

/// One `shop` row: the pictures of one base piece in one render.
#[derive(Clone, Debug, PartialEq)]
pub struct ShopRow {
    pub render: u16,
    pub ids: std::sync::Arc<[usize]>,
}

/// The parsed `shopfront-variants.tsv`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShopFronts {
    /// The render of each category (index `ShopCategory as usize`); 0 = the pack has no picture for it.
    pub render: [u16; ShopCategory::ALL.len()],
    /// `type` rows: the pack's own category of a legal business type (`None` = no shopfront), before the built-in.
    pub types: Vec<(u8, Option<ShopCategory>)>,
    /// `shop` rows by base piece.
    pub rows: Vec<Vec<ShopRow>>,
}

impl ShopFronts {
    /// Reads the file. `pieces` are the pack's location pieces, `groups` its `street-variants.tsv` table (before any
    /// mixed-mode trimming). Rows (tab separated; blank lines and lines starting with `#` are skipped):
    /// - `category <name> <render>`: a category's render (1 or more); each category once.
    /// - `type <id> <name or ->`: the category of a legal business type, replacing the built-in one.
    /// - `shop <render> <base> <id>...`: the pictures of base piece `base` in that render: one, or one per choice of
    ///   the base's own variant group (with a 48-choice wall group also 8, one per paint, or 6, one per design).
    pub fn parse(pieces: &[LocationTile], groups: &[PieceVariants], text: &str) -> Result<ShopFronts, String> {
        let mut out = ShopFronts::default();
        let mut used = std::collections::BTreeSet::new();
        for (row, line) in text.lines().enumerate() {
            let invalid = || format!("invalid shopfront variants at row {}", row + 1);
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let f: Vec<&str> = line.split('\t').collect();
            let num = |s: &str| s.parse::<usize>().map_err(|_| invalid());
            match f[0] {
                "category" if f.len() == 3 => {
                    let c = ShopCategory::from_name(f[1]).ok_or_else(invalid)?;
                    let r = u16::try_from(num(f[2])?).map_err(|_| invalid())?;
                    if r == 0 || out.render[c as usize] != 0 {
                        return Err(invalid());
                    }
                    out.render[c as usize] = r;
                }
                "type" if f.len() == 3 => {
                    let ty = u8::try_from(num(f[1])?).map_err(|_| invalid())?;
                    let c = if f[2] == "-" { None } else { Some(ShopCategory::from_name(f[2]).ok_or_else(invalid)?) };
                    if out.types.iter().any(|&(t, _)| t == ty) {
                        return Err(invalid());
                    }
                    out.types.push((ty, c));
                }
                "shop" if f.len() >= 4 => {
                    let r = u16::try_from(num(f[1])?).map_err(|_| invalid())?;
                    let base = num(f[2])?;
                    let ids = f[3..].iter().map(|s| num(s)).collect::<Result<Vec<_>, _>>()?;
                    let first = pieces.get(base).ok_or_else(invalid)?;
                    for &i in &ids {
                        let tile = pieces.get(i).ok_or_else(invalid)?;
                        if tile.kind != first.kind || tile.pixels.iter().zip(&first.pixels).any(|(&a, &b)| (a == 0) != (b == 0)) {
                            return Err(invalid());
                        }
                    }
                    let n = groups.get(base).map_or(0, |g| g.ids.len()).max(1);
                    if r == 0 || !fits(ids.len(), n) {
                        return Err(invalid());
                    }
                    if out.rows.len() <= base {
                        out.rows.resize(base + 1, Vec::new());
                    }
                    if out.rows[base].iter().any(|s| s.render == r) {
                        return Err(invalid());
                    }
                    out.rows[base].push(ShopRow { render: r, ids: ids.into() });
                    used.insert(r);
                }
                _ => return Err(invalid()),
            }
        }
        // every render a category names has pictures, and every render with pictures is named
        let named: std::collections::BTreeSet<u16> = out.render.iter().copied().filter(|&r| r != 0).collect();
        if named != used {
            return Err("shopfront variants: categories and shop rows name different renders".into());
        }
        Ok(out)
    }

    /// The category of legal business type `ty`: the pack's `type` row, else the built-in table when `built_in_ok`.
    pub fn category_of(&self, ty: u8, built_in_ok: bool) -> Option<ShopCategory> {
        match self.types.iter().find(|&&(t, _)| t == ty) {
            Some(&(_, c)) => c,
            None if built_in_ok => built_in(ty),
            None => None,
        }
    }

    /// The render the ground floor of the building drawn at a tile of kind `kind` shows, its address (anchor) being
    /// `address`; `None` keeps the ordinary choice.
    pub fn render_at(&self, w: &World, kind: u8, address: (i32, i32)) -> Option<u16> {
        if kind != 3 {
            return None;
        }
        let e = &w.game.economy;
        self.render_for(kind, saved_tile(w, address.0, address.1), e.group_first[0] == 0 && e.group_counts[0] == COMMERCIAL_TYPES)
    }

    /// [`ShopFronts::render_at`] once the address tile is found: only a drawn tile of kind 3 asks, so an illegal
    /// business (kind 2 / 4), whose address is its front's, never takes its front's picture.
    pub fn render_for(&self, kind: u8, address: Option<&Tile>, built_in_ok: bool) -> Option<u16> {
        if kind != 3 {
            return None;
        }
        let c = self.category_of(shown_type(address?)?, built_in_ok)?;
        Some(self.render[c as usize]).filter(|&r| r != 0)
    }

    /// The picture of base piece `piece` in render `render`, given the index `choice` the ordinary selector picked in
    /// the base's own group of `n` choices (0 of 1 without a group); `None` when the pack has none that fits.
    pub fn pick(&self, piece: usize, render: u16, choice: usize, n: usize) -> Option<usize> {
        let row = self.rows.get(piece)?.iter().find(|s| s.render == render)?;
        let k = row.ids.len();
        let i = if k == 1 {
            0
        } else if k == n {
            choice
        } else if n == 48 && k == 8 {
            choice % 8
        } else if n == 48 && k == 6 {
            choice / 8
        } else {
            return None;
        };
        row.ids.get(i).copied()
    }

    /// Mixed mode: never exchange install pictures. A single packed picture may serve many base IDs,
    /// but their install stencils and metadata need not agree. Split only the conflicting uses in memory,
    /// before the caller applies any stencil. Return the install base for each shop-only picture.
    pub fn mixed_masks(
        &mut self, pieces: &mut Vec<LocationTile>, source: &[LocationTile], groups: &[PieceVariants],
    ) -> std::collections::HashMap<usize, usize> {
        use std::collections::HashMap;
        let mut masks = HashMap::new();
        let mut pictures = HashMap::new();
        let mut owners = HashMap::new();
        for (base, rows) in self.rows.iter_mut().enumerate() {
            rows.retain(|s| s.ids.iter().all(|&i| i == base || i >= source.len()));
            if rows.is_empty() { continue; }
            let Some(original) = source.get(base) else { continue };
            let holes = original.pixels.iter().map(|&p| p == 0).collect::<Vec<_>>();
            let mask = *masks.entry((original.kind, original.value, original.extra, holes)).or_insert(base);
            for row in rows {
                for id in std::sync::Arc::make_mut(&mut row.ids) {
                    if *id == base { continue; }
                    let packed = *id;
                    let wall = groups.get(packed).and_then(|g| g.ids.first()).copied();
                    if wall == Some(base) { continue; } // already gets this stencil from the wall group
                    *id = *pictures.entry((packed, mask)).or_insert_with(|| {
                        let mut index = packed;
                        if wall.is_some() || owners.contains_key(&packed) {
                            index = pieces.len();
                            pieces.push(pieces[packed].clone());
                        }
                        owners.insert(index, base);
                        index
                    });
                }
            }
        }
        owners
    }
}

/// Whether a row of `k` pictures fits a base group of `n` choices ([`ShopFronts::pick`]).
fn fits(k: usize, n: usize) -> bool {
    k == 1 || k == n || (n == 48 && (k == 8 || k == 6))
}

#[cfg(test)]
mod tests {
    use super::*;
    use formats::save::city::{Building, Kind3, TileBase};

    fn piece(kind: u8, fill: u8) -> LocationTile {
        let mut p = LocationTile { kind, pixels: vec![0; 1024], value: 0, extra: 0 };
        for px in p.pixels[..512].iter_mut() {
            *px = fill;
        }
        p
    }

    pub(crate) fn tile(kind: u8, ty: u8, flags: u16) -> Tile {
        let building = Building { bits_28: 0, b_34: 0, b_35: 0, bits_40_hi: 0, bits_38_a: 0, bits_38_b: flags, bits_38_c: 0, b_3c: 0, bits_40_lo: 0 };
        let k3 = Kind3 { b_44: ty, w_4e: 0, w_54: 0, b_50: 0, b_51: 0, w_56: 0, b_52: 0, w_58: [0; 4], b_4c: 0, v_48: 0, w_64: [0; 3], v_60: 0 };
        let base = TileBase { b_7: kind, b_4: 0, b_5: 0, b_6: 0, sub_count: 0, subs: vec![], b_8: 0, path_words: vec![], path_bytes: vec![], path_c: 0, path_e: 0, path_10: 0, path_12: 0 };
        Tile { kind, a: -1, b: -1, base, body: TileBody::Kind3 { building, k3 } }
    }

    /// Every commercial type of the install's table has exactly one category; no other type has one.
    #[test]
    fn shopfront_categories_cover_the_commercial_types_once() {
        let mut seen = [0; 256];
        for (_, ids) in BUILT_IN {
            for &i in ids {
                seen[usize::from(i)] += 1;
            }
        }
        assert!(seen[..COMMERCIAL_TYPES as usize].iter().all(|&n| n == 1));
        assert!(seen[COMMERCIAL_TYPES as usize..].iter().all(|&n| n == 0));
        for c in ShopCategory::ALL {
            assert_eq!(ShopCategory::from_name(c.name()), Some(c));
            assert_eq!(ShopCategory::ALL[c as usize], c);
            assert!(BUILT_IN.iter().any(|&(k, ids)| k == c && !ids.is_empty()));
        }
        assert_eq!(built_in(84), Some(ShopCategory::Pawnshop));
        assert_eq!(built_in(117), None);
        assert_eq!(ShopCategory::from_name("Bakery"), None);
    }

    /// Only an open, normal legal business shows its type; everything else falls back.
    #[test]
    fn shopfront_shown_type_falls_back() {
        let open = sim::buildings::OPEN;
        assert_eq!(shown_type(&tile(3, 7, open)), Some(7));
        for flags in [sim::buildings::CLOSED, open | sim::buildings::SHUT_DOWN, open | sim::buildings::FOR_SALE, sim::buildings::CLOSED | sim::buildings::FOR_SALE] {
            assert_eq!(shown_type(&tile(3, 7, flags)), None, "{flags:#x}");
        }
        let with = |f: &dyn Fn(&mut Building)| {
            let mut t = tile(3, 7, open);
            if let TileBody::Kind3 { building, .. } = &mut t.body {
                f(building);
            }
            shown_type(&t)
        };
        assert_eq!(with(&|b| b.bits_28 |= 0x10), None, "empty");
        assert_eq!(with(&|b| b.b_34 = 4), None, "broke");
        for state in 1..=4 {
            assert_eq!(with(&|b| b.bits_38_a = state), None, "state {state}");
        }
        // a house stored with the kind-3 body, and a linked part: nothing
        assert_eq!(shown_type(&tile(9, 151, open)), None);
        assert_eq!(shown_type(&Tile { a: 1, b: 2, ..tile(3, 7, open) }), None);
    }

    /// An illegal business (kind 2 / 4) never shows a trade, whatever its type: the drawn tile's kind decides
    /// before any record is read, and the kind-2 body has no legal type to show.
    #[test]
    fn shopfront_illegal_business_shows_nothing() {
        let mut t = tile(3, 7, sim::buildings::OPEN);
        t.kind = 2;
        assert_eq!(shown_type(&t), None);
        let fronts = ShopFronts { render: [1; 17], ..Default::default() };
        // the block centre's business, its address the front's: the front shows, the business does not
        let front = tile(3, 84, sim::buildings::OPEN);
        assert_eq!(fronts.render_for(3, Some(&front), true), Some(1));
        for kind in [0, 1, 2, 4, 5, 6, 7, 8, 9, 10] {
            assert_eq!(fronts.render_for(kind, Some(&front), true), None, "kind {kind}");
        }
        // a category the pack does not cover, a missing tile: nothing
        let fronts = ShopFronts { render: [0; 17], ..Default::default() };
        assert_eq!(fronts.render_for(3, Some(&front), true), None);
        assert_eq!(fronts.render_for(3, None, true), None);
    }

    #[test]
    fn shopfront_file_is_read_and_checked() {
        let mut pieces: Vec<LocationTile> = (0..8).map(|i| piece(1, i as u8 + 1)).collect();
        pieces.push(piece(4, 9));
        let wall: std::sync::Arc<[usize]> = std::sync::Arc::from((0..48).map(|_| 0).collect::<Vec<_>>());
        let groups = vec![PieceVariants { ids: wall, seed: crate::street::PieceSeed::Building }];
        let text = "# test\ncategory\tbakery\t1\ncategory\tgrocer\t1\ncategory\tpawnshop\t2\n\ntype\t200\tgarage\ntype\t7\t-\n\
                    shop\t1\t0\t1\t2\t3\t4\t5\t6\t7\t1\nshop\t2\t0\t3\nshop\t2\t1\t2\n";
        let s = ShopFronts::parse(&pieces, &groups, text).unwrap();
        assert_eq!(s.render[ShopCategory::Bakery as usize], 1);
        assert_eq!(s.render[ShopCategory::Grocer as usize], 1);
        assert_eq!(s.render[ShopCategory::Pawnshop as usize], 2);
        assert_eq!(s.render[ShopCategory::Diner as usize], 0);
        assert_eq!(s.category_of(200, true), Some(ShopCategory::Garage));
        assert_eq!(s.category_of(7, true), None);
        assert_eq!(s.category_of(84, true), Some(ShopCategory::Pawnshop));
        assert_eq!(s.category_of(84, false), None);
        // eight paints of the 48 wall choices; one picture; a group-less base
        assert_eq!(s.pick(0, 1, 13, 48), Some(6));
        assert_eq!(s.pick(0, 2, 13, 48), Some(3));
        assert_eq!(s.pick(1, 2, 0, 1), Some(2));
        assert_eq!(s.pick(1, 1, 0, 1), None);
        assert_eq!(s.pick(5, 1, 0, 1), None);
        // a mixed-mode trim (no group: eight pictures no longer fit) falls back
        assert_eq!(s.pick(0, 1, 0, 1), None);
        assert_eq!(ShopFronts::parse(&pieces, &groups, "").unwrap(), ShopFronts::default());
        for bad in [
            "category\tbar\t1\nshop\t1\t0\t1",
            "category\tbakery\t0\nshop\t0\t0\t1",
            "category\tbakery\t1\ncategory\tbakery\t2\nshop\t1\t0\t1\nshop\t2\t0\t1",
            "category\tbakery\t1",
            "shop\t1\t0\t1",
            "category\tbakery\t1\nshop\t1\t0\t8",
            "category\tbakery\t1\nshop\t1\t0\t99",
            "category\tbakery\t1\nshop\t1\t0\t1\t2",
            "category\tbakery\t1\nshop\t1\t0\t1\nshop\t1\t0\t2",
            "category\tbakery\t1\nshop\t1\t0\t1\ntype\t7\tbar",
            "category\tbakery\t1\nshop\t1\t0\t1\ntype\t7\t-\ntype\t7\t-",
            "category\tbakery\t1\nshop\t1\t0\t1\nwall\t0\t1",
        ] {
            assert!(ShopFronts::parse(&pieces, &groups, bad).is_err(), "{bad:?}");
        }
        let mut differs = pieces.clone();
        differs[1].pixels[600] = 3;
        assert!(ShopFronts::parse(&differs, &groups, "category\tbakery\t1\nshop\t1\t0\t1").is_err());
    }

    #[test]
    fn shopfront_mixed_mode_keeps_appended_pictures_only() {
        let mut s = ShopFronts::default();
        s.rows = vec![vec![ShopRow { render: 1, ids: [10, 11].into() }, ShopRow { render: 2, ids: [3].into() }], vec![ShopRow { render: 1, ids: [1, 12].into() }]];
        let owners = s.mixed_masks(&mut vec![piece(4, 1); 13], &vec![piece(4, 1); 10], &[]);
        assert_eq!(s.rows[0], vec![ShopRow { render: 1, ids: [10, 11].into() }]);
        assert_eq!(s.rows[1].len(), 1);
        assert_eq!(owners, [(10, 0), (11, 0), (12, 1)].into());
    }
}

/// Test access to the saved tiles.
#[cfg(test)]
pub(crate) mod tests_support {
    pub fn tile_at(w: &sim::world::World, (x, y): (i32, i32)) -> Option<&formats::save::city::Tile> {
        super::saved_tile(w, x, y)
    }
}
