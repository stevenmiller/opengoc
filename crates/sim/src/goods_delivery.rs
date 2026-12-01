// SPDX-License-Identifier: GPL-3.0-or-later
//! The delivery vehicles of a gang's goods ledger (game `+0x84A4 + 0x8C * gang`, docs/systems/goods.md) as the
//! export order (31, `Order_export_step` 0x4CB340) uses them: `GoodsLedger_delivery_at` 0x41FBD0 and
//! `GoodsLedger_unload` 0x41FD70, plus `GoodsDelivery_count` 0x41E140 (also used by `GoodsWeek` 0x41E260 and
//! `GoodsLedger_tick_deliveries` 0x41DFA0). Doc: docs/systems/goods_delivery.md.
//!
//! Verified: goldens `goods_delivery_at` / `goods_unload` (crates/sim/tests/goods_delivery.rs, emulator oracle
//! `tools/run9_assets_cases.py fbd0|fd70`).

use crate::goods::Pending;

/// One delivery item (12-byte list node `{item, next, prev}` → item `{vehicle +0, flags +4, amount +8, +9, +0xA,
/// +0xB, +0xC}`). `vehicle` is a handle, 0 = none (the item of a released vehicle).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DeliveryItem {
    pub vehicle: u32,
    /// `+4`: `& 3` good (0 liquor, 1 stolen goods, 2 counterfeit, 3 none), bit 2 second counter, bit 0x10 arrived.
    pub flags: u32,
    pub amount: u8,
    /// `+9` / `+0xA`: the tile where the vehicle waits (compared with a tile's `+4` / `+5`).
    pub from: [u16; 2],
    /// `+0xB` / `+0xC`: the other end (copied into the export order's target).
    pub to: [u16; 2],
}

/// What [`delivery_at`] found.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DeliveryAt {
    /// The vehicle returned (0 = none: the export step then writes through NULL, original bug).
    pub vehicle: u32,
    /// The `u16` pair written to the out pointer (the export order's target `+0x14` / `+0x16`), if any.
    pub dest: Option<[u16; 2]>,
    /// Vehicles of later matching items, each given `Vehicle_pop_waypoint` 0x618C50, in order.
    pub popped: Vec<u32>,
}

/// `GoodsLedger_delivery_at` 0x41FBD0 (thiscall ledger, (tile, out)): every item whose `from` equals the tile's
/// `+4` / `+5`; while nothing was found yet (result still 0) the item's vehicle becomes the result and `to` is
/// written to `out` (so a matching item without vehicle does not count and a later match writes `out` again);
/// once a vehicle is found every later matching item's vehicle gets 0x618C50 (pop its first way-point).
pub fn delivery_at(items: &[DeliveryItem], tile: [u16; 2]) -> DeliveryAt {
    let mut r = DeliveryAt::default();
    for it in items {
        if it.from != tile {
            continue;
        }
        if r.vehicle == 0 {
            r.vehicle = it.vehicle;
            r.dest = Some([u16::from(it.to[0]), u16::from(it.to[1])]);
        } else {
            r.popped.push(it.vehicle);
        }
    }
    r
}

/// Pending counters of a ledger: liquor / stolen / counterfeit (`+0x40` / `+0x64`, `+0x44` / `+0x68`, `+0x48` /
/// `+0x6C`).
pub type LedgerPending = [Pending; 3];

/// `GoodsDelivery_count` 0x41E140 (thiscall ledger, item): 1 for an item without vehicle or of good 3; arrived
/// (`0x10`) → the amount goes to the second counter (flag bit 2) or the first, 1; else the good's update
/// (0x41F3D0 / 0x41F5D0 / 0x41F7D0, `update`) returns 0 → the item gets `0x10`, 0; non-zero → 1.
pub fn delivery_count(p: &mut LedgerPending, it: &mut DeliveryItem, update: &mut dyn FnMut(&DeliveryItem) -> bool) -> bool {
    if it.vehicle == 0 {
        return true;
    }
    let k = (it.flags & 3) as usize;
    if k == 3 {
        return true;
    }
    if it.flags & 0x10 != 0 {
        let a = i32::from(it.amount);
        if it.flags & 4 != 0 {
            p[k].second = p[k].second.wrapping_add(a);
        } else {
            p[k].first = p[k].first.wrapping_add(a);
        }
        return true;
    }
    if !update(it) {
        it.flags |= 0x10;
        return false;
    }
    true
}

/// The destination building of a delivery as the per-good update reads it (tile at the item's `to` = `+0xB` /
/// `+0xC`, `Map_tile_at` 0x664D50).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UpdateTile {
    /// vt `+0x20` (tile kind).
    pub kind: u8,
    /// vt `+0x88` (flag word; 0x100 = open).
    pub flags: u32,
    /// vt `+0xC8` (state byte; must be 0).
    pub state: u8,
    /// vt `+0xA8` (controller): its type byte `+0x0A`, `None` = no controller.
    pub controller: Option<u8>,
    /// The business record's goods flag of this good: kind 2 = illegal record (game `+0xA2C`)[`+0x54`] `+0x50 +
    /// good`, kind 3 = legal record (game `+0x9E0`)[`+0x44`] `+0x4E + good`; kind 6 does not look (always stores).
    pub record_ok: bool,
    /// The building's stock of this good: kind 2 `i16 +0x68 / +0x6A / +0x6C`, kinds 3 / 6 `+0x64 / +0x66 / +0x68`.
    pub stock: i16,
}

/// The ledger counters the per-good update writes: `+0x58 / +0x5C / +0x60` (stored in buildings this week) and
/// `+0x7C / +0x80 / +0x84` (sold this week, the quantities `GoodsWeek` sells), both in units of 1/100.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UpdateLedger {
    pub stored: [i32; 3],
    pub sold: [i32; 3],
}

/// The per-good delivery update `GoodsDelivery_update_liquor` 0x41F3D0 / `_stolen` 0x41F5D0 / `_counterfeit`
/// 0x41F7D0 (thiscall ledger, item; the same code with the good's counters and stock adders). By tile kind:
/// - 1: 0 (the item gets `0x10` and the vehicle turns back);
/// - 2 / 3 / 6: the building must be open (flag 0x100), state 0 and have a controller that is no gang boss (type
///   0x1E), else 0. Then a normal item (flag bit 2 clear): ledger stored += 100 × amount and the stock adder (kind 2
///   0x6EDBC0 / 0x6EDEB0 / 0x6EE140, kind 3 0x6286C0 / 0x628990 / 0x628C10 — only when the record's goods flag is
///   set — kind 6 0x52CC40 / 0x52CDC0 / 0x52CF20 always): stock = i16(amount × 100) + stock; 1. A flag-4 item:
///   ledger sold += 100 × amount, 1;
/// - 8: 1; a flag-4 item also adds to sold;
/// - any other kind: 1, nothing changes.
pub fn goods_update(good: usize, it: &DeliveryItem, t: &mut UpdateTile, led: &mut UpdateLedger) -> bool {
    let amt = i32::from(it.amount) * 100;
    match t.kind {
        1 => false,
        2 | 3 | 6 => {
            if t.flags & 0x100 == 0 || t.state != 0 || matches!(t.controller, None | Some(0x1E)) {
                return false;
            }
            if it.flags & 4 == 0 {
                led.stored[good] = led.stored[good].wrapping_add(amt);
                if t.kind == 6 || t.record_ok {
                    t.stock = (i16::from(it.amount)).wrapping_mul(100).wrapping_add(t.stock);
                }
            } else {
                led.sold[good] = led.sold[good].wrapping_add(amt);
            }
            true
        }
        8 => {
            if it.flags & 4 != 0 {
                led.sold[good] = led.sold[good].wrapping_add(amt);
            }
            true
        }
        _ => true,
    }
}

/// The vehicle side of [`unload`] (and of `GoodsLedger_tick_deliveries` 0x41DFA0).
pub trait DeliveryVehicles {
    /// Kind byte of the first way-point (`WaypointQueue_nth(0)` on `+0x114`), `None` for an empty queue.
    fn first_waypoint_kind(&self, v: u32) -> Option<u8>;
    /// Vehicle vt `+0x38` (its drive tick).
    fn drive(&mut self, v: u32);
    /// Arrival: `+0x4F` = 0.
    fn arrived(&mut self, v: u32);
    /// Turned back: `WaypointQueue_clear`, then `Vehicle_find_stop` 0x6161E0 near (x, y, 0x30, 0x30) with mode 1;
    /// when found, the stop goes to `+0x12C..+0x131`.
    fn turn_back(&mut self, v: u32, x: u16, y: u16);
    /// Type byte `+0x0A` (0x0C truck, 0x0D car).
    fn vtype(&self, v: u32) -> u8;
    /// Released (types 0x0C / 0x0D): drive plan byte `[+0x13C]` = 0, `WaypointQueue_clear`, 0x618BF0 (passengers of
    /// types 0x12, 0x14, 0x1A, 0x1B, 0x1C, 0x1E, 0x1F get vt `+0x5C(0, 6)`), then appended (if not there) to game
    /// list `+0x23C` (truck) / `+0x25C` (car).
    fn release(&mut self, v: u32, truck: bool);
    /// `+0x80` (the game id).
    fn game_id(&self, v: u32) -> u32;
}

/// One item's arrival step, shared by 0x41FD70 and 0x41DFA0: first way-point not kind 3 → vt `+0x38`; else `+0x4F`
/// = 0 and [`delivery_count`]: 0 (just marked arrived) → `from` / `to` swapped and [`DeliveryVehicles::turn_back`]
/// to the old `from`; else a truck / car is released (item vehicle = 0), other types are left.
pub fn delivery_step(
    p: &mut LedgerPending,
    it: &mut DeliveryItem,
    vs: &mut dyn DeliveryVehicles,
    update: &mut dyn FnMut(&DeliveryItem) -> bool,
) {
    let v = it.vehicle;
    if vs.first_waypoint_kind(v) != Some(3) {
        vs.drive(v);
        return;
    }
    vs.arrived(v);
    if !delivery_count(p, it, update) {
        let old = it.from;
        it.from = it.to;
        it.to = old;
        vs.turn_back(v, u16::from(old[0]), u16::from(old[1]));
        return;
    }
    match vs.vtype(v) {
        0x0C => {
            vs.release(v, true);
            it.vehicle = 0;
        }
        0x0D => {
            vs.release(v, false);
            it.vehicle = 0;
        }
        _ => {}
    }
}

/// `GoodsLedger_unload` 0x41FD70 (thiscall ledger, car): [`delivery_step`] on every item whose vehicle is `car`;
/// then the first item (in order) whose vehicle has the car's game id `+0x80` decides: result = that vehicle is not
/// the car; no such item → result = car non-null. So the export succeeds when the car was released.
pub fn unload(
    p: &mut LedgerPending,
    items: &mut [DeliveryItem],
    car: u32,
    vs: &mut dyn DeliveryVehicles,
    update: &mut dyn FnMut(&DeliveryItem) -> bool,
) -> bool {
    for it in items.iter_mut() {
        if it.vehicle != 0 && it.vehicle == car {
            delivery_step(p, it, vs, update);
        }
    }
    let id = vs.game_id(car);
    for it in items.iter() {
        if it.vehicle != 0 && vs.game_id(it.vehicle) == id {
            return it.vehicle != car;
        }
    }
    car != 0
}

// ---------------------------------------------------------------------------------------------------------------
// On the World (the gang's `GangSlot::deliveries`; handle = object index + 1)

use crate::behaviour::Pos;
use crate::map::Map;
use crate::tick::vehicle_run::{pack_54, unpack_158, unpack_54};
use crate::tick::TickState;
use crate::vehicle_route::{self, StopVehicle};
use std::cell::RefCell;
use crate::rng::GameRng;
use crate::world::{ObjData, ObjId, World};
use formats::save::objects::vehicle::Vehicle;

fn handle(id: ObjId) -> u32 {
    id.0 + 1
}

fn obj_of(h: u32) -> ObjId {
    ObjId(h - 1)
}

fn world_items(w: &World, gi: usize) -> Vec<DeliveryItem> {
    w.gangs[gi]
        .deliveries
        .iter()
        .map(|d| DeliveryItem {
            vehicle: handle(d.vehicle),
            flags: u32::from(d.bits_4),
            amount: d.f_8,
            from: [d.f_9, d.f_a],
            to: [d.f_b, d.f_c],
        })
        .collect()
}

fn vehicle_mut(w: &mut World, id: ObjId) -> Option<&mut Vehicle> {
    match &mut w.obj_mut(id).data {
        ObjData::Car(c) => Some(&mut c.base),
        ObjData::Truck(c) => Some(&mut c.base),
        _ => None,
    }
}

fn vehicle(w: &World, id: ObjId) -> Option<&Vehicle> {
    match &w.obj(id).data {
        ObjData::Car(c) => Some(&c.base),
        ObjData::Truck(c) => Some(&c.base),
        _ => None,
    }
}

/// `Vehicle_pop_waypoint` 0x618C50: the first way-point is dropped (0x5F22A0 in between is empty).
pub fn pop_waypoint(w: &mut World, id: ObjId) {
    if let Some(v) = vehicle_mut(w, id) {
        if !v.waypoints.is_empty() {
            v.waypoints.remove(0);
        }
    }
}

/// Vehicle `+0x54` read / written through the packed save byte.
pub fn set_flag_54(w: &mut World, id: ObjId, set: u32, clear: u32) {
    if let Some(v) = vehicle_mut(w, id) {
        v.b_0 = pack_54((unpack_54(v.b_0) & !clear) | set);
    }
}

/// Export phase 1 on the World: [`delivery_at`] on gang `gi`'s deliveries for the tile whose `+4` / `+5` are
/// `tile`; the later matches' vehicles get [`pop_waypoint`]. Returns the vehicle (None: the original goes on with
/// NULL and crashes) and the destination written to the order's target.
pub fn export_take_vehicle(w: &mut World, gi: usize, tile: [u16; 2]) -> (Option<ObjId>, Option<[u16; 2]>) {
    let r = delivery_at(&world_items(w, gi), tile);
    for &v in &r.popped {
        if v != 0 {
            pop_waypoint(w, obj_of(v));
        }
    }
    ((r.vehicle != 0).then(|| obj_of(r.vehicle)), r.dest)
}

/// Index in `GangSlot::stats` (the ledger from `+0x20` on) of ledger offset `off`.
const fn ledger(off: usize) -> usize {
    (off - 0x20) / 4
}

/// The (block, tile) index of map tile (x, y), `None` off the map.
fn tile_at(w: &World, x: i32, y: i32) -> Option<(usize, usize)> {
    if !w.tile_exists(x as i16, y as i16) {
        return None;
    }
    let bw = w.game.city.blocks_w as usize;
    let (x, y) = (x as usize, y as usize);
    Some(((y / 5) * bw + x / 5, (y % 5) * 5 + x % 5))
}

/// The update's view of tile (bi, k) for `good`: stock word (kind 2: `+0x68 + 2 good` = `w_62[3 + good]`; kinds
/// 3 / 5 / 9: `+0x64 + 2 good` = `w_64[good]`; kind 6: `w_64[good]`), business record flag (kind 2 illegal `b_50`,
/// kind 3 legal `b_4e`), flag word / state of the building part, controller type.
/// A linked kind-3 / 9 part (`TileKind3B`, vtable 0x781260) forwards vt `+0x20` (kind), `+0x88` (flags), `+0xC8`
/// (state) and `+0xA8` (controller) to its anchor `+0x6C` (run 49 d VtDump), which `GoodsDelivery_update_liquor`
/// 0x41F3D0 (and its two siblings) call on the `Map_tile_at` tile; the stock adder (kind 3: 0x6286C0) is not
/// virtual and reads the part's own record `+0x44` and stock `+0x64` (run 49 d2 disassembly).
fn update_tile(w: &World, bi: usize, k: usize, good: usize) -> UpdateTile {
    let mut u = own_update_tile(w, bi, k, good);
    let bw = w.game.city.blocks_w as usize;
    let (x, y) = ((bi % bw * 5 + k % 5) as i32, (bi / bw * 5 + k / 5) as i32);
    let (ax, ay) = crate::gang_intel::slot_anchor(w, x, y);
    if (ax, ay) != (x, y) {
        if let Some((abi, ak)) = tile_at(w, ax, ay) {
            let a = own_update_tile(w, abi, ak, good);
            (u.kind, u.flags, u.state, u.controller) = (a.kind, a.flags, a.state, a.controller);
        }
    }
    u
}

fn own_update_tile(w: &World, bi: usize, k: usize, good: usize) -> UpdateTile {
    use formats::save::city::TileBody;
    let t = &w.game.city.blocks[bi].tiles[k];
    let e = &w.game.economy;
    let mut u = UpdateTile { kind: t.kind, ..Default::default() };
    let b = match &t.body {
        TileBody::Kind2 { building, k2 } | TileBody::Kind4 { building, k2, .. } => {
            u.stock = k2.w_62[3 + good] as i16;
            u.record_ok = e.illegal.get(usize::from(k2.b_54)).is_some_and(|r| r.b_50[good] != 0);
            Some(building)
        }
        TileBody::Kind3 { building, k3 } | TileBody::Kind5 { building, k3, .. } | TileBody::Kind9 { building, k3, .. } => {
            u.stock = k3.w_64[good] as i16;
            u.record_ok = e.businesses.get(usize::from(k3.b_44)).is_some_and(|r| r.b_4e[good] != 0);
            Some(building)
        }
        TileBody::Kind6 { building, w_64, .. } => {
            u.stock = w_64[good] as i16;
            Some(building)
        }
        TileBody::Kind1 { building } | TileBody::Kind10 { building } => Some(building),
        TileBody::Kind7 { building, .. } | TileBody::Kind8 { building, .. } => Some(building),
        _ => None,
    };
    if let Some(b) = b {
        u.flags = u32::from(b.bits_38_b);
        u.state = b.bits_38_a;
    }
    u.controller = w
        .tile_links
        .find(bi, k)
        .and_then(|l| l.f_2c.obj())
        .filter(|&o| o.index() < w.objects.len() && !w.is_removed(o))
        .map(|o| w.obj(o).data.entity().map_or_else(|| w.obj(o).class.type_id().unwrap_or(0), |e| e.kind));
    u
}

/// The per-good update ([`goods_update`]) on the World for gang `gi`'s delivery `it`: the tile at `to`, the stock
/// word written back, the ledger's `+0x58..` / `+0x7C..` in `GangSlot::stats`. A linked kind-3 / 9 part as `to`:
/// kind / flags / state / controller of the anchor, stock and record of the part ([`update_tile`]); `to` off the
/// map makes the original read through NULL (taken as 1 here).
pub fn goods_update_world(w: &mut World, gi: usize, it: &DeliveryItem) -> bool {
    use formats::save::city::TileBody;
    let good = (it.flags & 3) as usize;
    if good == 3 {
        return true;
    }
    let Some((bi, k)) = tile_at(w, i32::from(it.to[0]), i32::from(it.to[1])) else { return true };
    let mut t = update_tile(w, bi, k, good);
    let st = &w.gangs[gi].stats;
    let mut led = UpdateLedger {
        stored: [0, 1, 2].map(|g| st[ledger(0x58) + g] as i32),
        sold: [0, 1, 2].map(|g| st[ledger(0x7C) + g] as i32),
    };
    let r = goods_update(good, it, &mut t, &mut led);
    let st = &mut w.gangs[gi].stats;
    for g in 0..3 {
        st[ledger(0x58) + g] = led.stored[g] as u32;
        st[ledger(0x7C) + g] = led.sold[g] as u32;
    }
    match &mut w.game.city.blocks[bi].tiles[k].body {
        TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } => k2.w_62[3 + good] = t.stock as u16,
        TileBody::Kind3 { k3, .. } | TileBody::Kind5 { k3, .. } | TileBody::Kind9 { k3, .. } => k3.w_64[good] = t.stock as u16,
        TileBody::Kind6 { w_64, .. } => w_64[good] = t.stock as u16,
        _ => {}
    }
    r
}

/// Facing count of a truck / car (byte 0 of its model template `+0x120`: trucks game `+0x2507` = model 3, cars
/// `+0x24E6 + 11 × kind`; as `tick::vehicle_run::template`).
fn vehicle_dirs(w: &World, id: ObjId) -> u8 {
    let model = match &w.obj(id).data {
        ObjData::Car(c) => usize::from(c.kind),
        ObjData::Truck(_) => 3,
        _ => 4,
    };
    w.values.vehicle_templates.get(model * 11).copied().unwrap_or(0)
}

struct WorldVehicles<'a, 'm, 'p, 'r> {
    w: &'a RefCell<&'m mut World>,
    map: Option<&'a Map>,
    /// The tick (A5): vt `+0x38` = `tick::run::vehicle_tick`, the map is the tick's.
    tick: Option<&'a mut TickState>,
    /// The export step in the people tick: vt `+0x38` with the World's drive kit ([`PeopleDrive`]).
    people: Option<PeopleDrive<'p>>,
    stubs: Vec<&'static str>,
    /// Released vehicles, in order.
    released: Vec<ObjId>,
    /// The export step's passenger walk of a released vehicle (0x618BF0 inside the release), run at once.
    on_release: Option<&'r mut dyn FnMut(&mut World, ObjId)>,
}

impl DeliveryVehicles for WorldVehicles<'_, '_, '_, '_> {
    fn first_waypoint_kind(&self, v: u32) -> Option<u8> {
        vehicle(&self.w.borrow(), obj_of(v)).and_then(|x| x.waypoints.first()).map(|x| x.head.kind)
    }
    /// vt `+0x38` of a truck / car: its per-tick drive (`tick::run::vehicle_tick`); in the people tick (the export
    /// step) through [`PeopleDrive`]; a stub without either.
    fn drive(&mut self, v: u32) {
        match (self.tick.as_deref_mut(), self.people.as_mut()) {
            (Some(st), _) => crate::tick::run::vehicle_tick(&mut self.w.borrow_mut(), st, obj_of(v)),
            (None, Some(pd)) => pd.drive(&mut self.w.borrow_mut(), obj_of(v), &mut self.stubs),
            (None, None) => self.stubs.push("delivery vehicle vt +0x38 (drive tick; no TickState in the people tick)"),
        }
    }
    /// `+0x4F` = 0: the saved byte `f_48[7]` (`Vehicle_load` 0x610430 reads `+0x48..+0x50` one byte each; run 48 d).
    fn arrived(&mut self, v: u32) {
        if let Some(x) = vehicle_mut(&mut self.w.borrow_mut(), obj_of(v)) {
            x.f_48[7] = 0;
        }
    }
    /// Queue cleared, then `Vehicle_find_stop` 0x6161E0((x, y, 0x30, 0x30), avenue stop 1) — the queue is empty, so
    /// the spiral search (`vehicle_route::find_stop`, 0 or 2 game draws); found → the vehicle's `+0x12C..+0x131`
    /// (the saved `pos`: `Vehicle_load` reads it with `Rec6_read` at `+0x12C`, 0x610813; run 48 d).
    fn turn_back(&mut self, v: u32, x: u16, y: u16) {
        let id = obj_of(v);
        let mut wb = self.w.borrow_mut();
        let w: &mut World = &mut wb;
        let dirs = vehicle_dirs(w, id);
        if vehicle(w, id).is_none() {
            return;
        }
        // run 51 d: the map as the original's one map stands now: in the people tick the earlier items' drives
        // (`PeopleDrive`'s copy, which has the queued marks too), else the tick's / people tick's map with the tile
        // marks queued so far in this tick
        let drove = self.people.as_ref().and_then(|p| p.scratch.as_ref()).map(|s| &s.1);
        let base = drove.or(self.tick.as_deref().map(|t| &t.map)).or(self.map);
        let patched = match base {
            Some(m) if drove.is_none() && !w.tile_marks.is_empty() => {
                let mut m = m.clone();
                for k in &w.tile_marks {
                    if let Some(mut t) = m.tile_mut(k.x.into(), k.y.into()) {
                        t.flags2c = (t.flags2c & !k.clear) | k.set;
                    }
                }
                Some(m)
            }
            _ => None,
        };
        let Some(x0) = vehicle_mut(w, id) else { return };
        x0.waypoints.clear();
        let Some(map) = patched.as_ref().or(base) else {
            self.stubs.push("delivery turned back: Vehicle_find_stop 0x6161E0 without a map");
            return;
        };
        let at = &x0.base.pos;
        let at = Pos { x: at.x, y: at.y, sx: at.f_4 as i8, sy: at.f_5 as i8 };
        let sv = StopVehicle {
            pos: at,
            heading: x0.f_48[2],
            dirs,
            tile: map.tile(at.x.into(), at.y.into()),
            flags158: unpack_158(x0.bits_158),
        };
        let dest = Pos { x: x as i16, y: y as i16, sx: 0x30, sy: 0x30 };
        let s = vehicle_route::find_stop(map, &mut w.rng, &mut Vec::new(), &sv, dest, true);
        if s.found != 0 {
            if let Some(x0) = vehicle_mut(w, id) {
                x0.pos = formats::save::objects::Pos { x: s.pos.x, y: s.pos.y, f_4: s.pos.sx as u8, f_5: s.pos.sy as u8 };
            }
        }
    }
    fn vtype(&self, v: u32) -> u8 {
        match self.w.borrow().obj(obj_of(v)).data {
            ObjData::Truck(_) => 0x0C,
            ObjData::Car(_) => 0x0D,
            _ => 0,
        }
    }
    /// Drive plan kind byte 0, queue cleared, 0x618BF0 (its passengers of types 0x12, 0x14, 0x1A–0x1C, 0x1E, 0x1F
    /// walked by the caller, [`Unloaded::cars`]), then game list `+0x23C` / `+0x25C`.
    fn release(&mut self, v: u32, truck: bool) {
        let id = obj_of(v);
        let mut wb = self.w.borrow_mut();
        let w: &mut World = &mut wb;
        if let Some(x) = vehicle_mut(w, id) {
            if let Some(p) = x.drive_plan.as_mut() {
                p.kind = 0;
            }
            x.waypoints.clear();
        }
        // run 50 d: in the tick (A5, 0x41DFA0) the passengers hear code 6 right away, inside the release (0x618BF0
        // before the list append), so before the later items and the people tick; the export (people tick) leaves
        // the walk to its caller ([`Unloaded::cars`])
        if let Some(st) = self.tick.as_deref_mut() {
            w.riders_out.push(id);
            crate::car_riders::deliver_out(w, st);
        } else {
            self.released.push(id);
            // run 51 d: the export step's walk runs here too, before the later items (was after the unloading)
            if let Some(f) = self.on_release.as_deref_mut() {
                f(w, id);
            }
        }
        let l = if truck { &mut w.lists.trucks } else { &mut w.lists.cars };
        if !l.contains(&id) {
            l.push(id);
        }
    }
    fn game_id(&self, v: u32) -> u32 {
        vehicle(&self.w.borrow(), obj_of(v)).map_or(0, |x| x.f_64.0[7])
    }
}

/// vt `+0x38` of a delivery vehicle from the people tick (the export step's unloading 0x41FD70 drives the other
/// deliveries' vehicles): the tick's map cannot be changed there (the people tick reads it), so the drive runs on a
/// copy of it (with the queued [`World::tile_marks`] applied) and its tile-flag changes are queued as tile marks
/// for the end of the tick ([`PeopleDrive::finish`]); the other drive parts are the World's drive kit
/// (`tick::vehicle_run::DriveKit`, lent by `run_tick`). People ticked later in the same tick read the lane counters
/// through the queued marks (`tick::walk_rules::kerb_busy` with `GoalCtx::tile_marks`, run 51 a; the walkers' kerb test is the people
/// tick's reader of `+0x2C`), so they see the drive's changes as in the original's one map.
pub struct PeopleDrive<'a> {
    pub map: &'a Map,
    pub anims: &'a crate::tick::run::VehicleAnims,
    /// (before, after) copies of the map, made at the first drive.
    scratch: Option<(Map, Map)>,
}

impl<'a> PeopleDrive<'a> {
    pub fn new(map: &'a Map, anims: &'a crate::tick::run::VehicleAnims) -> PeopleDrive<'a> {
        PeopleDrive { map, anims, scratch: None }
    }

    fn drive(&mut self, w: &mut World, id: ObjId, stubs: &mut Vec<&'static str>) {
        let Some(mut kit) = w.drive_kit.take() else {
            stubs.push("delivery vehicle vt +0x38 from the people tick without the World's drive kit");
            return;
        };
        let (_, after) = self.scratch.get_or_insert_with(|| {
            let mut m = self.map.clone();
            for k in &w.tile_marks {
                if let Some(mut t) = m.tile_mut(k.x.into(), k.y.into()) {
                    t.flags2c = (t.flags2c & !k.clear) | k.set;
                }
            }
            (m.clone(), m)
        });
        let mut st = crate::tick::people::Stubs::default();
        let mut cx = crate::tick::vehicle_run::DriveCtx {
            speed: w.game.city.g_16d8.max(1),
            maneuvers: &kit.maneuvers,
            tan: &kit.tan,
            map: after,
            stubs: &mut st,
            slot_turns: &mut kit.slot_turns,
            vehicle_anims: self.anims,
            ghost: crate::tick::lod::Ghost::Off,
            far_river: false,
        };
        if !crate::tick::run::road_vehicle_tick(w, &mut cx, id) {
            stubs.push("delivery vehicle vt +0x38 from the people tick: not a truck / car (tram tick needs the TickState)");
        }
        for (k, n) in st.0 {
            for _ in 0..n {
                stubs.push(k);
            }
        }
        w.drive_kit = Some(kit);
    }

    /// The tile-flag changes of the drives, queued as [`World::tile_marks`].
    pub fn finish(self, w: &mut World) {
        let Some((before, after)) = self.scratch else { return };
        let tw = before.tiles_w().max(1) as usize;
        for (i, (a, b)) in before.tiles.iter().zip(after.tiles.iter()).enumerate() {
            if a.flags2c != b.flags2c {
                w.tile_marks.push(crate::police_car::TileMark {
                    x: (i % tw) as i16,
                    y: (i / tw) as i16,
                    clear: a.flags2c & !b.flags2c,
                    set: b.flags2c & !a.flags2c,
                });
            }
        }
    }
}

/// What [`export_unload`] did.
#[derive(Debug, Clone, Default)]
pub struct Unloaded {
    /// The result of 0x41FD70 (true: the car was released, the export succeeded).
    pub ok: bool,
    /// Stubs hit.
    pub stubs: Vec<&'static str>,
    /// The vehicles released, in order: 0x618BF0 walks each one's passengers and sends those of types 0x12, 0x14,
    /// 0x1A–0x1C, 0x1E, 0x1F vt `+0x5C(0, 6)` ("the car arrived", no sender), following `node[1]` after each
    /// handler (run 49 d5, decompile of 0x618BF0), so a passenger that takes itself out of the car ends that car's
    /// walk (as `car_riders::deliver_out`). The original walks inside the release, before the later items and the list append:
    /// [`export_unload_with`] takes that walk as a callback (`tick::order_steps4::export_step`, with
    /// `car_riders::next_after`; run 51 d, was a walk after the whole unloading); [`export_unload`] only lists them.
    pub cars: Vec<ObjId>,
}

fn pending_of(w: &World, gi: usize) -> LedgerPending {
    let st = &w.gangs[gi].stats;
    [0usize, 1, 2].map(|k| Pending { first: st[ledger(0x40) + k] as i32, second: st[ledger(0x64) + k] as i32 })
}

/// Writes the pending counters and the items back; a released item (vehicle 0) cannot be held by
/// `GangSlot::deliveries`, so it is dropped (`GoodsWeek` counts nothing for such an item). Decided (run 49 d7):
/// the original keeps the item until `GoodsWeek` frees the list at the week's end (neither 0x41FD70 nor 0x41DFA0
/// unlinks it), and its list writer `GoodsLedger_save` 0x419950 writes the count `+0xC` and then every node through
/// `Holding_save` 0x419460, which reads the vehicle's type byte `+0x0A` and calls its save virtual with no null test:
/// a save between the release and the week's end would fault in the original, so there is nothing to compare; the
/// port's drop keeps its saves loadable.
fn store_back(w: &mut World, gi: usize, p: &LedgerPending, items: &[DeliveryItem]) {
    let st = &mut w.gangs[gi].stats;
    for k in 0..3 {
        st[ledger(0x40) + k] = p[k].first as u32;
        st[ledger(0x64) + k] = p[k].second as u32;
    }
    let ds = &mut w.gangs[gi].deliveries;
    let mut keep = Vec::with_capacity(ds.len());
    for (d, it) in ds.drain(..).zip(items.iter()) {
        if it.vehicle == 0 {
            continue;
        }
        let mut d = d;
        d.bits_4 = it.flags as u8;
        d.f_9 = it.from[0];
        d.f_a = it.from[1];
        d.f_b = it.to[0];
        d.f_c = it.to[1];
        keep.push(d);
    }
    *ds = keep;
}

/// Export phase 2 on the World (after the car's `+0x54` bit 2 is cleared and [`pop_waypoint`]): [`unload`] of gang
/// `gi`'s ledger with `car`, the goods' own updates by [`goods_update_world`], the turn-back stop search on `map`
/// (`map`) and, with `map` and `anims` (the people tick's), the other vehicles' vt `+0x38` through [`PeopleDrive`]
/// (with the World's drive kit; a counted stub without it).
pub fn export_unload(w: &mut World, gi: usize, car: ObjId, map: Option<&Map>, anims: Option<&crate::tick::run::VehicleAnims>) -> Unloaded {
    export_unload_with(w, gi, car, map, anims, &mut |_, _| {})
}

/// [`export_unload`] with `on_release(world, vehicle)` called inside each release (0x618BF0's passenger walk, before
/// the later items).
pub fn export_unload_with(
    w: &mut World,
    gi: usize,
    car: ObjId,
    map: Option<&Map>,
    anims: Option<&crate::tick::run::VehicleAnims>,
    on_release: &mut dyn FnMut(&mut World, ObjId),
) -> Unloaded {
    let mut items = world_items(w, gi);
    let mut p = pending_of(w, gi);
    let cell = RefCell::new(w);
    let mut upd = |it: &DeliveryItem| goods_update_world(&mut cell.borrow_mut(), gi, it);
    let people = match (map, anims) {
        (Some(m), Some(a)) => Some(PeopleDrive::new(m, a)),
        _ => None,
    };
    let mut vs = WorldVehicles { w: &cell, map, tick: None, people, stubs: vec![], released: vec![], on_release: Some(on_release) };
    let ok = unload(&mut p, &mut items, handle(car), &mut vs, &mut upd);
    let (stubs, cars, people) = (vs.stubs, vs.released, vs.people);
    let w = cell.into_inner();
    if let Some(pd) = people {
        pd.finish(w);
    }
    store_back(w, gi, &p, &items);
    Unloaded { ok, stubs, cars }
}

/// `GoodsLedger_tick_deliveries` 0x41DFA0 (tick step A5, fastcall ledger) on gang `gi`: [`delivery_step`] on every
/// item with a vehicle, in list order — a vehicle not yet at its kind-3 way-point drives (vt `+0x38` =
/// `tick::run::vehicle_tick`), an arrived one books its goods ([`goods_update_world`]) and turns back or is
/// released. The released vehicles' passengers get code 6 right away (`car_riders::deliver_out` from the release,
/// as 0x618BF0 inside 0x41DFA0; run 50 d, before: at the end of the tick). Returns the stubs hit.
pub fn tick_deliveries(w: &mut World, st: &mut TickState, gi: usize) -> Vec<&'static str> {
    let mut items = world_items(w, gi);
    if items.is_empty() {
        return vec![];
    }
    let mut p = pending_of(w, gi);
    // An item whose vehicle was deleted (the World keeps the ObjId) is skipped. The original has no unlink:
    // `Vehicle_dtor` 0x60FF40 frees only the vehicle's own buffers (names.csv, run 34 P), so such an item would
    // keep a dangling pointer (use after free). A released item has vehicle 0 before the vehicle goes to the
    // cleanup list, so this needs a delivery vehicle deleted while still driving. Not reached (run 49 d5): vehicles
    // are retired only by week processing (`retire_vehicle` callers: police / FBI / vehicle weeklies, succession,
    // resources' sale between weeks, and `GoodsWeek` step 5, which retires every delivery vehicle and frees the
    // list) and deleted only by `World_cleanup_week` (`week_people`); the only tick-time removal is a projectile.
    let gone: Vec<bool> = items.iter().map(|it| it.vehicle == 0 || w.is_removed(obj_of(it.vehicle))).collect();
    let cell = RefCell::new(w);
    let mut upd = |it: &DeliveryItem| goods_update_world(&mut cell.borrow_mut(), gi, it);
    let mut vs = WorldVehicles { w: &cell, map: None, tick: Some(st), people: None, stubs: vec![], released: vec![], on_release: None };
    for (it, gone) in items.iter_mut().zip(gone) {
        if !gone {
            delivery_step(&mut p, it, &mut vs, &mut upd);
        }
    }
    let stubs = vs.stubs;
    let w = cell.into_inner();
    store_back(w, gi, &p, &items);
    stubs
}

// ---------------------------------------------------------------------------------------------------------------
// New deliveries: the export plan at the lieutenant's week start (0x48FF60 -> 0x41D830 / 0x41D930 / 0x41DA30)

/// Destination of an export delivery (0x41D830 and its two siblings): the train station (game `+0x24C2` /
/// `+0x24C4`, `city.recs_23f0[35]`) or the docks (`+0x24C8` / `+0x24CA`, `recs_23f0[36]`), whichever is nearer
/// to the source tile (squared distance, ties: the docks' distance + `rand() & 1`, one game draw 0x712500); a missing
/// station (x = −1) gives the docks, a missing docks (x = −1, station present) the station. The docks win when
/// their distance is not greater.
pub fn export_destination(from: [u16; 2], station: (i16, i16), docks: (i16, i16), rng: &mut GameRng) -> (i16, i16) {
    let (ds, mut dd) = if station.0 == -1 {
        (1, 0)
    } else if docks.0 == -1 {
        (0, 1)
    } else {
        let d = |p: (i16, i16)| {
            let dx = i32::from(from[0]) - i32::from(p.0);
            let dy = i32::from(from[1]) - i32::from(p.1);
            dx * dx + dy * dy
        };
        (d(station), d(docks))
    };
    if station.0 != -1 && docks.0 != -1 && ds == dd {
        dd += rng.next() & 1;
    }
    if dd <= ds {
        docks
    } else {
        station
    }
}

/// `0x41DB30`'s split of `amount` crates: `(amount + 31) >> 5` trucks, each `amount / n` (a byte), the first
/// `amount % n` one more. Nothing below 1.
pub fn export_loads(amount: i32) -> Vec<u8> {
    if amount < 1 {
        return vec![];
    }
    let n = (amount + 0x1F) >> 5;
    let (q, r) = (amount / n, amount % n);
    (0..n).map(|i| (q + i32::from(i < r)) as u8).collect()
}

/// Goods stock word `+0x64 + 2 good` of a tile, as the non-virtual getters 0x52CB50 / 0x52CCE0 / 0x52CE60 read
/// it (kinds 3 / 5 / 9 / 6: `w_64[good]`; kinds 2 / 4: `w_62[1 + good]`); `None` for the other kinds
/// (what those classes keep at `+0x64` is not read; not reached: the 532 delivery items of 517 saves come from
/// kind-2 (529) and kind-6 (3) tiles; run 49 d6 probe).
fn stock_word(t: &mut formats::save::city::Tile, good: usize) -> Option<&mut u16> {
    use formats::save::city::TileBody;
    match &mut t.body {
        TileBody::Kind3 { k3, .. } | TileBody::Kind5 { k3, .. } | TileBody::Kind9 { k3, .. } => Some(&mut k3.w_64[good]),
        TileBody::Kind6 { w_64, .. } => Some(&mut w_64[good]),
        TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } => k2.w_62.get_mut(1 + good),
        _ => None,
    }
}

/// The parts of the World the export plan's week-start step writes, apart from the game seed (the plan walk of
/// 0x48FF60 holds that through its `plans::Env`): the city (stock words, station / docks records), the free trucks
/// `+0x23C`, gang `gi`'s ledger items and the trucks still to be made ([`finish_new_trucks`]).
pub struct ExportCtx<'a> {
    pub city: &'a mut formats::save::city::City,
    pub trucks: &'a mut Vec<ObjId>,
    pub deliveries: &'a mut Vec<crate::world::Delivery>,
    pub new_trucks: &'a mut Vec<NewTruck>,
}

/// A truck made by `Truck0C_ctor` 0x605EB0 for a delivery when the free trucks `+0x23C` ran out: the drawn colour
/// (stopping gap, `+0x54` bits 3–6) and sprite type, and the index of its item in the ledger. The object is added to
/// the World after the plan walk ([`finish_new_trucks`]); until then the item holds a placeholder vehicle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewTruck {
    pub item: usize,
    pub colour: u8,
    pub sprite: u16,
}

fn city_tile_at(c: &formats::save::city::City, x: i32, y: i32) -> Option<(usize, usize)> {
    let (bw, bh) = (c.blocks_w as i32, c.blocks_h as i32);
    if x < 0 || y < 0 || x >= bw * 5 || y >= bh * 5 {
        return None;
    }
    let (x, y) = (x as usize, y as usize);
    Some(((y / 5) * bw as usize + x / 5, (y % 5) * 5 + x % 5))
}

/// `Truck0C_ctor` 0x605EB0's draws: `Vehicle_ctor` 0x60FCA0 `rand() & 0xF` (colour), then `rand() & 3` → sprite type
/// 8 / 0x10 / 0x11 / 0x12.
pub fn truck_ctor_draws(rng: &mut GameRng) -> (u8, u16) {
    let colour = (rng.next() & 0xF) as u8;
    let sprite = [8, 0x10, 0x11, 0x12][(rng.next() & 3) as usize];
    (colour, sprite)
}

/// A truck as `Truck0C_ctor` 0x605EB0 leaves it (no placement, on no list and no tile): entity type 0x0C, sprite
/// `sprite`, position (−1, −1, 0x30, 0x30) (`Pos_ctor`), sprite bytes 0; vehicle bytes `+0x48..+0x50` 0, `+0x54` = the
/// colour in bits 3–6, `+0x58..+0x80` 0 (game id `+0x80` = 0: the id comes from `Vehicle_place_new`, not run),
/// tile slots (0xFF, 0xFF, 0), `+0x128` = −1, no parts, `+0x12C` = (−1, −1, 0x30, 0x30), no drive plan, `+0x144` =
/// 0x0C, no way-points, `+0x158` = 0.
pub fn new_truck(colour: u8, sprite: u16) -> formats::save::objects::vehicle::Truck {
    use formats::save::objects::vehicle::{Truck, VehicleTile};
    use formats::save::objects::{Entity, Fixed, Pos as SPos};
    let nowhere = SPos { x: -1, y: -1, f_4: 0x30, f_5: 0x30 };
    Truck {
        base: Vehicle {
            base: Entity { f_0e: 0, f_10: 0, f_0f: 0, f_0c: sprite, f_11: 0, kind: 0x0C, pos: nowhere.clone() },
            f_48: [0; 9],
            b_0: pack_54(u32::from(colour & 0xF) << 3),
            f_58: 0,
            f_5a: 0,
            f_5c: 0,
            f_5e: 0,
            b_1: 0,
            f_64: Fixed(vec![0; 8]),
            tiles: Fixed(vec![VehicleTile { x: formats::save::objects::CoordOr::NONE, y: formats::save::objects::CoordOr::NONE, bits: [0; 2] }; 12]),
            f_128: u32::MAX,
            list_a: vec![],
            list_b: vec![],
            f_24: 0,
            pos: nowhere,
            drive_plan: None,
            bits_140: 0,
            f_144: 0x0C,
            waypoints: vec![],
            bits_158: 0,
        },
    }
}

/// Placeholder vehicle of an item whose truck is still in [`ExportCtx::new_trucks`].
const PENDING_TRUCK: ObjId = ObjId(u32::MAX);

/// Adds the trucks of `new` to the World ([`new_truck`], owner none, on no game list) and puts them into gang `gi`'s
/// items. Returns the new objects in order.
pub fn finish_new_trucks(w: &mut World, gi: usize, new: &[NewTruck]) -> Vec<ObjId> {
    let mut out = Vec::with_capacity(new.len());
    for t in new {
        let id = w.add_object(crate::world::Class::Truck, ObjData::Truck(Box::new(new_truck(t.colour, t.sprite))), None);
        if let Some(d) = w.gangs[gi].deliveries.get_mut(t.item) {
            if d.vehicle == PENDING_TRUCK {
                d.vehicle = id;
            }
        }
        out.push(id);
    }
    out
}

/// The export plan (type 0x1F, men `+0x11` != 0) of a lieutenant of gang `gi` at the week start (0x48FF60, plan walk
/// at 0x4907CE over the sorted and expanded copies: `plans::check_layout_with` calls it there): when the plan's tile
/// (`+0x14` / `+0x16`) exists, `0x41D830` (liquor), `0x41D930` (stolen), `0x41DA30` (counterfeit) on gang `gi`'s
/// ledger: the whole stock in crates (`stock / 100`) leaves the tile (`stock -= 100 × crates`), and `0x41DB30` loads
/// it on trucks for [`export_destination`]: each truck is the head of the free trucks `+0x23C` (taken off the list,
/// nothing else changed: it keeps its way-points); when they run out, a new truck `Truck0C_ctor` 0x605EB0 (two draws,
/// [`new_truck`], on no list and no tile). Each becomes a new delivery item `{truck, flags good | 4, crates, from =
/// the tile, to = the destination tile}` appended to the ledger. Returns the stubs hit.
pub fn export_deliveries(w: &mut World, gi: usize, x: i16, y: i16) -> Vec<&'static str> {
    let mut stubs = vec![];
    let mut new = vec![];
    {
        let mut cx = ExportCtx {
            city: &mut w.game.city,
            trucks: &mut w.lists.trucks,
            deliveries: &mut w.gangs[gi].deliveries,
            new_trucks: &mut new,
        };
        export_plan(&mut cx, &mut w.rng, x, y, &mut stubs);
    }
    finish_new_trucks(w, gi, &new);
    stubs
}

/// [`export_deliveries`] on the parts ([`ExportCtx`]); new trucks are left in `cx.new_trucks`.
pub fn export_plan(cx: &mut ExportCtx, rng: &mut GameRng, x: i16, y: i16, stubs: &mut Vec<&'static str>) {
    if city_tile_at(cx.city, i32::from(x), i32::from(y)).is_none() {
        return;
    }
    for good in 0..3 {
        export_good_on(cx, rng, x, y, good, stubs);
    }
}

/// One of 0x41D830 (`good` 0, liquor) / 0x41D930 (1, stolen) / 0x41DA30 (2, counterfeit) with (tile (x, y), 0) on
/// gang `gi`'s ledger (see [`export_deliveries`]); stubs hit go to `stubs`. New trucks are added to the World.
pub fn export_good(w: &mut World, gi: usize, x: i16, y: i16, good: usize, stubs: &mut Vec<&'static str>) {
    let mut new = vec![];
    {
        let mut cx = ExportCtx {
            city: &mut w.game.city,
            trucks: &mut w.lists.trucks,
            deliveries: &mut w.gangs[gi].deliveries,
            new_trucks: &mut new,
        };
        export_good_on(&mut cx, &mut w.rng, x, y, good, stubs);
    }
    finish_new_trucks(w, gi, &new);
}

/// [`export_good`] on the parts.
pub fn export_good_on(cx: &mut ExportCtx, rng: &mut GameRng, x: i16, y: i16, good: usize, stubs: &mut Vec<&'static str>) {
    let Some((bi, k)) = city_tile_at(cx.city, i32::from(x), i32::from(y)) else { return };
    let from = [crate::map_size::MapSize::of_city(cx.city).wrap_pos(i32::from(x)), crate::map_size::MapSize::of_city(cx.city).wrap_pos(i32::from(y))];
    let rec = |c: &formats::save::city::City, i: usize| c.recs_23f0.get(i).map_or((-1, -1), |r| (r.a as i16, r.b as i16));
    let (station, docks) = (rec(cx.city, 35), rec(cx.city, 36));
    let crates = match stock_word(&mut cx.city.blocks[bi].tiles[k], good) {
        Some(s) => i32::from(*s / 100),
        None => {
            stubs.push("export delivery: plan tile kind without a goods stock at +0x64");
            0
        }
    };
    let to = export_destination(from, station, docks, rng);
    if let Some(s) = stock_word(&mut cx.city.blocks[bi].tiles[k], good) {
        *s = (*s as i16).wrapping_sub((crates * 100) as i16) as u16;
    }
    let loads = export_loads(crates);
    if loads.is_empty() {
        return;
    }
    if city_tile_at(cx.city, i32::from(to.0), i32::from(to.1)).is_none() {
        // the original reads the destination tile's +4 / +5 through NULL
        stubs.push("export delivery: destination off the map (original reads NULL)");
        return;
    }
    add_loads(cx, rng, from, [crate::map_size::MapSize::of_city(cx.city).wrap_pos(i32::from(to.0)), crate::map_size::MapSize::of_city(cx.city).wrap_pos(i32::from(to.1))], good as u8, &loads, true);
}

/// `GoodsLedger_add_deliveries` 0x41DB30 (thiscall ledger, (from tile, to tile, good, crates, flag)): the crates on
/// [`export_loads`] trucks, each the head of the free trucks `+0x23C` (taken off the list) or a new truck
/// (`Truck0C_ctor`, two draws, [`ExportCtx::new_trucks`]); each an item `{truck, good | flag << 2, crates, from, to}`
/// appended to the ledger. `from` / `to` are the tiles' `+4` / `+5`.
pub fn add_deliveries(cx: &mut ExportCtx, rng: &mut GameRng, from: [u16; 2], to: [u16; 2], good: u8, crates: i32, flag: bool) {
    add_loads(cx, rng, from, to, good, &export_loads(crates), flag);
}

fn add_loads(cx: &mut ExportCtx, rng: &mut GameRng, from: [u16; 2], to: [u16; 2], good: u8, loads: &[u8], flag: bool) {
    for &amount in loads {
        let truck = if cx.trucks.is_empty() {
            let (colour, sprite) = truck_ctor_draws(rng);
            cx.new_trucks.push(NewTruck { item: cx.deliveries.len(), colour, sprite });
            PENDING_TRUCK
        } else {
            cx.trucks.remove(0)
        };
        cx.deliveries.push(crate::world::Delivery {
            vehicle: truck,
            bits_4: good | u8::from(flag) << 2,
            f_8: amount,
            f_9: from[0],
            f_a: from[1],
            f_b: to[0],
            f_c: to[1],
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delivery_at_skips_empty_first_match() {
        let it = |v, f: [u16; 2], t: [u16; 2]| DeliveryItem { vehicle: v, from: f, to: t, ..Default::default() };
        let items = [it(0, [5, 6], [1, 2]), it(7, [5, 6], [3, 4]), it(8, [5, 6], [9, 9]), it(9, [1, 1], [0, 0])];
        let r = delivery_at(&items, [5, 6]);
        assert_eq!(r, DeliveryAt { vehicle: 7, dest: Some([3, 4]), popped: vec![8] });
    }
}
