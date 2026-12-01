// SPDX-License-Identifier: GPL-3.0-or-later
//! The type-7 animations of game list `+0x164` (run 34 AA): the bullet-impact puffs.
//!
//! - **Created** by `Tile_impact_puff` 0x6201F0 (`this` = the target's tile `Map_tile_at`, arg = the target's
//!   position), called by the three shooters (`Hood_shoot` 0x6F7490, `Police_shoot` 0x516860, `Fbi_shoot` 0x425880)
//!   after a shot that did not bring the target down. `Type07_ctor` 0x43E100 (on `TileSub_ctor` 0x712580): sprite
//!   type `+0x0C` = 0x20, type byte `+0x0A` = 7, `+0x18` = 0, animation `+0x11 = rand() % 3`; then the tile's
//!   position bytes `+4` / `+5` (widened to the entity's x / y) and the sub-position `target + rand() % 48 − 24`,
//!   clamped to 0..0x5F, x first (the three draws are [`crate::combat::impact_puff`]). The new object joins the
//!   tile's entity list (slot `+0x30`, head; not modelled: no reader of the tile lists looks at type 7) and is appended
//!   to list `+0x164` (unless listed). Run 34 AC: the street view draws them from that list (type 7 < 0xF and not
//!   4: a shadow item and an object item, `StreetDraw_tile_items` 0x5C2C30), so the World keeps their place in it
//!   ([`crate::world::TilePeople::puff_stamp`]).
//! - **Ticked** in the slow half, step B2 of `Game_tick` (0x6643A2..0x664462, before the sound bursts): an object
//!   whose `+0x18` is set is taken off the list (0x6718D0), off its tile (`Entity_unlink_from_map` 0x712810) and
//!   deleted; every other one runs `Effect07_tick` 0x43E230 (`+0x0F` += 1 (not the game speed); when the frame count
//!   of (sprite type, `+0x11`, `+0x0E`) in the vehicle / street-furniture sprite table (game `+0x940`) is reached:
//!   `+0x18` = 1 and the frame = count − 1). No draws. So a puff lives frame-count + 1 slow ticks.
//! - **Saved** in chunk 19's third list (`formats::save::misc::Chunk19::t07`, the World keeps them there), emptied
//!   by `World_cleanup_week` ([`crate::week_people`]).
//!
//! Emulator-verified on `Week 25.011` (`crates/sim/tests/run34_puffs.rs`): the object 0x6201F0 makes (written by
//! its save slot 0x43E1D0) and the frame / done bytes after 1..12 ticks of each animation.

use crate::combat::Puff;
use crate::world::World;
use formats::save::objects::chunks::Type07;
use formats::save::objects::{Entity, Pos};

/// `Tile_impact_puff` 0x6201F0 after its draws: a new type-7 object for the puff `p` on the map tile at (x, y) (the
/// target's position; the object takes the tile's own position bytes `+4` / `+5`). Nothing without a tile there.
pub fn add(w: &mut World, x: i16, y: i16, p: Puff) {
    let Some((bi, k)) = crate::tick::building_attack::save_tile(w, x, y) else { return };
    let b = &w.game.city.blocks[bi].tiles[k].base;
    let pos = Pos { x: (b.b_4 as i16), y: (b.b_5 as i16), f_4: p.sub_x, f_5: p.sub_y };
    w.game.chunk19.t07.push(Type07 { base: Entity { f_0e: 0, f_10: 0, f_0f: 0, f_0c: 0x20, f_11: p.anim, kind: 7, pos }, f_18: 0 });
    w.tile_people.add_puff();
}

/// Step B2 of the slow half: finished puffs (`+0x18` set) are deleted, the others run `Effect07_tick` 0x43E230.
/// `frames(sprite type, animation, direction)` = the vehicle / street-furniture sprite table's frame counts.
pub fn tick(w: &mut World, frames: &dyn Fn(u16, u8, u8) -> u8) {
    let keep: Vec<bool> = w.game.chunk19.t07.iter().map(|o| o.f_18 == 0).collect();
    w.tile_people.retain_puffs(&keep);
    let list = &mut w.game.chunk19.t07;
    list.retain(|o| o.f_18 == 0);
    for o in list.iter_mut() {
        effect07_tick(o, frames);
    }
}

/// `Effect07_tick` 0x43E230 on one object: frame `+0x0F` + 1; at the frame count `+0x18` = 1, frame = count − 1.
pub fn effect07_tick(o: &mut Type07, frames: &dyn Fn(u16, u8, u8) -> u8) {
    if crate::tick::effect_step(&mut o.base.f_0f, frames(o.base.f_0c, o.base.f_11, o.base.f_0e)) {
        o.f_18 = 1;
    }
}
