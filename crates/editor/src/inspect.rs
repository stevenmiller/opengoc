// SPDX-License-Identifier: GPL-3.0-or-later
//! The info panel: what the editor knows about one map tile. The block / tile / controller / owner lines come from
//! the game's own info panel (`game::info::lines`); the editor adds the anchor / part, the building's name, the
//! gangs of the controller and owner (`sim::building_window::view`) and the street names of the block.

use crate::info;
use crate::plan::Selection;
use crate::source::City;
use formats::save::city::TileBody;

/// The text of a street-name slot up to its NUL.
fn cstr(b: &[u8]) -> String {
    String::from_utf8_lossy(b.split(|&c| c == 0).next().unwrap_or(&[])).trim().to_string()
}

/// The tile at map tile (tx, ty): (block index, tile index in the block), None off the map.
pub fn tile_index(c: &City, tx: i32, ty: i32) -> Option<(usize, usize)> {
    let city = &c.world().game.city;
    let (bw, bh) = (city.blocks_w as i32, city.blocks_h as i32);
    if tx < 0 || ty < 0 || tx >= bw * 5 || ty >= bh * 5 {
        return None;
    }
    Some(((ty / 5 * bw + tx / 5) as usize, ((ty % 5) * 5 + tx % 5) as usize))
}

/// Street kinds of the river tiles (docs/systems/map.md "The river").
pub fn is_river_kind(k: u8) -> bool {
    matches!(k, 0x46 | 0x47 | 0x54..=0x5A)
}

/// The lines of the info panel for map tile (tx, ty).
pub fn lines(c: &mut City, tx: i32, ty: i32) -> Vec<String> {
    let Some((bi, k)) = tile_index(c, tx, ty) else {
        return vec![format!("Tile {tx},{ty}: outside the map")];
    };
    let (bx, by) = (tx / 5, ty / 5);
    let mut out = info::lines(&c.session, Selection::Place { bx, by, tx, ty }, &[]);
    // the game's panel ends with the people count, which the editor does not track
    if out.last().is_some_and(|l| l.starts_with("People in the block")) {
        out.pop();
    }
    out.insert(1, format!("  block index {bi}, tile {k} in the block"));
    let w = c.world();
    let t = &w.game.city.blocks[bi].tiles[k];
    match &t.body {
        TileBody::Kind0 { b_28, b_29, .. } | TileBody::Kind0B { b_28, b_29, .. } => {
            let mut what = Vec::new();
            if b_28 & 1 != 0 {
                what.push("pavement");
            }
            if b_28 & 2 != 0 {
                what.push("road");
            }
            if matches!(t.body, TileBody::Kind0B { .. }) {
                what.push("junction");
            }
            if is_river_kind(*b_29) {
                what.push("river");
            }
            out.push(format!("  street kind 0x{b_29:02X}  {}", if what.is_empty() { "-".to_string() } else { what.join(", ") }));
        }
        _ => {}
    }
    // anchor / part: a linked part of a kind-3 / 9 building names its anchor's column and row in the block
    if (t.kind == 3 || t.kind == 9) && (0..5).contains(&t.a) && (0..5).contains(&t.b) {
        out.push(format!("  part of the building at {},{}", bx * 5 + t.a, by * 5 + t.b));
    } else if (1..12).contains(&t.kind) {
        out.push("  anchor (own tile)".to_string());
    }
    if (1..12).contains(&t.kind) {
        let ctx = sim::news::Ctx::new(w, crate::names::all());
        let name = ctx.building_phrase(tx, ty, 1);
        if !name.is_empty() && name != "Unknown" {
            out.push(format!("  \"{name}\""));
        }
    }
    if let Some(core) = &c.core {
        if let Some(ti) = core.tile(tx as u32, ty as u32) {
            if ti.own_pos != (tx as u16, ty as u16) {
                out.push(format!("  own position bytes {},{} (not its place)", ti.own_pos.0, ti.own_pos.1));
            }
        }
        for (g, hq) in core.hqs().iter().enumerate() {
            if *hq == Some((tx as i16, ty as i16)) {
                out.push(format!("  HQ of {}", info::gang_name(w, g)));
            }
            if core.hq_targets(g).contains(&(tx as u32, ty as u32)) {
                out.push(format!("  HQ building of {} (M moves its HQ here)", info::gang_name(w, g)));
            }
        }
        // a New HQ site (map test; the gang is the owner, else gang 0; ownership by another gang is checked on Shift+M)
        let at = (tx as u32, ty as u32);
        let g = crate::hq::owner_gang(core, at).unwrap_or(0);
        if core.new_hq_site(g, at).is_ok() {
            out.push(format!("  New HQ site (Shift+M: new HQ of {}, Ctrl+Shift+M: with a new lieutenant)", info::gang_name(w, g)));
        }
        // owner change (run 66 a): P gives the owner to the next gang, Shift+P the controller
        if let Ok(o) = core.owner_site(at) {
            let next = crate::owner::next_owner(core, at, false).map_or("nobody".to_string(), |g| info::gang_name(w, g));
            let now = match (o.owner_gang, o.owner) {
                (Some(g), _) => info::gang_name(w, g),
                (None, Some(_)) => "a civilian".to_string(),
                (None, None) => "nobody".to_string(),
            };
            out.push(format!("  owner {now} (P: owner {next}, Shift+P: controller)"));
        }
        if let Some(s) = core.building_state((tx as u32, ty as u32)) {
            let mut what = Vec::new();
            for (on, name) in [(s.open, "open"), (s.closed, "closed"), (s.shut_down, "shut down"), (s.for_sale, "for sale")] {
                if on {
                    what.push(name);
                }
            }
            let st = if s.state != 0 { format!(", state {}", s.state) } else { String::new() };
            out.push(format!("  business: {}{st}", if what.is_empty() { "-".to_string() } else { what.join(", ") }));
        }
    }
    let streets = &w.game.street_names;
    let h = streets.horizontal.get(by as usize).map(|s| cstr(s)).unwrap_or_default();
    let v = streets.vertical.get(bx as usize).map(|s| cstr(s)).unwrap_or_default();
    out.push(format!("Streets: {} / {}", if h.is_empty() { "-" } else { &h }, if v.is_empty() { "-" } else { &v }));
    let player = c.session.player();
    if let Some(v) = sim::building_window::view(c.world_mut(), tx as i16, ty as i16, player) {
        let w = c.world();
        let gang = |g: Option<usize>| g.map_or("no gang".to_string(), |g| info::gang_name(w, g));
        if v.ctrl.obj().is_some() || v.owner.obj().is_some() {
            out.push(format!("Controlled by {}", gang(v.ctrl_gang)));
            out.push(format!("Owned by {}", gang(v.owner_gang)));
        }
        if v.value != 0 {
            out.push(format!("  value ${}", v.value));
        }
    }
    out
}
