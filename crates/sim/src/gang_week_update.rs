// SPDX-License-Identifier: GPL-3.0-or-later
//! The parts of `Gang_week_update` 0x6CFB30 (gang in play) around the finance close (helper run22c,
//! docs/systems/gang_week.md). `sim::week::gang_week_update` calls them in the original's order:
//!
//! 1. [`hostile_blocks`] 0x6DFFF0 (after `+0x82C = 0`): blocks where one of our buildings has flag 8 → the
//!    business owners (controllers of type 0x0F) on the block's 3 × 3 interior get +8 hostility to all four gangs.
//! 2. suspicion decay; [`intel_week`]: 0x6DF4C0 `GangIntel_income_type` per other gang into the intel record
//!    `+0x00` ([`World::gang_intel_node`], read by Attack Enemy).
//! 3. the captive list `+0x17C` (0x4A79C0 / 0x4A7A10, saved as the gang's `paths`): `sim::captive_week` (run 29).
//! 4. [`hq_check`]: the HQ tile `+0x2D0` must be a kind-2 tile with state (vt `+0xC8`) 0, else the HQ moves to the
//!    first such tile of the list `+0x1FC` (`Gang_move_hq` 0x6DBC70) or, with none, the gang's virtual `+0x30`
//!    runs ([`gang_die`]) and the update ends.
//! 5. [`vehicles_week`]: each vehicle of `+0x19C` gets its weekly (vt `+0x34`, `sim::vehicle_week`) and its
//!    passenger list `+0x28` is emptied.
//! 6. hostility decay; [`lawyer_weeks`] (`+0x4E8` with `Lawyer_can_go_straight` 0x761B00).
//! 7. the hood-list weeklies (`sim::takings`; the candidates `+0x27C`: [`candidates_week`]).
//! 8. [`new_recruit_needed`]: a gang with nobody left gets a new Hood in `+0x27C` (not ported, reported).
//! 9. size, wages ([`wage_hostility`] = the 0x6D3E70 walk of `Gang_pay_wages` 0x6D3D20), the finance close with
//!    the lawyer's bribes [`lawyer_bribes_week`] 0x75DA90, the records with [`net_worth_record`] 0x6DD2A0.

use crate::world::{ObjData, ObjId, Ref, World};

// ---------------------------------------------------------------------------------------------------------------
// 0x6DF4C0

/// The business sum `GangIntel_income_type` 0x6DF4C0 reads of gang slot `g`: the i16 `+0x46` of every tile of its
/// kind-2 list `+0x1FC` plus vt `+0x154` (0x626D90 = tile i16 `+0x56`) of every tile of its legal list `+0x1DC`,
/// summed as i32. A tile of another kind in the lists would add 0 here: not reachable (run 48 c2): the in-play adders
/// file by kind, `Tile_set_controller` 0x525710 (vt `+0x20` switch: 2 -> `+0x1FC`, 3 / 9 -> `+0x1DC`) and
/// `Gang_rebuild_property_lists` 0x6E0890 (same kinds); the other `+0x1FC` / `+0x1DC` sites are unlinks (0x6ED390,
/// 0x6277B0), the loaders and the succession move of a `+0x1FC` element (0x6D2377).
pub fn intel_business_sum(w: &World, g: usize) -> i32 {
    use formats::save::city::TileBody::*;
    let Some(slot) = w.gangs.get(g) else { return 0 };
    let tile = |p: &[u16; 2]| crate::gang_assets::tile_at(w, i32::from(p[0]), i32::from(p[1])).map(|(bi, k)| &w.game.city.blocks[bi].tiles[k].body);
    let mut a = 0i32;
    for p in &slot.tiles.tiles_1fc {
        if let Some(Kind2 { k2, .. } | Kind4 { k2, .. }) = tile(p) {
            a = a.wrapping_add(i32::from(k2.w_46 as i16));
        }
    }
    for p in &slot.tiles.tiles_1dc {
        if let Some(Kind3 { k3, .. } | Kind5 { k3, .. } | Kind9 { k3, .. }) = tile(p) {
            a = a.wrapping_add(i32::from(k3.w_56 as i16));
        }
    }
    a
}

/// `GangIntel_income_type` 0x6DF4C0 of gang slot `g` (`None` = no gang in the slot: the record keeps 56):
/// [`crate::gang_ai_goals::income_type`] of g's `+0x83C`, `+0x838` and [`intel_business_sum`].
pub fn intel_income_type(w: &World, g: usize) -> Option<u8> {
    if g >= w.gang_bytes() || g >= w.gangs.len() {
        return None;
    }
    let [p, r] = w.gang_week_takings[g];
    Some(crate::gang_ai_goals::income_type(r, p, intel_business_sum(w, g)))
}

/// `Gang_week_update` 0x6CFB30's loop over g = 0..3 (g != the gang's byte `+0xF8`): each call 0x6DF4C0 writes 56
/// to gang i's record `+0x5A4 + 0x94·g` first, then the type when slot g holds a gang.
pub fn intel_week(w: &mut World, i: usize) {
    let own = usize::from(crate::week::gang_data(w, i).gang_index);
    for g in 0..w.gang_bytes() {
        if g != own {
            w.gang_intel_node[i][g] = u32::from(intel_income_type(w, g).unwrap_or(56));
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// 0x6DFFF0

fn building_flags(b: &formats::save::city::TileBody) -> Option<u16> {
    use formats::save::city::TileBody::*;
    match b {
        Kind1 { building } | Kind2 { building, .. } | Kind3 { building, .. } | Kind4 { building, .. } | Kind5 { building, .. }
        | Kind6 { building, .. } | Kind7 { building, .. } | Kind8 { building, .. } | Kind9 { building, .. } | Kind10 { building } => {
            Some(building.bits_38_b)
        }
        _ => None,
    }
}

/// Adds `delta` (clamped 0..255) to the hostility byte `+0x18 + g` of any actor (`Actor_change_hostility`
/// 0x5A2B10, vtable `+0x6C`).
fn actor_add_hostility(w: &mut World, id: ObjId, g: usize, delta: i32) {
    if g >= w.gang_bytes() {
        return;
    }
    if let Some(a) = w.obj_mut(id).data.actor_mut() {
        let b = &mut a.hostility[g];
        *b = (i32::from(*b) + delta).clamp(0, 255) as u8;
    }
}

/// `Gang_mark_hostile_blocks` 0x6DFFF0 (thiscall gang). Pass 1: every map tile (`Map_tile_at` over 200 × 160) of
/// kind 1..10 (vt `+0x20`) whose owner (vt `+0xB0`) is this gang object and whose flag word (vt `+0x88`) has bit 8
/// sets bit (x / 5, y / 5) of a 40 × 32 grid. Pass 2: for each set block (index `by * 40 + bx`), the interior
/// slots (rows / columns 1..3 of the pointer array, block `+0x18`): a tile of kind 1..10 whose controller (vt
/// `+0xA8`, a linked part answers its anchor's) has type 0x0F gets vt `+0x6C(g, 8)` for g = 0..3. No draws.
/// Flag 8 is "refused protection" (the Collect Protection act `tick::order_business` `collect_act` sets it when
/// the fee could not be taken or the attitude / rivals test failed; a paid fee sets flag 1). A
/// linked part answers owner / flags with its anchor's (vt `+0xB0` 0x6B78B0, `+0x88` 0x6B7660 forward; the anchor is
/// in the same block, so the bit is the anchor's own; run 49 c2). The block refresh of a type-0x0F actor's hostility setter (0x664E10 /
/// 0x555C10, the runtime overlay `+0x72`) is not modelled. Returns the number of controllers changed.
pub fn hostile_blocks(w: &mut World, i: usize) -> u32 {
    let gang = w.gangs[i].boss;
    // run 82 t: the World's shared link map (the same last-entry-wins answers; was a SipHash map of every tile link
    // built per gang)
    let shared = w.tile_links.link_map();
    let link = |b: usize, k: usize| shared.get(&(b as u32, k as u8)).map(|l| (l.0.obj(), l.1.obj()));
    let (bw, bh) = (w.game.city.blocks_w as usize, w.game.city.blocks_h as usize);
    // run 82 f: the rule size (the exe's 40 × 32 unless a Fan large city)
    let rule = w.rule_size();
    let mut grid = vec![vec![false; rule.blocks_w as usize]; rule.blocks_h as usize];
    for (bi, b) in w.game.city.blocks.iter().enumerate() {
        for (k, t) in b.tiles.iter().enumerate() {
            let (x, y) = ((bi % bw.max(1)) * 5 + k % 5, (bi / bw.max(1)) * 5 + k / 5);
            if !rule.contains_tile(x as i32, y as i32) {
                continue;
            }
            let kind = t.base.b_7 as i8;
            if !(1..=10).contains(&kind) {
                continue;
            }
            // vt +0xB0 (owner) / +0x88 (flags) of a linked part forward to its anchor (0x6B78B0 / 0x6B7660)
            let (ab, ak) = crate::tile_sale::virtual_tile(w, bi, k);
            let owner = link(ab, ak).and_then(|l| l.1);
            let flags = if (ab, ak) == (bi, k) { building_flags(&t.body) } else { building_flags(&w.game.city.blocks[ab].tiles[ak].body) };
            if owner != Some(gang) || flags.unwrap_or(0) & 8 == 0 {
                continue;
            }
            grid[y / 5][x / 5] = true;
        }
    }
    let mut changed = 0;
    for (by, row) in grid.iter().enumerate() {
        for (bx, &set) in row.iter().enumerate() {
            // the original indexes the block array as by * 40 + bx (a 40-block-wide map)
            if !set || bx >= bw || by >= bh {
                continue;
            }
            let bi = by * rule.blocks_w as usize + bx;
            if bi >= w.game.city.blocks.len() {
                continue;
            }
            for r in 1..4 {
                for c in 1..4 {
                    let (tb, tk) = crate::tile_sale::virtual_tile(w, bi, crate::block_lots::tile_of(r * 5 + c));
                    let kind = w.game.city.blocks[tb].tiles[tk].base.b_7 as i8;
                    if !(1..=10).contains(&kind) {
                        continue;
                    }
                    let Some(ctrl) = link(tb, tk).and_then(|l| l.0) else { continue };
                    if w.is_removed(ctrl) || w.obj(ctrl).data.entity().map(|e| e.kind) != Some(0x0F) {
                        continue;
                    }
                    for g in 0..4 {
                        actor_add_hostility(w, ctrl, g, 8);
                    }
                    changed += 1;
                }
            }
        }
    }
    changed
}

// ---------------------------------------------------------------------------------------------------------------
// HQ check

/// What [`hq_check`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hq {
    /// The HQ tile is a kind-2 tile in state 0.
    Kept,
    /// Moved to entry `n` of the list `+0x1FC` (`Gang_move_hq` 0x6DBC70).
    Moved(usize),
    /// No usable tile. The weekly update calls [`gang_die`] and returns.
    Lost,
}

/// (kind vt `+0x20`, state vt `+0xC8` = `+0x38 & 7`) of the saved tile at (x, y).
fn kind_state(w: &World, x: i32, y: i32) -> Option<(u8, u8)> {
    use formats::save::city::TileBody::*;
    let c = &w.game.city;
    let (bw, bh) = (c.blocks_w as i32, c.blocks_h as i32);
    if x < 0 || y < 0 || x >= bw * 5 || y >= bh * 5 {
        return None;
    }
    let t = c.blocks.get(((y / 5) * bw + x / 5) as usize)?.tiles.get(((y % 5) * 5 + x % 5) as usize)?;
    let state = match &t.body {
        Kind1 { building } | Kind2 { building, .. } | Kind3 { building, .. } | Kind4 { building, .. } | Kind5 { building, .. }
        | Kind6 { building, .. } | Kind7 { building, .. } | Kind8 { building, .. } | Kind9 { building, .. } | Kind10 { building } => {
            building.bits_38_a & 7
        }
        _ => 0,
    };
    Some((t.base.b_7, state))
}

/// 0x6D05E6..0x6D06B9: `Map_tile_at(+0x2D0, +0x2D2)`; when it is not a kind-2 tile or its state (vt `+0xC8`) is not
/// 0, the first tile of `+0x1FC` (in list order) with state 0 becomes the HQ (0x6DBC70). The original has no guard
/// (0x6D05A4..0x6D05BF: `Map_tile_at`, then `MOV EBX,[EAX]`), so an HQ position off the map (`Map_tile_at` 0x664D50
/// returns NULL only off the map) would crash it; taken as "not kind 2" (run 48 C). Not reachable (run 48 c2): the
/// only writers of `+0x2D0` / `+0x2D2` (FieldUses) are `Gang_move_hq` 0x6DBC89 and `Gang_succession` 0x6D239B /
/// 0x6D2B10, each storing the zero-extended tile bytes `+4` / `+5` of a real map tile, plus the save loaders; a lost
/// HQ (`Hq::Lost`) keeps the old on-map position. Only a hand-edited save could hold an off-map HQ.
pub fn hq_check(w: &mut World, i: usize) -> Hq {
    let g = crate::week::gang_data(w, i);
    let (x, y) = (i32::from(g.pos_2d0.x), i32::from(g.pos_2d0.y));
    if kind_state(w, x, y) == Some((2, 0)) {
        return Hq::Kept;
    }
    let list = w.gangs[i].tiles.tiles_1fc.clone();
    for (n, p) in list.iter().enumerate() {
        if kind_state(w, i32::from(p[0]), i32::from(p[1])).is_some_and(|(_, s)| s == 0) {
            crate::gang_ai_handlers9::move_hq(w, i, p[0], p[1]);
            return Hq::Moved(n);
        }
    }
    Hq::Lost
}

// ---------------------------------------------------------------------------------------------------------------
// Vehicles +0x19C

/// What [`vehicles_week`] did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VehiclesWeek {
    pub vehicles: u32,
    /// Vehicles on which a branch `vehicle_week` does not model applied.
    pub partial: u32,
    pub passengers_dropped: u32,
}

/// The gang's vehicles `+0x19C`: vt `+0x34` (truck 0x606100 / car 0x5FA3D0 = `sim::vehicle_week::vehicle_week`, on
/// a map with the pending tile marks applied; the flag changes go back as marks, as `free_vehicles_week` does),
/// then the passenger list `+0x28` freed.
pub fn vehicles_week(w: &mut World, i: usize) -> VehiclesWeek {
    let mut r = VehiclesWeek::default();
    let ids: Vec<ObjId> = w.obj(w.gangs[i].boss).child_list("vehicles").to_vec();
    if ids.is_empty() {
        return r;
    }
    let mut map = crate::map::Map::from_world(w);
    for m in &w.tile_marks {
        if let Some(mut t) = map.tile_mut(m.x.into(), m.y.into()) {
            t.flags2c = (t.flags2c & !m.clear) | m.set;
        }
    }
    let before = map.flags2c_copy();
    for id in ids {
        if id.index() >= w.objects.len() || w.is_removed(id) {
            continue;
        }
        r.vehicles += 1;
        if !crate::vehicle_week::vehicle_week(w, &mut map, id) {
            r.partial += 1;
        }
        let o = w.obj_mut(id);
        let n = o.links.len();
        o.links.retain(|l| l.field != "+0x28");
        r.passengers_dropped += (n - o.links.len()) as u32;
    }
    let (bw, bh) = (before.blocks_w as i32 * 5, before.blocks_h as i32 * 5);
    for y in 0..bh {
        for x in 0..bw {
            let (Some(a), Some(b)) = (before.tile(x, y), map.tile(x, y)) else { continue };
            if a.flags2c != b.flags2c {
                w.tile_marks.push(crate::police_car::TileMark {
                    x: x as i16,
                    y: y as i16,
                    clear: a.flags2c & !b.flags2c,
                    set: b.flags2c & !a.flags2c,
                });
            }
        }
    }
    r
}

// ---------------------------------------------------------------------------------------------------------------
// Lawyer: +0x4E8 and the bribes

fn lawyer(w: &World, i: usize) -> Option<ObjId> {
    w.obj(w.gangs[i].boss).child_list("t1b").first().copied().filter(|&l| !w.is_removed(l))
}

/// `Lawyer_can_go_straight` 0x761B00 (thiscall lawyer): −7 when his `+0x84` has bit 0x80, or when the gang's net
/// worth (0x6DD2A0) is below 250 000 and its `+0x4E8` is 0; −11 when a crime event of the police list (`+0xF8`
/// of game `+0x29C`) has one of the gang's people (0x724D50) and is in state 4..7, or when a tile of the gang's
/// list `+0x1FC` has an illegal business type (`+0x54`) other than 10; else 1. The net worth is computed (and its
/// side effect on the legal businesses' `+0x56` kept) only when bit 0x80 is clear.
pub fn lawyer_can_go_straight(w: &mut World, i: usize, lawyer: ObjId) -> i32 {
    let flags = w.obj(lawyer).data.hood_base().map_or(0, |h| h.flags);
    if flags & 0x80 != 0 {
        return -7;
    }
    let nw = crate::week::net_worth(w, i).total();
    if nw < 250_000 && crate::week::gang_data(w, i).lawyer_weeks == 0 {
        return -7;
    }
    let g = (flags & 0x1F) as usize;
    if let Some(police) = w.lists.t21 {
        for &e in w.obj(police).child_list("events") {
            if w.is_removed(e) {
                continue;
            }
            let state = match &w.obj(e).data {
                ObjData::CrimeEvent(d) => d.bits_14a & 0x1F,
                _ => continue,
            };
            if crate::gang_ai_handlers2::event_has_gang(w, e, g) && (4..8).contains(&state) {
                return -11;
            }
        }
    }
    let pos = tile_index(w);
    for p in &w.gangs[i].tiles.tiles_1fc {
        let Some((bi, k)) = pos.get(&(u16::from(p[0]), u16::from(p[1]))) else { continue };
        if let formats::save::city::TileBody::Kind2 { k2, .. } = &w.game.city.blocks[bi].tiles[k].body {
            if k2.b_54 != 10 {
                return -11;
            }
        }
    }
    1
}

/// (x, y) → (block, file index) as `Map_tile_at` 0x664D50 finds the tile (run 34 AC: by the block's tile order, not
/// the tiles' position bytes).
fn tile_index(w: &World) -> crate::week::TilePositions {
    crate::week::tile_positions(w)
}

/// 0x6D07BE..0x6D07F0: `+0x4E8` > 0 → reset to 0 when the lawyer exists and [`lawyer_can_go_straight`] is
/// negative, then +1 (the weeks since the gang went straight). Returns the new value.
pub fn lawyer_weeks(w: &mut World, i: usize) -> u32 {
    let v = crate::week::gang_data(w, i).lawyer_weeks as i32;
    if v <= 0 {
        return v as u32;
    }
    let mut v = v;
    if let Some(l) = lawyer(w, i) {
        if lawyer_can_go_straight(w, i, l) < 0 {
            v = 0;
        }
    }
    v += 1;
    crate::week::gang_data_mut(w, i).lawyer_weeks = v as u32;
    v as u32
}

/// One entry of the lawyer's bribe list `+0xCC` (0x0C bytes: amount `+0`, person `+4`, "paid half" `+8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bribe {
    /// Index in the saved list before the week.
    pub k: usize,
    pub amount: i32,
    pub person: Option<ObjId>,
    pub half: bool,
}

fn bribes(w: &World, l: ObjId) -> Vec<Bribe> {
    let o = w.obj(l);
    let ObjData::T1B(p) = &o.data else { return vec![] };
    p.pairs
        .iter()
        .enumerate()
        .map(|(k, pr)| Bribe {
            k,
            amount: pr.f_0 as i32,
            person: o.links.iter().find(|x| x.field == "pairs.+4" && x.at[0] == k as u32).and_then(|x| x.target.obj()),
            half: pr.f_8 != 0,
        })
        .collect()
}

fn set_bribes(w: &mut World, l: ObjId, v: &[Bribe]) {
    if std::env::var_os("WF_TRACE_PAIRS").is_some() { eprintln!("SET_BRIBES id={} n={}", w.obj(l).game_id.unwrap_or(l.0), v.len()); }
    let o = w.obj_mut(l);
    if let ObjData::T1B(p) = &mut o.data {
        p.pairs = v
            .iter()
            .map(|b| {
                let mut pr = p.pairs[b.k].clone();
                pr.f_0 = b.amount as u32;
                pr.f_8 = u32::from(b.half);
                pr
            })
            .collect();
    }
    o.links.retain(|x| x.field != "pairs.+4");
    for (k, b) in v.iter().enumerate() {
        if let Some(t) = b.person {
            o.links.push(crate::world::Link { field: "pairs.+4", at: [k as u32, 0, 0], target: Ref::To(t) });
        }
    }
}

fn bytes_of(w: &World, id: ObjId, g: usize) -> (u8, u8) {
    let g = w.gang_slot_index(g);
    w.obj(id).data.actor().map_or((0, 0), |a| (a.hostility[g], a.fear[g]))
}

fn set_fear(w: &mut World, id: ObjId, g: usize, v: i32) {
    let g = w.gang_slot_index(g);
    if let Some(a) = w.obj_mut(id).data.actor_mut() {
        a.fear[g] = v.clamp(0, 255) as u8;
    }
}

static FIX_GL6: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `--fix-bug GL6` (docs/BUGS.md): an official the lawyer drops because he is unhappy also loses the payroll bit.
pub fn set_fix_gl6(on: bool) {
    FIX_GL6.store(on, std::sync::atomic::Ordering::Relaxed);
}

fn fix_gl6() -> bool {
    FIX_GL6.load(std::sync::atomic::Ordering::Relaxed)
}

/// `Person_clear_payroll` 0x51B390: bit g of `+0x90` (types 0x11 / 0x12).
fn clear_payroll(w: &mut World, id: ObjId, g: usize) {
    if crate::gang_bits::is_wide(w, g) {
        // gangs 4..7 of a game of more gangs (run 82 z)
        if matches!(w.obj(id).data, ObjData::T11(_) | ObjData::T12(_)) {
            crate::gang_bits::set_officer_bit(w, id, g, false);
        }
        return;
    }
    let m = !(1u8 << (g & 7));
    match &mut w.obj_mut(id).data {
        ObjData::T12(t) => t.base.bits_90 &= m,
        ObjData::T11(t) => t.bits_90 &= m,
        _ => {}
    }
}

fn attitude(h: u8, f: u8) -> i32 {
    (i32::from(h) - i32::from(f) + 256) >> 1
}

/// Splits `v` around the key `p` as the sorts' partition loops do: each element goes to the front of the
/// high (key > p), equal or low (key < p) list (prepended, so each list ends up in reverse order).
fn partition<T: Copy>(v: &[T], p: i32, key: &dyn Fn(&T) -> i32) -> (Vec<T>, Vec<T>, Vec<T>) {
    let (mut hi, mut eq, mut lo) = (vec![], vec![], vec![]);
    for e in v {
        match key(e).cmp(&p) {
            std::cmp::Ordering::Greater => hi.push(*e),
            std::cmp::Ordering::Equal => eq.push(*e),
            std::cmp::Ordering::Less => lo.push(*e),
        }
    }
    hi.reverse();
    eq.reverse();
    lo.reverse();
    (hi, eq, lo)
}

/// `List_qsort_part` 0x7647B0 (a list of `n` ≥ 2): pivot = node `rand() % n` (from the head), unlinked; the rest
/// partitioned ([`partition`]); the pivot is put at the front of the smaller side (the low side on a tie); the
/// high side, then the low side are sorted the same way (when longer than 1); result high + equal + low.
fn list_qsort_part<T: Copy>(rng: &mut crate::rng::GameRng, mut v: Vec<T>, key: &dyn Fn(&T) -> i32) -> Vec<T> {
    let r = (rng.next() % v.len() as i32) as usize;
    let pivot = v.remove(r);
    let (mut hi, eq, mut lo) = partition(&v, key(&pivot), key);
    if lo.len() > hi.len() {
        hi.insert(0, pivot);
    } else {
        lo.insert(0, pivot);
    }
    if hi.len() > 1 {
        hi = list_qsort_part(rng, hi, key);
    }
    if lo.len() > 1 {
        lo = list_qsort_part(rng, lo, key);
    }
    hi.into_iter().chain(eq).chain(lo).collect()
}

/// `List_sort` 0x764120 with a comparator "sign(key(element) − key(pivot))" (the bribe list's 0x7610B0: the
/// persons' `Actor_attitude` to the lawyer's gang): a randomized quicksort, highest key first. Fewer than 2 nodes:
/// nothing (no draw). Else pivot = node `rand() % n`, left in the list (so it lands in the equal part); the high
/// part, then the low part go through [`list_qsort_part`]. Emulator: 14 draws on gang 0's 18 bribes of
/// `Week 25.011`.
pub fn list_sort<T: Copy>(rng: &mut crate::rng::GameRng, v: Vec<T>, key: &dyn Fn(&T) -> i32) -> Vec<T> {
    if v.len() < 2 {
        return v;
    }
    let r = (rng.next() % v.len() as i32) as usize;
    let (mut hi, eq, mut lo) = partition(&v, key(&v[r]), key);
    if hi.len() > 1 {
        hi = list_qsort_part(rng, hi, key);
    }
    if lo.len() > 1 {
        lo = list_qsort_part(rng, lo, key);
    }
    hi.into_iter().chain(eq).chain(lo).collect()
}

/// `Lawyer_bribes_week` 0x75DA90 (thiscall lawyer; its result is added to the gang's `+0x4FC`). The list `+0xCC`
/// is first sorted ([`list_sort`] 0x764120 with the comparator 0x4087A1 → 0x7610B0: the person's attitude to the
/// gang, highest first; it draws). Then per entry, g = the lawyer's
/// gang, with `cut` = 0x20 × the entries dropped so far:
/// - fear(g) −= cut (0x5A42E0 clamps); `d = amount + ((attitude >> 1) + 50) / −5`; d < 0 → hostility += −d;
/// - hostility − fear ≥ 0x81 (unhappy): the entry is dropped, hostility += 0x20, `cut` += 0x20; his payroll bit g
///   is **not** cleared (that branch has no 0x51B390 call, bug GL6: he stays "the gang's man" unpaid, and
///   the employ search 0x760690 / the bribe-list add 0x75D3B0 skip him for good; `--fix-bug GL6` clears it);
/// - else by the payment state (0 paying, 1 short of money, 2 broke): state 0: `total += amount`; if cash
///   `+0x514` − total < 0: `total −= amount / 2`, hostility += hostility / 2, half = 1, state 1; else if half was
///   set: hostility −= hostility / 2, half = 0. State 1: `total += amount / 2`, hostility += hostility / 2, half = 1;
///   if cash − total < 0: `total −= amount / 2`, hostility += hostility (low byte), the entry dropped, his payroll
///   bit g cleared (0x51B390), state 2. State 2: hostility += hostility, entry dropped, payroll bit cleared.
///
/// Hostility changes go through the person's vt `+0x6C` (`Actor_change_hostility`, i16 delta, clamped). Returns the
/// total paid. `cash` = the gang's `+0x514` at the call (after the campaign cost). The `this` of `Actor_fear` /
/// `Actor_set_gang_attr2` / `Actor_attitude` is the bribed person: `ECX` = entry `+4` at 0x75DB08, 0x75DB1B, 0x75DB2C
/// (run 48 c2, disassembly).
pub fn lawyer_bribes_week(w: &mut World, i: usize, cash: i32) -> Option<i32> {
    let l = lawyer(w, i)?;
    let g = (w.obj(l).data.hood_base().map_or(0, |h| h.flags) & 0x1F) as usize;
    let list = bribes(w, l);
    let keys: Vec<i32> = list
        .iter()
        .map(|b| {
            b.person.map_or(0, |p| {
                let (h, f) = bytes_of(w, p, g);
                attitude(h, f)
            })
        })
        .collect();
    let order = list_sort(&mut w.rng, (0..list.len()).collect(), &|k: &usize| keys[*k]);
    let list: Vec<Bribe> = order.into_iter().map(|k| list[k]).collect();
    let (mut total, mut cut, mut state) = (0i32, 0i32, 0u8);
    let mut kept = vec![];
    for mut b in list {
        let Some(p) = b.person else {
            kept.push(b);
            continue;
        };
        let (_, f) = bytes_of(w, p, g);
        set_fear(w, p, g, i32::from(f) - cut);
        let (h, f) = bytes_of(w, p, g);
        let d = b.amount + ((attitude(h, f) >> 1) + 0x32) / -5;
        if d < 0 {
            actor_add_hostility(w, p, g, i32::from((-d) as i16));
        }
        let (h, f) = bytes_of(w, p, g);
        if i32::from(h) - i32::from(f) >= 0x81 {
            actor_add_hostility(w, p, g, 0x20);
            cut += 0x20;
            if fix_gl6() {
                clear_payroll(w, p, g);
            }
            continue;
        }
        let h = |w: &World| i32::from(bytes_of(w, p, g).0);
        match state {
            0 => {
                total = total.wrapping_add(b.amount);
                if cash.wrapping_sub(total) < 0 {
                    total -= b.amount / 2;
                    let v = h(w) >> 1;
                    actor_add_hostility(w, p, g, v);
                    b.half = true;
                    state = 1;
                } else if b.half {
                    let v = h(w) >> 1;
                    actor_add_hostility(w, p, g, -v);
                    b.half = false;
                }
                kept.push(b);
            }
            1 => {
                total += b.amount / 2;
                let v = h(w) >> 1;
                actor_add_hostility(w, p, g, v);
                b.half = true;
                if cash.wrapping_sub(total) < 0 {
                    total -= b.amount / 2;
                    let v = h(w);
                    actor_add_hostility(w, p, g, v);
                    clear_payroll(w, p, g);
                    state = 2;
                } else {
                    kept.push(b);
                }
            }
            _ => {
                let v = h(w);
                actor_add_hostility(w, p, g, v);
                clear_payroll(w, p, g);
            }
        }
    }
    set_bribes(w, l, &kept);
    Some(total)
}

// ---------------------------------------------------------------------------------------------------------------
// Candidates +0x27C, new recruit, wages, records

/// The candidates `+0x27C` (0x6D0A9F..0x6D0C80): the list is emptied and rebuilt from the live entries: each one
/// gets its weekly (vt `+0x50`, `sim::takings::member_week`; a candidate without a gang `+0x74` runs the civilian
/// weekly instead, `objects_week::hood_week_no_gang`, which draws: run 29, needs the data-file tables for the
/// entrance test), then it is looked up by its id `+0x40` (`Game_object_by_id` 0x664E30, over the game's lists while
/// the candidate list is empty): nothing found keeps the candidate; else the object found (after 0x4A8430; a 0x1D is
/// taken out of the hoods' list `+0x64` by `List_remove`) is appended when alive (`List_add_unique` 0x434960).
/// Run 35 F (emulator, third played week of Week 25.011): four candidates of gang 1 whose id also names an older
/// retired copy (life state 3, found first) are dropped this way, which changes the next hire. Dead entries are
/// dropped from the list (not deleted). Returns (weeklies, dropped).
pub fn candidates_week(w: &mut World, i: usize, out: &mut crate::takings::Booked) -> (u32, u32) {
    let g = w.gangs[i].boss;
    let (mut n, mut dropped) = (0, 0);
    let mut kit: Option<(std::sync::Arc<crate::map::Map>, crate::world::GangGrids)> = None;
    let old: Vec<ObjId> = w.obj(g).child_list("any").to_vec();
    // the list is empty while the entries are looked up again
    if let Some(l) = w.obj_mut(g).children.iter_mut().find(|l| l.field == "any") {
        l.ids.clear();
    }
    let order = w.id_search_order();
    let mut rebuilt: Vec<ObjId> = Vec::new();
    for c in old {
        if w.is_removed(c) {
            continue;
        }
        if w.obj(c).data.life_state().unwrap_or(0) == 0 {
            if w.obj(c).link("+0x74").and_then(Ref::obj).is_none() && w.assets.is_some() {
                if kit.is_none() {
                    kit = w.person_kit().map(|k| (k.map, k.territory));
                }
                if let Some((map, grids)) = &kit {
                    crate::objects_week::hood_week_no_gang(w, c, map, grids);
                }
            } else {
                crate::takings::member_week(w, c, out);
            }
            n += 1;
            let id = w.obj(c).game_id;
            let found = order.iter().copied().find(|&o| !w.is_removed(o) && id.is_some() && w.obj(o).game_id == id);
            // an object found is taken out of the game's hiring list `+0x124` (`PtrList_remove` 0x4A8430) and, a
            // plain hood (type 0x1D), out of the hoods' list `+0x64` (`List_remove` 0x4A1740) (run 35 K, disassembly
            // 0x6D0BD6..0x6D0C06); it is the one appended, also when it is another object than the candidate
            // (run 35 K3: emulator case `tests/run35_gw9.rs`, a candidate whose id names a live hood of `+0x64`: the
            // hood is appended in his place and leaves `+0x64`)
            if let Some(f) = found {
                w.list_remove(crate::world::GameList::MixedA, f);
                if w.obj(f).data.actor().is_some_and(|a| a.base.kind == 0x1D) {
                    w.list_remove(crate::world::GameList::Hoods, f);
                }
            }
            let f = found.unwrap_or(c);
            if w.obj(f).data.life_state().unwrap_or(0) == 0 {
                if !rebuilt.contains(&f) {
                    rebuilt.push(f);
                }
            } else {
                crate::draw_probe::note(|| format!("path candidate dropped g{i} {:x}", id.unwrap_or(0)));
                if w.obj(c).owner.is_some_and(|(o, f)| o == g && f == "any") {
                    w.obj_mut(c).owner = None;
                }
                dropped += 1;
            }
        } else {
            dropped += 1;
        }
    }
    if let Some(l) = w.obj_mut(g).children.iter_mut().find(|l| l.field == "any") {
        l.ids = rebuilt;
    }
    (n, dropped)
}

/// 0x6D0F0F: no lieutenants (`+0xFC`, `+0x11C`), no hoods `+0x13C`, (computer gang or fewer than 2 gangsters
/// `+0x1BC`) and no candidates `+0x27C` → the original makes a new Hood (`Hood_ctor` 0x6F1AC0, vt `+0xC`, gang
/// index in `+0x84` bits 0..4) and adds it to `+0x27C`. Not ported (the hood generator draws): reports the case.
pub fn new_recruit_needed(w: &World, i: usize) -> bool {
    let o = w.obj(w.gangs[i].boss);
    let n = |f: &str| o.child_list(f).iter().filter(|&&x| !w.is_removed(x)).count();
    n("t1f_a") == 0 && n("hoods_a") == 0 && n("t1f_b") == 0 && (crate::week::gang_is_ai(w, i) || n("t1c") < 2) && n("any") == 0
}

/// The people the hostility walk 0x6D3E70 of `Gang_pay_wages` visits, in its order: accountant, lawyer, per
/// lieutenant of `+0xFC` then `+0x11C` the lieutenant, his `+0x1A0`, `+0x1E0` hoods, his gangsters `+0x1C0` each
/// followed by the gangster's `+0x114` hoods; then `+0x13C`, `+0x15C`, `+0x1BC`.
fn wage_walk(w: &World, gang: ObjId) -> Vec<ObjId> {
    let g = w.obj(gang);
    let mut v: Vec<ObjId> = g.child_list("t1a").iter().chain(g.child_list("t1b")).copied().collect();
    for field in ["t1f_a", "t1f_b"] {
        for &l in g.child_list(field) {
            let lo = w.obj(l);
            v.push(l);
            v.extend(lo.child_list("hoods_a").iter().chain(lo.child_list("hoods_b")));
            for &c in lo.child_list("type1c") {
                v.push(c);
                v.extend(w.obj(c).child_list("hoods"));
            }
        }
    }
    v.extend(g.child_list("hoods_a").iter().chain(g.child_list("hoods_b")).chain(g.child_list("t1c")));
    v
}

/// `Gang_hostility_all` 0x6D3E70(gang index `+0xF8`, delta) after a short wage payment (`Gang_pay_wages`: +8 half,
/// +32 none): every member's vt `+0x6C` = hostility to the own gang += delta (clamped). Returns the people changed.
pub fn wage_hostility(w: &mut World, i: usize, delta: i32) -> u32 {
    if delta == 0 {
        return 0;
    }
    let gang = w.gangs[i].boss;
    let g = usize::from(crate::week::gang_data(w, i).gang_index);
    let mut n = 0;
    for m in wage_walk(w, gang) {
        if w.is_removed(m) {
            continue;
        }
        actor_add_hostility(w, m, g, delta);
        n += 1;
    }
    n
}

/// `Gang_hostility_all` 0x6D3E70 on gang object `gang` with any gang byte `g`: every member of [`wage_walk`]'s
/// lists (a person listed twice gets it twice) has his hostility to gang `g` (vt `+0x6C`, byte `+0x18 + g`, clamped)
/// changed by `delta`. The Prisoners report's Kill / a deadly Assault run it on the victim's gang with the captors'
/// byte and 0x40 (0x4A7D90 / 0x4A7D00). Returns the people visited.
pub fn hostility_all(w: &mut World, gang: ObjId, g: u8, delta: i32) -> u32 {
    let mut n = 0;
    for m in wage_walk(w, gang) {
        if w.is_removed(m) {
            continue;
        }
        actor_add_hostility(w, m, usize::from(g), delta);
        n += 1;
    }
    n
}

/// The net worth for the record `+0x4DC` (`Gang_net_worth` 0x6DD2A0, `sim::week::net_worth`).
pub fn net_worth_record(w: &mut World, i: usize) -> i32 {
    crate::week::net_worth(w, i).total()
}

// ---------------------------------------------------------------------------------------------------------------
// The accountant +0x488 and the lawyer +0x48C: vt +0x50 (helper run23d)

/// What [`staff_week`] did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StaffWeek {
    pub accountant: bool,
    pub lawyer: bool,
    /// Cars placed at the HQ and run through their weekly.
    pub cars: u32,
    /// Cars on which a branch `vehicle_week` / `place_pool_car` does not model applied.
    pub partial: u32,
    /// Orders handed to `Order_report_result` 0x6D9CA0.
    pub reports: u32,
    /// The accountant's laundering step on `+0x830` (new - old).
    pub laundered: i32,
    /// `HoodBase_week` counts (`takings::member_week`).
    pub members: crate::takings::Booked,
}

/// The car of a staff member (child list `vehicle`, `+0xAC` / `+0xEC`): vt `+0x3C` (`Vehicle_place_at` 0x614E10 /
/// `Car0D_place_at` 0x5FA380) at the gang's HQ `+0x2D0`, vt `+0x34` (the vehicle weekly), passenger list `+0x28`
/// freed (the lieutenant car loop of 0x48E140 does the same).
fn staff_car_week(w: &mut World, i: usize, person: ObjId, out: &mut StaffWeek) {
    let cars: Vec<ObjId> = w.obj(person).child_list("vehicle").to_vec();
    if cars.is_empty() {
        return;
    }
    let p = &crate::week::gang_data(w, i).pos_2d0;
    let at = crate::behaviour::Pos { x: p.x, y: p.y, sx: p.f_4 as i8, sy: p.f_5 as i8 };
    // The original's Vehicle_leave_world (0x618CD0) releases a retired vehicle's destination marks immediately.
    // Include those deferred releases before the staff cars search for stops, just as the other weekly car paths do.
    let mut map = crate::tick::vehicle_leave::week_map(w);
    let before = map.flags2c_copy();
    for id in cars {
        if id.index() >= w.objects.len() || w.is_removed(id) {
            continue;
        }
        out.cars += 1;
        let mut full = crate::vehicle_week::place_pool_car(w, &mut map, id, at);
        full &= crate::vehicle_week::vehicle_week(w, &mut map, id);
        if !full {
            out.partial += 1;
        }
        w.obj_mut(id).links.retain(|l| l.field != "+0x28");
    }
    let (bw, bh) = (before.blocks_w as i32 * 5, before.blocks_h as i32 * 5);
    for y in 0..bh {
        for x in 0..bw {
            let (Some(a), Some(b)) = (before.tile(x, y), map.tile(x, y)) else { continue };
            if a.flags2c != b.flags2c {
                w.tile_marks.push(crate::police_car::TileMark {
                    x: x as i16,
                    y: y as i16,
                    clear: a.flags2c & !b.flags2c,
                    set: b.flags2c & !a.flags2c,
                });
            }
        }
    }
}

type Head = formats::save::objects::person::RouteHead;

/// The order phase `(flags >> 8) & 0x7C` of a saved order head.
fn phase(h: &Head) -> u16 {
    (crate::tick::people::order_flags(h) >> 8) & 0x7C
}

/// `Order_report_result` 0x6D9CA0(order, result, person, 0) for each order of a finished-order list, with the
/// result `pick` gives (None: the order is not reported).
fn report_list(w: &mut World, person: ObjId, heads: Vec<Head>, pick: impl Fn(&Head) -> Option<u32>, out: &mut StaffWeek) {
    let mut stubs = crate::tick::people::Stubs::default();
    for h in heads {
        let Some(r) = pick(&h) else { continue };
        let Some(p) = crate::tick::people::Person::load(w, person) else { return };
        let mut items = Vec::new();
        crate::tick::gangster_die::report_result_items(w, &mut stubs, &h, r, &p, &mut items);
        out.reports += 1;
    }
}

/// `Accountant_week` 0x4BEF30 (vt `+0x50` of type 0x1A), on the gang's accountant `+0x488`:
/// 1. `HoodBase_week` 0x460300 ([`crate::takings::member_week`]; it frees the current order `+0x54`).
/// 2. In a gang (`+0x74`): history index `+0xF0` = (`+0xF0` + 1) & 15, `+0x10C` = 0, history slot `+0xB0 + 4 x
///    index` = 0; his car `+0xAC` ([`staff_car_week`]); not arrested (`+0x84 & 0x80`): the laundering
///    `gang +0x830 += (intelligence +0x80 x gang +0x4F0) / -31` (unsigned product, C division), not below 0;
///    `+0xF4` = NULL unless it is a 0x1C / 0x1F whose life bits (`+0x24 & 0x38000000`) are 0; the finished orders
///    `+0xFC` reported (type 0 / 0x0D: 1; 0x24: 1 at phase 0xC, else 0; others not reported); the current order
///    `+0x54` (always NULL after step 1: 0x460300 frees it and writes 0 before its vt `+4`, which for type 0x1A
///    (vtable 0x77EC80) is `Civilian_set_pos` 0x5D1E50, no order made; run 49 c) would report 1
///    for a 0x24 at phase 0xC, else 2.
/// 3. The order lists `+0x88` and `+0xFC` emptied (`OrderList_clear` 0x569230), `+0x10C` = 0.
pub fn accountant_week(w: &mut World, i: usize, a: ObjId, out: &mut StaffWeek) {
    out.accountant = true;
    hoodbase_week(w, a, &mut out.members);
    let in_gang = w.obj(a).link("+0x74").and_then(Ref::obj).is_some();
    if in_gang {
        if let ObjData::T1A(p) = &mut w.obj_mut(a).data {
            p.tax_cut_index = p.tax_cut_index.wrapping_add(1) & 0xF;
            p.f_10c = 0;
            let k = usize::from(p.tax_cut_index) * 4;
            p.tax_cut_history[k..k + 4].fill(0);
        }
        staff_car_week(w, i, a, out);
        let (flags, intel) = w.obj(a).data.hood_base().map_or((0, 0), |h| (h.flags, h.intelligence));
        if flags & 0x80 == 0 {
            let g = crate::week::gang_data_mut(w, i);
            let legal = g.legal_income;
            if let Some(v) = g.hidden_tax.0.as_mut() {
                let old = *v as i32;
                let new = (u32::from(intel).wrapping_mul(legal) as i32 / -31).wrapping_add(old).max(0);
                *v = new as u32;
                out.laundered = new.wrapping_sub(old);
            }
        }
        let keep = w.obj(a).link("+0xF4").and_then(Ref::obj).is_some_and(|t| {
            let o = w.obj(t);
            matches!(o.class.type_id(), Some(0x1C | 0x1F)) && o.data.life_state().unwrap_or(0) == 0
        });
        if !keep {
            w.obj_mut(a).links.retain(|l| l.field != "+0xF4");
        }
        let heads = match &w.obj(a).data {
            ObjData::T1A(p) => p.routes.iter().map(|r| r.head.clone()).collect(),
            _ => vec![],
        };
        let pick = |h: &Head| match h.f_10 {
            0 | 0x0D => Some(1),
            0x24 => Some(u32::from(phase(h) == 0xC)),
            _ => None,
        };
        report_list(w, a, heads, pick, out);
    }
    accountant_week_end(w, a);
}

/// The end of `Accountant_week` 0x4BEF30, from 0x4BF0F6: the `+0x74` test at the start (0x4BEF43) jumps here, so an
/// accountant without a gang gets it too. His order queue `+0x88` and his finished orders `+0xFC` are emptied and
/// `+0x10C` = 0. Nobody else is changed.
pub(crate) fn accountant_week_end(w: &mut World, a: ObjId) {
    let o = w.obj_mut(a);
    let ObjData::T1A(p) = &mut o.data else { return };
    p.base.routes.clear();
    p.routes.clear();
    p.f_10c = 0;
    o.links.retain(|l| !l.field.starts_with("routes_88.") && !l.field.starts_with("routes_fc."));
}

/// The lawyer's weekly 0x75C870 (vt `+0x50` of type 0x1B), on the gang's lawyer `+0x48C`: `HoodBase_week`
/// ([`crate::takings::member_week`]); the list `+0xF0` (items, 0x54-byte order copies) freed, `+0x120` = 0; his
/// car `+0xEC` ([`staff_car_week`]); the finished orders reported (type 0 / 0x0D / 0x26: 1; 0x29: 1 at phase 8,
/// else 0; others not reported); the current order `+0x54` (NULL after `HoodBase_week`, see
/// [`accountant_week`]) would report 1 for 0x26 or 0x29 at phase 8, else 2; the order lists `+0x88` and `+0x110` emptied (the ECX of the two 0x569230 calls: 0x75CADB `ADD ECX,0x88`,
/// 0x75CB00 `MOV ECX,ESI` with ESI = this + 0x110 from 0x75C9E9; run 48 C). Unlike the
/// accountant's, nothing tests `+0x74`.
pub fn lawyer_week(w: &mut World, i: usize, l: ObjId, out: &mut StaffWeek) {
    out.lawyer = true;
    hoodbase_week(w, l, &mut out.members);
    let o = w.obj_mut(l);
    if let ObjData::T1B(p) = &mut o.data {
        p.items.clear();
        p.f_120 = 0;
    }
    o.links.retain(|x| x.field != "items");
    staff_car_week(w, i, l, out);
    let heads = match &w.obj(l).data {
        ObjData::T1B(p) => p.routes.iter().map(|r| r.head.clone()).collect(),
        _ => vec![],
    };
    let pick = |h: &Head| match h.f_10 {
        0 | 0x0D | 0x26 => Some(1),
        0x29 => Some(u32::from(phase(h) == 8)),
        _ => None,
    };
    report_list(w, l, heads, pick, out);
    let o = w.obj_mut(l);
    if let ObjData::T1B(p) = &mut o.data {
        p.base.routes.clear();
        p.routes.clear();
    }
    o.links.retain(|x| !x.field.starts_with("routes_88.") && !x.field.starts_with("routes_110."));
}

/// `HoodBase_week` 0x460300 as the accountant's / lawyer's weekly calls it: in a gang (`+0x74`) the member part
/// ([`crate::takings::member_week`]), without one `Civilian_week` 0x5D1EC0 (the entrance draw, maybe a new home;
/// [`crate::objects_week::hood_week_no_gang`]). Run 41 b: sadasd.01 week 70, gang 1's accountant `+0x488` with
/// `+0x74` NULL drew one entrance draw (0x609E24 <- 0x5D1F46 <- 0x4603FC <- 0x4BEF3E, emulator caller chain).
fn hoodbase_week(w: &mut World, id: ObjId, out: &mut crate::takings::Booked) {
    if w.obj(id).link("+0x74").and_then(Ref::obj).is_some() {
        crate::takings::member_week(w, id, out);
    } else if let Some(k) = w.person_kit() {
        crate::objects_week::hood_week_no_gang(w, id, &k.map, &k.territory);
    }
}

/// 0x6D1007..: the accountant's then the lawyer's vt `+0x50` (after the gangsters `+0x1BC`, before the
/// new-recruit check).
pub fn staff_week(w: &mut World, i: usize) -> StaffWeek {
    let mut out = StaffWeek::default();
    if let Some(a) = w.obj(w.gangs[i].boss).child_list("t1a").first().copied() {
        accountant_week(w, i, a, &mut out);
    }
    if let Some(l) = lawyer(w, i) {
        lawyer_week(w, i, l, &mut out);
    }
    out
}

// ---------------------------------------------------------------------------------------------------------------
// HQ lost: gang vt +0x30; the new recruit of an empty gang (helper run23d)

/// `Gang_die` 0x6D9C20 (gang vt `+0x30`, called when [`hq_check`] finds no HQ; `Gang_week_update` then ends): in
/// life state (`+0x24` bits 27..29) 0 or 4: `LastWeekReport_dead` 0x438480, `LastWeekReport_burned` 0x43AB60(2)
/// unless state 4, `MessageLog_report_dead` 0x480530 unless the gang number `+0x84 & 0x1F` is 0xF, life state 2;
/// always `Entity_unlink_from_map` 0x712810. No draws. Returns whether the state changed.
pub fn gang_die(w: &mut World, i: usize) -> bool {
    let g = w.gangs[i].boss;
    let ls = w.obj(g).data.life_state().unwrap_or(0);
    let f84 = w.obj(g).data.hood_base().map_or(0, |h| h.flags);
    let alive = ls == 0 || ls == 4;
    if alive {
        crate::tick::death_report::report_dead_obj(w, g, f84);
        if ls != 4 {
            crate::tick::death_report::report_kind6(w, g, 2);
        }
        if let Some(p) = crate::message_log::pos_of(w, g) {
            crate::message_log::dead(w, g, f84, p);
        }
        if let Some(a) = w.obj_mut(g).data.actor_mut() {
            a.bits_24b = 2;
        }
    }
    w.unlink_from_map(g);
    alive
}

/// 0x6D1007..0x6D10C4: when [`new_recruit_needed`], a new plain Hood (`Hood_ctor` 0x6F1AC0 + vt `+0x0C`
/// `Hood_init` 0x6F1BE0: `population_week::new_hood`, the init's draws), `+0x84` bits 0..4 = the gang number
/// `+0xF8`, appended to the candidates `+0x27C` (0x434960). Returns the new hood (None: not needed, or the World
/// has no assets / no 0x1D to copy).
pub fn new_recruit(w: &mut World, i: usize) -> Option<ObjId> {
    if !new_recruit_needed(w, i) {
        return None;
    }
    let h = crate::population_week::new_hood(w).ok()?;
    let gi = u32::from(crate::week::gang_data(w, i).gang_index);
    if let ObjData::Hood(p) = &mut w.obj_mut(h).data {
        p.base.flags = (p.base.flags & !0x1F) | (gi & 0x1F);
    }
    let g = w.gangs[i].boss;
    crate::actions::attach(w, h, g, "any");
    Some(h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use formats::GameDir;

    /// 0x6D05E6 and 0x6DBC70. Give the player two backup offices and set their condition
    /// directly so the choice of office can be tested independently of a fight or a succession.
    #[test]
    fn a_damaged_headquarters_moves_the_same_boss_and_crew_to_the_first_usable_office() {
        use crate::tick::building_attack::save_tile;
        use crate::week::gang_data;
        let Some(dir) = formats::test_game_dir() else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap()).after_game_load();
        let boss = w.gangs[0].boss;
        let lt = w.obj(boss).child_list("t1f_a")[0];
        let hq = |w: &World| {
            let p = &gang_data(w, 0).pos_2d0;
            (p.x, p.y)
        };
        let hideaway = |w: &World| {
            let p = &gang_data(w, 0).pos_2d6;
            (p.x, p.y)
        };
        let original = hq(&w);
        let hide = hideaway(&w);
        for i in [1, 2] {
            let p = &gang_data(&w, i).pos_2d0;
            let (b, k) = save_tile(&w, p.x, p.y).unwrap();
            assert!(crate::tile_controller::set_controller(&mut w, b, k, Some(boss)));
        }
        let sites = w.gangs[0].tiles.tiles_1fc.clone();
        assert_eq!(sites.len(), 3);
        let set_state = |w: &mut World, i: usize, state: u8| {
            let [x, y] = sites[i];
            let (b, k) = save_tile(w, x as i16, y as i16).unwrap();
            let formats::save::city::TileBody::Kind2 { building, .. } = &mut w.game.city.blocks[b].tiles[k].body else {
                panic!("expected an office");
            };
            building.bits_38_a = (building.bits_38_a & !7) | state;
        };
        let index = sites.iter().position(|&[x, y]| (x as i16, y as i16) == original).unwrap();
        let backups: Vec<_> = (0..sites.len()).filter(|&i| i != index).collect();
        assert_eq!(hq_check(&mut w, 0), Hq::Kept);
        set_state(&mut w, index, 1);
        for i in backups {
            let [x, y] = sites[i];
            assert_eq!(hq_check(&mut w, 0), Hq::Moved(i));
            assert_eq!(w.gangs[0].boss, boss);
            assert_eq!(hq(&w), (x as i16, y as i16));
            assert_eq!(hideaway(&w), hide);
            for id in [boss, lt] {
                assert_eq!(w.tile_people.tile_of(id), Some(hq(&w)));
            }
            let home = w.obj(lt).data.actor().unwrap();
            assert_eq!([home.f_3e.0, home.f_3f.0], [x, y]);
            assert_eq!(hq_check(&mut w, 0), Hq::Kept);
            set_state(&mut w, i, 1);
        }
        let last = hq(&w);
        assert_eq!(hq_check(&mut w, 0), Hq::Lost);
        assert_eq!(hq(&w), last);
    }

    fn load(name: &str) -> Option<World> {
        let g = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let bytes = std::fs::read(g.path(&format!("Saved Games/{name}"))).ok()?;
        let tables = formats::tables::Tables::load(&g).ok()?;
        Some(World::from_save(formats::save::parse(&bytes).expect("save parses"), tables).after_game_load())
    }

    /// `GangIntel_income_type` 0x6DF4C0 (called from `Gang_week_update` 0x6CFB30) writes the record's `+0x00` weekly
    /// and Attack Enemy 0x73A3D0 reads that copy (`MOV ..., [gang + 0x5A4 + t*0x94]` at 0x73A4F5), it does not
    /// recompute it: after the weekly write the stored type is the node Attack Enemy plans with even when the inputs
    /// that produced it change. Skips without a save.
    #[test]
    fn attack_enemy_reads_the_stored_intel_type() {
        let Some(mut w) = load("Week 10.012") else {
            eprintln!("no save: skipped");
            return;
        };
        assert!(w.gangs.len() >= 3, "three gangs in this save");
        w.gang_week_takings[1] = [500, 0];
        w.gang_intel_node.fill([0; crate::gang_slots::MAX_GANGS]);
        intel_week(&mut w, 0);
        let stored = w.gang_intel_node[0][1];
        assert!((54..=57).contains(&stored), "the weekly write produced an attack node type (got {stored})");
        assert_eq!(u32::from(intel_income_type(&w, 1).expect("gang 1")), stored, "the record holds the income type");
        assert_eq!(crate::gang_ai_handlers2::attack_enemy_input(&w, 0, 1).intel_type, stored);
        // a takings pair whose recomputation is a different type (robbery > 0 alone gives 54 unless protection or
        // the business sum is at least as large); Attack Enemy must still read the stored one
        let b = intel_business_sum(&w, 1);
        let other = [(b + 500, 1_000_000), (b + 500, b - 1), (1, 0), (0, -1)]
            .into_iter()
            .find_map(|t| {
                w.gang_week_takings[1] = [t.0, t.1];
                let n = u32::from(intel_income_type(&w, 1).expect("gang 1"));
                (n != stored).then_some((t, n))
            })
            .expect("a different takings pair");
        assert_eq!(crate::gang_ai_handlers2::attack_enemy_input(&w, 0, 1).intel_type, stored, "Attack Enemy reads +0x00");
        assert_ne!(other.1, stored);
        // the own slot is never written (0x6DEED0 skips g == our index), and a slot without a gang keeps 56
        w.gang_intel_node[0][0] = 0;
        w.gang_intel_node[0][3] = 0;
        intel_week(&mut w, 0);
        assert_eq!(w.gang_intel_node[0][0], 0, "our own record on our own slot stays as it was");
        if w.gangs.len() < 4 {
            assert_eq!(w.gang_intel_node[0][3], 0, "no gang in slot 3");
        }
    }
}
