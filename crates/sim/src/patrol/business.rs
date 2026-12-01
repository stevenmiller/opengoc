// SPDX-License-Identifier: GPL-3.0-or-later
//! The weekly business guards and patrols (police weekly, before the area patrols of [`super::alloc`]):
//! `Police_business_guards` 0x575330 and `Police_business_patrols` 0x575F40. Every legal business (tile kind 3)
//! and every kind-8 building keeps two records — a guard squad (one detective of list `+0x118` waiting at the
//! building, order type 1, with squad members) and single patrol detectives (list `+0x138`, a patrol order over
//! the building's block) — whose sizes rise after trouble nearby and fall back after quiet weeks. No random
//! numbers. docs/systems/patrols.md, "Business guards and patrols".
//!
//!
//! The records (0x34 bytes, ctor 0x57E420; saved as `Type21Item` in the police's 24 item lists `+0xBD8 + 0x20·i`,
//! the list chosen by `Police_item_list` 0x579AB0 from the tile kind and business type): `+0x00` kind 0xE (patrol),
//! `+0x04` wanted patrols, `+0x08` list of its patrol detectives, `+0x28` quiet-week timer, `+0x2C` the tile.

/// Which of the police's 24 item lists (`0..24`, list `+0xBD8 + 0x20·i`) holds the records of a building:
/// legal businesses (kind 3) by business type (virtual `+0x12C`) 3, 0x1F, 0x21, 0x2F, 0x34, 0x41, 0x73, 0x43,
/// 0x44, 0x66, 0x83, 0x8E (0x8B shares 0x83's list, so list 12 is never used — harmless, records are found by
/// their tile); kind-8 buildings by their byte `+0x44` 0, 1, 2, 3, 7, 5, 6, 8, 10, 12, 13. Other types: none (no
/// patrols).
pub fn item_list(kind: u8, sub: u8) -> Option<usize> {
    let off = match (kind, sub) {
        (3, 0x03) => 0xBD8,
        (3, 0x1F) => 0xBF8,
        (3, 0x21) => 0xC18,
        (3, 0x2F) => 0xC38,
        (3, 0x34) => 0xC58,
        (3, 0x41) => 0xC78,
        (3, 0x73) => 0xC98,
        (3, 0x43) => 0xCB8,
        (3, 0x44) => 0xCD8,
        (3, 0x66) => 0xCF8,
        (3, 0x83) | (3, 0x8B) => 0xD18,
        (3, 0x8E) => 0xD58,
        (8, 0) => 0xD78,
        (8, 1) => 0xD98,
        (8, 2) => 0xDB8,
        (8, 3) => 0xDD8,
        (8, 7) => 0xDF8,
        (8, 5) => 0xE18,
        (8, 6) => 0xE38,
        (8, 8) => 0xE58,
        (8, 10) => 0xE78,
        (8, 12) => 0xE98,
        (8, 13) => 0xEB8,
        _ => return None,
    };
    Some((off - 0xBD8) / 0x20)
}

/// `Police_trouble_near` 0x666EA0(x, y) (`this` = the game): a block within ±4 blocks of the tile's block (a
/// 9 × 9 square; the block grid is taken as 40 × 32, hard-coded) has a non-zero `+0x76` (i16: the hot-spot
/// sets on the block's tiles since it was last cleared, bodies / bombs / fires; docs/systems/trouble.md).
pub fn trouble_near(block_76: impl Fn(i32, i32) -> i16, x: i32, y: i32) -> bool {
    let f = crate::map_size::MapSize::FIXED;
    trouble_near_in((f.blocks_w as i32, f.blocks_h as i32), block_76, x, y)
}

/// [`trouble_near`] on a block grid of `blocks` (run 82 f: a Fan large city's own size; 40 × 32 otherwise).
pub fn trouble_near_in(blocks: (i32, i32), block_76: impl Fn(i32, i32) -> i16, x: i32, y: i32) -> bool {
    let (bx, by) = (x / 5, y / 5);
    for yy in by - 4..=by + 4 {
        if !(0..blocks.1).contains(&yy) {
            continue;
        }
        for xx in bx - 4..=bx + 4 {
            if (0..blocks.0).contains(&xx) && block_76(xx, yy) != 0 {
                return true;
            }
        }
    }
    false
}

/// Which of the two weekly steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// 0x575330: record kind 1, economy bytes `+0x47` / `+0x48`; the officers are one detective (the first one
    /// taken, placed on the building's tile with a "go and wait" order to it, police list `+0x118`) and the squad
    /// members after him (`+0x88` = the detective, placed at his position). Count = squad + 1 (0 without
    /// detective). Too many: his **first** squad member goes back. Wanted 0: the squad, then the detective.
    Guard,
    /// 0x575F40: record kind 0xE, economy bytes `+0x49` / `+0x4A`; every officer is a patrol detective of his own
    /// (placed on the tile, patrol order over the building's block, list `+0x138`). Too many: the record's
    /// **first** patrol goes back.
    Patrol,
}

impl Mode {
    /// The record kind byte `+0x00`.
    pub fn kind(self) -> u8 {
        match self {
            Mode::Guard => 1,
            Mode::Patrol => 0x0E,
        }
    }
}

/// One business record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record<T> {
    /// `+0x00`: 1 guard, 0xE patrol.
    pub kind: u8,
    pub x: i16,
    pub y: i16,
    /// `+0x04`.
    pub wanted: i32,
    /// `+0x28`.
    pub timer: i32,
    /// `+0x08`, in list order (guards: the detective, then his squad in order).
    pub patrols: Vec<T>,
}

/// One building the weekly scan visits (tile positions x outer, y inner, anchors only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Building {
    pub x: i16,
    pub y: i16,
    /// The item list ([`item_list`]).
    pub list: usize,
    /// Economy record bytes (game `+0x9E0`, record `game[+0x9BC] + type` for kind 3, `game[+0x9D4] + type` for
    /// kind 8; 0x84 bytes each): the usual and the highest number of officers — `+0x47` / `+0x48` for guards,
    /// `+0x49` / `+0x4A` for patrols.
    pub base: u8,
    pub max: u8,
    /// [`trouble_near`].
    pub trouble: bool,
    /// The tile's virtual `+0x88` bit 0x20: raided this week. Its only setter is `Tile_raid_take` 0x626620
    /// (`+0x8C(+0x88 | 0x20)`, the only `| 0x20` call of vt `+0x8C` in the decompile, run 50 b3); the weekly
    /// clear `&= 0x1C0` (week_people.rs) drops it.
    pub flag_20: bool,
}

/// What happened to the patrols.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change<T> {
    /// A pool policeman became a patrol of the building (a new detective placed on its tile, order 0xE with the
    /// building's block as grid).
    Created { officer: T, x: i16, y: i16 },
    /// A patrol went back to the pool (a new policeman placed at the station `+0xEE8`).
    Dismissed(T),
}

/// The weekly step for one building (the inner part of 0x575330 / 0x575F40; one call per building and mode). `records` = its item list; `pool` = the policeman
/// pool (front first); `pool_dry` = the original's "pool was empty" flag (`local_44`), which once set stops every
/// later creation of this week.
/// 1. Find the record of the tile (this mode's kind, same position), or append a new one: wanted = base, timer 8.
/// 2. No trouble near: timer − 1; below 1: wanted = base. Trouble without `flag_20`: wanted + 2 (at most max),
///    timer 8. Trouble with `flag_20`: **every** record of this list — of either kind —
///    gets timer 8 and wanted + 2 (at most this building's max of the current mode).
/// 3. wanted 0: all its patrols are dismissed (in list order). Otherwise one at a time until the count equals
///    wanted: too few → the pool's first policeman becomes a patrol (none left: `pool_dry`, stop); too many → the
///    record's **first** patrol is dismissed.
pub fn week<T: Copy + PartialEq>(
    mode: Mode,
    b: &Building,
    records: &mut Vec<Record<T>>,
    pool: &mut Vec<T>,
    pool_dry: &mut bool,
    out: &mut Vec<Change<T>>,
) {
    let kind = mode.kind();
    let k = match records.iter().position(|r| r.kind == kind && r.x == b.x && r.y == b.y) {
        Some(k) => k,
        None => {
            records.push(Record { kind, x: b.x, y: b.y, wanted: i32::from(b.base), timer: 8, patrols: Vec::new() });
            records.len() - 1
        }
    };
    let max = i32::from(b.max);
    if !b.trouble {
        let r = &mut records[k];
        r.timer -= 1;
        if r.timer < 1 {
            r.wanted = i32::from(b.base);
        }
    } else if !b.flag_20 {
        let r = &mut records[k];
        r.wanted += 2;
        r.timer = 8;
        if max < r.wanted {
            r.wanted = max;
        }
    } else {
        for r in records.iter_mut() {
            r.timer = 8;
            r.wanted += 2;
            if max < r.wanted {
                r.wanted = max;
            }
        }
    }
    let r = &mut records[k];
    if r.wanted == 0 {
        let mut all = std::mem::take(&mut r.patrols);
        if mode == Mode::Guard && !all.is_empty() {
            let leader = all.remove(0);
            all.push(leader);
        }
        for o in all {
            pool.push(o);
            out.push(Change::Dismissed(o));
        }
        return;
    }
    while r.patrols.len() as i32 != r.wanted && !*pool_dry {
        if (r.patrols.len() as i32) < r.wanted {
            if pool.is_empty() {
                *pool_dry = true;
                break;
            }
            let o = pool.remove(0);
            r.patrols.push(o);
            out.push(Change::Created { officer: o, x: b.x, y: b.y });
        } else {
            let k = match mode {
                Mode::Patrol => 0,
                Mode::Guard => 1,
            };
            if k < r.patrols.len() {
                let o = r.patrols.remove(k);
                pool.push(o);
                out.push(Change::Dismissed(o));
            } else {
                break;
            }
        }
    }
}
