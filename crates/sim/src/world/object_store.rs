// SPDX-License-Identifier: GPL-3.0-or-later
//! [`ObjectStore`]: [`World::objects`](super::World::objects) behind guarded writes (run 67 f).
//!
//! Reading goes through `Deref` to the `Vec<Object>` as before. There is no `DerefMut`: every write path takes
//! one of the methods below, and each of them moves the version ([`ObjectStore::version`]) of what it hands out, so
//! a cache of something decoded from an object (e.g. the people tick's loaded person) can tell whether the object
//! is still as it was. The compiler enforces it, as with run 62 a's `Blocks`.
//!
//! The version of object `i` is `(epoch << 32) | ver[i]`: [`ObjectStore::get_mut`] and its relatives move `ver[i]`;
//! [`ObjectStore::all_mut`] (the whole Vec, any length change) takes a new epoch, which invalidates every object's
//! version at once. A version seen once never comes back for a changed object (epochs are process-wide unique).

use super::object::{ObjId, Object};

pub struct ObjectStore {
    v: Vec<Object>,
    /// Per object index; may be shorter than `v` (a missing entry reads 0).
    ver: Vec<u32>,
    epoch: u32,
    /// Run 73 d: the residents' goals in their tick form ([`crate::tick::people::LiveTable`]). A dirty entry is newer
    /// than the object's route steps and goal links; every write path below writes it into the object first
    /// (`flush`), so a writer always sees the object as the old per-tick store left it.
    pub(crate) live: crate::tick::people::LiveTable,
    /// Run 82 aj: the object indices written since the last [`ObjectStore::t1f_indices`] refresh (at most
    /// [`TOUCH_CAP`]; more set `touched_over`, which makes the next refresh a full scan).
    touched: Vec<u32>,
    touched_over: bool,
    /// Run 82 aj: the indices of the lieutenant records (`ObjData::T1F`), ascending, valid for `t1f_epoch` (0 = not
    /// made yet) once the `touched` objects are looked at again.
    t1f: Vec<u32>,
    t1f_epoch: u32,
}

/// Run 82 aj: the write log's length (a longer run of writes between two refreshes makes the next a full scan).
const TOUCH_CAP: usize = 8192;

/// Epochs are drawn from one process-wide counter: a new, cloned or wholly changed store never shows a version
/// that another store (or this one before) showed, so a cache entry can not match a store it was not made from.
static NEXT_EPOCH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

fn fresh_epoch() -> u32 {
    NEXT_EPOCH.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl canonical::Encode for ObjectStore {
    fn encode(&self, out: &mut canonical::Encoder) {
        // Materialise pending routes without touching live caches or hashing process-specific epochs.
        self.clone().v.encode(out);
    }
}

/// A read checkpoint is in save form, as a clone is: versions and caches start again.
impl canonical::Decode for ObjectStore {
    fn decode(r: &mut canonical::Decoder<'_>) -> Result<Self, canonical::Error> {
        Ok(ObjectStore::new(canonical::Decode::decode(r)?))
    }
}

impl Default for ObjectStore {
    fn default() -> Self {
        ObjectStore::new(Vec::new())
    }
}

impl Clone for ObjectStore {
    fn clone(&self) -> Self {
        // a clone is always in save form (its live table empty)
        let mut v = self.v.clone();
        self.live.flush_into(&mut v);
        ObjectStore { v, ver: self.ver.clone(), epoch: fresh_epoch(), live: Default::default(), touched: Vec::new(), touched_over: true, t1f: Vec::new(), t1f_epoch: 0 }
    }
}

impl ObjectStore {
    /// Run 82 aj: the indices of the objects that are lieutenant records (`ObjData::T1F`), ascending: the same set a
    /// walk over every object finds. Kept from call to call; only the objects written since the last call (the
    /// write log of [`ObjectStore::bump`]) are looked at again, a new epoch or a full log scans everything.
    pub fn t1f_indices(&mut self) -> &[u32] {
        let is = |o: &Object| matches!(o.data, super::ObjData::T1F(_));
        if self.t1f_epoch != self.epoch || self.touched_over {
            self.t1f = self.v.iter().enumerate().filter(|(_, o)| is(o)).map(|(i, _)| i as u32).collect();
            self.t1f_epoch = self.epoch;
        } else {
            for k in 0..self.touched.len() {
                let i = self.touched[k];
                let now = self.v.get(i as usize).is_some_and(is);
                match (self.t1f.binary_search(&i), now) {
                    (Err(at), true) => self.t1f.insert(at, i),
                    (Ok(at), false) => {
                        self.t1f.remove(at);
                    }
                    _ => {}
                }
            }
        }
        self.touched.clear();
        self.touched_over = false;
        if super::id_table::idx_verify() {
            let full: Vec<u32> = self.v.iter().enumerate().filter(|(_, o)| is(o)).map(|(i, _)| i as u32).collect();
            assert_eq!(self.t1f, full, "t1f_indices differs from the full walk");
        }
        &self.t1f
    }

    /// Run 82 aj: the list the last [`ObjectStore::t1f_indices`] made (writes since then not looked at).
    pub fn t1f_cached(&self) -> &[u32] {
        &self.t1f
    }

    pub fn new(v: Vec<Object>) -> Self {
        let ver = vec![0; v.len()];
        ObjectStore { v, ver, epoch: fresh_epoch(), live: Default::default(), touched: Vec::new(), touched_over: true, t1f: Vec::new(), t1f_epoch: 0 }
    }

    /// Run 73 d: the live table's dirty entry of `i` written into object `i` (its route steps and goal links).
    #[inline]
    fn flush(&mut self, i: usize) {
        if self.live.is_dirty(i) {
            self.live.flush_one(i, &mut self.v);
        }
    }

    /// Run 73 f: object `id`'s dirty live entry written into it (its route steps and goal links as the old per-tick
    /// store left them; the entry stays valid): for a reader through `&World` of a person's steps / goal links or of
    /// his whole data (a copy of a person). Its version does not move.
    #[inline]
    pub fn flush_obj(&mut self, id: ObjId) {
        self.flush(id.index());
    }

    /// Every dirty live entry written into its object (the objects then as the old per-tick store left them).
    pub fn flush_all(&mut self) {
        self.live.flush_all(&mut self.v);
    }

    /// Run 73 f: the live table's counters ([`crate::tick::people::LiveStats`]).
    pub fn live_stats(&self) -> crate::tick::people::LiveStats {
        self.live.stats
    }

    #[inline]
    pub(crate) fn live_stats_mut(&mut self) -> &mut crate::tick::people::LiveStats {
        &mut self.live.stats
    }

    /// Run 73 d: the live entry of `i` valid at the object's version now (after [`ObjectStore::at_mut_live`]).
    #[inline]
    pub(crate) fn live_set_ver(&mut self, i: usize) {
        let v = self.version(i);
        self.live.set_ver(i, v);
    }

    /// Run 73 d: object `id` to change without writing its live entry first, with the live table ([`Person::store`]
    /// of a resident: it writes the tick form back itself). The version moves.
    ///
    /// [`Person::store`]: crate::tick::people::Person::store
    #[inline]
    pub(crate) fn at_mut_live(&mut self, id: ObjId) -> (&mut Object, &mut crate::tick::people::LiveTable) {
        let i = id.index();
        assert!(i < self.v.len(), "object {i} out of range ({})", self.v.len());
        self.bump(i);
        (&mut self.v[i], &mut self.live)
    }

    /// The live table (read).
    #[inline]
    pub(crate) fn live(&self) -> &crate::tick::people::LiveTable {
        &self.live
    }

    /// Run 82 t: the store's epoch (moves with every [`ObjectStore::all_mut`], i.e. any change of the Vec as a whole).
    #[inline]
    pub fn epoch(&self) -> u32 {
        self.epoch
    }

    /// The version of object index `i`: changes whenever the object may have been written.
    #[inline]
    pub fn version(&self, i: usize) -> u64 {
        (u64::from(self.epoch) << 32) | u64::from(self.ver.get(i).copied().unwrap_or(0))
    }

    #[inline]
    fn bump(&mut self, i: usize) {
        if i >= self.ver.len() {
            self.ver.resize(self.v.len().max(i + 1), 0);
        }
        self.ver[i] = self.ver[i].wrapping_add(1);
        if self.touched.len() < TOUCH_CAP {
            self.touched.push(i as u32);
        } else {
            self.touched_over = true;
        }
        if self.ver[i] == 0 {
            // 2^32 writes of one object: start a new epoch rather than reuse a version
            self.epoch = fresh_epoch();
        }
    }

    /// Object index `i` to change (its version moves).
    #[inline]
    pub fn get_mut(&mut self, i: usize) -> Option<&mut Object> {
        if i >= self.v.len() {
            return None;
        }
        self.flush(i);
        self.bump(i);
        self.v.get_mut(i)
    }

    /// Object `id` to change (panics when out of range, as indexing).
    #[inline]
    pub fn at_mut(&mut self, id: ObjId) -> &mut Object {
        let i = id.index();
        assert!(i < self.v.len(), "object {i} out of range ({})", self.v.len());
        self.flush(i);
        self.bump(i);
        &mut self.v[i]
    }

    /// Two different objects to change at once.
    pub fn pair_mut(&mut self, a: usize, b: usize) -> (&mut Object, &mut Object) {
        assert!(a != b && a < self.v.len() && b < self.v.len());
        self.flush(a);
        self.flush(b);
        self.bump(a);
        self.bump(b);
        if a < b {
            let (x, y) = self.v.split_at_mut(b);
            (&mut x[a], &mut y[0])
        } else {
            let (x, y) = self.v.split_at_mut(a);
            (&mut y[0], &mut x[b])
        }
    }

    /// Appends an object (a new index).
    pub fn push(&mut self, o: Object) {
        self.v.push(o);
        if self.ver.len() < self.v.len() {
            self.ver.resize(self.v.len(), 0);
        }
        let i = self.v.len() - 1;
        self.bump(i);
    }

    /// The whole Vec to change (any object, any length): every version moves.
    pub fn all_mut(&mut self) -> &mut Vec<Object> {
        self.flush_all();
        self.epoch = fresh_epoch();
        self.touched_over = true;
        &mut self.v
    }

    /// Every object to change, in order (every version moves).
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, Object> {
        self.all_mut().iter_mut()
    }

    pub fn into_vec(mut self) -> Vec<Object> {
        self.flush_all();
        self.v
    }
}

impl std::ops::Deref for ObjectStore {
    type Target = Vec<Object>;
    #[inline]
    fn deref(&self) -> &Vec<Object> {
        &self.v
    }
}

impl From<Vec<Object>> for ObjectStore {
    fn from(v: Vec<Object>) -> Self {
        ObjectStore::new(v)
    }
}

impl<'a> IntoIterator for &'a ObjectStore {
    type Item = &'a Object;
    type IntoIter = std::slice::Iter<'a, Object>;
    fn into_iter(self) -> Self::IntoIter {
        self.v.iter()
    }
}

impl<'a> IntoIterator for &'a mut ObjectStore {
    type Item = &'a mut Object;
    type IntoIter = std::slice::IterMut<'a, Object>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl<I: std::slice::SliceIndex<[Object]>> std::ops::Index<I> for ObjectStore {
    type Output = I::Output;
    #[inline]
    fn index(&self, i: I) -> &I::Output {
        &self.v[i]
    }
}

impl std::ops::IndexMut<usize> for ObjectStore {
    /// `objects[i] = ..` / `&mut objects[i]`: the version of `i` moves.
    #[inline]
    fn index_mut(&mut self, i: usize) -> &mut Object {
        assert!(i < self.v.len(), "object {i} out of range ({})", self.v.len());
        self.flush(i);
        self.bump(i);
        &mut self.v[i]
    }
}

/// The objects only (as the `Vec<Object>` it replaced: world dumps and Debug compares see no versions).
impl std::fmt::Debug for ObjectStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.live.any_dirty() {
            let mut v = self.v.clone();
            self.live.flush_into(&mut v);
            return v.fmt(f);
        }
        self.v.fmt(f)
    }
}

impl PartialEq for ObjectStore {
    fn eq(&self, o: &Self) -> bool {
        // run 73 d: compared in save form
        let saved = |s: &Self| {
            let mut v = s.v.clone();
            s.live.flush_into(&mut v);
            v
        };
        match (self.live.any_dirty(), o.live.any_dirty()) {
            (false, false) => self.v == o.v,
            _ => saved(self) == saved(o),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Class, ObjData};
    use formats::save::objects::{Entity, Pos};

    fn obj() -> Object {
        Object { class: Class::Plain, game_id: None, owner: None, data: ObjData::Plain(Box::new(Entity { f_0e: 0, f_10: 0, f_0f: 0, f_0c: 0, f_11: 0, kind: 1, pos: Pos { x: 0, y: 0, f_4: 0, f_5: 0 } })), children: vec![], links: vec![] }
    }

    #[test]
    fn versions_move_on_every_write() {
        let mut s = ObjectStore::new(vec![obj(), obj(), obj()]);
        let v: Vec<u64> = (0..3).map(|i| s.version(i)).collect();
        // reads leave every version alone
        let _ = (&s[1], s.get(2), s.iter().count(), s.len());
        assert_eq!(v, (0..3).map(|i| s.version(i)).collect::<Vec<_>>());
        // one object: only its version moves
        s.get_mut(1).unwrap().game_id = Some(5);
        assert_eq!((s.version(0), s.version(2)), (v[0], v[2]));
        assert_ne!(s.version(1), v[1]);
        let v1 = s.version(1);
        s[1].game_id = Some(6);
        assert_ne!(s.version(1), v1);
        s.at_mut(ObjId(0)).game_id = Some(1);
        assert_ne!(s.version(0), v[0]);
        let (a, b) = (s.version(0), s.version(2));
        let _ = s.pair_mut(2, 0);
        assert!(s.version(0) != a && s.version(2) != b);
        // a new object; the whole Vec moves every version
        s.push(obj());
        let all: Vec<u64> = (0..4).map(|i| s.version(i)).collect();
        s.all_mut().truncate(4);
        assert!((0..4).all(|i| s.version(i) != all[i]));
        let all: Vec<u64> = (0..4).map(|i| s.version(i)).collect();
        for _ in s.iter_mut() {}
        assert!((0..4).all(|i| s.version(i) != all[i]));
        // a clone never shows the versions of its source
        let c = s.clone();
        assert!((0..4).all(|i| c.version(i) != s.version(i)));
        assert!(c == s);
        // Debug shows the objects only (world dumps compare it)
        assert_eq!(format!("{c:?}"), format!("{s:?}"));
        assert_eq!(format!("{s:?}"), format!("{:?}", *s));
    }
}
