// SPDX-License-Identifier: GPL-3.0-or-later
//! What the building window (window type 10, `BuildingWindow_refresh` 0x6B10A0 + text builder 0x6B1840) shows
//! for one map tile: the special one-line texts, the tile's controller and gang, its value (virtual `+0xE0`, the
//! "sell for" price), and the buttons ([`crate::buildings::Buttons`]). The actions themselves are in
//! [`crate::buildings`]. docs/systems/building_window.md.

pub mod text;

use crate::buildings::{self, Buttons};
use crate::legal_business;
use crate::business_week::Controller;
use crate::world::{Ref, World};
use formats::save::city::TileBody;
use formats::tables::exe_news::News;

/// The window texts that replace everything else (0x6B1840 start; refresh sets the window ints by tile kind).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Special {
    /// Kind 10 (window `+0x17C`).
    OutsideCity,
    /// Kind 8 (window `+0x180`).
    Municipal,
    /// Kind 12 (window `+0x1BC`).
    Alley,
}

impl Special {
    pub fn text(self) -> &'static str {
        match self {
            Special::OutsideCity => formats::tables::exe::ExeTexts::install().outside_city.as_str(),
            Special::Municipal => formats::tables::exe::ExeTexts::install().municipal.as_str(),
            Special::Alley => formats::tables::exe::ExeTexts::install().alley.as_str(),
        }
    }
}

/// Everything the window needs about one tile.
#[derive(Clone, Debug)]
pub struct View {
    pub x: i16,
    pub y: i16,
    /// Block index and tile index (file order) in the block.
    pub bi: usize,
    pub k: usize,
    /// The tile the window's virtuals run on (block, tile index, map x / y): a linked kind-3 / 9 part (class
    /// 0x781260, `a != -1`) forwards every virtual 0x6B10A0 calls (`+0x20 +0x5C +0x64 +0x88 +0x90 +0xA8 +0xB0 +0xB8
    /// +0xC8 +0xDC +0xE0 +0xE4 +0x108 +0x12C +0x144`: the forwarders 0x6B7600..0x6B7DC0 load `+0x6C` and jump through
    /// its vtable, disassembly run 51 d) to its anchor; every other tile is its own. Only the office test and the HQ
    /// test read the clicked tile's own bytes `+4 / +5` (`x`, `y`).
    pub vbi: usize,
    pub vk: usize,
    pub vx: i16,
    pub vy: i16,
    /// Tile kind (virtual `+0x20`).
    pub kind: u8,
    pub special: Option<Special>,
    /// State `+0x38 & 7` (0 = running, else under construction / being set up).
    pub state: u8,
    /// The flag word (`+0x88`, see [`buildings`]).
    pub flags: u16,
    pub works: bool,
    /// Controller `+0x2C` and owner `+0x30`.
    pub ctrl: Ref,
    pub owner: Ref,
    pub ctrl_gang: Option<usize>,
    /// The gang whose object is the owner `+0x30`.
    pub owner_gang: Option<usize>,
    /// The tile is in one of the player's property lists (chunk 12 `+0x1DC..+0x25C`).
    pub players: bool,
    /// The controller is a hood: his weekly bonus `i16 +0x7E` ("You're paying $X a week.").
    pub hood_wage: Option<i16>,
    /// Virtual `+0xE0` (window `+0x168`): kinds 3/5/9 0x626CA0, 6 0x52C8D0, 7 0x55EBF0, 1/2/4/8/10 the land price
    /// 0x527530 (2/4 through 0x6ED570); a linked part gives its anchor's; 0 for the other kinds.
    pub value: i32,
    /// The tile is its block's office / HQ anchor (centre tile of kind 2/4 points at it): shut down and sell off.
    pub office: bool,
    /// Window `+0x150` (virtual `+0x5C` 0x61FB40): the player's gang controls the tile.
    pub active: bool,
    /// The buttons when the player's gang controls the tile (window `+0x140` = 1), else None.
    pub buttons: Option<Buttons>,
    /// Window bytes `+0x124` sack (zone 0x198, mode 5, kind 0x28), `+0x125` give (0x199, kind 0x29), `+0x126` pay
    /// (0x19A, mode 4, kind 0x23) usable: active, and not the player's HQ (kind 2, `+0x54` == 10, at gang
    /// `+0x2D0/+0x2D2`). 0x6B10A0 also disables them while `Window_current_layer` 0x62ECF0 is 0 (the city; the
    /// organiser is layer 1: `UI_enter_city` 0x738C50 / `UI_enter_organiser` 0x738AA0 disassembly, run 51 d): the
    /// window's layer is the front end's, so `game::building_win` applies it (`BuildingWin::layer`).
    pub staff: bool,
    /// The player's headquarters tile (kind 2, `+0x54` == 10, at gang `+0x2D0/+0x2D2`): 0x6B10A0 disables the open
    /// and shut down strip buttons (`+0x120` / `+0x122` = 2) and the three round buttons there, and sets `+0x170` so
    /// the round buttons are drawn (disabled) although the gang itself controls the tile (run 70 h).
    pub hq: bool,
    /// Window `+0x1A8` (0x6B10A0): the loyalty-star level 1..10 of a hood controller (type 0x1C) of the player's gang
    /// (set only in the `+0x150` branch, run 72 m; a rival's hood gets 0 stars), 0 otherwise.
    pub stars: u8,
    /// Window `+0x170` (0x6B10A0): the controller `+0x148` is set and is not the player's gang object (game `+0x210`),
    /// or the tile is the player's HQ; 0 on the special tiles. With the strip (`+0x150`) it means one of the player's
    /// hoods (the round buttons are drawn); without it (a rival's hood or gang, or a neutral controller) the hit test
    /// 0x6B0CF0 still gives the round buttons' zones 0x198..0x19A, undrawn (bug GU20, run 72 m).
    pub round: bool,
    /// Window `+0x1A0` (0x6B10A0, in its `+0x150` branch): the player's gang controls the tile, it is not kind 2, and
    /// its block's centre tile is kind 2 (not 4) whose door `+0x56/+0x58` is this (virtual) tile: the front of an
    /// illegal business. The title gets the exe suffix at 0x7BC92C ([`title`]).
    pub front: bool,
}

/// The window title (`BuildingWindow_title` 0x6B3C90, called after the refresh 0x6B10A0 and the text 0x6B1840 when the
/// window is given its tile, 0x6B0900, and when its surface is rebuilt, 0x6B0870; set by `Window_set_title` 0x7389C0
/// with colour 3, left-aligned). By the kind of the window's tile (virtual `+0x20` of `+0x14C`):
/// - 1: the exe text at 0x7BC908 when the tile is its block's centre (x % 5 = y % 5 = 2) and the player's gang does
///   not know it (virtual `+0x90`, `Tile_gang_knows`), else the tile's name (virtual `+0xF8`);
/// - 2: the exe text at 0x7BC91C when the player's gang does not know the tile, else its name;
/// - 3 and 6..10: the name; 12: the exe text at 0x7BC910;
/// - anything else (4, 5, 11, and the kinds outside 1..12): the exe text at 0x7BC924.
///
/// Then the exe suffix at 0x7BC92C when window `+0x1A0` is set ([`View::front`]). The texts are read from the install.
pub fn title(w: &World, v: &View, player: usize) -> String {
    let name = || crate::news::tile_name(w, i32::from(v.x), i32::from(v.y));
    let known = || {
        crate::buildings::building(&w.game.city.blocks[v.vbi].tiles[v.vk].body)
            .is_some_and(|b| crate::gang_bits::knows(w, v.vbi, v.vk, b.bits_28, player))
    };
    let exe = formats::tables::ui_text::exe;
    let mut t = match v.kind {
        1 if v.vx % 5 == 2 && v.vy % 5 == 2 && !known() => exe(0x7BC908).to_string(),
        2 if !known() => exe(0x7BC91C).to_string(),
        1..=3 | 6..=10 => name(),
        12 => exe(0x7BC910).to_string(),
        _ => exe(0x7BC924).to_string(),
    };
    if v.front {
        t.push_str(exe(0x7BC92C));
    }
    t
}

/// `0x6B10A0`: the star level from the hood's skill bytes `+0xAF` and `+0xB5`: table `[1,2,2,3,3,4,4,5,6,7,8,8,8,9,10,10]`
/// at `((af + b5) / 2) >> 2` (a byte shift, so at most 63). Index >= 16 (business + organisation >= 128, reachable
/// with skills up to 100) reads past the 16-byte table `[ESP+0x10]` (disassembly 0x6B1607..0x6B1682; frame: SUB 0x10,
/// four pushes, no arguments): 16..19 = the return address bytes (low byte 0x5C from `BuildingWindow_set_tile`
/// 0x6B0957, 0x18 / 0xB5 / 0xE1 / 0x0B / 0x35 from the five `BuildingWindow_update` calls 0x6B3E13..0x6B3F30; then
/// 0x09 / 0x3E / 0x3F, 0x6B, 0x00), 20..63 the caller's frame: an original display bug (garbage star count). The
/// port clamps to 10 (run 49 d3: decided, display only; the window does not know its caller).
pub fn star_level(af: u8, b5: u8) -> u8 {
    const T: [u8; 16] = [1, 2, 2, 3, 3, 4, 4, 5, 6, 7, 8, 8, 8, 9, 10, 10];
    let i = (((i32::from(af) + i32::from(b5)) >> 1) as u8 >> 2) as usize;
    T.get(i).copied().unwrap_or(10)
}

/// Block and file-order tile index of map tile (x, y): `Map_tile_at` 0x664D50 (the block's tile pointer array, not
/// the tiles' own position bytes `+4` / `+5`, which bug GX5 sets wrong on a big building's inner tiles; run 34 AC).
pub fn tile_index(w: &World, x: i16, y: i16) -> Option<(usize, usize)> {
    crate::tick::building_attack::save_tile(w, x, y)
}

/// Virtual `+0xE0` of the tile (the sell price). Kinds 3/9 run `legal_tile_value`, whose side effect on `+0x56`
/// is undone here (the window only reads).
pub fn value(w: &mut World, bi: usize, k: usize) -> i32 {
    // a linked kind-3 / 9 part: `LinkedPart_value` 0x6B77C0 calls the anchor's (`+0x6C`) vt +0xE0
    let (bi, k) = crate::tile_sale::virtual_tile(w, bi, k);
    let t = &w.game.city.blocks[bi].tiles[k];
    let land = w.game.city.blocks[bi].b_68;
    let closed = |b: &formats::save::city::Building| b.bits_28 & 0x10 != 0;
    match (t.kind, &t.body) {
        // kinds 1 / 8 / 10: `Building_land_price` 0x527530; kinds 2 / 4: `IllegalBusiness_value` 0x6ED570, which
        // calls 0x527530 on either branch of its closed test (run 49 d3, VtSlot +0xE0 of the kind vtables)
        (1 | 2 | 4 | 8 | 10, _) => {
            let row0 = w.game.economy.empty_land_cost.get(usize::from(land >> 4)).and_then(|r| r.first()).copied().unwrap_or(0);
            crate::net_worth::land_price(row0)
        }
        (6, TileBody::Kind6 { building, .. }) => crate::net_worth::kind6_value(land, closed(building)),
        (7, TileBody::Kind7 { building, .. }) => crate::net_worth::kind7_value(land, closed(building)),
        // kind 5 shares `LegalBusiness_value` 0x626CA0 with 3 / 9 (vtable 0x77E140)
        (3 | 5 | 9, TileBody::Kind3 { k3, .. } | TileBody::Kind5 { k3, .. } | TileBody::Kind9 { k3, .. }) => {
            let old = k3.w_56;
            let (ctrl, _, has_owner, share) = crate::week::tile_controller(w, bi, k);
            let mut parts = crate::net_worth::NetWorthParts::default();
            let v = crate::net_worth::legal_tile_value_with(w, bi, k, ctrl, has_owner, share, &mut parts, true);
            if let TileBody::Kind3 { k3, .. } | TileBody::Kind5 { k3, .. } | TileBody::Kind9 { k3, .. } =
                &mut w.game.city.blocks[bi].tiles[k].body
            {
                k3.w_56 = old;
            }
            v
        }
        _ => 0,
    }
}

/// The window's view of map tile (x, y) for the player's gang slot `player`; None off the map.
pub fn view(w: &mut World, x: i16, y: i16, player: usize) -> Option<View> {
    let (bi, k) = tile_index(w, x, y)?;
    let t = &w.game.city.blocks[bi].tiles[k];
    let kind = t.kind;
    let special = match kind {
        10 => Some(Special::OutsideCity),
        8 => Some(Special::Municipal),
        12 => Some(Special::Alley),
        _ => None,
    };
    // a linked kind-3 / 9 part: the virtuals run on its anchor (same block)
    let (vbi, vk) = crate::tile_sale::virtual_tile(w, bi, k);
    let (vx, vy) = (x - x % 5 + (vk % 5) as i16, y - y % 5 + (vk / 5) as i16);
    let b = buildings::building_at(w, vx, vy).copied();
    // run 53 c: the works switch is read with a direct call (`Building_works` 0x529440, ECX = the window's tile
    // `+0x1B8`, BuildingWindow_refresh 0x6B1592), so a part answers with its own `+0x40` bit 1, as the toggle 0x529420
    // writes it; state / flags are the forwarded virtuals `+0xC8` / `+0x88`
    let (state, flags, works) = b.map_or((0, 0, false), |b| (b.bits_38_a & 7, b.bits_38_b, buildings::works_at(w, x, y).unwrap_or(false)));
    // The controller (window `+0x148` = vt `+0xA8`, also read by `+0x5C` 0x61FB40 for `+0x150`): a non-anchor tile of
    // a kind-6 / 7 / 8 building forwards it through `Tile_anchor` 0x5C4610 to its anchor tile (0x52D030 / 0x55ED70 /
    // 0x6FDAD0), as the overlays do ([`crate::plan_overlay::controller_tile`]); run 58 c, owner play-test T3: the port
    // read the clicked part's own (empty) controller, so a run factory showed the unknown-controller line.
    let (cbi, ck) = if (6..=8).contains(&kind) { crate::plan_overlay::controller_tile(w, &w.place_map_shared(), bi, k) } else { (vbi, vk) };
    let link = w.tile_links.find(vbi, vk);
    let owner = link.map_or(Ref::Null, |l| l.f_30);
    let ctrl = w.tile_links.find(cbi, ck).map_or(Ref::Null, |l| l.f_2c);
    let (c, ctrl_gang, _, _) = if b.is_some() { crate::week::tile_controller(w, cbi, ck) } else { (Controller::None, None, false, 0) };
    // `+0x1A8` is written only inside 0x6B10A0's `+0x150` branch (window `+0x170` and a 0x1C / 0x1D / 0x1F
    // controller): a rival's hood has no stars (run 72 m; reset to 0 at the top of the refresh)
    let stars = match c {
        Controller::Hood { skill_af, skill_b5, .. } if special.is_none() => star_level(skill_af, skill_b5),
        _ => 0,
    };
    let hood_wage = match c {
        Controller::Hood { bonus, .. } => Some(bonus),
        _ => None,
    };
    // 0x6B10A0: the block's centre tile (vx/5*5+2, vy/5*5+2) of kind 2 or 4 whose +0x56/+0x58 is the *virtual* tile
    // (the window's own tile object `+0x14C`, which a linked part forwards to its anchor). Measured on the original's
    // own window (decompile 0x6B10A0 at 0x6B1679..0x6B16F6 and the emulator's field log): tile (102, 41), a linked part
    // whose `+0x14C` tile is (101, 42), has its block's office at (102, 42) with `+0x56/+0x58` = (101, 42) - so its
    // shut down and sell buttons are off (window bytes `+0x122` / `+0x123` = 2). Comparing with the clicked tile left
    // them enabled and drew the strip's up faces where the original draws the disabled ones.
    let (cx, cy) = (vx / 5 * 5 + 2, vy / 5 * 5 + 2);
    let office = tile_index(w, cx, cy).is_some_and(|(cb, ck)| match &w.game.city.blocks[cb].tiles[ck].body {
        TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } => k2.rec_56.a as i16 == vx && k2.rec_56.b as i16 == vy,
        _ => false,
    });
    // `+0x1A0`: the same centre tile, kind 2 only, for a tile that is not kind 2 itself (`+0x190` clear)
    let front_door = kind != 2
        && tile_index(w, cx, cy).is_some_and(|(cb, ck)| {
            let t = &w.game.city.blocks[cb].tiles[ck];
            matches!(&t.body, TileBody::Kind2 { k2, .. } if t.kind == 2 && k2.rec_56.a as i16 == vx && k2.rec_56.b as i16 == vy)
        });
    let value = if b.is_some() { value(w, bi, k) } else { 0 };
    let owner_gang = owner.obj().and_then(|o| w.gangs.iter().position(|g| g.boss == o));
    // virtual +0x64 0x61FBB0 (forwarded) on the tile's position
    let pos = [w.map_size().wrap_pos(i32::from(vx)), w.map_size().wrap_pos(i32::from(vy))];
    let players = w.gangs.get(player).is_some_and(|g| {
        let t = &g.tiles;
        [&t.tiles_1dc, &t.tiles_1fc, &t.tiles_21c, &t.tiles_23c, &t.tiles_25c].iter().any(|l| l.contains(&pos))
    });
    // Window +0x140 = 1 needs virtual +0x5C (0x61FB40, window +0x150) != 0: kind 1..10 and the controller
    // (+0x2C) is a hood 0x1C/0x1D/0x1F of the selected gang (`+0x74` == game `+0x210`) or that gang itself. The
    // owner +0x30 (virtual +0xB0) does not count. `tile_controller` resolves 0x1C and gangs only: no tile of the 4
    // shipped saves and the 481 emulator saves in re/extract/state has a 0x1D / 0x1F controller (run 49 d4 probe:
    // controllers are Actor, gang, 0x18, 0x1C, 0x20..0x22), so the 0x1D / 0x1F cases of 0x6B10A0 are not reached.
    // run 51 d: after bug GX9 game `+0x210` points a few bytes below the gang object (`crate::player_pointer`), so
    // 0x61FB40's compare of the controller's gang `+0x74` (or the 0x1E gang itself) with it fails for every gang
    let intact = crate::player_pointer::shift(w).is_none_or(|s| s == 0);
    let mine = (1..=10).contains(&kind) && ctrl_gang == Some(player) && intact;
    let closed = b.is_some() && {
        let (ab, ak) = crate::tile_sale::virtual_tile(w, bi, k);
        buildings::building(&w.game.city.blocks[ab].tiles[ak].body).is_some_and(|b| b.bits_28 & 0x10 != 0)
    };
    let hq = match &w.game.city.blocks[bi].tiles[k].body {
        TileBody::Kind2 { k2, .. } if k2.b_54 == 10 => {
            w.gangs.get(player).is_some_and(|_| {
                let g = crate::week::gang_data(w, player);
                g.pos_2d0.x == x && g.pos_2d0.y == y
            })
        }
        _ => false,
    };
    let buttons = (special.is_none() && b.is_some() && mine).then(|| {
        let mut bt = buildings::buttons(state, flags, works);
        if office {
            bt.shut_down = false;
            bt.sell = false;
        }
        // window +0x190 (kind 2) disables sell; +0x178 (virtual +0xDC, 0x6B133D) disables open and shut down:
        // `Building_is_closed` 0x527520 = bit 4 of +0x28 (vtables 0x780AC0 / 0x781A10); a linked kind-3 / 9 part
        // (vtable 0x781260) forwards to its anchor (`TileLinked_is_closed` 0x6B7990; run 49 d3, VtSlot +0xDC)
        if kind == 2 {
            bt.sell = false;
        }
        if closed {
            bt.open = None;
            bt.shut_down = false;
        }
        // run 70 h: the player's HQ (kind 2, `+0x54` == 10, at gang `+0x2D0/+0x2D2`; 0x6B1797..0x6B17E9) disables open
        // and shut down too (sell is already off for kind 2)
        if hq {
            bt.open = None;
            bt.shut_down = false;
        }
        bt
    });
    let staff = mine && special.is_none() && b.is_some() && !hq;
    let stars = if mine { stars } else { 0 };
    // +0x170: 1, then 0 without a controller and when the controller is game `+0x210` (the player's gang object;
    // with bug GX9's shifted pointer no object matches), 1 again on the player's HQ (kind 2, `+0x54` == 10, at gang
    // `+0x2D0/+0x2D2`, read through the same pointer: no match when shifted, as `fields`)
    let boss = w.gangs.get(player).map(|g| g.boss).filter(|_| intact);
    let round = special.is_none() && ((ctrl.obj().is_some() && ctrl.obj() != boss) || (hq && intact));
    Some(View { x, y, bi, k, vbi, vk, vx, vy, kind, special, state, flags, works, ctrl, owner, ctrl_gang, owner_gang, players, hood_wage, value, office, active: mine, buttons, staff, hq, stars, round, front: mine && front_door })
}

/// The window fields of 0x6B10A0 that the text builder ([`text::build`]) reads, from the save. The person's
/// `name_line` / `name` are left empty (the front end formats names). Security (virtual `+0xE4` 0x524720), the
/// profit of kinds 1 / 6 / 7 (cost table game `+0x9E8`, 0x55F540), the kind 2/4 market (0x4FB880) and the
/// construction cost / weeks (the getters 0x628D10 / 0x6EE4D0 / 0x52D6E0 / 0x55F530, `+0x35`) are filled (run 50 d:
/// the former "not filled yet" list was stale). For a linked kind-3 / 9 part the virtuals run on its anchor
/// ([`View::vbi`], run 51 d).
pub fn fields(w: &World, v: &View, player: usize) -> text::Fields {
    let mut f = text::Fields {
        outside: v.special == Some(Special::OutsideCity),
        municipal: v.special == Some(Special::Municipal),
        alley: v.special == Some(Special::Alley),
        kind: v.kind,
        active: v.active,
        value: v.value,
        ..Default::default()
    };
    if v.special.is_some() {
        return f;
    }
    f.stock = crate::goods_ledger::window_stock(w, (v.vbi, v.vk));
    let t = &w.game.city.blocks[v.vbi].tiles[v.vk];
    let b = match &t.body {
        TileBody::Kind1 { building }
        | TileBody::Kind2 { building, .. }
        | TileBody::Kind3 { building, .. }
        | TileBody::Kind4 { building, .. }
        | TileBody::Kind5 { building, .. }
        | TileBody::Kind6 { building, .. }
        | TileBody::Kind7 { building, .. }
        | TileBody::Kind9 { building, .. }
        | TileBody::Kind10 { building } => Some(building),
        _ => None,
    };
    let Some(b) = b else { return f };
    // +0x160 virtual +0xE4 0x524720 (sim::legal_business::security).
    {
        let ctrl = v.ctrl.obj().map(|c| {
            let o = w.obj(c);
            (o.data.entity().map_or(0, |e| e.kind), o.data.hood_base().map_or(0, |h| h.flags as u8))
        });
        let g = legal_business::security_gang(v.owner_gang.map(|g| g as u8), v.owner.obj().is_some(), ctrl);
        let people: Vec<(u8, u32)> = w
            .tile_people
            .at(v.vx, v.vy)
            .iter()
            .map(|&id| {
                let o = w.obj(id);
                (o.data.entity().map_or(0, |e| e.kind), o.data.hood_base().map_or(0, |h| u32::from(h.flags)))
            })
            .collect();
        f.security = i32::from(legal_business::security(g, &people));
    }
    // +0x154 = virtual +0x90(g) 0x5256A0: bit g of +0x28 (bits 0..3).
    f.known = crate::gang_bits::knows(w, v.vbi, v.vk, b.bits_28, player);
    f.bankrupt = b.b_34 != 0; // virtual +0xB8 0x526870
    f.empty = b.bits_28 & 0x10 != 0; // virtual +0xDC 0x527520
    f.empty_unknown = f.empty && !f.known; // +0x19C
    f.setting_up = b.bits_38_a & 7 == 4; // virtual +200 0x5268B0
    f.trading = v.flags & 0x40 == 0; // virtual +0x88 bit 0x40 clear
    // +0x170: a controller that is not the player's gang object itself.
    // `+0x148 == game +0x210`: no object matches the shifted pointer of bug GX9 (run 51 d)
    let intact = crate::player_pointer::shift(w).is_none_or(|s| s == 0);
    let boss = w.gangs.get(player).map(|g| g.boss).filter(|_| intact);
    f.show_person = v.ctrl.obj().is_some() && v.ctrl.obj() != boss;
    if let Some(id) = v.ctrl.obj() {
        if let Some(ws) = crate::hoods::wage_state(w, id) {
            let gang = w.obj(id).data.hood_base().map_or(0xF, |h| (h.flags & 0x1F) as u8);
            let slot = if gang < 4 { u32::from(w.values.g_214[gang as usize]) } else if crate::gang_bits::is_wide(w, usize::from(gang)) { u32::from(w.values.g_214[usize::from(gang)] & 7) } else { 0xFF };
            f.person = Some(text::Person {
                hood: true,
                wage: ws.paid,
                underpaid: i32::from(ws.paid) + 20 < i32::from(ws.demanded),
                gang,
                colour: crate::message_log::gang_ink(w, slot as usize),
                ..Default::default()
            });
        } else {
            f.person = Some(text::Person::default());
        }
    }
    let market = |r: u8| {
        w.game.economy.businesses.get(usize::from(r)).map_or(0, |e| {
            let (cc, np) = (e.i_58[0] as i32, e.i_58[3] as i32);
            if np == 0 { 0 } else { cc.wrapping_mul(100) / np }
        })
    };
    match &t.body {
        TileBody::Kind3 { k3, .. } | TileBody::Kind9 { k3, .. } | TileBody::Kind5 { k3, .. } => {
            f.appears = i32::from(k3.b_50); // virtual +0x144 0x626D50
            // 0x6B4F20 (window `+0x188` set for kinds 3 / 5 / 9): owner `+0x1AC` = vt `+0xB0` when a hood
            // (0x712D30: type 0x1A..0x1F), fee vt `+0x134` (`+0x4E`), arrears vt `+0x13C` (`+0x54`)
            f.pay = v.owner.obj().and_then(|o| {
                let ob = w.obj(o);
                let kind = ob.data.entity().map(|e| e.kind)?;
                if !(0x1A..=0x1F).contains(&kind) {
                    return None;
                }
                let gang = ob.data.hood_base().map_or(0xF, |h| (h.flags & 0x1F) as u8);
                let slot = if gang < 4 { u32::from(w.values.g_214[gang as usize]) } else if crate::gang_bits::is_wide(w, usize::from(gang)) { u32::from(w.values.g_214[usize::from(gang)] & 7) } else { 0xFF };
                Some(text::Pay {
                    gang,
                    colour: crate::message_log::gang_ink(w, slot as usize),
                    fee: k3.w_4e as i16,
                    arrears: k3.w_54 as i16,
                })
            });
            f.profit = i32::from(k3.w_58[0] as i16); // virtual +0x108 0x628D40
            f.market = market(k3.b_44); // 0x46F1F0(+0x44): CC * 100 / NP
            f.has_market = true;
        }
        TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } => {
            f.profit = i32::from(k2.w_5e as i16); // virtual +0x108 0x6EE4E0
            f.sub = k2.b_54;
            f.has_market = k2.b_54 != 10;
            f.market = legal_business::market_illegal(w, k2.b_54); // 0x4FB880
            f.produced_raw = k2.v_4c as i32;
            f.dispatched_raw = k2.w_62[6];
            if k2.b_54 == 10 {
                let g = crate::week::gang_data(w, player);
                f.float = g.cash as i32;
                // 0x6B10A0: +0x170 = 1 again when the tile (bytes +4 / +5) is the player's gang's HQ (gang
                // +0x2D0 / +0x2D2), after the "controller is the gang itself" clear: the HQ's controller is the
                // gang object (the boss), and the header names him as the one running it (run 35 Y, owner
                // report: a new game's HQ showed the nobody-running-it line).
                // (with bug GX9's shifted pointer these words are other bytes of the gang: not modelled, no match)
                if intact && g.pos_2d0.x == v.x && g.pos_2d0.y == v.y {
                    f.show_person = true;
                }
            }
        }
        TileBody::Kind7 { v_44, .. } => {
            f.charity = v_44[0] as i32; // 0x55EBD0
            // virtual +0x108 0x55F540 (sim::legal_business)
            let e = &w.game.economy;
            let (ctrl, _, has_owner, _) = crate::week::tile_controller(w, v.bi, v.k);
            let idx = e.group_first[5] as usize + v_44[0] as usize;
            if let Some(r) = e.businesses.get(idx) {
                // Quirk of 0x55F540: the extra cost (+0x42) and the shares (+0x70) come from record [type], not
                // [+0x9D0 + type]; only the cost column (+0x45) uses the group base.
                let q = e.businesses.get(v_44[0] as usize);
                let share = v.ctrl_gang.filter(|&g| g < crate::gang_slots::MAX_GANGS).zip(q).map_or(0, |(g, q)| i16::from_le_bytes([q.b_70[2 * g], q.b_70[2 * g + 1]]));
                let band = legal_business::tile_band(b);
                let extra = q.map_or(0, |q| q.b_3c[6]);
                f.profit = legal_business::profit_kind7(ctrl, has_owner, &e.running_costs, band, r.b_3c[9], extra, b.bits_38_a, share, &e.market_share);
            }
        }
        TileBody::Kind6 { .. } => {
            let band = legal_business::tile_band(b);
            f.profit = i32::from(legal_business::profit_kind6(&w.game.economy.running_costs, band)); // 0x52D6F0
        }
        TileBody::Kind1 { .. } | TileBody::Kind10 { .. } => {
            let band = legal_business::tile_band(b);
            f.profit = i32::from(legal_business::profit_kind1(&w.game.economy.running_costs, band)); // 0x529480
        }
        _ => {}
    }
    // "Cost:" / "Time:" while the state (virtual +200 0x5268B0) is not 0: cost 0x628D10 (kinds 3 / 5 / 9, +0x60),
    // 0x6EE4D0 (2 / 4, +0x70), 0x52D6E0 (6, +0x6C), 0x55F530 (7, +0x4C); weeks virtual +0xC0 0x526890 (+0x35).
    if b.bits_38_a & 7 != 0 {
        let cost = match &t.body {
            TileBody::Kind3 { k3, .. } | TileBody::Kind5 { k3, .. } | TileBody::Kind9 { k3, .. } => Some(k3.v_60),
            TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } => Some(k2.v_70),
            TileBody::Kind6 { v_6c, .. } => Some(*v_6c),
            TileBody::Kind7 { v_44, .. } => Some(v_44[2]),
            _ => None,
        };
        f.construction = cost.map(|c| (c as i32, b.b_35));
    }
    f
}

/// GU55: why a shop is still marked as not paying the player ([`protection_trouble`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// On an extortion order, but nobody has been to the shop.
    NotAsked,
    /// Not paying, and the records allow more than one reason.
    NotPaying,
    /// Under the player's protection, but the last collection failed.
    MissedPayment,
    /// Under the player's protection, but a later threat failed.
    StoodUp,
}

/// GU55, read only: the state behind the Assault / Intimidate target mark (vt `+0xA0`, building `+0x40` bits 8..23) of
/// a shop run by its own shopkeeper. A refused demand (0x4DD9C0) and a failed collection set the mark, but the extort
/// report (0x4D1000) also raises it for every shop on the order that does not pay, visited or not. The gang's visit
/// bit includes exploration. Blocked entry (0x4D0B10) sets the same flag as a refusal for the report to read.
pub fn protection_trouble(w: &World, v: &View, player: usize) -> Option<Trouble> {
    if !matches!(v.kind, 3 | 9) || v.special.is_some() || v.active {
        return None;
    }
    let b = buildings::building_at(w, v.vx, v.vy)?;
    // closed or bankrupt: no longer a target
    if b.b_34 != 0 || b.bits_28 & 0x10 != 0 {
        return None;
    }
    let keeper = w.obj(v.ctrl.obj()?);
    if keeper.data.entity()?.kind != 0x0F {
        return None;
    }
    let mark = if player < 4 { (b.bits_40_hi >> (4 * player)) as u8 & 0xF } else { crate::gang_bits::tile_nibble(w, v.vbi, v.vk, player) };
    if mark == 0 {
        return None;
    }
    trouble(Record {
        mark,
        ours: v.owner_gang == Some(player),
        visited: crate::gang_bits::knows(w, v.vbi, v.vk, b.bits_28, player),
        willing: keeper.data.actor().and_then(|a| a.bits_24.0.get(10)).map(|&b| b != 0),
        may_have_changed_hands: v.owner_gang.is_some() || a_gang_has_ended(w),
    })
}

/// What the save still says about a marked shop.
#[derive(Clone, Copy, Debug)]
struct Record {
    /// The player's mark on the building, 1..4.
    mark: u8,
    /// The player's gang owns the protection.
    ours: bool,
    /// The player's visit bit.
    visited: bool,
    /// Person `+0x28` bit 0x80 (None in a file without it). One bit for all gangs: any gang's extort report writes it.
    willing: Option<bool>,
    /// A change of owner (0x526570) clears every gang's visit bit and leaves the player's mark.
    may_have_changed_hands: bool,
}

fn trouble(r: Record) -> Option<Trouble> {
    Some(match r {
        Record { mark: 0, .. } => return None,
        // taking the shop over clears the mark, so these are later than that
        Record { ours: true, mark: 1, .. } => Trouble::MissedPayment,
        Record { ours: true, .. } => Trouble::StoodUp,
        Record { visited: false, willing: Some(true), may_have_changed_hands: false, .. } => Trouble::NotAsked,
        // Two blocked visits to an explored shop leave the same marks as a refusal followed by its report.
        _ => Trouble::NotPaying,
    })
}

/// A free shop can have had an owner only if that gang is gone (0x6E01B0): its slot is dead, or a successor has the
/// slot and the old gang stays in the save as a retired object.
fn a_gang_has_ended(w: &World) -> bool {
    (0..w.gangs.len()).any(|g| !crate::week::gang_alive(w, g))
        || w.objects.iter().any(|o| o.class == crate::world::Class::Gang && o.data.life_state().is_some_and(|l| l != 0))
}

/// The confirm texts of modes 2 / 3 (0x6B1840; `+0x140`).
/// The shut-down confirmation, read from the install (`0x7BBCC4`; plain fallback without one).
pub fn confirm_shut_down() -> &'static str {
    formats::tables::exe::ExeTexts::install().confirm_shut_down.as_str()
}

/// "Do you really want to sell for $X ?" (strings 0x7BBCF4 + "%s " with `Money_format` 0x6A3C50 + "?").
pub fn confirm_sell(value: i32) -> String {
    format!("{}{} ?", formats::tables::exe::ExeTexts::install().news(News::WinSellFor), text::money(value))
}

/// "Business appears to be poor. / reasonable. / good. / excellent." by window `+0x15C` (virtual `+0x144`).
pub fn appears(level: i32) -> &'static str {
    let id = match level {
        i32::MIN..=3 => News::WinAppearsPoor,
        4..=7 => News::WinAppearsReasonable,
        8..=11 => News::WinAppearsGood,
        _ => News::WinAppearsExcellent,
    };
    formats::tables::exe::ExeTexts::install().news(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts() {
        if !formats::test_install_present() {
            eprintln!("skipped: no game install (the text and tables come from it)");
            return;
        }
        assert_eq!(appears(3), "poor.");
        assert_eq!(appears(4), formats::tables::exe::ExeTexts::install().news(News::WinAppearsReasonable));
        assert_eq!(appears(11), "good.");
        assert_eq!(appears(12), formats::tables::exe::ExeTexts::install().news(News::WinAppearsExcellent));
        assert_eq!(confirm_sell(1200), "Do you really want to sell for $1,200 ?");
    }
}

#[cfg(test)]
mod trouble_tests {
    use super::{trouble, Record, Trouble::*};

    #[test]
    fn gu55_only_says_what_the_records_prove() {
        let r = Record { mark: 2, ours: false, visited: true, willing: Some(false), may_have_changed_hands: false };
        assert_eq!(trouble(Record { mark: 0, ..r }), None);
        for mark in 1..=4 {
            assert_eq!(trouble(Record { mark, ..r }), Some(NotPaying), "mark {mark}");
        }
        let missed = Record { visited: false, willing: Some(true), ..r };
        assert_eq!(trouble(missed), Some(NotAsked), "missed two weeks running");
        assert_eq!(trouble(Record { mark: 1, ..missed }), Some(NotAsked));
        for unclear in [
            Record { may_have_changed_hands: true, ..r },
            Record { may_have_changed_hands: true, ..missed },
            Record { visited: false, ..r },
            Record { willing: Some(true), ..r },
            Record { willing: None, ..r },
            Record { willing: None, ..missed },
            Record { mark: 1, willing: Some(true), ..r },
        ] {
            assert_eq!(trouble(unclear), Some(NotPaying), "{unclear:?}");
        }
        for r in [r, missed, Record { may_have_changed_hands: true, ..r }] {
            assert_eq!(trouble(Record { ours: true, mark: 1, ..r }), Some(MissedPayment));
            assert_eq!(trouble(Record { ours: true, ..r }), Some(StoodUp));
        }
    }
}
