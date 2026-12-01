// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 78 d (speed experiment): the game's allocator. Small blocks (up to [`MAX`] bytes) come from size classes of
//! 16 bytes, each a LIFO free list over chunks taken from the system heap and handed out in address order; larger
//! blocks go to the system heap. Why: the Windows heap's low-fragmentation front end places blocks of one size at
//! random spots of its buckets, so the people the tick walks one after the other (residents in object order) had their
//! data boxes, goal buffers and route steps scattered (run 78 d: data boxes a median 3 KB apart, goal buffers 1.2 MB);
//! here blocks made one after the other (the load, the first tick's stores) lie one after the other. Only where blocks
//! lie changes, never what they hold: the simulation is the same.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(test)]
use std::sync::atomic::{AtomicIsize, AtomicUsize};

/// Largest size (bytes) served from the size classes.
const MAX: usize = 1024;
/// Size class step (and the alignment every class block has).
const STEP: usize = 16;
const CLASSES: usize = MAX / STEP;
/// Bytes taken from the system heap at once for one class.
const CHUNK: usize = 64 * 1024;

struct Class {
    /// Head of the free list (each free block holds the next one's address in its first word).
    free: *mut u8,
    /// Next never-used block of the current chunk, and the chunk's end.
    bump: *mut u8,
    end: *mut u8,
}

pub struct Slab {
    lock: AtomicBool,
    classes: UnsafeCell<[Class; CLASSES]>,
    #[cfg(test)]
    stats: TestStats,
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, Default)]
pub struct AllocationStats {
    pub live_blocks: isize,
    pub live_bytes: isize,
    pub total_allocations: usize,
    pub total_deallocations: usize,
}

#[cfg(test)]
struct TestStats {
    live_blocks: AtomicIsize,
    live_bytes: AtomicIsize,
    total_allocations: AtomicUsize,
    total_deallocations: AtomicUsize,
}

#[cfg(test)]
impl TestStats {
    const fn new() -> Self {
        Self {
            live_blocks: AtomicIsize::new(0),
            live_bytes: AtomicIsize::new(0),
            total_allocations: AtomicUsize::new(0),
            total_deallocations: AtomicUsize::new(0),
        }
    }

    fn allocated(&self, size: usize) {
        self.live_blocks.fetch_add(1, Ordering::Relaxed);
        self.live_bytes.fetch_add(size as isize, Ordering::Relaxed);
        self.total_allocations.fetch_add(1, Ordering::Relaxed);
    }

    fn deallocated(&self, size: usize) {
        self.live_blocks.fetch_sub(1, Ordering::Relaxed);
        self.live_bytes.fetch_sub(size as isize, Ordering::Relaxed);
        self.total_deallocations.fetch_add(1, Ordering::Relaxed);
    }

    fn resized(&self, old: usize, new: usize) {
        self.live_bytes.fetch_add(new as isize - old as isize, Ordering::Relaxed);
    }

    fn snapshot(&self) -> AllocationStats {
        AllocationStats {
            live_blocks: self.live_blocks.load(Ordering::Relaxed),
            live_bytes: self.live_bytes.load(Ordering::Relaxed),
            total_allocations: self.total_allocations.load(Ordering::Relaxed),
            total_deallocations: self.total_deallocations.load(Ordering::Relaxed),
        }
    }
}

// SAFETY: `classes` is only touched while `lock` is held.
unsafe impl Sync for Slab {}

impl Slab {
    pub const fn new() -> Slab {
        const C: Class = Class { free: std::ptr::null_mut(), bump: std::ptr::null_mut(), end: std::ptr::null_mut() };
        Slab {
            lock: AtomicBool::new(false),
            classes: UnsafeCell::new([C; CLASSES]),
            #[cfg(test)]
            stats: TestStats::new(),
        }
    }

    #[inline]
    fn class_of(l: Layout) -> Option<usize> {
        (l.size() <= MAX && l.align() <= STEP).then(|| l.size().max(1).div_ceil(STEP) - 1)
    }

    #[inline]
    fn lock(&self) {
        let mut spins = 0u32;
        while self.lock.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
            // another thread holds it (the game allocates on one thread nearly always): spin a little, then give
            // the holder the CPU
            spins += 1;
            if spins < 64 {
                std::hint::spin_loop();
            } else {
                std::thread::yield_now();
            }
        }
    }

    #[inline]
    fn unlock(&self) {
        self.lock.store(false, Ordering::Release);
    }

    #[cfg(test)]
    pub fn allocation_stats(&self) -> AllocationStats {
        self.stats.snapshot()
    }
}

impl Default for Slab {
    fn default() -> Self {
        Slab::new()
    }
}

unsafe impl GlobalAlloc for Slab {
    #[inline]
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let Some(k) = Slab::class_of(l) else {
            let p = unsafe { System.alloc(l) };
            #[cfg(test)]
            if !p.is_null() {
                self.stats.allocated(l.size());
            }
            return p;
        };
        let size = (k + 1) * STEP;
        self.lock();
        // SAFETY: the lock is held
        let c = unsafe { &mut (*self.classes.get())[k] };
        let p = if !c.free.is_null() {
            let p = c.free;
            // SAFETY: a free block holds the next free block's address
            c.free = unsafe { *(p as *mut *mut u8) };
            p
        } else {
            if c.bump.is_null() || (c.end as usize) - (c.bump as usize) < size {
                // SAFETY: a valid non-zero layout
                let chunk = unsafe { System.alloc(Layout::from_size_align_unchecked(CHUNK, 64)) };
                if chunk.is_null() {
                    self.unlock();
                    return chunk;
                }
                c.bump = chunk;
                c.end = chunk.wrapping_add(CHUNK);
            }
            let p = c.bump;
            c.bump = p.wrapping_add(size);
            p
        };
        self.unlock();
        #[cfg(test)]
        if !p.is_null() {
            self.stats.allocated(l.size());
        }
        p
    }

    #[inline]
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        let Some(k) = Slab::class_of(l) else {
            unsafe { System.dealloc(p, l) };
            #[cfg(test)]
            self.stats.deallocated(l.size());
            return;
        };
        self.lock();
        // SAFETY: the lock is held; `p` is a block of class `k` (same layout as its alloc)
        let c = unsafe { &mut (*self.classes.get())[k] };
        unsafe { *(p as *mut *mut u8) = c.free };
        c.free = p;
        self.unlock();
        #[cfg(test)]
        self.stats.deallocated(l.size());
    }

    #[inline]
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new_size: usize) -> *mut u8 {
        let old = Slab::class_of(l);
        // SAFETY: as the GlobalAlloc contract (same align, non-zero size)
        let nl = unsafe { Layout::from_size_align_unchecked(new_size, l.align()) };
        let new = Slab::class_of(nl);
        match (old, new) {
            (Some(a), Some(b)) if a == b => {
                #[cfg(test)]
                self.stats.resized(l.size(), new_size);
                p
            }
            (None, None) => {
                let q = unsafe { System.realloc(p, l, new_size) };
                #[cfg(test)]
                if !q.is_null() {
                    self.stats.resized(l.size(), new_size);
                }
                q
            }
            _ => {
                let q = unsafe { self.alloc(nl) };
                if !q.is_null() {
                    unsafe { std::ptr::copy_nonoverlapping(p, q, l.size().min(new_size)) };
                    unsafe { self.dealloc(p, l) };
                }
                q
            }
        }
    }
}
