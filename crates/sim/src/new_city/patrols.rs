// SPDX-License-Identifier: GPL-3.0-or-later
//! `Police_allocate_patrols` 0x577450 for the new city: the area-patrol part of `police_week::patrols_week_with`
//! (same inputs, same `patrol::alloc::allocate`) with the new patrols placed by [`super::patrol_pos::start_pos`]
//! (the tile kind through the linked part's anchor, draw-exact on all 36 emulator calls of seed 1).
//!
//! Run 35 K3: the objects as the police weekly makes them (`police_week::area_patrol_set_up` / `area_patrol_dismiss`,
//! one by one in the allocation's order): a set-up is a new detective (copy of the pool policeman, its draws taken in
//! the allocation before `Patrol_start_pos`) appended to list `+0x138` with a queued type-0xE order of the cell, at
//! the start position; a dismissal a new policeman in the pool. The cells become the police's `grid` links and the
//! pool is written back. Emulator: the end-of-build dump of the front end's city (EmuNewCity8 `nc34l/fe4`, lists
//! `+0x118..+0x198`; `tests/run35_newcity_patrols.rs`).

use crate::patrol::alloc::{self, AllocFixes, AllocInput, BlockInfo, Officer, Patrols};
use crate::world::{ObjId, World};
use formats::save::objects::BitGrid;

/// What [`area_patrols`] did, with the draws of each part (for the emulator comparison).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AreaPatrols {
    pub total: i32,
    pub created: Vec<(ObjId, usize, usize)>,
    pub dismissed: usize,
    pub per_gang: [i32; crate::gang_slots::MAX_GANGS],
    /// The seed before each `Patrol_start_pos` call.
    pub start_seeds: Vec<u32>,
    pub not_placed: u32,
    /// The pool sorts: gang, seed before, draws (emulator seed 1: 127 / 130 / 132 / 129).
    pub pool_sorts: Vec<(usize, u32, u32)>,
}

/// The officer's sort key as `Patrol_cmp` 0x5783F0 reads it: `Actor_attitude` 0x5A4400 of his current hostility
/// `+0x18` and fear `+0x1C` ((h − f + 256) >> 1), not the stored `+0x20` bytes `police_week` uses.
pub fn key(w: &World, o: ObjId) -> [u8; crate::gang_slots::MAX_GANGS] {
    w.obj(o).data.actor().map_or([0; crate::gang_slots::MAX_GANGS], |a| {
        let (h, f) = (a.hostility.bytes(), a.fear.bytes());
        std::array::from_fn(|g| crate::police_week::actor_attitude(h, f, g as u8) as u8)
    })
}

/// The area patrols of the police `w.lists.t21` (pool = its child list `type11`, no cell patrols yet).
pub fn area_patrols(w: &mut World, fixes: AllocFixes) -> Option<AreaPatrols> {
    let police = w.lists.t21?;
    let pool: Vec<ObjId> = w.obj(police).child_list("type11").to_vec();
    let c = &w.game.city;
    let (bw, bh) = (c.blocks_w as i32, c.blocks_h as i32);
    let blocks: Vec<BlockInfo> = c
        .blocks
        .iter()
        .map(|b| BlockInfo { density: b.b_68, f_74: 0, gangs: std::array::from_fn(|g| u32::from(b.v_6a[g as usize]) != 0) })
        .collect();
    let mayor = w.lists.t20.and_then(|m| w.obj(m).data.actor()).map(|a| {
        let (h, f) = (a.hostility.bytes(), a.fear.bytes());
        std::array::from_fn(|g| (h[g], f[g]))
    });
    let input = AllocInput {
        blocks_w: bw,
        blocks_h: bh,
        blocks,
        pool: pool.len() as i32,
        patrols: w.obj(police).child_list("type12.1").len() as i32,
        attitude: key(w, police),
        mayor,
        gangs: w.gang_bytes(),
        divisor: w.tables.constants.police_patrol_divisor,
    };
    // tokens as `police_week::patrols_week_hooks`: one per pool object, one more per dismissal (its copy)
    let mut objs: Vec<ObjId> = pool.clone();
    let mut cells: Vec<Vec<Vec<Officer<usize>>>> = vec![vec![Vec::new(); 8]; ((bw / 4).max(0) as usize).max(10)];
    for l in &w.obj(police).links {
        if l.field == "grid" {
            if let Some(o) = l.target.obj() {
                let (cx, cy) = (l.at[0] as usize / 8, l.at[0] as usize % 8);
                if cx < cells.len() {
                    objs.push(o);
                    cells[cx][cy].push(Officer { id: objs.len() - 1, attitude: key(w, o) });
                }
            }
        }
    }
    let mut state = Patrols { pool: pool.iter().enumerate().map(|(i, &o)| Officer { id: i, attitude: key(w, o) }).collect(), cells };
    let mut src: Vec<Option<usize>> = vec![None; objs.len()];
    let none = crate::behaviour::Pos { x: -1, y: -1, sx: 0x30, sy: 0x30 };
    let at: std::cell::RefCell<Vec<(crate::behaviour::Pos, bool)>> = std::cell::RefCell::new(
        objs.iter().map(|&o| (crate::police_week::area_pos_of(w, o).unwrap_or(none), w.obj(o).data.actor().is_some_and(|a| a.bits_24b == 3))).collect(),
    );
    let map = w.place_map_shared();
    let (gw, gh) = (bw.max(0) as u32, bh.max(0) as u32);
    let cell_grid = |cx: usize, cy: usize| {
        let mut g = BitGrid { w: gw, h: gh, data: vec![0; ((gw * gh + 7) / 8) as usize].into() };
        for x in cx as i32 * 4..cx as i32 * 4 + 4 {
            for y in cy as i32 * 4..cy as i32 * 4 + 4 {
                if x < gw as i32 && y < gh as i32 {
                    let i = (y * gw as i32 + x) as usize;
                    g.data[i >> 3] |= 0x80 >> (i & 7);
                }
            }
        }
        g
    };
    let mut rng = w.rng;
    let mut rep = AreaPatrols { total: alloc::patrol_total(&input), ..AreaPatrols::default() };
    let mut starts = Vec::new();
    let res = alloc::allocate_with(
        &input,
        &mut state,
        &mut rng,
        fixes,
        |rng, t, cx, cy| {
            // 0x748A60's draws (the source's position, `police_week::area_copy_draws`), then `Patrol_start_pos`
            let (from, dead) = at.borrow()[t];
            let copy_spot = crate::police_week::area_copy_draws(&map, rng, from);
            rep.start_seeds.push(rng.seed);
            let p = super::patrol_pos::start_pos(&map, rng, &cell_grid(cx, cy), 100_000);
            if p.is_none() {
                rep.not_placed += 1;
            }
            if let (Some(p), false) = (p, dead) {
                at.borrow_mut()[t].0 = p;
            }
            starts.push((copy_spot, p));
        },
        |t| {
            let s = at.borrow()[t];
            at.borrow_mut().push(s);
            src.push(Some(t));
            src.len() - 1
        },
    );
    w.rng = rng;
    objs.resize(src.len(), police);
    let set_map = w.place_map_shared();
    let mut starts = starts.into_iter();
    for ev in &res.events {
        match *ev {
            alloc::AllocEvent::Dismissed(t) => {
                let o = objs[src[t].expect("a dismissal's copy")];
                objs[t] = crate::police_week::area_patrol_dismiss(w, police, o);
            }
            alloc::AllocEvent::Created(t, cx, cy) => {
                let (copy_spot, p) = starts.next().expect("one copy per patrol");
                objs[t] = crate::police_week::area_patrol_set_up(w, police, objs[t], cell_grid(cx, cy), copy_spot, p, &set_map);
            }
        }
    }
    let new_pool: Vec<ObjId> = state.pool.iter().map(|o| objs[o.id]).filter(|p| !w.lists.objects.contains(p)).collect();
    let p = w.obj_mut(police);
    p.links.retain(|l| l.field != "grid");
    for (cx, col) in state.cells.iter().enumerate() {
        for (cy, list) in col.iter().enumerate() {
            for (j, o) in list.iter().enumerate() {
                p.links.push(crate::world::Link { field: "grid", at: [(cx * 8 + cy) as u32, j as u32, 0], target: crate::world::Ref::To(objs[o.id]) });
            }
        }
    }
    if let Some(cl) = p.children.iter_mut().find(|c| c.field == "type11") {
        cl.ids = new_pool;
    }
    rep.created = res.created.iter().map(|&(t, cx, cy)| (objs[t], cx, cy)).collect();
    rep.dismissed = res.dismissed.len();
    rep.per_gang = res.per_gang;
    rep.pool_sorts = res.pool_sorts;
    Some(rep)
}
