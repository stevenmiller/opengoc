// SPDX-License-Identifier: GPL-3.0-or-later
//! Fan large city (run 82 f, g; docs/fan_large_city_step6.md "Level of detail" and "P5"; answer (1) of section 3 of
//! docs/fan_large_city.md): the residents and the free vehicles far from everything that matters tick every k-th
//! (slow) tick at k × the game speed (the original's own speed rule: a person's step, frame and timers advance by the
//! speed `+0x16D8` each tick, a vehicle's stride by the clock speed), so a Huge city's four times as many residents
//! and vehicles cost no more than the original's.
//!
//! "Far" is decided once per slow tick on a block grid. Near are: the block of a gang's person (hood, gangster,
//! lieutenant, accountant, lawyer whose owner chain reaches a gang; and the four bosses), the blocks within
//! [`EVENT_RADIUS`] of a live crime event ([`event_live`]), and those within [`VIEW_RADIUS`] of the player's view ([`Lod::view`], set by the
//! front end). The police, the F.B.I., the hoods / accountants / lawyers for hire and the city's other people do not
//! count: on a Huge city the 1 600 policemen are everywhere (with them as sources no block was far), and the people
//! for hire stand about the city (run 82 g: with them and a radius of 3 blocks 36 % of the residents were near;
//! without them, with the person radius 0, under 1 % at week 1).
//! Near residents tick every slow tick as before; a far one ticks when `(phase + object index) % k == 0`, so the
//! residents take turns and no draw is made for a skipped one. A free vehicle (a tram, or a truck or car that is not
//! owned and carries no one) on a far block or off the city drives when `(tick + object index) % k == 0`. Only on a
//! large city (k = [`LARGE_K`]); every other city (every Legacy city, a Fan city of the original size, the test maps)
//! has k = 1 and the tick is unchanged.
//!
//! Run 82 p: a crime event counts only while live ([`event_live`]) and with radius 0; the police / F.B.I. squads
//! have a level of detail of their own ([`Lod::police`]: far from every gang person by [`POLICE_RADIUS`] blocks and
//! in a plain stop / walk goal → every k-th slow tick at k × the speed).
//!
//! Run 82 s: a far truck or car drives as a **ghost** ([`Ghost`], [`Lod::ghost_eligible`]): it gives up its tile
//! slots and drives without the road-ahead step (no vehicle ahead, no junction queue, no lane counters); when it is
//! near again (or no longer eligible) it takes its slots at its position first. The near vehicles (the gangs', the
//! police's, every one in a near block or the view) drive as before.
//!
//! Above the original's top speed ([`MAX_SPEED`]): a vehicle's round of way-points drives at most a tile
//! (`vehicle_move::move_waypoints`), a resident's move-to-target goal goes in parts of at most the top speed
//! (`people::civilian_behave`); a walker's step is one step of k × the speed (its axes stop at the way-point, as
//! always: no overshoot; see the doc).

use crate::map_size::MapSize;
use crate::world::{Class, ObjData, ObjId, World};

/// Blocks around a crime event within which residents tick every slow tick (a gang's person: his own block only).
/// Run 82 p: 0 (was 1), and only for a live event ([`event_live`]): late in a Huge game the 400..600 events of the
/// past weeks made a fifth of the city near.
pub const EVENT_RADIUS: i32 = 0;


/// Whether a crime event makes its block near (run 82 p): only while it is reported or being investigated (states
/// [`crate::crime_events::state::PENDING`] / `INVESTIGATING`, `+0x14` bits 0..4), when the police may come to the
/// scene; a dropped, solved or court event is a record only.
pub fn event_live(e: &formats::save::objects::person::CrimeEvent) -> bool {
    use crate::crime_events::state;
    matches!(e.bits_14a, state::PENDING | state::INVESTIGATING)
}

/// Blocks around the view centre within which residents tick every slow tick (the street view shows about 6 × 4
/// blocks at 1024 pixels).
pub const VIEW_RADIUS: i32 = 8;

/// The original's top game speed (`+0x16D8`, the front end's 1..=10). Only the level of detail's fast ticks go above
/// it; the vehicles' way-points ([`super::vehicle_move::move_waypoints`]) and the residents' move-to-target goal then
/// move in steps of at most a tile / this speed.
pub const MAX_SPEED: u8 = 10;

/// `speed` in parts of at most [`MAX_SPEED`] (as even as they go; the sum is `speed`).
pub fn speed_parts(speed: u8) -> impl Iterator<Item = u8> {
    let n = speed.div_ceil(MAX_SPEED).max(1);
    (0..n).map(move |i| speed / n + u8::from(i < speed % n))
}

/// Blocks around a gang's person within which the police / F.B.I. squads tick every slow tick (run 82 p; a squad
/// looks round itself further than a resident: its scans reach about 2 blocks).
pub const POLICE_RADIUS: i32 = 2;

/// [`Lod::free_vehicle_block`] of a vehicle off the city.
const OFF_CITY: u32 = u32::MAX - 1;

/// How often (slow ticks) the list of sources is made again (their positions are read every slow tick).
pub const SOURCES_EVERY: u32 = 16;

/// Run 82 u: the k of a far free vehicle ([`LodSwitches::far_vehicles`]): it drives every this many ticks at this many
/// times the speed (a round of way-points still drives at most a tile: two rounds at the usual speed 10).
pub const FAR_VEHICLE_K: u8 = 16;

/// The k of a large city (run 82 f: 4; run 82 g: 8, docs/fan_large_city_step6.md "P5").
pub const LARGE_K: u8 = 8;

/// What [`Lod::resident`] / [`Lod::vehicle`] decides for one resident / vehicle this (slow) tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tick {
    /// Tick as the original does.
    Normal,
    /// Not this tick.
    Skip,
    /// Tick with the game speed (`+0x16D8` / the clock speed) set to this (k × the speed) for his tick.
    Fast(u8),
}

/// Run 82 s: how [`super::vehicle_run::drive_with`] drives a free vehicle this tick ([`Lod::drive_mode`], set by the
/// tick's vehicle loop round each vehicle; every other caller drives [`Ghost::Off`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[derive(canonical::Encode)]
pub enum Ghost {
    /// As the original.
    #[default]
    Off,
    /// The far drive ([`Lod::ghost_eligible`]): no tile slots (given up first when it holds some: lane counters
    /// down, slot 0's lane bits off), no road-ahead step (no vehicle ahead, no junction queue, no stop line), no slot
    /// refill at a tile change or a new route; the movement, the trips (route searches, random destinations), the
    /// tile lists and the draws of the stride and the tile changes as before. A kind-2 way-point (a stop) ends the
    /// drive for the tick.
    Drive,
    /// A ghost that drives normally again (near, or no longer eligible): its slots are filled at its position first
    /// (`Vehicle_fill_slots` as at a tile change), then the normal drive.
    Wake,
}

/// The level-of-detail state of a tick state (not saved: after a load the phase starts at 0 again).
#[derive(Debug, Clone, Default)]
#[derive(canonical::Encode)]
pub struct Lod {
    /// k: 1 = off.
    pub k: u8,
    /// Slow ticks since the state was made.
    pub phase: u32,
    /// The player's view centre in tiles (the front end sets it; `None` headless).
    pub view: Option<(i32, i32)>,
    /// Per block of the city: 1 = near (this slow tick).
    near: Vec<u8>,
    blocks_w: i32,
    blocks_h: i32,
    /// Per object index: the block a resident stood on after his last tick (`u32::MAX`: not known). A skipped
    /// resident does not move, so the skip is decided from this without touching his object (the residents' tick is
    /// memory-bound: loading the object was most of the cost of a skipped one).
    block_of: Vec<u32>,
    /// Per object index: the block a free vehicle stood on after its last drive ([`OFF_CITY`] off the city;
    /// `u32::MAX`: not known, or not a free vehicle), so a skipped one is not loaded at all (as [`Lod::block_of`]).
    vblock_of: Vec<u32>,
    /// The objects whose block is near (crime events, the gangs' people), made again every [`SOURCES_EVERY`] slow
    /// ticks.
    sources: Vec<ObjId>,
    /// Per block: 1 = near for the police / F.B.I. squads ([`Lod::police`]): within [`POLICE_RADIUS`] of a gang's
    /// person, within 1 block of a live crime event, or in the view.
    police_near: Vec<u8>,
    /// Per object index: the block of a squad's boss (detective / F.B.I. leader) after his last tick when he and his
    /// squad were in a plain stop or walk goal ([`Lod::note_police`]); `u32::MAX` otherwise.
    squad_block: Vec<u32>,
    /// [`Lod::begin`]'s lists of the live events' and the gang people's blocks (kept for their allocations).
    #[canonical(skip)]
    scratch_ev: Vec<(i32, i32)>,
    #[canonical(skip)]
    scratch_gp: Vec<(i32, i32)>,
    /// Run 82 s: per object index, whether the vehicle's last drive was a [`Ghost::Drive`] (not saved: after a load a
    /// ghost has no slots and takes them at its next tile change, as any vehicle with an empty slot 0).
    ghost: Vec<bool>,
    /// Run 82 s: the drive mode of the vehicle being driven ([`Ghost`]).
    pub drive_mode: Ghost,
    /// Run 82 u: per object index, the k of a free vehicle at its last drive ([`Lod::k_of`]; next to `vblock_of`).
    vk: Vec<u8>,
    /// Run 82 u: the vehicle being driven is a far one ([`Tick::Fast`]; set by the tick's vehicle loop round each
    /// vehicle).
    pub far_drive: bool,
    /// Run 82 u: the switches of the run-82-u levels of detail ([`LodSwitches`]).
    pub switches: LodSwitches,
}

/// Run 82 u (owner: more level-of-detail shortcuts allowed on a Fan large city): which of the run's levels of detail
/// are on (all by default where the level of detail is on; `GX_LOD_FAR_VEHICLES=0`,
/// `GX_LOD_PARKED=0`, `GX_LOD_FAR_RIVER=0` turn one off).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct LodSwitches {
    /// A far free vehicle (tram, truck or car) drives every [`FAR_VEHICLE_K`]-th tick (instead of every k-th) at that
    /// many times the speed.
    pub far_vehicles: bool,
    /// A far parked free vehicle waits without the drive (its stop's count only).
    pub parked: bool,
    /// A far vehicle's new cruise from outside the river rows (± 5, where the router searches lane by lane) does not
    /// go into them ([`Lod::far_river`]).
    pub river: bool,
}

impl Default for LodSwitches {
    fn default() -> Self {
        let on = |k: &str| std::env::var(k).map_or(true, |v| v != "0");
        LodSwitches {
            far_vehicles: on("GX_LOD_FAR_VEHICLES"),
            parked: on("GX_LOD_PARKED"),
            river: on("GX_LOD_FAR_RIVER"),
        }
    }
}

impl Lod {
    /// k = [`LARGE_K`] on a large city, else off.
    pub fn for_city(size: MapSize) -> Lod {
        Lod { k: if size.is_large() { LARGE_K } else { 1 }, ..Default::default() }
    }

    /// Whether the level of detail is on.
    pub fn on(&self) -> bool {
        self.k > 1
    }

    /// Run 82 u: the vehicle being driven keeps its new cruises out of the river rows ([`LodSwitches::river`]).
    pub fn far_river(&self) -> bool {
        self.on() && self.far_drive && self.switches.river
    }

    /// The start of the residents' part of a slow tick: the next phase and the near blocks.
    pub fn begin(&mut self, w: &World) {
        if !self.on() {
            return;
        }
        self.phase = self.phase.wrapping_add(1);
        let (bw, bh) = (w.game.city.blocks_w as i32, w.game.city.blocks_h as i32);
        self.blocks_w = bw;
        self.blocks_h = bh;
        // the sources (a walk over every object) every SOURCES_EVERY slow ticks
        if self.phase % SOURCES_EVERY == 1 || self.sources.is_empty() {
            self.sources.clear();
            for (i, o) in w.objects.iter().enumerate() {
                let src = match o.class {
                    Class::CrimeEvent | Class::Gang => true,
                    Class::T1A | Class::T1B | Class::T1C | Class::Hood | Class::T1F => in_gang(w, o),
                    _ => false,
                };
                if src {
                    self.sources.push(ObjId(i as u32));
                }
            }
        }
        // run 82 r: the grids from the distinct source blocks (squares filled round each; `grow` over the whole
        // city per grid and slow tick was 2 % of a late Huge tick); the same cells as before
        let n = (bw.max(0) * bh.max(0)) as usize;
        let mut grid = std::mem::take(&mut self.near);
        grid.clear();
        grid.resize(n, 0);
        let mut pg = std::mem::take(&mut self.police_near);
        pg.clear();
        pg.resize(n, 0);
        let block = |x: i16, y: i16| {
            let (bx, by) = (i32::from(x).div_euclid(5), i32::from(y).div_euclid(5));
            ((0..bw).contains(&bx) && (0..bh).contains(&by)).then_some((bx, by))
        };
        // grid: a live crime event's block grown by EVENT_RADIUS, a gang person's own block; pg: a live event's block
        // grown by 1, a gang person's block grown by POLICE_RADIUS
        let mut ev = std::mem::take(&mut self.scratch_ev);
        let mut gp = std::mem::take(&mut self.scratch_gp);
        ev.clear();
        gp.clear();
        for &id in &self.sources {
            if w.is_removed(id) {
                continue;
            }
            match &w.obj(id).data {
                ObjData::CrimeEvent(e) => {
                    if let Some(b) = block(e.pos.x, e.pos.y).filter(|_| event_live(e)) {
                        ev.push(b);
                    }
                }
                d => {
                    if let Some(b) = d.entity().and_then(|e| block(e.pos.x, e.pos.y)) {
                        gp.push(b);
                    }
                }
            }
        }
        ev.sort_unstable();
        ev.dedup();
        gp.sort_unstable();
        gp.dedup();
        let fill = |g: &mut [u8], b: (i32, i32), r: i32| fill_square(g, bw, bh, b, r);
        for &b in &ev {
            fill(&mut grid, b, EVENT_RADIUS);
            fill(&mut pg, b, 1);
        }
        for &b in &gp {
            fill(&mut grid, b, 0);
            fill(&mut pg, b, POLICE_RADIUS);
        }
        self.scratch_ev = ev;
        self.scratch_gp = gp;
        if let Some((vx, vy)) = self.view {
            let (cx, cy) = (vx.div_euclid(5), vy.div_euclid(5));
            for by in (cy - VIEW_RADIUS).max(0)..(cy + VIEW_RADIUS + 1).min(bh) {
                for bx in (cx - VIEW_RADIUS).max(0)..(cx + VIEW_RADIUS + 1).min(bw) {
                    grid[(by * bw + bx) as usize] = 1;
                    pg[(by * bw + bx) as usize] = 1;
                }
            }
        }
        self.near = grid;
        self.police_near = pg;
    }

    /// Whether resident `id` is skipped this slow tick by his block after his last tick (false when not known: then
    /// [`Lod::resident`] decides on his object).
    pub fn skip_known(&self, id: ObjId) -> bool {
        if !self.on() {
            return false;
        }
        let Some(&b) = self.block_of.get(id.index()) else { return false };
        b != u32::MAX
            && self.near.get(b as usize).is_some_and(|&n| n == 0)
            && self.phase.wrapping_add(id.index() as u32) % u32::from(self.k) != 0
    }

    /// After resident `id`'s tick: the block he stands on (for [`Lod::skip_known`]); far ones only, a near one is
    /// forgotten (he is looked at again next time).
    pub fn note(&mut self, w: &World, id: ObjId) {
        if !self.on() {
            return;
        }
        let o = w.obj(id);
        let b = match o.data.entity() {
            Some(e) if o.class == Class::Civilian && matches!(o.data.life_state(), Some(0 | 1)) => {
                let (bx, by) = (i32::from(e.pos.x).div_euclid(5), i32::from(e.pos.y).div_euclid(5));
                if (0..self.blocks_w).contains(&bx) && (0..self.blocks_h).contains(&by) {
                    (by * self.blocks_w + bx) as u32
                } else {
                    u32::MAX
                }
            }
            _ => u32::MAX,
        };
        if self.block_of.len() <= id.index() {
            self.block_of.resize(id.index() + 1, u32::MAX);
        }
        self.block_of[id.index()] = b;
    }

    /// Whether free vehicle `id` is skipped at tick `tick` by its block after its last drive (false when not known:
    /// then [`Lod::vehicle`] decides on its object).
    pub fn vehicle_skip_known(&self, id: ObjId, tick: u64) -> bool {
        if !self.on() || self.near.is_empty() {
            return false;
        }
        let Some(&b) = self.vblock_of.get(id.index()) else { return false };
        let k = self.vk.get(id.index()).copied().unwrap_or(self.k).max(1);
        b != u32::MAX
            && !self.block_near(b)
            && (tick as u32).wrapping_add(id.index() as u32) % u32::from(k) != 0
    }

    /// After vehicle `id`'s drive: its block when it is a free vehicle (for [`Lod::vehicle_skip_known`]).
    pub fn note_vehicle(&mut self, w: &World, id: ObjId) {
        if !self.on() {
            return;
        }
        let b = match self.free_vehicle_block(w, id) {
            Some(b) => b,
            None => u32::MAX,
        };
        if self.vblock_of.len() <= id.index() {
            self.vblock_of.resize(id.index() + 1, u32::MAX);
            self.vk.resize(id.index() + 1, self.k);
        }
        self.vblock_of[id.index()] = b;
        self.vk[id.index()] = if w.is_removed(id) { self.k } else { self.k_of(w.obj(id).class) };
    }

    /// The block of free vehicle `id` (a tram, truck or car that is not owned and carries no one) on the city.
    fn free_vehicle_block(&self, w: &World, id: ObjId) -> Option<u32> {
        if w.is_removed(id) {
            return None;
        }
        let o = w.obj(id);
        if !matches!(o.class, Class::Tram | Class::Truck | Class::Car) {
            return None;
        }
        let v = o.data.vehicle()?;
        // an owned vehicle (`+0x54` bit 2) or one with passengers (list `+0x28`) ticks as before
        if super::vehicle_run::unpack_54(v.b_0) & 4 != 0 || o.links.iter().any(|l| l.field == "+0x28" && l.target.obj().is_some()) {
            return None;
        }
        let (bx, by) = (i32::from(v.base.pos.x).div_euclid(5), i32::from(v.base.pos.y).div_euclid(5));
        // off the city (a tram waiting to come in at an edge): far
        Some(if (0..self.blocks_w).contains(&bx) && (0..self.blocks_h).contains(&by) { (by * self.blocks_w + bx) as u32 } else { OFF_CITY })
    }

    /// Whether block `b` ([`Lod::free_vehicle_block`]) is near this slow tick.
    fn block_near(&self, b: u32) -> bool {
        b != OFF_CITY && self.near.get(b as usize).is_none_or(|&n| n != 0)
    }

    /// The decision for free vehicle `id` (game lists `+0x23C` trucks / `+0x25C` cars; trams always tick) at tick
    /// `tick`: far (its block not near at the last slow tick) and not carrying anyone → every k-th tick at k × the
    /// speed.
    pub fn vehicle(&self, w: &World, id: ObjId, tick: u64) -> Tick {
        if !self.on() || self.near.is_empty() {
            return Tick::Normal;
        }
        let Some(b) = self.free_vehicle_block(w, id) else { return Tick::Normal };
        if self.block_near(b) {
            return Tick::Normal;
        }
        let k = self.k_of(w.obj(id).class);
        if (tick as u32).wrapping_add(id.index() as u32) % u32::from(k) != 0 {
            return Tick::Skip;
        }
        Tick::Fast(w.game.city.g_16d8.max(1).saturating_mul(k))
    }

    /// The k of a free vehicle of class `c`: [`FAR_VEHICLE_K`] with [`LodSwitches::far_vehicles`], else k.
    fn k_of(&self, c: Class) -> u8 {
        if matches!(c, Class::Tram | Class::Truck | Class::Car) && self.switches.far_vehicles {
            FAR_VEHICLE_K
        } else {
            self.k
        }
    }

    /// Run 82 u ([`LodSwitches::parked`]): far free vehicle `id` (a fast drive at `speed`, [`Tick::Fast`]) standing
    /// at its stop (way-point of kind 2 at the head, its tile taken) whose wait (way-point byte `+9`) lasts beyond this
    /// drive only counts the wait down by `speed`, without the drive (as the stop's case of `Vehicle_move` does at the
    /// end of the wait's every other tick; its frames, slots and the rest are left as they are). True when done so.
    pub fn parked_wait(&self, w: &mut World, map: &crate::map::Map, id: ObjId, speed: u8) -> bool {
        if !self.on() || !self.switches.parked {
            return false;
        }
        let o = w.obj(id);
        if !matches!(o.class, Class::Truck | Class::Car) {
            return false;
        }
        let Some(v) = o.data.vehicle() else { return false };
        let Some(wp) = v.waypoints.first() else { return false };
        let Some([1, b9]) = wp.f_08 else { return false };
        if wp.head.kind != 2 || b9 < speed {
            return false;
        }
        let taken = map.tile(v.base.pos.x.into(), v.base.pos.y.into()).is_some_and(|t| t.flags2c & 0x80 != 0);
        if !taken {
            return false;
        }
        if let Some(v) = super::vehicle_run::vehicle_mut(&mut w.obj_mut(id).data) {
            if let Some(b) = v.waypoints[0].f_08.as_mut() {
                b[1] = b9 - speed;
            }
        }
        true
    }

    /// Run 82 s: whether far free vehicle `id` ([`Lod::vehicle`] gave [`Tick::Fast`]) drives as a ghost
    /// ([`Ghost::Drive`]): a truck or car on the city, not at a junction (`+0x128` = −1: no junction queue holds it;
    /// `+0x140` bits 6 / 7 may stay set after `Junction_leave` 0x47C910 of an empty queue, as in the original, and
    /// the ghost leaves them as they are), not parked or sent to a plan (`+0x60` bits 6 / 7 clear), no deferred park
    /// (`+0x158` bit 0) and its first way-point not a stop (kind 2).
    pub fn ghost_eligible(&self, w: &World, id: ObjId) -> bool {
        use super::vehicle_run::{unpack_158, unpack_60};
        let o = w.obj(id);
        if !matches!(o.class, Class::Truck | Class::Car) {
            return false;
        }
        let Some(v) = o.data.vehicle() else { return false };
        let (bx, by) = (i32::from(v.base.pos.x).div_euclid(5), i32::from(v.base.pos.y).div_euclid(5));
        (0..self.blocks_w).contains(&bx)
            && (0..self.blocks_h).contains(&by)
            && v.f_128 as i32 == -1
            && unpack_60(v.b_1) & 0xC0 == 0
            && unpack_158(v.bits_158) & 1 == 0
            && v.waypoints.first().is_none_or(|w| w.head.kind != 2)
    }

    /// Run 82 s: the drive mode of vehicle `id` this tick from whether it drives as a ghost now (`ghost`) and did at
    /// its last drive; remembers `ghost`.
    pub fn ghost_mode(&mut self, id: ObjId, ghost: bool) -> Ghost {
        if !self.on() {
            return Ghost::Off;
        }
        let i = id.index();
        if self.ghost.len() <= i {
            if !ghost {
                return Ghost::Off;
            }
            self.ghost.resize(i + 1, false);
        }
        let was = std::mem::replace(&mut self.ghost[i], ghost);
        match (was, ghost) {
            (_, true) => Ghost::Drive,
            (true, false) => Ghost::Wake,
            (false, false) => Ghost::Off,
        }
    }

    /// The decision for resident `id` this slow tick (after [`Lod::begin`]).
    pub fn resident(&self, w: &World, id: ObjId) -> Tick {
        if !self.on() {
            return Tick::Normal;
        }
        let o = w.obj(id);
        // a resident in any state but the plain one (dying, carried, ...) ticks as before
        if o.class != Class::Civilian || !matches!(o.data.life_state(), Some(0 | 1)) {
            return Tick::Normal;
        }
        let Some(e) = o.data.entity() else { return Tick::Normal };
        let (bx, by) = (i32::from(e.pos.x).div_euclid(5), i32::from(e.pos.y).div_euclid(5));
        if !(0..self.blocks_w).contains(&bx) || !(0..self.blocks_h).contains(&by) || self.near[(by * self.blocks_w + bx) as usize] != 0 {
            return Tick::Normal;
        }
        if self.phase.wrapping_add(id.index() as u32) % u32::from(self.k) != 0 {
            return Tick::Skip;
        }
        Tick::Fast(w.game.city.g_16d8.max(1).saturating_mul(self.k))
    }
}

impl Lod {
    /// The decision for the squad of detective / F.B.I. leader `id` this slow tick (run 82 p; `Police_tick` /
    /// `Fbi_tick`, [`crate::patrol::squad::police_fbi_tick_lod`]): a squad whose boss and members were in a plain
    /// stop (kind 1) or walk (kind 2) goal after the boss's last tick, on a block that is not near for the police
    /// ([`POLICE_RADIUS`]), ticks every k-th slow tick at k × the speed (boss and members together, as the boss's
    /// tick runs the squad's); decided from the block kept by [`Lod::note_police`], without loading him.
    pub fn police(&self, w: &World, id: ObjId) -> Tick {
        if !self.on() || self.police_near.is_empty() {
            return Tick::Normal;
        }
        let Some(&b) = self.squad_block.get(id.index()) else { return Tick::Normal };
        if b == u32::MAX || self.police_near.get(b as usize).is_none_or(|&n| n != 0) {
            return Tick::Normal;
        }
        if self.phase.wrapping_add(id.index() as u32) % u32::from(self.k) != 0 {
            return Tick::Skip;
        }
        Tick::Fast(w.game.city.g_16d8.max(1).saturating_mul(self.k))
    }

    /// After the tick of squad boss `id`: his block when he (life state 0) and every member of his squad (life
    /// state 0) are in a stop or walk goal, else not known (the squad ticks every slow tick).
    pub fn note_police(&mut self, w: &World, id: ObjId) {
        if !self.on() {
            return;
        }
        let plain = |p: ObjId| {
            !w.is_removed(p)
                && w.obj(p).data.life_state() == Some(0)
                && matches!(super::people::head_kinds(w, p), Some((1 | 2, _)))
        };
        let b = (|| {
            if !plain(id) {
                return None;
            }
            let e = w.obj(id).data.entity()?;
            let (bx, by) = (i32::from(e.pos.x).div_euclid(5), i32::from(e.pos.y).div_euclid(5));
            if !(0..self.blocks_w).contains(&bx) || !(0..self.blocks_h).contains(&by) {
                return None;
            }
            if !crate::patrol::squad::members(w, id).into_iter().all(plain) {
                return None;
            }
            Some((by * self.blocks_w + bx) as u32)
        })()
        .unwrap_or(u32::MAX);
        if self.squad_block.len() <= id.index() {
            self.squad_block.resize(id.index() + 1, u32::MAX);
        }
        self.squad_block[id.index()] = b;
    }
}

fn in_gang(w: &World, o: &crate::world::Object) -> bool {
    let mut cur = o.owner;
    while let Some((p, _)) = cur {
        let po = w.obj(p);
        if po.class == Class::Gang {
            return true;
        }
        cur = po.owner;
    }
    false
}

/// Sets every cell of the `w` × `h` grid within `r` (Chebyshev) of cell `(bx, by)` (run 82 r).
fn fill_square(g: &mut [u8], w: i32, h: i32, (bx, by): (i32, i32), r: i32) {
    for y in (by - r).max(0)..(by + r + 1).min(h) {
        let row = (y * w) as usize;
        g[row + (bx - r).max(0) as usize..row + (bx + r + 1).min(w) as usize].fill(1);
    }
}

/// Every cell within `r` (Chebyshev) of a set cell is set (grown along the rows, then along the columns). Run 82 r:
/// [`Lod::begin`] fills squares round its source blocks instead; kept as the tests' reference.
#[cfg(test)]
fn grow(g: &mut [u8], w: i32, h: i32, r: i32) {
    let mut tmp = vec![0u8; g.len()];
    for y in 0..h {
        let row = (y * w) as usize;
        let mut last = i32::MIN / 2;
        for x in 0..w {
            if g[row + x as usize] != 0 {
                last = x;
            }
            if x - last <= r {
                tmp[row + x as usize] = 1;
            }
        }
        let mut next = i32::MAX / 2;
        for x in (0..w).rev() {
            if g[row + x as usize] != 0 {
                next = x;
            }
            if next - x <= r {
                tmp[row + x as usize] = 1;
            }
        }
    }
    for x in 0..w {
        let mut last = i32::MIN / 2;
        for y in 0..h {
            if tmp[(y * w + x) as usize] != 0 {
                last = y;
            }
            g[(y * w + x) as usize] = u8::from(y - last <= r);
        }
        let mut next = i32::MAX / 2;
        for y in (0..h).rev() {
            if tmp[(y * w + x) as usize] != 0 {
                next = y;
            }
            if next - y <= r {
                g[(y * w + x) as usize] = 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run 82 s: the ghost drive modes: off on a city that is not large; a vehicle that becomes a ghost drives as
    /// one while it stays one, wakes once when it stops being one, and is plain after that.
    #[test]
    fn ghost_modes_follow_the_far_drives() {
        let mut off = Lod::for_city(MapSize::ORIGINAL);
        assert_eq!(off.ghost_mode(ObjId(3), true), Ghost::Off);
        let mut l = Lod::for_city(MapSize::HUGE);
        let id = ObjId(5);
        assert_eq!(l.ghost_mode(id, false), Ghost::Off);
        assert_eq!(l.ghost_mode(id, true), Ghost::Drive);
        assert_eq!(l.ghost_mode(id, true), Ghost::Drive);
        assert_eq!(l.ghost_mode(ObjId(2), false), Ghost::Off);
        assert_eq!(l.ghost_mode(id, false), Ghost::Wake);
        assert_eq!(l.ghost_mode(id, false), Ghost::Off);
    }

    #[test]
    fn grow_is_a_square() {
        let (w, h) = (9, 7);
        let mut g = vec![0u8; 63];
        g[(3 * w + 4) as usize] = 1;
        grow(&mut g, w, h, 2);
        for y in 0..h {
            for x in 0..w {
                let want = (x - 4).abs() <= 2 && (y - 3).abs() <= 2;
                assert_eq!(g[(y * w + x) as usize] != 0, want, "({x}, {y})");
            }
        }
    }

    /// Run 82 r: the squares filled round the source cells are the grown grid of before.
    #[test]
    fn filled_squares_are_the_grown_grid() {
        let (w, h) = (17, 11);
        let mut rng = crate::rng::GameRng::new(7);
        for r in 0..4 {
            for _ in 0..50 {
                let cells: Vec<(i32, i32)> = (0..rng.below(8)).map(|_| (rng.below(w), rng.below(h))).collect();
                let mut grown = vec![0u8; (w * h) as usize];
                for &(x, y) in &cells {
                    grown[(y * w + x) as usize] = 1;
                }
                grow(&mut grown, w, h, r);
                let mut filled = vec![0u8; (w * h) as usize];
                for &c in &cells {
                    fill_square(&mut filled, w, h, c, r);
                }
                assert_eq!(grown, filled, "r {r} cells {cells:?}");
            }
        }
    }

    #[test]
    fn speed_parts_sum() {
        for s in 1..=255u8 {
            let p: Vec<u8> = speed_parts(s).collect();
            assert_eq!(p.iter().map(|&v| u32::from(v)).sum::<u32>(), u32::from(s));
            assert!(p.iter().all(|&v| (1..=MAX_SPEED).contains(&v)), "{s}: {p:?}");
        }
        assert_eq!(speed_parts(40).collect::<Vec<_>>(), [10, 10, 10, 10]);
    }

    #[test]
    fn off_on_original_cities() {
        assert!(!Lod::for_city(MapSize::ORIGINAL).on());
        assert!(!Lod::for_city(MapSize::new(4, 4)).on());
        assert_eq!(Lod::for_city(MapSize::HUGE).k, LARGE_K);
    }

    /// Run 82 u: the far free vehicles' k with its switch on and off; the far-trip switches need the level of detail.
    #[test]
    fn far_vehicle_k_and_switches() {
        let mut l = Lod::for_city(MapSize::HUGE);
        l.switches = LodSwitches { far_vehicles: true, parked: true, river: true };
        for c in [Class::Tram, Class::Truck, Class::Car] {
            assert_eq!(l.k_of(c), FAR_VEHICLE_K);
        }
        assert_eq!(l.k_of(Class::Civilian), LARGE_K);
        l.switches.far_vehicles = false;
        assert_eq!(l.k_of(Class::Tram), LARGE_K);
        l.far_drive = true;
        assert!(l.far_river());
        l.switches.river = false;
        assert!(!l.far_river());
        let mut off = Lod::for_city(MapSize::ORIGINAL);
        off.far_drive = true;
        assert!(!off.far_river());
    }
}
