// SPDX-License-Identifier: GPL-3.0-or-later
//! Pack-only joined roof pictures. Select the building by the saved lot, not by its last roof id:
//! the city hall, stores and ordinary apartments can all use the same roof. No changes to the map.
use formats::save::city::{Block, TileBody as Body};
use formats::spr::Sprite;
use std::collections::HashMap;

// Tile family, selector within the family, quarter-turns clockwise.
type Model = (u8, u8, u8);

#[derive(Default)]
pub struct Kit {
    first: HashMap<Model, usize>,
    pictures: Vec<Sprite>,
    /// Large plaques are already on the joined roofs. Older kits still need the small civic pin.
    pub emblems: bool,
}

impl Kit {
    pub fn load(g: &formats::GameDir) -> Self {
        if !g.has_pack() {
            return Self::default();
        }
        let read = |file| g.read_cat(formats::AssetCategory::MapTiles, file).ok();
        let Some(rows) = read("Graphics/Map Graphics/landmarks.tsv") else {
            return Self::default();
        };
        let Some(pictures) =
            read("Graphics/Map Graphics/landmarks.spr").and_then(|s| formats::spr::parse(&s).ok())
        else {
            return Self::default();
        };
        let mut first = HashMap::new();
        for row in String::from_utf8_lossy(&rows).lines() {
            let mut fields = row.split_ascii_whitespace();
            let mut byte = || fields.next()?.parse::<u8>().ok();
            let (Some(group), Some(key), Some(turn)) = (byte(), byte(), byte()) else {
                continue;
            };
            let Some(i) = fields.next().and_then(|v| v.parse::<usize>().ok()) else {
                continue;
            };
            let Some(set) = pictures.get(i..).and_then(|s| s.get(..10)) else {
                continue;
            };
            if fields.next().is_none()
                && set[..9]
                    .iter()
                    .all(|s| (s.w, s.h, s.x, s.y) == (20, 20, 0, 0))
                && matches!((set[9].w, set[9].h), (24, 24) | (8, 24) | (24, 8) | (8, 8))
            {
                first.insert((group, key, turn), i);
            }
        }
        let emblems = rows.starts_with(b"# emblems-v1");
        Self { first, pictures, emblems }
    }

    pub fn roof(
        &self,
        blocks: &[Block],
        bw: usize,
        bi: usize,
        x: usize,
        y: usize,
    ) -> Option<(&[u8], bool)> {
        if self.first.is_empty() || !(1..=3).contains(&x) || !(1..=3).contains(&y) {
            return None;
        }
        if let Some(i) = self.single(blocks.get(bi)?, x + 5 * y) {
            return Some((&self.pictures[i + 4].pixels, false));
        }
        let lot = select(blocks, bw, bi)?;
        let (u, v) = (x + 2 - lot.cx, y + 2 - lot.cy);
        if !lot.contains(u, v) {
            return None;
        }
        let i = self.first.get(&lot.model)? + (v - 1) * 3 + u - 1;
        Some((&self.pictures[i].pixels, lot.model == (8, 10, 0)))
    }

    // A single-cell charity shares a block with other shops, even with a three-cell hotel.
    fn single(&self, block: &Block, slot: usize) -> Option<usize> {
        let Body::Kind7 { building, v_44 } = &block.tiles.get(slot)?.body else {
            return None;
        };
        if v_44[0] != 0 || building.bits_38_a & 7 == 3 {
            return None;
        }
        self.first.get(&(7, 0, 0)).copied()
    }

    pub fn singles<'a>(
        &'a self,
        block: &'a Block,
    ) -> impl Iterator<Item = (&'a Sprite, i32, i32)> + 'a {
        INNER.into_iter().filter_map(move |k| {
            let i = self.single(block, k)?;
            Some((
                &self.pictures[i + 9],
                8 * (k % 5) as i32 - 4,
                8 * (k / 5) as i32 - 4,
            ))
        })
    }

    pub fn plan(&self, blocks: &[Block], bw: usize, bi: usize) -> Option<(&Sprite, i32, i32)> {
        if self.first.is_empty() {
            return None;
        }
        let lot = select(blocks, bw, bi)?;
        let picture = &self.pictures[self.first.get(&lot.model)? + 9];
        let x = 16 + 8 * (lot.cx as i32 - 2) - i32::from(picture.w) / 2;
        let y = 16 + 8 * (lot.cy as i32 - 2) - i32::from(picture.h) / 2;
        Some((picture, x, y))
    }
}

struct Lot {
    model: Model,
    cx: usize,
    cy: usize,
}

impl Lot {
    fn contains(&self, u: usize, v: usize) -> bool {
        match self.model {
            (8, 10, _) | (3, 103, 1) => u == 2 && (1..=3).contains(&v),
            (7, 1, _) | (3, 103, 0) => v == 2 && (1..=3).contains(&u),
            _ => (1..=3).contains(&u) && (1..=3).contains(&v),
        }
    }
}

const INNER: [usize; 9] = [6, 7, 8, 11, 12, 13, 16, 17, 18];

/// Check the whole footprint. In particular, two works blocks actually have warehouse tiles, two have
/// a printing works, and the centre of an eight-cell store may be a separate occupied headquarters.
fn select(blocks: &[Block], bw: usize, bi: usize) -> Option<Lot> {
    let b = blocks.get(bi)?;
    let tiles = b.tiles.get(..25)?;
    let mut lot = Lot {
        model: (0, 0, 0),
        cx: 2,
        cy: 2,
    };
    let mut owner = None;
    lot.model = match &tiles[12].body {
        Body::Kind8 { b_44, .. } => (8, *b_44, 0),
        Body::Kind7 { v_44, .. } if matches!(v_44[0], 1 | 2) => (7, v_44[0] as u8, 0),
        Body::Kind6 { .. } => (6, 152, 0),
        _ if matches!(b.v_64, 4 | 7 | 9 | 11..=18 | 49 | 50 | 55) => {
            let (k, key) = INNER.iter().find_map(|&i| match &tiles[i].body {
                Body::Kind3 { k3, .. }
                    if tiles[i].a == -1 && matches!(k3.b_44, 31 | 67 | 68 | 103 | 117..=149) =>
                {
                    Some((i, k3.b_44))
                }
                _ => None,
            })?;
            owner = Some(k);
            let turn = match key {
                103 => {
                    lot.cx = k % 5;
                    lot.cy = k / 5;
                    u8::from(lot.cx != 2)
                }
                124 => water_side(blocks, bw, bi)?,
                _ => 0,
            };
            (3, key, turn)
        }
        _ => return None,
    };
    for &i in &INNER {
        if !lot.contains(i % 5 + 2 - lot.cx, i / 5 + 2 - lot.cy) {
            continue;
        }
        let t = &tiles[i];
        let building = match (&t.body, lot.model) {
            (Body::Kind8 { b_44, building }, (8, k, _)) if *b_44 == k => building,
            (Body::Kind7 { v_44, building }, (7, k, _)) if v_44[0] == u32::from(k) => building,
            (Body::Kind6 { building, .. }, (6, _, _)) => building,
            (Body::Kind1 { building } | Body::Kind2 { building, .. }, (3, 31 | 67 | 68, _))
                if i == 12 =>
            {
                building
            }
            (Body::Kind3 { building, .. }, (3, _, _)) if t.kind == 3 => {
                let k = owner?;
                if i != k && (t.a, t.b) != ((k % 5) as i32, (k / 5) as i32) {
                    return None;
                }
                building
            }
            _ => return None,
        };
        if building.bits_38_a & 7 == 3 {
            return None; // do not paint a roof over rubble
        }
    }
    Some(lot)
}

fn water_side(blocks: &[Block], bw: usize, i: usize) -> Option<u8> {
    if bw == 0 {
        return None;
    }
    // Prefer the long waterfront at a bend, then either short side.
    let neighbours = [
        (i.checked_sub(bw), 0),
        (i.checked_add(bw), 2),
        ((i % bw + 1 < bw).then_some(i + 1), 1),
        (i.checked_sub(1).filter(|_| i % bw != 0), 3),
    ];
    neighbours
        .into_iter()
        .find_map(|(n, turn)| matches!(blocks.get(n?)?.v_64, 19..=24 | 40).then_some(turn))
}
