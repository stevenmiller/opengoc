// SPDX-License-Identifier: GPL-3.0-or-later
//! The map tiles' entity lists (tile `+0x20`, linked through the entity's `+0x14`): who stands on which tile.
//!
//! The original keeps one singly linked list per tile; tile slot `+0x30` (0x61EEA0, every tile class) puts an
//! entity at the **head** unless it is in the list already, slot `+0x34` (0x61EEF0) unlinks it. `Entity_load`
//! 0x7126D0 attaches every loaded entity whose position is on the map and whose type byte `+0x0A` is not 0x0F
//! (actors), in load order — the world's object order — so after a load each list holds the tile's entities in
//! reverse load order. `Entity_set_pos` 0x7125C0 (and the inlined moves of the people's tick methods) leave the
//! old tile and join the new one; a killed person leaves the tile (its body goes to the tile's other list `+0x24`,
//! slot `+0x38`, 0x61F1B0, head insertion unless listed; 0x61F200 unlinks one, slot `+0x3C` 0x61F290 empties it
//! into game list `+0x24`). The body list is not saved, and the loaders take every object of game list `+0x24`
//! (chunk 15, where the bodies are) off the map again right after loading it (0x65C45B / 0x4547A3); a person in
//! life state 2 loaded anywhere else (a killed lieutenant still in his gang's list) goes from the tile list to the
//! body list at the end of `Civilian_load` 0x5D20C0 (run 50 e2): after a load
//! a body is on neither list. Readers: `Hood_look_at_tile` 0x6F69A0 (iterator 0x61EF40 / 0x61EF60, head to tail), the police /
//! FBI scans. docs/systems/tick.md "Tile lists".
//!
//! Here the lists are kept per tile with index 0 = head. [`World::sync_tile`] moves one object to the tile of its
//! stored position (leave + join, as the original does when the position changes); the people tick calls it when
//! it writes a person back, [`World::sync_all_tiles`] catches every other mover (vehicles, birds, the train).

use super::{ObjId, World};
use std::collections::BTreeMap;

/// A map keyed by object id kept as a vector indexed by the id (object ids are dense indices): the tile sync looks
/// up every object every tick (run 49 g, full-speed profile), where a `BTreeMap` lookup was most of its time.
/// Compares and prints like a map (trailing empty slots do not count).
#[derive(Clone)]
#[derive(canonical::Encode)]
pub struct IdMap<T>(Vec<Option<T>>);

impl<T> Default for IdMap<T> {
    fn default() -> Self {
        IdMap(Vec::new())
    }
}

impl<T: Copy> IdMap<T> {
    #[inline]
    pub fn get(&self, id: &ObjId) -> Option<&T> {
        self.0.get(id.index()).and_then(Option::as_ref)
    }
    #[inline]
    pub fn contains_key(&self, id: &ObjId) -> bool {
        self.get(id).is_some()
    }
    pub fn insert(&mut self, id: ObjId, v: T) -> Option<T> {
        let i = id.index();
        if i >= self.0.len() {
            self.0.resize(i + 1, None);
        }
        self.0[i].replace(v)
    }
    pub fn remove(&mut self, id: &ObjId) -> Option<T> {
        self.0.get_mut(id.index()).and_then(Option::take)
    }
    fn iter(&self) -> impl Iterator<Item = (ObjId, &T)> {
        self.0.iter().enumerate().filter_map(|(i, v)| v.as_ref().map(|v| (ObjId(i as u32), v)))
    }
}

impl<T: Copy + PartialEq> PartialEq for IdMap<T> {
    fn eq(&self, o: &Self) -> bool {
        self.iter().eq(o.iter())
    }
}

impl<T: Copy + Eq> Eq for IdMap<T> {}

impl<T: Copy + std::fmt::Debug> std::fmt::Debug for IdMap<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}

/// Run 58 d: the objects whose tile list entry may be out of date ([`World::sync_all_tiles`] looks only at these).
/// An object is marked whenever it is reached mutably through [`World::obj_mut`], whenever its own tile state here
/// changes (listed tile, body list, off the map) and when it is removed; the code that writes objects past
/// `obj_mut` (vehicle drives) marks them itself. A new / cloned / reset list has every object marked, so the first
/// sync after a load or a copy looks at all of them (as before). Not part of the list's value: it compares equal
/// and prints as nothing.
#[derive(canonical::Encode)]
pub struct SyncDirty {
    all: bool,
    bits: Vec<u64>,
    /// Run 68 a: marked by every change of an object's own tile state (listed tile, body list, off the map, removed:
    /// [`SyncDirty::mark`]) but not by a plain write of the object ([`SyncDirty::mark_obj`], [`World::obj_mut`]);
    /// cleared by a full [`World::sync_tile`] of the object.
    side: Vec<u64>,
    /// Run 68 a: per object index, [`sync_key`] of the object at its last full sync when that sync left it listed on
    /// the tile it wants with no rider / walker state; 0 = none. See [`World::sync_tile`].
    keys: Vec<u64>,
}

impl SyncDirty {
    /// A change of `id`'s tile state (and so of what its sync reads).
    #[inline]
    pub fn mark(&mut self, id: ObjId) {
        if self.all {
            return;
        }
        let i = id.index();
        if i / 64 >= self.bits.len() {
            self.bits.resize(i / 64 + 1, 0);
        }
        self.bits[i / 64] |= 1 << (i % 64);
        if i / 64 >= self.side.len() {
            self.side.resize(i / 64 + 1, 0);
        }
        self.side[i / 64] |= 1 << (i % 64);
    }
    /// Run 68 a: a write of the object itself (its tile state here unchanged): marked for the next sync, and its
    /// [`sync_key`] tells whether that sync can be skipped.
    #[inline]
    pub fn mark_obj(&mut self, id: ObjId) {
        if self.all {
            return;
        }
        let i = id.index();
        if i / 64 >= self.bits.len() {
            self.bits.resize(i / 64 + 1, 0);
        }
        self.bits[i / 64] |= 1 << (i % 64);
    }
    /// Run 68 a: the tile state of `id` changed since its last full sync (or everything is marked).
    #[inline]
    fn side_marked(&self, id: ObjId) -> bool {
        let i = id.index();
        self.all || self.side.get(i / 64).is_some_and(|w| w & (1 << (i % 64)) != 0)
    }
    /// Run 68 a: the key of the last full sync of `id` (0: none).
    #[inline]
    fn key(&self, id: ObjId) -> u64 {
        self.keys.get(id.index()).copied().unwrap_or(0)
    }
    /// Run 68 a: after a full sync of `id`: its tile state is in place; `key` (0: none) for the next sync.
    #[inline]
    fn synced(&mut self, id: ObjId, key: u64) {
        let i = id.index();
        if let Some(w) = self.side.get_mut(i / 64) {
            *w &= !(1 << (i % 64));
        }
        if i >= self.keys.len() {
            if key == 0 {
                return;
            }
            self.keys.resize(i + 1, 0);
        }
        self.keys[i] = key;
    }
    /// Marked (or everything marked) since its last sync.
    #[inline]
    pub fn is_marked(&self, id: ObjId) -> bool {
        let i = id.index();
        self.all || self.bits.get(i / 64).is_some_and(|w| w & (1 << (i % 64)) != 0)
    }
    #[inline]
    pub fn unmark(&mut self, id: ObjId) {
        let i = id.index();
        if let Some(w) = self.bits.get_mut(i / 64) {
            *w &= !(1 << (i % 64));
        }
    }
    pub fn mark_all(&mut self) {
        self.all = true;
        self.bits.clear();
    }
}

impl Default for SyncDirty {
    fn default() -> Self {
        SyncDirty { all: true, bits: Vec::new(), side: Vec::new(), keys: Vec::new() }
    }
}

impl Clone for SyncDirty {
    fn clone(&self) -> Self {
        SyncDirty::default()
    }
}

impl PartialEq for SyncDirty {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for SyncDirty {}

impl std::fmt::Debug for SyncDirty {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("..")
    }
}

/// The entity lists by tile (run 62 b): a list that empties stays with its allocation, so a walker stepping
/// between tiles does not free and allocate a list each time. Run 65 a: the tiles with 0 <= x, y < the grid's side
/// (256: every map tile of the shipped cities; run 81 g: it doubles up to [`GRID_MAX`] when a larger city's tile
/// joins, so a Fan large city has no hash-map cliff past 255) are a dense grid indexed by the tile (one cache miss for the list head where the
/// hash map before it cost a probe of its control bytes and its bucket: ~300 tile changes per tick, each a leave and
/// a join); any other key goes to the hash map (`--` keys off the map). Iterated in tile order (x, then y) like the
/// map before ([`TileLists::sorted`]); compares and prints like that map without its empty lists (an empty list and
/// no list read the same everywhere: [`TilePeople::at`], [`TilePeople::tiles`] and the searches skip them).
/// Run 67 b: the grid's lists hold up to [`INLINE`] entities in the grid itself (the bench's lists average 1.5
/// entities at a leave, fewer than 1 % hold more than 4): a leave or join reads one cache line, not the list head
/// and then its allocation.
#[derive(Clone)]
struct TileLists {
    grid: Vec<TileList>,
    /// The grid's side is `1 << shift` (8 = 256 tiles: every Legacy city; more only for a Fan large city).
    shift: u32,
    other: std::collections::HashMap<(i16, i16), Vec<ObjId>, TileHash>,
}

impl Default for TileLists {
    fn default() -> Self {
        TileLists { grid: Vec::new(), shift: GRID_SHIFT, other: Default::default() }
    }
}

/// The entities a [`TileList`] holds in place.
const INLINE: usize = 4;

/// Marks the free slots of [`TileList::Inline`] (no object has this id; a list that would hold it goes to the heap).
const FREE: ObjId = ObjId(u32::MAX);

/// One tile's entity list, head first: up to [`INLINE`] ids in place (the used ones first, then [`FREE`]), more on
/// the heap. A list on the heap stays there (keeping its allocation, as the lists did before).
#[derive(Clone)]
enum TileList {
    Inline([ObjId; INLINE]),
    Heap(Vec<ObjId>),
}

impl Default for TileList {
    fn default() -> Self {
        TileList::Inline([FREE; INLINE])
    }
}

impl TileList {
    #[inline]
    fn as_slice(&self) -> &[ObjId] {
        match self {
            TileList::Inline(a) => &a[..a.iter().position(|&e| e == FREE).unwrap_or(INLINE)],
            TileList::Heap(v) => v,
        }
    }
    /// `insert(0, id)`.
    #[inline]
    fn push_head(&mut self, id: ObjId) {
        if let TileList::Inline(a) = self {
            let n = a.iter().position(|&e| e == FREE).unwrap_or(INLINE);
            if n < INLINE && id != FREE {
                a.copy_within(0..n, 1);
                a[0] = id;
                return;
            }
        }
        self.vec_mut().insert(0, id);
    }
    /// `retain(|&e| e != id)`.
    #[inline]
    fn remove_id(&mut self, id: ObjId) {
        match self {
            TileList::Inline(a) => {
                let mut n = 0;
                for k in 0..INLINE {
                    let e = a[k];
                    if e != id {
                        a[n] = e;
                        n += 1;
                    }
                }
                a[n..].fill(FREE);
            }
            TileList::Heap(v) => v.retain(|&e| e != id),
        }
    }
    /// The list as a vector (moved to the heap first when it is in place).
    fn vec_mut(&mut self) -> &mut Vec<ObjId> {
        if let TileList::Inline(_) = self {
            *self = TileList::Heap(self.as_slice().to_vec());
        }
        match self {
            TileList::Heap(v) => v,
            TileList::Inline(_) => unreachable!(),
        }
    }
}

/// The side of [`TileLists`]' grid to start with: `1 << GRID_SHIFT` = 256 tiles.
const GRID_SHIFT: u32 = 8;
/// The largest side the grid grows to (tiles at or past it go to the hash map).
const GRID_MAX: usize = 4096;

/// Tiles the grid can hold (it grows to them): 0 <= x, y < [`GRID_MAX`].
#[inline]
fn grid_key(k: &(i16, i16)) -> bool {
    (k.0 as u16 as usize | k.1 as u16 as usize) < GRID_MAX
}

/// The hasher of [`TileLists`] (a tile key is 4 bytes: one multiply, no SipHash).
#[derive(Clone, Copy, Default)]
struct TileHash;

impl std::hash::BuildHasher for TileHash {
    type Hasher = TileHasher;
    fn build_hasher(&self) -> TileHasher {
        TileHasher(0)
    }
}

struct TileHasher(u64);

impl std::hash::Hasher for TileHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u64(u64::from(b));
        }
    }
    fn write_i16(&mut self, v: i16) {
        self.write_u64(u64::from(v as u16));
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x517C_C1B7_2722_0A95);
    }
}

impl canonical::Encode for TileLists {
    fn encode(&self, out: &mut canonical::Encoder) {
        self.sorted().encode(out);
    }
}

/// The lists back in tile order, head first, as [`TileLists::sorted`] wrote them. A checkpoint is untrusted: keys
/// must ascend, lists must be non-empty without repeats, and the grid they need is charged before it is made.
impl canonical::Decode for TileLists {
    fn decode(r: &mut canonical::Decoder<'_>) -> Result<Self, canonical::Error> {
        let lists = Vec::<((i16, i16), Vec<ObjId>)>::decode(r)?;
        let side = lists
            .iter()
            .filter(|(k, _)| grid_key(k))
            .map(|(k, _)| (k.0 as u16 | k.1 as u16) as u64 + 1)
            .max()
            .unwrap_or(0)
            .next_power_of_two();
        r.charge(side * side * std::mem::size_of::<TileList>() as u64)?;
        let mut t = TileLists::default();
        for (i, (k, ids)) in lists.iter().enumerate() {
            if ids.is_empty() || (i > 0 && lists[i - 1].0 >= *k) {
                return Err(canonical::Error("Unordered tile lists"));
            }
            for &id in ids.iter().rev() {
                if !t.join_head(*k, id) {
                    return Err(canonical::Error("Repeated tile entry"));
                }
            }
        }
        Ok(t)
    }
}

impl TileLists {
    /// The grid cell of tile `k` when the grid's side covers it.
    #[inline]
    fn grid_index(&self, k: &(i16, i16)) -> Option<usize> {
        let (x, y) = (k.0 as u16 as usize, k.1 as u16 as usize);
        ((x | y) >> self.shift == 0).then_some(y << self.shift | x)
    }
    /// Doubles the grid's side until tile `k` (a [`grid_key`]) fits, moving the lists to their new cells.
    #[cold]
    fn grow(&mut self, k: &(i16, i16)) {
        let old = self.shift;
        let mut shift = old;
        while (k.0 as u16 as usize | k.1 as u16 as usize) >> shift != 0 {
            shift += 1;
        }
        let rows = self.grid.len() >> old;
        let mut grid = Vec::new();
        grid.resize_with(rows << shift, TileList::default);
        for (i, l) in std::mem::take(&mut self.grid).into_iter().enumerate() {
            grid[(i >> old) << shift | (i & ((1 << old) - 1))] = l;
        }
        (self.grid, self.shift) = (grid, shift);
    }
    #[inline]
    fn get(&self, k: &(i16, i16)) -> Option<&[ObjId]> {
        match self.grid_index(k) {
            Some(i) => self.grid.get(i).map(TileList::as_slice),
            None if grid_key(k) => None,
            None => self.other.get(k).map(Vec::as_slice),
        }
    }
    /// The list of `k` as a vector (a grid list in place moves to the heap: for the rare edits, not the moves).
    fn get_mut(&mut self, k: &(i16, i16)) -> Option<&mut Vec<ObjId>> {
        match self.grid_index(k) {
            Some(i) => self.grid.get_mut(i).map(TileList::vec_mut),
            None if grid_key(k) => None,
            None => self.other.get_mut(k),
        }
    }
    /// `get_mut(k)` then `retain(|&e| e != id)` (a leave), the list kept in place.
    #[inline]
    fn remove_id(&mut self, k: &(i16, i16), id: ObjId) {
        match self.grid_index(k) {
            Some(i) => {
                if let Some(l) = self.grid.get_mut(i) {
                    l.remove_id(id);
                }
            }
            None if grid_key(k) => {}
            None => {
                if let Some(v) = self.other.get_mut(k) {
                    v.retain(|&e| e != id);
                }
            }
        }
    }
    /// The list of `k` (made empty when there is none): unless it holds `id`, `id` goes to its head (true).
    #[inline]
    fn join_head(&mut self, k: (i16, i16), id: ObjId) -> bool {
        if self.grid_index(&k).is_none() && grid_key(&k) {
            self.grow(&k);
        }
        match self.grid_index(&k) {
            Some(i) => {
                if i >= self.grid.len() {
                    // whole rows, so a walker going down the map grows it a few times only
                    self.grid.resize_with(((i >> self.shift) + 1) << self.shift, TileList::default);
                }
                let l = &mut self.grid[i];
                if l.as_slice().contains(&id) {
                    return false;
                }
                l.push_head(id);
                true
            }
            None => {
                let v = self.other.entry(k).or_default();
                if v.contains(&id) {
                    return false;
                }
                v.insert(0, id);
                true
            }
        }
    }
    fn remove(&mut self, k: &(i16, i16)) {
        match self.grid_index(k) {
            Some(i) => {
                if let Some(v) = self.grid.get_mut(i) {
                    *v = TileList::default();
                }
            }
            None if grid_key(k) => {}
            None => {
                self.other.remove(k);
            }
        }
    }
    /// The non-empty lists in tile order (x, then y).
    fn sorted(&self) -> Vec<((i16, i16), &[ObjId])> {
        let mut v: Vec<_> = (self.grid.iter().enumerate())
            .map(|(i, l)| (i, l.as_slice()))
            .filter(|(_, l)| !l.is_empty())
            .map(|(i, l)| (((i & ((1 << self.shift) - 1)) as i16, (i >> self.shift) as i16), l))
            .chain(self.other.iter().filter(|(_, l)| !l.is_empty()).map(|(&k, l)| (k, l.as_slice())))
            .collect();
        v.sort_unstable_by_key(|&(k, _)| k);
        v
    }
}

impl PartialEq for TileLists {
    fn eq(&self, o: &Self) -> bool {
        self.sorted() == o.sorted()
    }
}

impl Eq for TileLists {}

impl std::fmt::Debug for TileLists {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_map().entries(self.sorted()).finish()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct TilePeople {
    tiles: TileLists,
    at: IdMap<(i16, i16)>,
    /// Tile `+0x24`: the bodies of the people killed there (head first).
    bodies: BTreeMap<(i16, i16), Vec<ObjId>>,
    body_at: IdMap<(i16, i16)>,
    /// Entities taken off the map by `Entity_unlink_from_map` 0x712810 (riders while in a car): no tile list until
    /// they are placed again ([`World::place_on_map`]). Not saved: after a load every entity is on its tile again,
    /// as `Entity_load` 0x7126D0 attaches riders too.
    /// Run 65 a: a bit set (every tile sync asks it; the `BTreeSet` it was held up to ~700 riders: a tree walk).
    off: super::IdSet,
    /// Of `off`: the ones unlinked by [`World::unlink_until_moved`], with the tile they left.
    off_walk: BTreeMap<ObjId, (i16, i16)>,
    /// Join stamps (run 34 AC): every insertion at a list head takes the next stamp, so each tile's list, head first,
    /// is in falling stamp order. The type-7 puffs of `game.chunk19.t07` (not world objects, `sim::puffs`) join their
    /// tile's list too (`Tile_impact_puff` 0x6201F0 slot `+0x30`; `Type07_load` 0x43E200 through `Entity_load` after
    /// the objects); their stamps (`puffs`, index for index with `t07`) let the street view put them in the list.
    stamp: u64,
    stamps: IdMap<u64>,
    puffs: Vec<u64>,
    /// Run 50 f6: the join stamps of the tile subs made in play (`Tile_add_rubble` 0x529140 attaches each pile at
    /// the head of its tile's list, `Tile_add_entity` 0x61EEA0), head first: the first entries of the tile's
    /// `TileBase::subs`. Not saved: a load reads the subs first, so they are at the tails again.
    subs: BTreeMap<(i16, i16), Vec<u64>>,
    /// Run 44 n: the entity lists that go on into a body list ([`TilePeople::relink_stale`]): (entity tile, the
    /// body that links them, its body tile).
    stale: Vec<((i16, i16), ObjId, (i16, i16))>,
    /// Run 55 c: riders loaded in a car, with the tile of their load entry ([`TilePeople::leave_stale_rider`]).
    stale_riders: IdMap<(i16, i16)>,
    /// A stale entry can cut its original furniture tail only on the first new head
    /// insertion (0x61EEA0). Later moves replace the shared link behind the same prefix.
    pending_stale_cut: super::IdSet,
    /// A stale entry (see `stale_riders`) that joined another list head took its link `+0x14` with it: the old
    /// list ended at the entry, so the tile subs behind it (the ones read with the city and the ones made in play
    /// before its join) are no longer reachable from that tile. (tile, the entry's join stamp there), waiting for
    /// [`TilePeople::take_sub_cuts`].
    sub_cuts: Vec<((i16, i16), u64)>,
    /// Run 55 c: (tile, entry, tile): the first tile's list goes on after the entry with the second tile's list
    /// after it ([`TilePeople::refresh_mirrors`]).
    mirrors: Vec<((i16, i16), ObjId, (i16, i16))>,
    /// Run 68 h: the bird flocks' followers (the marker objects of a class-6 "Junction", `tick::birds::markers`; not
    /// world objects): (flock, follower number) -> (the tile whose list holds it, its join stamp). Each is an entity
    /// of its own on the tile lists of the original (`Junction_load` 0x624980 attaches them after the leader; the
    /// flight 0x624CE0 and `Bird_respawn` 0x624550 move them between lists). Only the street view reads them (by
    /// stamp among the tile's list, as the puffs); the sim's tile scans see the world objects only.
    birds: BTreeMap<(ObjId, u8), ((i16, i16), u64)>,
    /// Run 82 r: the number of [`TilePeople::birds`] entries per tile (so [`TilePeople::birds_at`] skips a tile
    /// without one: the week's tile clean-up asked every tile of a Huge city).
    bird_tiles: std::collections::BTreeMap<(i16, i16), u32>,
    /// Run 68 h: the join stamps of the effect entities of `sim::map_markers` (game list `+0x84`, class 4): each
    /// joins the head of its tile's list when it is made (and in load order after the objects and puffs); index for
    /// index with `World::map_markers.effects` while those are only appended / removed through
    /// [`TilePeople::add_effect`] / [`TilePeople::retain_effects`].
    effects: Vec<u64>,
    /// Run 58 d: [`SyncDirty`].
    pub dirty: SyncDirty,
}

impl TilePeople {
    /// For measurements (`GX_WEEK_COUNTS`): the sizes of the off-map sets (`off`, `off_walk`, `stale_riders`).
    pub fn off_sizes(&self) -> (usize, usize, usize) {
        (self.off.len(), self.off_walk.len(), self.stale_riders.iter().count())
    }

    /// Run 69 f: asks the CPU for the grid cell of tile (x, y) (a leave / join reads it). A hint only.
    #[inline]
    pub fn prefetch_cell(&self, x: i16, y: i16) {
        if let Some(c) = self.tiles.grid_index(&(x, y)).and_then(|i| self.tiles.grid.get(i)) {
            crate::tick::people::prefetch(c);
        }
    }

    /// The entities on tile (x, y), head first.
    pub fn at(&self, x: i16, y: i16) -> &[ObjId] {
        self.tiles.get(&(x, y)).unwrap_or(&[])
    }

    /// Every non-empty tile list, by tile (x, y), each head first.
    pub fn tiles(&self) -> impl Iterator<Item = ((i16, i16), &[ObjId])> {
        self.tiles.sorted().into_iter()
    }

    /// The tile an entity is listed on.
    pub fn tile_of(&self, id: ObjId) -> Option<(i16, i16)> {
        self.at.get(&id).copied()
    }

    /// Tile slot `+0x30` (0x61EEA0): at the head unless already listed. Returns false when it was listed.
    pub fn join(&mut self, id: ObjId, x: i16, y: i16) -> bool {
        self.dirty.mark(id);
        if !self.tiles.join_head((x, y), id) {
            // listed here already: off its position ([`TilePeople::join_off_pos`]) it still leaves the tile of its
            // position, and this tile becomes the one it leaves next
            if let Some(old) = self.at.insert(id, (x, y)) {
                if old != (x, y) {
                    self.unlink(old, id);
                }
            }
            return false;
        }
        let old_stamp = self.stamps.get(&id).copied();
        self.stamp += 1;
        self.stamps.insert(id, self.stamp);
        if let Some(old) = self.at.insert(id, (x, y)) {
            if old != (x, y) {
                self.tiles.remove_id(&old, id);
            }
        }
        // run 55 c: a stale rider's entry ([`TilePeople::leave_stale_rider`]) shares his link `+0x14`: the head
        // insertion here points it at this list's old head, so the old list goes on with this one after him
        // (emulator, Scene1 week 4 `w3m` tick 7970: tile (110, 49) reads the list of (109, 51) after him)
        if let Some(&t) = self.stale_riders.get(&id) {
            if t != (x, y) {
                if self.tiles.get(&t).is_some_and(|v| v.contains(&id)) && self.pending_stale_cut.remove(&id) {
                    self.sub_cuts.push((t, old_stamp.unwrap_or(0)));
                }
                self.mirrors.retain(|m| m.1 != id);
                self.mirrors.push((t, id, (x, y)));
            }
        }
        self.refresh_mirrors();
        true
    }

    /// Run 55 c: the lists that go on with another list after a shared entry (`mirrors`: (list, entry, the list
    /// whose tail it follows)) are brought up to date. A mirror ends when the entry leaves either list.
    fn refresh_mirrors(&mut self) {
        if self.mirrors.is_empty() {
            return;
        }
        let mut keep = Vec::new();
        for (a, id, b) in std::mem::take(&mut self.mirrors) {
            let tail = match self.tiles.get(&b).and_then(|v| v.iter().position(|&e| e == id).map(|j| v[j + 1..].to_vec())) {
                Some(t) => t,
                None => continue,
            };
            let Some(v) = self.tiles.get_mut(&a) else { continue };
            let Some(i) = v.iter().position(|&e| e == id) else { continue };
            v.truncate(i + 1);
            v.extend(tail);
            keep.push((a, id, b));
        }
        self.mirrors = keep;
    }

    /// Run 40 a: an entity listed on tile `listed` while its position is on tile `pos` (`Entity_copy` 0x7128B0
    /// calls the new object's vt `+4` before it copies the position: a new detective's `Detective_set_pos`
    /// 0x74A5B0 joins the tile of a street spot, then the source's position is written over it without a move).
    /// The tile it leaves later is the one of its position (`Entity_set_pos` 0x7125C0 leaves the tile at the
    /// stored position), so the entry on `listed` stays there (emulator, sadasd.01 tick 10650: detective 0x11C8
    /// at (155, 50) is seen from tile (154, 50)).
    pub fn join_off_pos(&mut self, id: ObjId, listed: (i16, i16), pos: (i16, i16)) {
        self.dirty.mark(id);
        self.leave(id);
        self.join(id, listed.0, listed.1);
        self.at.insert(id, pos);
        // run 57 d: the entry left on `listed` is his own link `+0x14`, as a stale rider's (run 55 c): when he joins
        // another list at its head, `listed` goes on with that list after him (newcity seed 4 week 9 tick 5518:
        // policeman 0x1175, listed on (94, 110) at (95, 111), walked on to (97, 114); the look of gangster 0x169A
        // at (94, 110) met 0x1175 and then 0x169A, 0x1604, 0x11CB of (97, 114): one more add to his 2-bit seen
        // count, so the original found an enemy)
        if listed != pos {
            self.stale_riders.insert(id, listed);
            self.pending_stale_cut.insert(id);
        }
    }

    /// The join stamp of a listed entity (larger = nearer the head of its tile's list).
    pub fn stamp_of(&self, id: ObjId) -> Option<u64> {
        self.at.contains_key(&id).then(|| self.stamps.get(&id).copied()).flatten()
    }

    /// The join stamp of puff `i` of `game.chunk19.t07` (`None` when the puffs were changed without
    /// [`TilePeople::add_puff`]).
    pub fn puff_stamp(&self, i: usize) -> Option<u64> {
        self.puffs.get(i).copied()
    }

    /// A new tile sub (inserted at the head of tile (x, y)'s `TileBase::subs`) joins the head of the tile's list.
    pub fn add_sub(&mut self, x: i16, y: i16) {
        self.stamp += 1;
        self.subs.entry((x, y)).or_default().insert(0, self.stamp);
    }

    /// The join stamp of sub `j` of tile (x, y) (`n` subs on the tile) when it was made in play ([`Self::add_sub`]);
    /// `None` for the subs read with the city (the tail of the list) or when the tile's subs were replaced since.
    pub fn sub_stamp(&self, x: i16, y: i16, j: usize, n: usize) -> Option<u64> {
        self.subs.get(&(x, y)).filter(|v| v.len() <= n).and_then(|v| v.get(j).copied())
    }

    /// The tile subs cut off by stale entries that joined another list ([`TilePeople::sub_cuts`]): for each tile the
    /// number of its first `TileBase::subs` that stay, the in-play ones made after the entry's join (the list head
    /// side); every other sub of the tile (read with the city, or older than the entry) is behind the entry and
    /// leaves with the cut. The caller truncates the tile's subs to that count.
    pub fn has_sub_cuts(&self) -> bool {
        !self.sub_cuts.is_empty()
    }

    pub fn take_sub_cuts(&mut self) -> Vec<((i16, i16), usize)> {
        let cuts = std::mem::take(&mut self.sub_cuts);
        cuts.into_iter()
            .map(|(t, stamp)| {
                let kept = match self.subs.get_mut(&t) {
                    Some(v) => {
                        let n = v.iter().take_while(|&&s| s > stamp).count();
                        v.truncate(n);
                        n
                    }
                    None => 0,
                };
                (t, kept)
            })
            .collect()
    }

    /// The subs of tile (x, y) kept by `keep` (index for index with `TileBase::subs` before its `retain`): their
    /// in-play join stamps stay with them.
    pub fn retain_subs(&mut self, x: i16, y: i16, keep: &[bool]) {
        if let Some(v) = self.subs.get_mut(&(x, y)) {
            let mut i = 0;
            v.retain(|_| {
                i += 1;
                keep.get(i - 1).copied().unwrap_or(true)
            });
        }
    }

    /// The tiles with subs made in play.
    pub fn sub_tiles(&self) -> impl Iterator<Item = (i16, i16)> + '_ {
        self.subs.keys().copied()
    }

    /// A new puff (appended to `t07`) joins the head of its tile's list.
    pub fn add_puff(&mut self) {
        self.stamp += 1;
        self.puffs.push(self.stamp);
    }

    /// The puffs kept by `keep` (index for index with `t07` before its `retain`).
    pub fn retain_puffs(&mut self, keep: &[bool]) {
        if keep.len() == self.puffs.len() {
            let mut i = 0;
            self.puffs.retain(|_| {
                i += 1;
                keep[i - 1]
            });
        } else {
            self.puffs.clear();
        }
    }

    /// Every puff gone (`World_cleanup_week`).
    pub fn clear_puffs(&mut self) {
        self.puffs.clear();
    }

    /// Run 68 h: follower `k` of flock `id` joins the head of tile (x, y)'s list (slot `+0x30`, 0x61EEA0: nothing
    /// when it is listed there already).
    pub fn bird_join(&mut self, id: ObjId, k: u8, x: i16, y: i16) {
        if self.birds.get(&(id, k)).is_some_and(|e| e.0 == (x, y)) {
            return;
        }
        self.stamp += 1;
        if let Some((old, _)) = self.birds.insert((id, k), ((x, y), self.stamp)) {
            self.bird_tile_dec(old);
        }
        *self.bird_tiles.entry((x, y)).or_insert(0) += 1;
    }

    /// Run 68 h: follower `k` of flock `id` leaves its tile's list (slot `+0x34`).
    pub fn bird_leave(&mut self, id: ObjId, k: u8) {
        if let Some((old, _)) = self.birds.remove(&(id, k)) {
            self.bird_tile_dec(old);
        }
    }

    fn bird_tile_dec(&mut self, t: (i16, i16)) {
        if let Some(n) = self.bird_tiles.get_mut(&t) {
            *n -= 1;
            if *n == 0 {
                self.bird_tiles.remove(&t);
            }
        }
    }

    /// Run 82 r: the bird followers listed on tile `at` (flock, follower number), in [`TilePeople::bird_entries`]'
    /// order.
    pub fn birds_at(&self, at: (i16, i16)) -> Vec<(ObjId, u8)> {
        if !self.bird_tiles.contains_key(&at) {
            return Vec::new();
        }
        self.birds.iter().filter(|e| e.1 .0 == at).map(|e| *e.0).collect()
    }

    /// Run 68 h: every listed bird follower: ((flock, follower number), (tile, join stamp)).
    pub fn bird_entries(&self) -> impl Iterator<Item = ((ObjId, u8), ((i16, i16), u64))> + '_ {
        self.birds.iter().map(|(&k, &v)| (k, v))
    }

    /// Run 68 h: a new effect entity (appended to `map_markers.effects`) joins the head of its tile's list.
    pub fn add_effect(&mut self) {
        self.stamp += 1;
        self.effects.push(self.stamp);
    }

    /// Run 68 h: the effects kept by `keep` (index for index with `map_markers.effects` before its `retain`); a
    /// count that does not match drops every stamp (the street view then falls back to the vec order).
    pub fn retain_effects(&mut self, keep: &[bool]) {
        if keep.len() == self.effects.len() {
            let mut i = 0;
            self.effects.retain(|_| {
                i += 1;
                keep[i - 1]
            });
        } else {
            self.effects.clear();
        }
    }

    /// Run 68 h: the join stamps of the effects, index for index with `map_markers.effects` (`None` when the counts
    /// differ: effects changed past [`TilePeople::add_effect`]).
    pub fn effect_stamps(&self, n: usize) -> Option<&[u64]> {
        (self.effects.len() == n).then_some(self.effects.as_slice())
    }

    /// The bodies on tile (x, y) (tile `+0x24`), head first.
    pub fn bodies_at(&self, x: i16, y: i16) -> &[ObjId] {
        self.bodies.get(&(x, y)).map_or(&[], |v| v.as_slice())
    }

    /// The tile whose body list holds `id`.
    pub fn body_tile(&self, id: ObjId) -> Option<(i16, i16)> {
        self.body_at.get(&id).copied()
    }

    /// Tile slot `+0x38` (0x61F1B0): `id` at the head of the body list unless listed there. Returns whether it was
    /// added.
    pub fn add_body(&mut self, id: ObjId, x: i16, y: i16) -> bool {
        self.dirty.mark(id);
        let v = self.bodies.entry((x, y)).or_default();
        if v.contains(&id) {
            return false;
        }
        v.insert(0, id);
        self.body_at.insert(id, (x, y));
        true
    }

    /// 0x61F200 (`Tile_remove_body`): unlink `id` from the body list of its tile. Run 44 n: an entity list that goes
    /// on into that body list behind a stale body ([`TilePeople::relink_stale`]) shares the links, so a body behind
    /// the stale one leaves it too (its predecessor's link is rewritten). The stale body itself removed (run 49 b4,
    /// decompile of 0x61F200): its link `+0x14` is set to 0, so the list that holds him ends with him (the body
    /// chain behind him is cut off there too).
    pub fn remove_body(&mut self, id: ObjId) {
        self.dirty.mark(id);
        if let Some(&bt) = self.body_at.get(&id) {
            let after = |v: &[ObjId], s: ObjId| match (v.iter().position(|&e| e == s), v.iter().position(|&e| e == id)) {
                (Some(a), Some(b)) => b > a,
                _ => false,
            };
            let bodies = self.bodies.get(&bt).cloned().unwrap_or_default();
            let mut keep = Vec::new();
            for (t, s, b) in std::mem::take(&mut self.stale) {
                if b != bt || s == id {
                    if b != bt {
                        keep.push((t, s, b));
                    } else if let Some(v) = self.tiles.get_mut(&t) {
                        // 0x61F200 clears the removed body's own link +0x14
                        if let Some(i) = v.iter().position(|&e| e == s) {
                            v.truncate(i + 1);
                        }
                    }
                    continue;
                }
                if after(&bodies, s) {
                    if let Some(v) = self.tiles.get_mut(&t) {
                        if let Some(i) = v.iter().position(|&e| e == s) {
                            if let Some(j) = v[i + 1..].iter().position(|&e| e == id) {
                                v.remove(i + 1 + j);
                            }
                        }
                    }
                }
                keep.push((t, s, b));
            }
            self.stale = keep;
        }
        if let Some(t) = self.body_at.remove(&id) {
            if let Some(v) = self.bodies.get_mut(&t) {
                v.retain(|&e| e != id);
                if v.is_empty() {
                    self.bodies.remove(&t);
                }
            }
        }
    }

    /// Run 43 n: both lists of a tile link their entities through the same field (`+0x14`). An entity listed off its
    /// position ([`TilePeople::join_off_pos`]) that is killed is not unlinked from the list that holds it (slot
    /// `+0x34` walks the list of its position's tile), and the head insertion into the body list (slot `+0x38`)
    /// overwrites its link with the body list's old head: the list that holds it goes on with that body list after
    /// it, and the entries that followed it there are cut off (still "listed" for their own unlink and join, which
    /// find nothing). Emulator, hum2 week 5 tick 4202: promoted detective 0x11C3 (listed on (55, 93), position on
    /// (59, 93)) shot dead; (55, 93) then reads 0x14E4, 0x11C3, 0x11C2, 0x161B (the bodies of (59, 93)) and the
    /// lieutenant 0x1619 behind him is gone from it until he moves (seen by `Gangster_fight_officers` at tick
    /// 20846). Run 44 n: a body unlinked later from behind him ([`TilePeople::remove_body`]) leaves the shared tail
    /// too; new bodies go in at the body list's head, before him, and do not reach it. Run 49 b4 (code-read): his own
    /// removal from the body list (0x61F200) clears his link, which ends that list at him
    /// ([`TilePeople::remove_body`]); the emptying of the body list ([`TilePeople::take_bodies`], 0x61F290: pops the
    /// head through `+0x14` and writes no body's `+0x14`) keeps the tail as it was.
    /// `old_bodies` = the body list before the insertion, head first; `body_tile` = the tile of that body list.
    pub fn relink_stale(&mut self, id: ObjId, old_bodies: &[ObjId], body_tile: (i16, i16)) {
        // Every list reaching this entity shares the same next link, not just the first tile found.
        let tiles: Vec<_> = self.tiles.sorted().into_iter().filter(|(_, v)| v.contains(&id)).map(|(t, _)| t).collect();
        for t in tiles {
            let v = self.tiles.get_mut(&t).unwrap();
            let i = v.iter().position(|&e| e == id).unwrap();
            v.truncate(i + 1);
            v.extend_from_slice(old_bodies);
            self.stale.push((t, id, body_tile));
            // The tile subs behind him in every aliased list are cut off too.
            self.sub_cuts.push((t, self.stamps.get(&id).copied().unwrap_or(0)));
        }
    }

    /// `--fix-bug GX11`: a killed entity listed off his position leaves the list that holds him (as slot `+0x34`
    /// would on the right tile), before he joins the body list.
    pub fn leave_listed(&mut self, id: ObjId) {
        let tiles: Vec<(i16, i16)> = self.tiles.sorted().into_iter().filter(|(_, v)| v.contains(&id)).map(|(k, _)| k).collect();
        for t in tiles {
            let v = self.tiles.get_mut(&t).unwrap();
            v.retain(|&e| e != id);
            if v.is_empty() {
                self.tiles.remove(&t);
            }
        }
    }

    /// Slot `+0x34` of tile `t` on a stale entry: `id` is on `t`'s list while the port counts him on another tile
    /// (or none). The original unlinks him from the list it is given, so only this entry goes; the unlink also
    /// zeroes his link `+0x14`, so a list of his own tile that holds him now ends at him. False (nothing done) when
    /// `t` is the tile he is counted on.
    pub fn drop_stale_entry(&mut self, id: ObjId, t: (i16, i16)) -> bool {
        let own = self.at.get(&id).copied();
        if own == Some(t) || !self.tiles.get(&t).is_some_and(|v| v.contains(&id)) {
            return false;
        }
        self.dirty.mark(id);
        self.tiles.remove_id(&t, id);
        self.mirrors.retain(|m| m.1 != id);
        if let Some((tile, v)) = own.and_then(|o| self.tiles.get_mut(&o).map(|v| (o, v))) {
            if let Some(i) = v.iter().position(|&e| e == id) {
                v.truncate(i + 1);
                // 0x61EEF0 clears the same next link for people and street furniture.
                self.sub_cuts.push((tile, self.stamps.get(&id).copied().unwrap_or(0)));
            }
        }
        self.refresh_mirrors();
        true
    }

    /// Tile slot `+0x3C` (0x61F290): empties the body list of (x, y), head first (the caller puts every body that
    /// is not of type 0x1E into game list `+0x24`).
    pub fn take_bodies(&mut self, x: i16, y: i16) -> Vec<ObjId> {
        let v = self.bodies.remove(&(x, y)).unwrap_or_default();
        self.stale.retain(|&(_, _, b)| b != (x, y));
        for id in &v {
            self.body_at.remove(id);
            self.dirty.mark(*id);
        }
        v
    }

    /// Run 55 c: a rider listed by the load ([`World::build_tile_people`]): the car moves him by plain writes, so he
    /// stays in the list of his load tile while his position goes elsewhere; nothing unlinks that entry (slot
    /// `+0x34` of `Entity_set_pos` / 0x712810 walks the list of his position's tile). He counts as off the map
    /// until he is placed again ([`World::place_on_map`] at the car door), and the entry stays behind.
    pub fn leave_stale_rider(&mut self, id: ObjId) {
        self.dirty.mark(id);
        if let Some(t) = self.at.get(&id).copied() {
            self.off.insert(id);
            self.stale_riders.insert(id, t);
            self.pending_stale_cut.insert(id);
        }
    }

    /// [`TilePeople::leave_stale_rider`] each tick ([`World::sync_tile`]): a leave (slot `+0x34` on the tile of
    /// his position) finds the entry only while his position is on the tile that holds it. False when `id` is no
    /// such rider (any more).
    fn sync_stale_rider(&mut self, id: ObjId, pos: Option<(i16, i16)>) -> bool {
        let Some(&t) = self.stale_riders.get(&id) else { return false };
        if !self.tiles.get(&t).is_some_and(|v| v.contains(&id)) {
            self.stale_riders.remove(&id);
            self.pending_stale_cut.remove(&id);
            return false;
        }
        if !self.off.contains(&id) {
            return false;
        }
        if pos == Some(t) {
            self.at.insert(id, t);
        } else {
            self.at.remove(&id);
        }
        true
    }

    /// Whether `id` was taken off the map (0x712810) and not placed again.
    pub fn is_off_map(&self, id: ObjId) -> bool {
        self.off.contains(&id)
    }

    /// Tile slot `+0x34` (0x61EEF0) on the tile the entity is listed on.
    pub fn leave(&mut self, id: ObjId) {
        self.dirty.mark(id);
        if let Some(t) = self.at.remove(&id) {
            self.unlink(t, id);
        }
    }

    /// 0x61EEF0 clears the removed entity's own link at +0x14. A stale list sharing that
    /// link now ends at the entity, even when it immediately rejoins that same list.
    fn unlink(&mut self, t: (i16, i16), id: ObjId) {
        if let Some(&stale) = self.stale_riders.get(&id) {
            if stale != t && self.at(t.0, t.1).contains(&id) {
                if let Some(list) = self.tiles.get_mut(&stale) {
                    if let Some(i) = list.iter().position(|&entry| entry == id) {
                        list.truncate(i + 1);
                    }
                }
            }
        }
        self.tiles.remove_id(&t, id);
        self.refresh_mirrors();
    }
}

impl World {
    /// `Map_tile_at` 0x664D50's bounds: 0 ≤ x < blocks_w·5, 0 ≤ y < blocks_h·5.
    pub fn tile_exists(&self, x: i16, y: i16) -> bool {
        let (w, h) = (self.game.city.blocks_w as i32 * 5, self.game.city.blocks_h as i32 * 5);
        x >= 0 && y >= 0 && i32::from(x) < w && i32::from(y) < h
    }

    /// The tile an object belongs on: its entity position when that is on the map, for every entity class but
    /// the actors (0x0F) — the rule of `Entity_load` 0x7126D0 — and not for removed objects or bodies (tile
    /// `+0x24`). A killed person (life state 2) never joins a tile; one listed after a load stays where it is.
    fn wanted_tile(&self, id: ObjId) -> Option<(i16, i16)> {
        if self.is_removed(id) || self.tile_people.body_tile(id).is_some() || self.tile_people.is_off_map(id) {
            return None;
        }
        let o = self.obj(id);
        match o.data.life_state() {
            Some(2) => return self.tile_people.tile_of(id),
            // run 36 A4: a retired person (life state 3: Entity vt +8 0x7127B0 takes him off his tile,
            // `actions::retire`) stays off the map; the promoted hood of `Gangster_die` 0x4C7700 was put back on his
            // tile here and seen by `Order_rivals_check` 0x4DD1B0 (busy week Week 25.011 tick 9780; emulator tile list
            // (176, 132) from tick 5228 on holds only the new 0x1C copy)
            Some(3) => return None,
            _ => {}
        }
        // `load_tile` on the object in hand
        let e = o.data.entity()?;
        if e.kind == 0x0F {
            return None;
        }
        let (x, y) = (e.pos.x, e.pos.y);
        self.tile_exists(x, y).then_some((x, y))
    }

    /// `Entity_load`'s rule: the entity position when it is on the map, not for actors (0x0F).
    fn load_tile(&self, id: ObjId) -> Option<(i16, i16)> {
        let e = self.obj(id).data.entity()?;
        if e.kind == 0x0F {
            return None;
        }
        let (x, y) = (e.pos.x, e.pos.y);
        self.tile_exists(x, y).then_some((x, y))
    }

    /// The saved part of tile (x, y) (`Map_tile_at`; `None` off the map).
    pub fn tile_base_mut(&mut self, x: i16, y: i16) -> Option<&mut formats::save::city::TileBase> {
        if !self.tile_exists(x, y) {
            return None;
        }
        let c = &mut self.game.city;
        let bw = c.blocks_w as usize;
        let (x, y) = (x as usize, y as usize);
        c.blocks.get_mut((y / 5) * bw + x / 5)?.tiles.get_mut((y % 5) * 5 + x % 5).map(|t| &mut t.base)
    }

    /// A person killed on his tile (`Hood_tick` / `Civilian_behave` / `Person11_tick` / `Person13_tick` die goal):
    /// slot `+0x2C(+0x28() | 2)` ([`World::or_hot_spot`]: the tile's flag byte `+0x08` |= 2 and the block's trouble
    /// `+0x76`; a linked building part forwards the set to its anchor, 0x6B79E0), off the tile's entity list (slot
    /// `+0x34`) onto its body list (slot `+0x38`, not forwarded). (x, y) = his tile now. Nothing off the map.
    pub fn lay_body(&mut self, id: ObjId, x: i16, y: i16) {
        if self.tile_base_mut(x, y).is_none() {
            return;
        }
        self.or_hot_spot(x, y, 2);
        lay_body_lists(&mut self.tile_people, id, x, y, FIX_GX11.load(std::sync::atomic::Ordering::Relaxed));
        self.apply_sub_cuts();
    }

    /// `Entity_unlink_from_map` 0x712810: when the entity's position is on the map, it leaves the tile's entity
    /// list (slot `+0x34`) and the body list (0x61F200), and stays off the map ([`TilePeople::is_off_map`]) until
    /// [`World::place_on_map`]. Off the map nothing happens.
    pub fn unlink_from_map(&mut self, id: ObjId) {
        let Some(e) = self.obj(id).data.entity() else { return };
        let (x, y) = (e.pos.x, e.pos.y);
        if !self.tile_exists(x, y) {
            return;
        }
        self.tile_people.leave(id);
        self.tile_people.remove_body(id);
        self.tile_people.off.insert(id);
        self.tile_people.dirty.mark(id);
    }

    /// [`World::unlink_from_map`] for someone who keeps walking (the people for hire after `released`): the
    /// people's inlined moves leave the old tile and join the new one whenever the tile changes, so he is back
    /// on the map as soon as he stands on another tile than the one he was unlinked on (riders, whose position
    /// follows the car by a plain write, stay off until [`World::place_on_map`]). Run 50 b2: walks and flights
    /// (inlined tile change) and `Entity_set_pos` (vt `+4`, [`World::place_on_map`]) both list him again.
    /// Run 50 b3: someone already taken off the map by a plain [`World::unlink_from_map`] (a rider: boarding unlinks
    /// him, 0x712810, and the car moves him by plain writes) stays plainly off: the release's 0x712810 finds him on
    /// no list, and only his own walk ([`World::walk_onto_tile`]) or `Entity_set_pos` ([`World::place_on_map`],
    /// getting out at the door) lists him again, never the car's writes (was: listed at the first tile change).
    pub fn unlink_until_moved(&mut self, id: ObjId) {
        let Some(e) = self.obj(id).data.entity() else { return };
        let (x, y) = (e.pos.x, e.pos.y);
        if !self.tile_exists(x, y) {
            return;
        }
        if self.tile_people.off.contains(&id) && !self.tile_people.off_walk.contains_key(&id) {
            return;
        }
        self.unlink_from_map(id);
        self.tile_people.off_walk.insert(id, (x, y));
        self.tile_people.dirty.mark(id);
    }

    /// The people's inlined tile change (slot `+0x34` of the old tile, slot `+0x30` of the new one; walk 0x5D6A64
    /// and flee moves): it lists the mover on the new tile even when he was taken off the map, so a rider who
    /// walks on after his car goal was dropped without the door (a flight started in the car) is back on the map at
    /// his first tile change (run 39 E: busy week Week 25.011 tick 20412, gangster 0x13B2 fleeing from car 0x1E6F;
    /// emulator tile lists). The join itself happens when the person is stored ([`World::sync_tile`]).
    pub fn walk_onto_tile(&mut self, id: ObjId) {
        self.tile_people.dirty.mark(id);
        self.tile_people.off.remove(&id);
        self.tile_people.off_walk.remove(&id);
    }

    /// The tile part of `Entity_set_pos` 0x7125C0 (virtual `+4`; the caller stores the new position first): slot
    /// `+0x34` of the old tile (unlink), then slot `+0x30` of the tile of the stored position, so the entity ends
    /// up at the **head** of that list even when it was listed there already (run 30 C: the residents' weekly
    /// moves, `tests/run30_tile_lists.rs`). An entity taken off the map ([`World::unlink_from_map`], the people
    /// cleanup [`World::unlist_until_moved`]) is listed again.
    pub fn place_on_map(&mut self, id: ObjId) {
        self.tile_people.dirty.mark(id);
        self.tile_people.off.remove(&id);
        self.tile_people.off_walk.remove(&id);
        let want = self.wanted_tile(id);
        self.tile_people.leave(id);
        if let Some((x, y)) = want {
            self.tile_people.join(id, x, y);
            self.apply_sub_cuts();
        }
    }

    /// Run 68 h: the flight's inlined tile change of a bird (`Bird_tick` 0x624CE0; leader = `None`, else follower
    /// number `k`): when its new tile (`to`, the position written) is another than the one it left (`from`), slot
    /// `+0x34` of the old tile, then slot `+0x30` of the new one (nothing off the map). The leader goes through
    /// [`World::walk_onto_tile`] + [`World::sync_tile`] (a leader taken off its tile by the people cleanup is listed
    /// again at its next tile change, as a walker).
    pub fn bird_moved(&mut self, id: ObjId, k: Option<u8>, from: (i16, i16), to: (i16, i16)) {
        if from == to {
            return;
        }
        match k {
            None => {
                self.walk_onto_tile(id);
                self.sync_tile(id);
            }
            Some(k) => {
                self.tile_people.bird_leave(id, k);
                if self.tile_exists(to.0, to.1) {
                    self.tile_people.bird_join(id, k, to.0, to.1);
                }
            }
        }
    }

    /// Run 68 h: `Entity_set_pos` 0x7125C0 of a bird (`Bird_respawn` / `Junction_week` 0x624550; leader = `None`,
    /// else follower number `k`) at its stored position `to`: it leaves its tile and joins the head of the new one
    /// (even the same tile).
    pub fn bird_placed(&mut self, id: ObjId, k: Option<u8>, to: (i16, i16)) {
        match k {
            None => self.place_on_map(id),
            Some(k) => {
                self.tile_people.bird_leave(id, k);
                if self.tile_exists(to.0, to.1) {
                    self.tile_people.bird_join(id, k, to.0, to.1);
                }
            }
        }
    }

    /// Run 68 h: the followers of flock `id` join their tiles in load order (`Junction_load` 0x624980, right after
    /// the leader's `Entity_load`; each on its own position's tile when that is on the map).
    fn join_bird_followers(&self, t: &mut TilePeople, id: ObjId) {
        let super::ObjData::Junction(j) = &self.obj(id).data else { return };
        for (k, m) in crate::tick::run::birds::markers(j).into_iter().enumerate() {
            let (x, y) = (m.base.pos.x, m.base.pos.y);
            if self.tile_exists(x, y) {
                t.bird_join(id, k as u8, x, y);
            }
        }
    }

    /// Off its tile's list until it is placed again or changes tile: the people cleanup 0x61FD20 unlinks the
    /// entities (slot `+0x34`) and nothing puts them back; the next `Entity_set_pos` ([`World::place_on_map`]) or
    /// tile-changing move of the people's tick ([`World::sync_tile`]) lists them again. Run 30 C: the weekly
    /// cleanup of every street tile (`Block_tiles_week` 0x557A40, kinds 0 / 12 / 13) leaves the people standing
    /// there unlisted (`tests/run30_tile_lists.rs`).
    pub fn unlist_until_moved(&mut self, id: ObjId) {
        self.tile_people.leave(id);
        if let Some(t) = self.load_tile(id) {
            self.tile_people.off.insert(id);
            self.tile_people.off_walk.insert(id, t);
            self.tile_people.dirty.mark(id);
        }
    }

    /// The lists right after a load: every entity in load order ([`World::load_order`]) joins its tile; then
    /// each object of game list `+0x24` (chunk 15: bodies, effects …) is taken off the map again, as the loaders
    /// do right after appending it (`Entity_unlink_from_map` at 0x65C45B saved games / 0x4547A3 scenarios).
    /// Run 50 e2: `Civilian_load` 0x5D20C0 (the base load of every person class but the gang boss 0x1E) ends with
    /// a killed person (life state 2) leaving his tile's list (slot `+0x34`) for its body list (slot `+0x38`), right
    /// after his `Entity_load` put him there (emulator: hum2_w7m, the killed lieutenant 0x1455 still in his gang's
    /// `+0xFC` list is unlinked at load by the call returning to 0x5D231D; before, the port kept him listed and
    /// `Gang_strength_near` counted him at tick 288).
    pub fn build_tile_people(&mut self) {
        let mut t = TilePeople::default();
        let fix = FIX_GX11.load(std::sync::atomic::Ordering::Relaxed);
        for id in self.load_order() {
            if let Some((x, y)) = if self.is_removed(id) { None } else { self.load_tile(id) } {
                t.join(id, x, y);
                let d = &self.obj(id).data;
                if d.life_state() == Some(2) && d.civilian().is_some() && !matches!(d, super::ObjData::Gang(_)) {
                    lay_body_lists(&mut t, id, x, y, fix);
                }
            }
            if !self.is_removed(id) {
                self.join_bird_followers(&mut t, id);
            }
        }
        // chunk 19 after the objects: its effects (0x51DA40, run 68 h), then its type-7 puffs join their tiles
        // (`Type07_load` 0x43E200, `Entity_load`)
        for _ in &self.map_markers.effects {
            t.add_effect();
        }
        for _ in &self.game.chunk19.t07 {
            t.add_puff();
        }
        self.tile_people = t;
        for id in self.lists.objects.clone() {
            if !self.is_removed(id) {
                self.unlink_from_map(id);
            }
        }
        // run 55 c: the people loaded riding (a vehicle goal past getting in) keep their load tile's entry while the
        // car moves them (emulator, Scene1 week 4 `w3m`: gangster 0x4AD8, loaded in a car on (108, 49), is still in
        // that list at tick 5762 after getting out at (105, 51) and is told the alarm of 0x5DD630 there too)
        for i in 0..self.objects.len() {
            let id = ObjId(i as u32);
            if !self.is_removed(id) && self.tile_people.tile_of(id).is_some() && riding(self, id) {
                self.tile_people.leave_stale_rider(id);
            }
        }
    }

    /// The order in which the original's loader attaches the objects to their tiles: `Entity_load` 0x7126D0
    /// runs inside each object's load method, where the class calls its base load. Objects are numbered parent
    /// first (`world::build`), and most classes do load their base before their owned objects (Types 0x12 /
    /// 0x14 squads 0x748140 / 0x585170, Type 0x23 0x6EF380, Types 0x1A / 0x1B 0x4BF2A0 / 0x75CB60, the train
    /// 0x52B570). The exceptions read owned objects first: the gang boss (`Gang_load` 0x6CCD60: accountant
    /// `t1a`, lawyer `t1b`, then the garage 0x5F1AF0, then `HoodBase_load`, then the lists), Type 0x1C
    /// (`Hood1C_load` 0x4D7D40: garage, then `Hood_load`, then the hoods; Type 0x1F 0x497A30 starts with it) and
    /// Type 0x20 (garage, then the Civilian part). Run 29 I: the emulator's tile lists after loading
    /// "Week 25.011" put each boss after his accountant / lawyer (`tests/run29_tile_order.rs`).
    pub fn load_order(&self) -> Vec<ObjId> {
        fn before(class: super::Class) -> &'static [&'static str] {
            use super::Class as C;
            match class {
                C::Gang => &["t1a", "t1b", "garage.cars", "garage.trucks"],
                C::T1C | C::T1F | C::T20 => &["garage.cars", "garage.trucks"],
                _ => &[],
            }
        }
        fn emit(w: &World, id: ObjId, seen: &mut [bool], out: &mut Vec<ObjId>) {
            if std::mem::replace(&mut seen[id.index()], true) {
                return;
            }
            let o = w.obj(id);
            let first = before(o.class);
            for c in o.children.iter().filter(|c| first.contains(&c.field)) {
                for &k in &c.ids {
                    emit(w, k, seen, out);
                }
            }
            out.push(id);
            for c in o.children.iter().filter(|c| !first.contains(&c.field)) {
                for &k in &c.ids {
                    emit(w, k, seen, out);
                }
            }
        }
        let mut seen = vec![false; self.objects.len()];
        let mut out = Vec::with_capacity(self.objects.len());
        for i in 0..self.objects.len() {
            emit(self, ObjId(i as u32), &mut seen, &mut out);
        }
        out
    }

    /// Moves one object to the list of the tile it now stands on (leave the old tile, join the new at the head);
    /// nothing when it is listed there already.
    pub fn sync_tile(&mut self, id: ObjId) {
        // run 68 a: skipped when the object's tile state is untouched since its last full sync (no `side` mark: no
        // join / leave / body / off-map / removal change of it) and what the sync reads of the object itself (life
        // state, entity kind, tile x, y: [`sync_key`]) is what it was then: the sync would find it where it put it.
        // Mostly the ~1258 vehicle syncs per tick of the full-speed bench (a drive writes its vehicle every tick, so
        // the object version always moves; the key mostly stays). `GX_SYNCKEY_VERIFY=1` checks each skip.
        let d = &self.tile_people.dirty;
        let k = d.key(id);
        if k != 0
            && !d.side_marked(id)
            && k == sync_key(self.obj(id))
            && !self.tile_people.stale_riders.contains_key(&id)
            && !self.tile_people.off_walk.contains_key(&id)
        {
            if synckey_verify() {
                assert!(
                    self.tile_people.tile_of(id) == self.wanted_tile(id),
                    "GX_SYNCKEY_VERIFY: a skipped sync would move {id:?} ({:?} -> {:?})",
                    self.tile_people.tile_of(id),
                    self.wanted_tile(id)
                );
            }
            self.tile_people.dirty.unmark(id);
            return;
        }
        let key = self.sync_tile_now(id);
        self.tile_people.dirty.synced(id, key);
        // run 62 b: synced now; a later change to what the sync reads marks it again (`SyncDirty`), and a sync of an
        // unchanged object does nothing (it is listed where it belongs), so [`World::sync_all_tiles`] can skip it
        self.tile_people.dirty.unmark(id);
    }

    /// Run 67 b: a sync of `id` now would do nothing, as far as the marks tell (not marked since its last sync,
    /// no pending rider / walker tile state): the state [`World::sync_tile_kept`] needs from before a write.
    #[inline]
    pub fn sync_clean(&self, id: ObjId) -> bool {
        let t = &self.tile_people;
        !t.dirty.is_marked(id) && !t.stale_riders.contains_key(&id) && !t.off_walk.contains_key(&id)
    }

    /// Run 67 b: [`World::sync_tile`] after a write through [`World::obj_mut`] that kept everything the sync reads of
    /// the object (its tile x, y, class kind and life state `+0x24`; [`crate::tick::people::Person::store`]):
    /// `clean` = [`World::sync_clean`] before the write. A clean object is listed where it belongs (the invariant
    /// of [`SyncDirty`] that [`World::sync_all_tiles`] relies on), and the write changed nothing the sync reads, so
    /// the sync would find it in place: only the mark the write made is cleared (about half of the 2769 syncs per
    /// tick of the full-speed bench). `GX_STORESYNC_VERIFY=1` checks each skipped sync against the full one.
    #[inline]
    pub fn sync_tile_kept(&mut self, id: ObjId, clean: bool) {
        if !clean {
            return self.sync_tile(id);
        }
        if storesync_verify() {
            assert!(
                self.tile_people.tile_of(id) == self.wanted_tile(id)
                    && !self.tile_people.stale_riders.contains_key(&id)
                    && !self.tile_people.off_walk.contains_key(&id),
                "GX_STORESYNC_VERIFY: a skipped sync would move {id:?} ({:?} -> {:?})",
                self.tile_people.tile_of(id),
                self.wanted_tile(id)
            );
        }
        self.tile_people.dirty.unmark(id);
    }

    /// The sync; returns the [`sync_key`] of the object when it is now listed where it wants to be with no rider /
    /// walker state left (a later sync with the same key and no tile state change can be skipped), else 0.
    /// The tile subs a stale entry's link took with it ([`TilePeople::take_sub_cuts`]) leave their tiles (the saved
    /// `subs` list is the tile's list walk: Tile_write 0x61F690 stops where the chain ends).
    pub(crate) fn apply_sub_cuts(&mut self) {
        if !self.tile_people.has_sub_cuts() {
            return;
        }
        for ((x, y), kept) in self.tile_people.take_sub_cuts() {
            if let Some((bi, k)) = crate::tick::building_attack::save_tile(self, x, y) {
                let t = &mut self.game.city.blocks[bi].tiles[k].base;
                if t.subs.len() > kept {
                    t.subs.truncate(kept);
                    t.sub_count = t.subs.len() as u32;
                }
            }
        }
    }

    fn sync_tile_now(&mut self, id: ObjId) -> u64 {
        // first: an old entry on another tile does not keep someone off the map once he has moved on
        if let Some(&t) = self.tile_people.off_walk.get(&id) {
            if self.load_tile(id).is_some_and(|now| now != t) {
                self.tile_people.off_walk.remove(&id);
                self.tile_people.off.remove(&id);
            }
        }
        if self.tile_people.stale_riders.contains_key(&id) {
            let pos = self.load_tile(id);
            if self.tile_people.sync_stale_rider(id, pos) {
                return 0;
            }
        }
        let want = self.wanted_tile(id);
        if self.tile_people.tile_of(id) != want {
            self.tile_people.leave(id);
            if let Some((x, y)) = want {
                self.tile_people.join(id, x, y);
                self.apply_sub_cuts();
            }
        }
        let t = &self.tile_people;
        if t.tile_of(id) == want && !t.stale_riders.contains_key(&id) && !t.off_walk.contains_key(&id) {
            sync_key(self.obj(id))
        } else {
            0
        }
    }

    /// The lists of objects made in the order `order` (oldest first), each put at the head of its tile's list as
    /// it is created (the load rule [`World::load_tile`]); the others are left off. Run 33 C: a new city's people
    /// and vehicles in their creation order (`new_city::populate::join_tiles_in_creation_order`).
    pub fn build_tile_people_in(&mut self, order: &[ObjId]) {
        let mut t = TilePeople::default();
        for &id in order {
            if let Some((x, y)) = if self.is_removed(id) { None } else { self.load_tile(id) } {
                t.join(id, x, y);
            }
            if !self.is_removed(id) {
                self.join_bird_followers(&mut t, id);
            }
        }
        self.tile_people = t;
    }

    /// [`World::sync_tile`] for every object, in object order. Run 58 d: only the objects marked in
    /// [`SyncDirty`] and the riders / walkers with a pending tile state (`stale_riders`, `off_walk`), in object
    /// order: for every other object `sync_tile` finds it listed where it belongs and does nothing (it was synced
    /// when it was last marked, and nothing that it reads changed since). `GX_SYNC_VERIFY=1` checks that with a
    /// full pass after each sync (tests).
    pub fn sync_all_tiles(&mut self) {
        let n = self.objects.len();
        if self.tile_people.dirty.all {
            self.tile_people.dirty =
                SyncDirty { all: false, bits: Vec::with_capacity(n / 64 + 1), side: Vec::new(), keys: Vec::new() };
            for i in 0..n {
                self.sync_tile(ObjId(i as u32));
            }
        } else {
            let mut extra: Vec<ObjId> = self.tile_people.stale_riders.iter().map(|(id, _)| id).collect();
            extra.extend(self.tile_people.off_walk.keys().copied());
            for id in extra {
                self.tile_people.dirty.mark(id);
            }
            let words = self.tile_people.dirty.bits.len();
            for wi in 0..words {
                // read live: a sync may mark objects further on (they are then synced in this pass, as before)
                while self.tile_people.dirty.bits[wi] != 0 {
                    let b = self.tile_people.dirty.bits[wi].trailing_zeros() as usize;
                    self.tile_people.dirty.bits[wi] &= !(1u64 << b);
                    let i = wi * 64 + b;
                    if i < n {
                        self.sync_tile(ObjId(i as u32));
                    }
                }
            }
        }
        // what the syncs marked again is in its place now
        for w in &mut self.tile_people.dirty.bits {
            *w = 0;
        }
        if sync_verify() {
            let before = self.tile_people.clone();
            for i in 0..n {
                self.sync_tile(ObjId(i as u32));
            }
            if self.tile_people != before {
                let moved = (0..n).map(|i| ObjId(i as u32)).find(|&id| before.tile_of(id) != self.tile_people.tile_of(id));
                panic!("GX_SYNC_VERIFY: an unmarked object changed tile: {moved:?} {:?}", moved.map(|id| self.obj(id).class));
            }
            self.tile_people.dirty = SyncDirty { all: false, bits: Vec::new(), side: Vec::new(), keys: Vec::new() };
        }
    }

    /// Tile_write 0x61F690 follows the full chain. An actor in two lists shares
    /// the furniture behind him, including its original position, until unlinked.
    /// Write into the snapshot only. The live map still has one copy of each object.
    pub(super) fn write_mirrored_subs(&self, blocks: &mut formats::save::city::Blocks) {
        use crate::tick::building_attack::save_tile;
        let lists = &self.tile_people;
        let mut written = std::collections::BTreeSet::new();
        for &(dest, _, _) in &lists.mirrors {
            if !written.insert(dest) {
                continue;
            }
            let Some((bi, k)) = save_tile(self, dest.0, dest.1) else { continue };
            let tile = &mut blocks[bi].tiles[k].base;
            let mut seen = vec![dest];
            let mut at = dest;
            let mut chain = lists.at(at.0, at.1);
            // Follow only reachable links, in list order. A source can itself have a shared tail.
            while let Some(&(_, id, next)) = chain.iter().find_map(|&h| {
                lists.mirrors.iter().find(|&&(from, who, _)| from == at && who == h)
            }) {
                if seen.contains(&next) {
                    break;
                }
                seen.push(next);
                let (sx, sy) = next;
                let Some((si, sk)) = save_tile(self, sx, sy) else { break };
                let members = lists.at(sx, sy);
                let Some(j) = members.iter().position(|&h| h == id) else { break };
                let Some(stamp) = lists.stamp_of(id) else { break };
                let source = &self.game.city.blocks[si].tiles[sk].base.subs;
                // Furniture added after the actor joined is in front of the shared link.
                let front = (0..source.len())
                    .take_while(|&i| lists.sub_stamp(sx, sy, i, source.len()).is_some_and(|s| s > stamp))
                    .count();
                if front < source.len() {
                    tile.subs.extend_from_slice(&source[front..]);
                    tile.sub_count = tile.subs.len() as u32;
                }
                at = next;
                chain = &members[j + 1..];
            }
        }
    }
}

/// Run 68 a: what [`World::wanted_tile`] reads of the object itself (life state, entity kind and tile x, y), packed
/// (never 0). With the same tile state ([`SyncDirty`] `side`), the same key wants the same tile.
#[inline]
fn sync_key(o: &super::Object) -> u64 {
    let life = o.data.life_state().map_or(0, |l| 0x100 | u64::from(l));
    let ent = o.data.entity().map_or(0, |e| {
        1 << 40 | u64::from(e.kind) << 32 | u64::from(e.pos.x as u16) << 16 | u64::from(e.pos.y as u16)
    });
    1 << 63 | life << 48 | ent
}

/// `GX_SYNCKEY_VERIFY=1` (read once): [`World::sync_tile`] checks each sync it skips by its key (run 68 a).
fn synckey_verify() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("GX_SYNCKEY_VERIFY").is_ok_and(|v| v != "0" && !v.is_empty()))
}

/// `GX_STORESYNC_VERIFY=1` (read once): [`World::sync_tile_kept`] checks each sync it skips (run 67 b).
fn storesync_verify() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("GX_STORESYNC_VERIFY").is_ok_and(|v| v != "0" && !v.is_empty()))
}

/// `GX_SYNC_VERIFY=1`: [`World::sync_all_tiles`] checks its marks with a full pass.
fn sync_verify() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var_os("GX_SYNC_VERIFY").is_some_and(|v| v == "1"))
}

/// `--fix-bug GX11` (docs/BUGS.md): set by `game::fixes::init`.
static FIX_GX11: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `--fix-bug GX11`: a killed entity listed off his position is unlinked from the list that holds him, so no
/// entity list goes on into the body list.
pub fn set_fix_gx11(on: bool) {
    FIX_GX11.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// The list part of [`World::lay_body`]: slot `+0x34`, then slot `+0x38` (original: with the stale link of
/// [`TilePeople::relink_stale`]; `fix`: [`TilePeople::leave_listed`] first).
fn lay_body_lists(t: &mut TilePeople, id: ObjId, x: i16, y: i16, fix: bool) {
    t.leave(id);
    if fix {
        t.leave_listed(id);
    }
    let old_bodies = t.bodies_at(x, y).to_vec();
    if t.add_body(id, x, y) && !fix {
        t.relink_stale(id, &old_bodies, (x, y));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_insertion_relinks_every_aliased_entity_list_and_sub_tail() {
        let mut t = TilePeople::default();
        let (a, b, body_tile) = ((2, 2), (3, 3), (4, 4));
        let (body, rider, prefix, old_a, old_b) = (ObjId(1), ObjId(2), ObjId(3), ObjId(4), ObjId(5));
        t.add_sub(b.0, b.1);
        t.join_off_pos(body, b, body_tile);
        t.join_off_pos(rider, a, b);
        t.join(rider, b.0, b.1);
        let _ = t.take_sub_cuts();
        t.join(prefix, a.0, a.1);
        t.add_sub(a.0, a.1);
        t.add_body(old_a, body_tile.0, body_tile.1);
        t.add_body(old_b, body_tile.0, body_tile.1);
        assert_eq!(t.at(a.0, a.1), &[prefix, rider, body]);
        assert_eq!(t.at(b.0, b.1), &[rider, body]);
        lay_body_lists(&mut t, body, body_tile.0, body_tile.1, false);
        assert_eq!(t.at(a.0, a.1), &[prefix, rider, body, old_b, old_a]);
        assert_eq!(t.at(b.0, b.1), &[rider, body, old_b, old_a]);
        assert_eq!(t.take_sub_cuts(), vec![(a, 1), (b, 0)]);
    }

    /// Run 81 g (Fan large city step 3): tiles past 255 go to the dense grid, which doubles its side (moving the
    /// lists) instead of falling back to the hash map; the lists read and order the same as before the growth; off-map
    /// keys (negative, or past the grid's largest side) still go to the hash map.
    /// A stale entry (listed on a tile other than its position) that joins another list at its head takes its link
    /// with it: the old list ends at him, so the subs read with the city (behind every person) leave that tile, and
    /// so do the in-play subs made before his join; one made after it stays in front of him.
    #[test]
    fn the_cleanup_of_a_tile_drops_a_stale_entry_there_and_cuts_his_own_list_at_him() {
        let (d, a, b) = (ObjId(1), ObjId(2), ObjId(3));
        let mut t = TilePeople::default();
        t.join_off_pos(d, (5, 5), (9, 9)); // listed on (5, 5), standing on (9, 9)
        t.join(a, 7, 7);
        t.join(b, 7, 7);
        t.join(d, 7, 7); // (7, 7): d, b, a; (5, 5) goes on with them after d
        assert_eq!(t.at(5, 5), [d, b, a]);
        assert!(!t.drop_stale_entry(d, (7, 7)), "his own tile is not a stale entry");
        assert!(t.drop_stale_entry(d, (5, 5)));
        assert!(!t.at(5, 5).contains(&d));
        assert_eq!(t.at(7, 7), [d]);
    }

    #[test]
    fn moving_again_keeps_the_furniture_ahead_of_a_stale_entry() {
        let mut t = TilePeople::default();
        let actor = ObjId(1);
        t.add_sub(2, 2);
        t.join_off_pos(actor, (2, 2), (1, 2));
        t.add_sub(2, 2);
        let front = t.sub_stamp(2, 2, 0, 2).unwrap();
        t.leave(actor);
        t.join(actor, 3, 3);
        assert_eq!(t.take_sub_cuts(), vec![((2, 2), 1)]);
        t.leave(actor);
        t.join(actor, 4, 4);
        let _ = t.take_sub_cuts();
        assert_eq!(t.sub_stamp(2, 2, 0, 1), Some(front));
    }

    #[test]
    fn leaving_a_tile_clears_the_shared_link_before_returning_to_a_stale_entry() {
        let (officer, other, walker, prior) = (ObjId(1), ObjId(2), ObjId(3), ObjId(4));
        let mut t = TilePeople::default();
        t.join(prior, 2, 2);
        t.join_off_pos(officer, (2, 2), (3, 3));
        t.join(walker, 2, 2);
        t.join(other, 2, 3);
        t.leave(officer);
        assert_eq!(t.at(2, 2), [walker, officer, prior]); // no entry on (3, 3) to unlink
        t.join(officer, 2, 3);
        assert_eq!(t.at(2, 2), [walker, officer, other]);

        t.leave(officer);
        assert_eq!(t.at(2, 3), [other]);
        assert_eq!(t.at(2, 2), [walker, officer]);
        assert!(!t.join(officer, 2, 2));
        assert_eq!(t.at(2, 2), [walker, officer]);
    }

    #[test]
    fn stale_entry_joining_another_list_cuts_the_old_tile_subs() {
        let mut t = TilePeople::default();
        t.add_sub(5, 5); // made in play: stamp 1
        t.join_off_pos(ObjId(1), (5, 5), (6, 6));
        t.add_sub(5, 5); // after his join: in front of him
        assert!(!t.has_sub_cuts());
        assert!(t.join(ObjId(1), 7, 7));
        assert!(t.has_sub_cuts());
        assert_eq!(t.take_sub_cuts(), vec![((5, 5), 1)]); // (tile, subs kept: only the one made after his join)
        // a plain walker (not stale) cuts nothing
        let mut t = TilePeople::default();
        assert!(t.join(ObjId(2), 5, 5));
        t.leave(ObjId(2));
        assert!(t.join(ObjId(2), 7, 7));
        assert!(!t.has_sub_cuts());
    }

    #[test]
    fn stale_unlink_cuts_only_the_older_subs_on_the_current_tile() {
        let mut t = TilePeople::default();
        let id = ObjId(1);
        t.join_off_pos(id, (2, 2), (2, 3));
        t.add_sub(3, 3);
        t.join(id, 3, 3);
        assert_eq!(t.take_sub_cuts(), vec![((2, 2), 0)]);
        t.add_sub(3, 3);
        assert!(!t.drop_stale_entry(id, (2, 3)));
        assert!(!t.drop_stale_entry(id, (3, 3)));
        assert!(!t.has_sub_cuts());
        assert!(t.drop_stale_entry(id, (2, 2)));
        assert_eq!(t.take_sub_cuts(), vec![((3, 3), 1)]);
    }

    #[test]
    fn stale_unlink_also_handles_two_shared_links_in_a_row() {
        let (first, second) = (ObjId(1), ObjId(2));
        let mut t = TilePeople::default();
        t.add_sub(4, 4);
        t.join_off_pos(second, (3, 3), (1, 2));
        t.join(second, 4, 4);
        t.add_sub(4, 4);
        t.join_off_pos(first, (2, 2), (1, 2));
        t.join(first, 3, 3);
        let _ = t.take_sub_cuts();
        assert_eq!(t.at(2, 2), [first, second]);
        assert!(t.drop_stale_entry(first, (2, 2)));
        assert_eq!(t.take_sub_cuts(), vec![((3, 3), 0)]);
        assert_eq!(t.at(2, 2), [second]);
        assert_eq!(t.at(3, 3), [first]);
        assert!(t.drop_stale_entry(second, (2, 2)));
        assert_eq!(t.take_sub_cuts(), vec![((4, 4), 1)]);
        assert_eq!(t.at(4, 4), [second]);
    }

    #[test]
    fn grid_grows_past_255() {
        let mut t = TilePeople::default();
        assert_eq!(t.tiles.shift, GRID_SHIFT);
        assert!(t.join(ObjId(1), 10, 20));
        assert!(t.join(ObjId(2), 255, 159));
        assert!(t.join(ObjId(3), 10, 20));
        assert_eq!(t.tiles.shift, 8, "a Legacy city keeps the 256 grid");
        assert!(t.join(ObjId(4), 399, 319));
        assert_eq!(t.tiles.shift, 9);
        assert!(t.tiles.other.is_empty());
        assert_eq!((t.at(10, 20), t.at(255, 159), t.at(399, 319), t.at(300, 300)), (&[ObjId(3), ObjId(1)][..], &[ObjId(2)][..], &[ObjId(4)][..], &[][..]));
        assert!(t.join(ObjId(5), -1, -1));
        assert!(t.join(ObjId(6), 5000, 3));
        assert_eq!(t.tiles.other.len(), 2);
        // moving between the grid's old and new parts
        assert!(t.join(ObjId(2), 380, 300));
        assert_eq!((t.at(255, 159), t.at(380, 300), t.tile_of(ObjId(2))), (&[][..], &[ObjId(2)][..], Some((380, 300))));
        let keys: Vec<(i16, i16)> = t.tiles().map(|(k, _)| k).collect();
        assert_eq!(keys, vec![(-1, -1), (10, 20), (380, 300), (399, 319), (5000, 3)]);
    }

    /// Original head insertion, unlink, cross-tile move, and explicit same-tile set-position sequence.
    #[test]
    fn fabricated_move_sequence_preserves_tile_order_rules() {
        let (a, b, c) = (ObjId(1), ObjId(2), ObjId(3));
        let mut t = TilePeople::default();
        assert!(t.join(a, 10, 20));
        assert!(t.join(b, 10, 20));
        assert!(t.join(c, 10, 20));
        assert_eq!(t.at(10, 20), &[c, b, a]);

        // A tile-boundary walk unlinks from the old list and joins the new list's head.
        t.leave(b);
        assert!(t.join(b, 11, 20));
        assert_eq!(t.at(10, 20), &[c, a]);
        assert_eq!(t.at(11, 20), &[b]);

        // An explicit set-position to the same tile also unlinks/rejoins, moving the entity to the head.
        t.leave(b);
        assert!(t.join(b, 10, 20));
        assert_eq!(t.at(10, 20), &[b, c, a]);
        t.leave(c);
        assert!(t.join(c, 10, 20));
        assert_eq!(t.at(10, 20), &[c, b, a]);
    }

    /// Run 67 b: [`TileList`] (in place up to [`INLINE`] ids, then on the heap) against a plain vector under
    /// head insertions, removals and moves to the heap; it is no bigger than a vector.
    #[test]
    fn tile_list_against_vec() {
        assert!(std::mem::size_of::<TileList>() <= std::mem::size_of::<Vec<ObjId>>());
        let mut rng = 0x1234_5678u32;
        let mut next = || {
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            rng
        };
        for _ in 0..200 {
            let (mut l, mut v) = (TileList::default(), Vec::<ObjId>::new());
            for _ in 0..40 {
                let id = ObjId(next() % 8);
                match next() % 4 {
                    0 | 1 => {
                        if !v.contains(&id) {
                            v.insert(0, id);
                            l.push_head(id);
                        }
                    }
                    2 => {
                        v.retain(|&e| e != id);
                        l.remove_id(id);
                    }
                    _ => {
                        if next() % 8 == 0 {
                            l.vec_mut();
                        }
                    }
                }
                assert_eq!(l.as_slice(), v.as_slice());
            }
        }
        let mut l = TileList::default();
        l.push_head(ObjId(1));
        l.push_head(FREE);
        assert_eq!(l.as_slice(), &[FREE, ObjId(1)]);
    }

    /// Run 65 a: the grid of [`TileLists`] and its hash map for the keys off the grid read, iterate, compare and
    /// print as one map in tile order (x, then y); an emptied list reads as none.
    #[test]
    fn tile_lists_grid_and_off_grid() {
        let mut t = TilePeople::default();
        let keys = [(3i16, 4i16), (-1, 2), (300, 1), (3, 0), (255, 255), (256, 0), (0, -5), (7, 200)];
        for (i, &(x, y)) in keys.iter().enumerate() {
            t.join(ObjId(i as u32), x, y);
            t.join(ObjId(100 + i as u32), x, y);
        }
        let mut want: Vec<(i16, i16)> = keys.to_vec();
        want.sort();
        assert_eq!(t.tiles().map(|(k, _)| k).collect::<Vec<_>>(), want);
        for (i, &(x, y)) in keys.iter().enumerate() {
            assert_eq!(t.at(x, y), &[ObjId(100 + i as u32), ObjId(i as u32)]);
            assert_eq!(t.tile_of(ObjId(i as u32)), Some((x, y)));
        }
        let mut u = t.clone();
        assert_eq!(t, u);
        assert_eq!(format!("{t:?}"), format!("{u:?}"));
        u.leave(ObjId(1));
        u.leave(ObjId(101)); // (-1, 2) empty now
        u.leave(ObjId(0));
        u.leave(ObjId(100)); // (3, 4) empty now
        assert!(u.at(-1, 2).is_empty() && u.at(3, 4).is_empty());
        assert_eq!(u.tiles().count(), keys.len() - 2);
        let mut v = TilePeople::default();
        for (i, &(x, y)) in keys.iter().enumerate().skip(2) {
            v.join(ObjId(i as u32), x, y);
            v.join(ObjId(100 + i as u32), x, y);
        }
        assert_eq!(format!("{:?}", u.tiles().collect::<Vec<_>>()), format!("{:?}", v.tiles().collect::<Vec<_>>()));
    }

    /// Run 44 n: the stale link of a body listed off his position (run 43 n), its mirror of later unlinks from the
    /// body list, and `--fix-bug GX11`.
    #[test]
    fn stale_body_link_and_gx11() {
        let (d, a, b, c, l) = (ObjId(10), ObjId(1), ObjId(2), ObjId(3), ObjId(4));
        let mut t = TilePeople::default();
        t.add_body(a, 9, 9);
        t.add_body(b, 9, 9); // bodies of (9, 9): b, a
        t.join(l, 5, 5);
        t.join_off_pos(d, (5, 5), (9, 9)); // (5, 5): d, l
        t.join(c, 5, 5); // (5, 5): c, d, l
        let mut o = t.clone();
        lay_body_lists(&mut t, d, 9, 9, false);
        assert_eq!(t.at(5, 5), &[c, d, b, a]);
        assert_eq!(t.bodies_at(9, 9), &[d, b, a]);
        t.add_body(ObjId(11), 9, 9); // in at the head: not seen from (5, 5)
        t.remove_body(a); // behind d: gone from (5, 5) too
        assert_eq!(t.at(5, 5), &[c, d, b]);
        assert_eq!(t.bodies_at(9, 9), &[ObjId(11), d, b]);
        t.remove_body(d); // d himself: 0x61F200 clears his link, (5, 5) ends at him (run 49 b4)
        assert_eq!(t.at(5, 5), &[c, d]);
        t.remove_body(b);
        assert_eq!(t.at(5, 5), &[c, d]);
        lay_body_lists(&mut o, d, 9, 9, true);
        assert_eq!(o.at(5, 5), &[c, l]);
        assert_eq!(o.bodies_at(9, 9), &[d, b, a]);
    }

    #[test]
    fn head_insertion_and_unique() {
        let mut t = TilePeople::default();
        assert!(t.join(ObjId(1), 3, 4));
        assert!(t.join(ObjId(2), 3, 4));
        assert!(!t.join(ObjId(1), 3, 4));
        assert_eq!(t.at(3, 4), &[ObjId(2), ObjId(1)]);
        t.join(ObjId(1), 5, 5);
        assert_eq!(t.at(3, 4), &[ObjId(2)]);
        t.leave(ObjId(2));
        assert!(t.at(3, 4).is_empty());
        assert_eq!(t.tile_of(ObjId(1)), Some((5, 5)));
    }

    fn shared_tile_world() -> Option<World> {
        let Some(dir) = formats::test_game_dir() else {
            eprintln!("skipped shared tile save test without the installed scenario");
            return None;
        };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        Some(World::from_save(save, formats::tables::Tables::load(&dir).unwrap()))
    }

    #[test]
    fn saving_a_shared_tile_link_copies_only_the_furniture_behind_it() {
        use formats::save::{city::TileSub, report::Rec6};
        let Some(mut w) = shared_tile_world() else { return };
        let id = w.lists.t15[0];
        let old = TileSub { b_e: 0, b_10: 0, b_f: 0, w_c: 1, b_11: 0, kind: 2, pos: Rec6 { a: 3, b: 3, c: 0, d: 0 } };
        let newer = TileSub { w_c: 2, ..old };
        w.tile_people = TilePeople::default();
        w.tile_people.join_off_pos(id, (2, 2), (3, 2));
        w.tile_people.join(id, 3, 3);
        let _ = w.tile_people.take_sub_cuts();
        w.tile_people.add_sub(3, 3);
        for (i, subs) in [(12, vec![]), (18, vec![newer, old])] {
            let tile = &mut w.game.city.blocks[0].tiles[i].base;
            tile.sub_count = subs.len() as u32;
            tile.subs = subs;
        }
        let saved = w.game_save(Vec::new());
        assert_eq!(saved.game.city.blocks[0].tiles[12].base.subs, [old]);
        assert_eq!(saved.game.city.blocks[0].tiles[12].base.sub_count, 1);
        assert!(w.game.city.blocks[0].tiles[12].base.subs.is_empty());
        assert_eq!(w.game.city.blocks[0].tiles[18].base.subs, [newer, old]);
        w.tile_people.leave(id);
        assert!(w.game_save(Vec::new()).game.city.blocks[0].tiles[12].base.subs.is_empty());
    }

    #[test]
    fn saving_a_shared_tile_link_follows_only_reachable_entries_in_either_join_order() {
        use formats::save::{city::TileSub, report::Rec6};
        let Some(mut w) = shared_tile_world() else { return };
        let (a, b) = (w.lists.t15[0], w.lists.t15[1]);
        let old = TileSub { b_e: 0, b_10: 0, b_f: 0, w_c: 1, b_11: 0, kind: 2, pos: Rec6 { a: 4, b: 4, c: 0, d: 0 } };
        for (later, replaced) in [(false, false), (true, false), (false, true)] {
            // b links the middle tile to the last. In the third case a replaces b on the first tile.
            let mut t = TilePeople::default();
            t.join_off_pos(b, if replaced { (2, 2) } else { (3, 3) }, (1, 2));
            if !later {
                t.join(b, 4, 4);
            }
            t.join_off_pos(a, (2, 2), (1, 2));
            t.join(a, 3, 3);
            if later {
                t.join(b, 4, 4);
            }
            let _ = t.take_sub_cuts();
            w.tile_people = t;
            for (i, subs) in [(12, vec![]), (18, vec![]), (24, vec![old])] {
                let tile = &mut w.game.city.blocks[0].tiles[i].base;
                tile.sub_count = subs.len() as u32;
                tile.subs = subs;
            }
            let saved = w.game_save(Vec::new());
            let tiles = &saved.game.city.blocks[0].tiles;
            let expected = if replaced { vec![] } else { vec![old] };
            assert_eq!(tiles[12].base.subs, expected);
            assert_eq!(tiles[18].base.subs, expected);
            assert_eq!(tiles[24].base.subs, [old]);
            assert!(w.game.city.blocks[0].tiles[12].base.subs.is_empty());
        }
    }

    #[test]
    fn body_list() {
        let mut t = TilePeople::default();
        assert!(t.add_body(ObjId(1), 2, 2));
        assert!(t.add_body(ObjId(2), 2, 2));
        assert!(!t.add_body(ObjId(2), 2, 2));
        assert_eq!(t.bodies_at(2, 2), &[ObjId(2), ObjId(1)]);
        t.remove_body(ObjId(2));
        assert_eq!(t.body_tile(ObjId(2)), None);
        assert_eq!(t.take_bodies(2, 2), vec![ObjId(1)]);
        assert!(t.bodies_at(2, 2).is_empty() && t.body_tile(ObjId(1)).is_none());
    }
}

/// A person whose current goal (or the head goal of a tail goal at the head) is a vehicle goal (kind 10) past
/// getting in (phase 2 riding, 3 getting out): boarding took him off the map (0x712810).
fn riding(w: &World, id: ObjId) -> bool {
    let Some(p) = crate::tick::people::Person::load(w, id) else { return false };
    let Some(h) = p.goals.front() else { return false };
    let g = if h.kind() == 6 { h.sub.front() } else { Some(h) };
    g.is_some_and(|g| g.kind() == 10 && matches!(g.b[0xC], 2 | 3))
}
