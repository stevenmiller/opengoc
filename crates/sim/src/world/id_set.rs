// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 61 b: [`IdSet`], a set of object ids as a bit vector ([`super::World::removed`]: tested for most objects in
//! every tick, where the `BTreeSet` it replaces cost a tree walk each time).

use super::ObjId;

/// A set of [`ObjId`]s: the subset of `BTreeSet<ObjId>` the world uses, iterated in id order like it (its `Debug`
/// output is the same too).
#[derive(Clone, Default)]
#[derive(canonical::Encode)]
pub struct IdSet {
    bits: Vec<u64>,
    len: usize,
}

impl IdSet {
    #[inline]
    pub fn contains(&self, id: &ObjId) -> bool {
        let i = id.index();
        self.bits.get(i / 64).is_some_and(|w| w & (1 << (i % 64)) != 0)
    }

    /// True when `id` was not in the set.
    pub fn insert(&mut self, id: ObjId) -> bool {
        let i = id.index();
        if i / 64 >= self.bits.len() {
            self.bits.resize(i / 64 + 1, 0);
        }
        let w = &mut self.bits[i / 64];
        let new = *w & (1 << (i % 64)) == 0;
        *w |= 1 << (i % 64);
        self.len += usize::from(new);
        new
    }

    /// True when `id` was in the set (run 65 a).
    pub fn remove(&mut self, id: &ObjId) -> bool {
        let i = id.index();
        let Some(w) = self.bits.get_mut(i / 64) else { return false };
        let was = *w & (1 << (i % 64)) != 0;
        *w &= !(1 << (i % 64));
        self.len -= usize::from(was);
        was
    }

    pub fn clear(&mut self) {
        self.bits.clear();
        self.len = 0;
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The ids in rising order.
    pub fn iter(&self) -> impl Iterator<Item = ObjId> + '_ {
        self.bits.iter().enumerate().flat_map(|(wi, &w)| {
            let mut w = w;
            std::iter::from_fn(move || {
                if w == 0 {
                    return None;
                }
                let b = w.trailing_zeros();
                w &= w - 1;
                Some(ObjId(wi as u32 * 64 + b))
            })
        })
    }
}

/// Equal when they hold the same ids (run 65 a: with [`IdSet::remove`] a set can keep zero words at its end).
impl PartialEq for IdSet {
    fn eq(&self, o: &Self) -> bool {
        let n = self.bits.len().min(o.bits.len());
        self.len == o.len && self.bits[..n] == o.bits[..n] && self.bits[n..].iter().chain(&o.bits[n..]).all(|&w| w == 0)
    }
}

impl Eq for IdSet {}

impl Extend<ObjId> for IdSet {
    fn extend<I: IntoIterator<Item = ObjId>>(&mut self, it: I) {
        for id in it {
            self.insert(id);
        }
    }
}

impl<'a> Extend<&'a ObjId> for IdSet {
    fn extend<I: IntoIterator<Item = &'a ObjId>>(&mut self, it: I) {
        for id in it {
            self.insert(*id);
        }
    }
}

impl FromIterator<ObjId> for IdSet {
    fn from_iter<I: IntoIterator<Item = ObjId>>(it: I) -> Self {
        let mut s = IdSet::default();
        s.extend(it);
        s
    }
}

impl std::fmt::Debug for IdSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_set().entries(self.iter()).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_btreeset() {
        let ids = [5u32, 64, 0, 200, 63, 5, 129];
        let mut s = IdSet::default();
        let mut b = std::collections::BTreeSet::new();
        for &i in &ids {
            assert_eq!(s.insert(ObjId(i)), b.insert(ObjId(i)));
        }
        assert_eq!(s.len(), b.len());
        assert_eq!(s.iter().collect::<Vec<_>>(), b.iter().copied().collect::<Vec<_>>());
        assert_eq!(format!("{s:?}"), format!("{b:?}"));
        assert!(s.contains(&ObjId(129)) && !s.contains(&ObjId(130)) && !s.contains(&ObjId(100_000)));
        assert!(s.remove(&ObjId(200)) && b.remove(&ObjId(200)) && !s.remove(&ObjId(200)) && !s.remove(&ObjId(100_000)));
        assert_eq!(s.len(), b.len());
        assert_eq!(format!("{s:?}"), format!("{b:?}"));
        assert_eq!(s, b.iter().copied().collect::<IdSet>());
        s.clear();
        assert!(s.is_empty() && s.iter().next().is_none());
    }
}
