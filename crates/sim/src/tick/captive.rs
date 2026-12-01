// SPDX-License-Identifier: GPL-3.0-or-later
//! Captive objects: what a kidnapped person gives away. `Order_kidnap_step` 0x4D45B0 phase 6 (the victim is at the
//! kidnapper's HQ) makes a 0x5C-byte object (ctor `GangPath_ctor` 0x4A69F0: two empty lists `+0xC` / `+0x2C`,
//! `+0x54` = 0xF, the rest 0), fills it with `Captive_fill` 0x4A6C60(victim, my gang byte) and appends it to the
//! kidnapper's gang list `+0x17C` (saved as the gang's `paths`). Victim class 0x1A / 0x1B: one object; 0x1C / 0x1F:
//! one for him and one for each hood of his squad `+0x114`; other classes: none.
//!
//! `Captive_fill` 0x4A6C60(victim, g): `+0x4` = the victim, `+0x54` = g. Without a gang (`+0x74`) nothing else.
//! Else, with n = victim byte `+0x9D` >> 3 and m = `+0x9D` >> 4:
//! - the victim gang's people ([`gang_people`], 0x6D93B0) minus those already marked for g
//!   (`HoodBase_marked_for_gang` 0x461600, `+0x84` bit 8 + g); then up to n times (while any are left): a random one
//!   (`rand() % count`, game generator), taken out of the list and appended to `+0xC` (ids, add-unique);
//! - the victim gang's legal businesses (`+0x1DC`, add-unique) minus those known to g (tile virtual `+0x90`
//!   0x5256A0: bit g of `+0x28`, g < 4); then up to m times: a random one taken out, its tile (x, y) appended to
//!   `+0x2C` as a position (`Pos_ctor`: sub-tile bytes 0x30).
//!
//! The reader is the gang week: `Captive_week` 0x4A79C0 and `Captive_talk` 0x4A7A10 (the victim talks: the people of
//! `+0xC` marked known, the tiles of `+0x2C` get the gang bit), ported in [`crate::captive_week`] (run 29).

use crate::world::{Link, ObjId, Ref, World};
use formats::save::objects::person::GangPath;

/// `Gang_list_people` 0x6D93B0 (thiscall gang, list): accountant `+0x488`, lawyer `+0x48C`, the gang's hoods
/// `+0x13C`, `+0x15C` and gangsters `+0x1BC`, then per lieutenant (`+0xFC`, then `+0x11C`) the lieutenant, his hoods
/// `+0x1A0`, `+0x1E0` and gangsters `+0x1C0`, each followed by the gangster's squad `+0x114`. Add-unique (0x434960).
pub fn gang_people(w: &World, g: ObjId) -> Vec<ObjId> {
    let go = w.obj(g);
    let mut out: Vec<ObjId> = Vec::new();
    let mut add = |out: &mut Vec<ObjId>, id: ObjId| {
        if !out.contains(&id) {
            out.push(id);
        }
    };
    for field in ["t1a", "t1b", "hoods_a", "hoods_b"] {
        for &id in go.child_list(field) {
            add(&mut out, id);
        }
    }
    for &c in go.child_list("t1c") {
        add(&mut out, c);
    }
    for field in ["t1f_a", "t1f_b"] {
        for &l in go.child_list(field) {
            let lo = w.obj(l);
            add(&mut out, l);
            for &h in lo.child_list("hoods_a").iter().chain(lo.child_list("hoods_b")) {
                add(&mut out, h);
            }
            for &c in lo.child_list("type1c") {
                add(&mut out, c);
                for &h in w.obj(c).child_list("hoods") {
                    add(&mut out, h);
                }
            }
        }
    }
    out
}

/// One filled captive object: the saved record and its references (`+0x4` victim, `+0xC` ids).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Captive {
    pub path: GangPath,
    pub victim: ObjId,
    pub people: Vec<ObjId>,
}

/// 0x4A69F0 + `Captive_fill` 0x4A6C60(victim, g) (see the module doc).
pub fn fill(w: &mut World, victim: ObjId, g: u8) -> Captive {
    let mut path = GangPath { f_4c: 0, f_50: 0, f_54: g, f_08: 0, f_55: 0, points: vec![] };
    let mut people = Vec::new();
    let vgang = w.obj(victim).link("+0x74").and_then(Ref::obj);
    let Some(vg) = vgang else { return Captive { path, victim, people } };
    let b9d = w.obj(victim).data.hood_base().map_or(0, |h| h.f_9d);
    let (n, m) = (usize::from(b9d >> 3), usize::from(b9d >> 4));
    let marked = |w: &World, id: ObjId| {
        g < 24 && w.obj(id).data.hood_base().is_some_and(|h| h.flags & (1 << (8 + u32::from(g))) != 0)
    };
    let mut list: Vec<ObjId> = gang_people(w, vg).into_iter().filter(|&id| !marked(w, id)).collect();
    for _ in 0..n {
        if list.is_empty() {
            break;
        }
        let i = (w.rng.next() % list.len() as i32) as usize;
        let id = list.remove(i);
        if !people.contains(&id) {
            people.push(id);
        }
    }
    let gi = w.gangs.iter().position(|x| x.boss == vg);
    let mut tiles: Vec<[u16; 2]> = Vec::new();
    for &t in gi.map_or(&[][..], |gi| &w.gangs[gi].tiles.tiles_1dc[..]) {
        if !tiles.contains(&t) {
            tiles.push(t);
        }
    }
    let known = |w: &World, t: [u16; 2]| {
        if g >= 4 {
            return crate::gang_bits::knows_at(w, i32::from(t[0]), i32::from(t[1]), g as usize);
        }
        crate::buildings::building_at(w, (t[0] as i16), (t[1] as i16)).is_some_and(|b| b.bits_28 >> g & 1 != 0)
    };
    tiles.retain(|&t| !known(w, t));
    for _ in 0..m {
        if tiles.is_empty() {
            break;
        }
        let i = (w.rng.next() % tiles.len() as i32) as usize;
        let t = tiles.remove(i);
        // the point is the tile's own bytes +4 / +5 (0x4A6C60 reads them off the tile pointer; the list entry names
        // the tile, crate::tile_controller::list_pos); differs only after GX5 (docs/BUGS.md)
        let t = crate::gang_ai_recruit::saved_tile(w, i32::from(t[0]), i32::from(t[1])).map_or([u16::from(t[0]), u16::from(t[1])], |b| [b.base.b_4, b.base.b_5]);
        path.points.push(formats::save::objects::Pos { x: t[0] as i16, y: t[1] as i16, f_4: 0x30, f_5: 0x30 });
    }
    Captive { path, victim, people }
}

/// Appends a captive object to gang `gang`'s list `+0x17C` (`paths`, with the links `paths.+0x4` / `paths.+0xC`).
pub fn push(w: &mut World, gang: ObjId, c: Captive) {
    let k = match &mut w.obj_mut(gang).data {
        crate::world::ObjData::Gang(d) => {
            d.paths.push(c.path);
            d.paths.len() as u32 - 1
        }
        _ => return,
    };
    let o = w.obj_mut(gang);
    o.links.push(Link { field: "paths.+0x4", at: [k, 0, 0], target: Ref::To(c.victim) });
    for (j, &id) in c.people.iter().enumerate() {
        o.links.push(Link { field: "paths.+0xC", at: [k, j as u32, 0], target: Ref::To(id) });
    }
}

/// Sets the victim byte `+0x9D` (the golden test writes it before the fill).
pub fn set_b9d(w: &mut World, id: ObjId, v: u8) {
    if let Some(h) = crate::actions::hb_mut(&mut w.obj_mut(id).data) {
        h.f_9d = v;
    }
}

/// The captive part of kidnap phase 6: objects for the victim (0x1A / 0x1B / 0x1C / 0x1F) and, for 0x1C / 0x1F,
/// each hood of his squad `+0x114`, all with my gang byte `g` (`+0x84 & 0x1F`), onto my gang's `+0x17C`.
pub fn kidnapped(w: &mut World, my_gang: ObjId, victim: ObjId, g: u8) {
    let class = w.obj(victim).data.entity().map_or(0, |e| e.kind);
    if !matches!(class, 0x1A | 0x1B | 0x1C | 0x1F) {
        return;
    }
    let c = fill(w, victim, g);
    push(w, my_gang, c);
    if matches!(class, 0x1C | 0x1F) {
        for h in w.obj(victim).child_list("hoods").to_vec() {
            let c = fill(w, h, g);
            push(w, my_gang, c);
        }
    }
}
