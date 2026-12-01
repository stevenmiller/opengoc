// SPDX-License-Identifier: GPL-3.0-or-later
//! The info panel: text lines about a clicked place (block and tile) or object. Field meanings come from
//! docs/systems/map.md, city_week.md and world.md; anything unknown is shown as a raw value.

use crate::plan::{gang_of, Marker, MarkerKind, Selection};
use crate::session::Session;
use sim::world::{ObjData, ObjId, Ref, World};

fn cstr(b: &[u8]) -> String {
    b.iter().take_while(|&&c| c != 0).map(|&c| c as char).collect()
}

/// "Gang 1 (First Second)".
pub fn gang_name(w: &World, slot: usize) -> String {
    let g = sim::week::gang_data(w, slot);
    let name = format!("{} {}", cstr(&g.first_name), cstr(&g.second_name));
    format!("gang {slot} ({})", name.trim())
}

fn kind_name(k: u8) -> &'static str {
    match k {
        0 => "street",
        1 => "empty lot",
        2 => "illegal business / block centre",
        3 => "business (legal)",
        4..=8 | 10 => "building",
        9 => "home",
        12 | 13 => "plain",
        _ => "?",
    }
}

/// One object in a few words: class, game id, gang.
pub fn describe(w: &World, id: ObjId) -> String {
    let o = w.obj(id);
    let mut s = format!("{:?}", o.class);
    if let Some(t) = o.class.type_id() {
        s += &format!(" (0x{t:02X})");
    }
    if let Some(g) = o.game_id {
        s += &format!(" #{g}");
    }
    if let Some(g) = gang_of(w, id) {
        if w.gangs[g].boss == id {
            s += &format!(", boss of {}", gang_name(w, g));
        } else {
            s += &format!(", {}", gang_name(w, g));
        }
    }
    s
}

fn describe_ref(w: &World, r: Ref) -> String {
    match r {
        Ref::Null => "none".into(),
        Ref::To(id) => describe(w, id),
        Ref::Unresolved { id, .. } => format!("id {id} (not found)"),
    }
}

pub fn lines(s: &Session, sel: Selection, marks: &[Marker]) -> Vec<String> {
    let w = &s.world;
    let mut out = Vec::new();
    match sel {
        Selection::Place { bx, by, tx, ty } => {
            let bw = w.game.city.blocks_w as i32;
            let bi = (by * bw + bx) as usize;
            let b = &w.game.city.blocks[bi];
            out.push(format!("Block {bx},{by}"));
            out.push(format!("  type 0x{:02X}  density {}", b.v_64, b.b_68));
            let presence: Vec<String> = (0..4).filter(|&g| b.v_6a[g] != 0).map(|g| g.to_string()).collect();
            if !presence.is_empty() {
                out.push(format!("  gangs present: {}", presence.join(", ")));
            }
            // the tile at (tx, ty) by the block's tile order (`Map_tile_at`), not by the tiles' position bytes (run 34 AC)
            let at = (tx / 5 == bx && ty / 5 == by && tx >= 0 && ty >= 0).then(|| ((ty % 5) * 5 + tx % 5) as usize);
            if let Some((k, t)) = at.and_then(|k| b.tiles.get(k).map(|t| (k, t))) {
                out.push(format!("Tile {tx},{ty}: kind {} ({})", t.kind, kind_name(t.kind)));
                if (1..12).contains(&t.kind) {
                    out.push(format!("  building type {} (locations.dat record)", t.base.path_c));
                    if let Some(l) = w.tile_links.find(bi, k) {
                        out.push(format!("  controller: {}", describe_ref(w, l.f_2c)));
                        out.push(format!("  owner: {}", describe_ref(w, l.f_30)));
                    }
                }
            }
            let here: Vec<&Marker> = marks
                .iter()
                .filter(|m| m.kind == MarkerKind::Person && m.px.div_euclid(32) == bx && m.py.div_euclid(32) == by)
                .collect();
            out.push(format!("People in the block: {}", here.len()));
            for m in here.iter().filter(|m| m.gang.is_some()).take(6) {
                out.push(format!("  {}", describe(w, m.id)));
            }
        }
        Selection::Object(id) => {
            let o = w.obj(id);
            out.push(describe(w, id));
            if let Some(e) = o.data.entity() {
                out.push(format!("  at tile {},{} (sub {},{})", e.pos.x, e.pos.y, e.pos.f_4, e.pos.f_5));
            }
            if let Some(l) = o.data.life_state() {
                out.push(format!("  life state {l}"));
            }
            if let Some((owner, field)) = o.owner {
                out.push(format!("  in {} of {}", field, describe(w, owner)));
            }
            if let ObjData::Gang(g) = &o.data {
                out.push(format!("  cash ${}", g.cash as i32));
            }
            let kids: usize = o.children.iter().map(|c| c.ids.len()).sum();
            if kids > 0 {
                out.push(format!("  owns {kids} objects"));
            }
        }
    }
    out
}
