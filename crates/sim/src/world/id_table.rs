// SPDX-License-Identifier: GPL-3.0-or-later
//! The id index of the World (run 82 t): game id -> the first object of the game's search order with that id
//! (`Game_object_by_id` 0x664E30). It was a hash map rebuilt on every [`super::World::reindex`] (a lieutenant's
//! hood copies, squad cars, conversions: ~40 000 inserts per rebuild on a Huge city, ≈ 60 ms per Huge week turn).
//! Game ids are small counters (`+0x16F4` of the city, the crime-event counter), so ids below [`DENSE_LIMIT`] live in
//! a plain array indexed by the id; larger ones (none seen in a game) in a hash map. Same answers as the map: a
//! lookup only, never iterated in an order that matters.

use super::fast_hash::FastMap;
use super::object::{ObjData, ObjId};
use super::object_store::ObjectStore;

/// Ids below this are kept in the array (4 MB at most).
const DENSE_LIMIT: u32 = 1 << 20;

#[derive(Debug, Clone, Default)]
pub(super) struct IdTable {
    /// `ObjId + 1` by game id, 0 = none.
    dense: Vec<u32>,
    over: FastMap<u32, ObjId>,
}

impl IdTable {
    #[inline]
    pub fn get(&self, id: u32) -> Option<ObjId> {
        if id < DENSE_LIMIT {
            match self.dense.get(id as usize) {
                Some(&v) if v != 0 => Some(ObjId(v - 1)),
                _ => None,
            }
        } else {
            self.over.get(&id).copied()
        }
    }

    /// Adds `o` under `id` unless the id already has an object (the first of the search order wins).
    #[inline]
    pub fn insert_first(&mut self, id: u32, o: ObjId) {
        if id < DENSE_LIMIT {
            let i = id as usize;
            if i >= self.dense.len() {
                self.dense.resize((i + 1).next_power_of_two().max(1024), 0);
            }
            if self.dense[i] == 0 {
                self.dense[i] = o.0 + 1;
            }
        } else {
            self.over.entry(id).or_insert(o);
        }
    }

    /// Removes the entry of `id` if it is `o`.
    pub fn remove_if(&mut self, id: u32, o: ObjId) {
        if id < DENSE_LIMIT {
            if let Some(v) = self.dense.get_mut(id as usize) {
                if *v == o.0 + 1 {
                    *v = 0;
                }
            }
        } else if self.over.get(&id) == Some(&o) {
            self.over.remove(&id);
        }
    }

    /// Keeps only the entries whose object passes `keep`.
    pub fn retain(&mut self, mut keep: impl FnMut(ObjId) -> bool) {
        for v in self.dense.iter_mut() {
            if *v != 0 && !keep(ObjId(*v - 1)) {
                *v = 0;
            }
        }
        self.over.retain(|_, o| keep(*o));
    }

    /// Empties the table (keeps the array's memory).
    pub fn clear(&mut self) {
        self.dense.fill(0);
        self.over.clear();
    }
}

/// Run 82 t: the crime events of the World's objects, for the victim counts of every [`super::World::reindex`]
/// (≈ 600 per Huge week turn, each scanned all ~17 000 objects for them). An object is a crime event from its
/// creation on (`add_object` / the load; no write turns another object into one), so the list is kept while the
/// store's epoch stays and only objects appended since are looked at; an entry that is no longer a crime event is
/// skipped by the reader. `GX_IDX_VERIFY=1` checks every answer against the full scan.
#[derive(Debug, Clone, Default)]
pub(super) struct EventList {
    epoch: u32,
    scanned: usize,
    list: Vec<ObjId>,
}

impl EventList {
    /// The crime events among `objects` (and, after a variant change, maybe objects that no longer are).
    pub fn refresh(&mut self, objects: &ObjectStore) -> &[ObjId] {
        if self.epoch != objects.epoch() || self.scanned > objects.len() {
            *self = EventList { epoch: objects.epoch(), scanned: 0, list: Vec::new() };
        }
        for (i, o) in objects.iter().enumerate().skip(self.scanned) {
            if matches!(o.data, ObjData::CrimeEvent(_)) {
                self.list.push(ObjId(i as u32));
            }
        }
        self.scanned = objects.len();
        &self.list
    }
}

pub(crate) fn idx_verify() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("GX_IDX_VERIFY").is_ok_and(|v| v != "0" && !v.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_as_a_first_wins_map() {
        let mut t = IdTable::default();
        let mut m: FastMap<u32, ObjId> = FastMap::default();
        let mut s = 0x1234_5678u32;
        let mut next = || {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            s
        };
        for k in 0..20_000u32 {
            let r = next();
            let id = match r % 4 {
                0 => r >> 8,
                _ => (r >> 8) % 5000,
            };
            let o = ObjId(next() % 70_000);
            match k % 7 {
                0 => {
                    t.remove_if(id, o);
                    if m.get(&id) == Some(&o) {
                        m.remove(&id);
                    }
                }
                1 if k % 1000 == 1 => {
                    let cut = next() % 70_000;
                    t.retain(|x| x.0 < cut);
                    m.retain(|_, x| x.0 < cut);
                }
                _ => {
                    t.insert_first(id, o);
                    m.entry(id).or_insert(o);
                }
            }
        }
        for id in (0..5000).chain(m.keys().copied().collect::<Vec<_>>()) {
            assert_eq!(t.get(id), m.get(&id).copied(), "id {id}");
        }
        t.clear();
        assert!(m.keys().all(|&id| t.get(id).is_none()));
    }
}
