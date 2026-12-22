// SPDX-License-Identifier: GPL-3.0-or-later
//! The officers' goal engines on the world: `Person11_tick` 0x516A70 (policemen 0x11; detectives 0x12 call it
//! from `Person12_tick`) and `Person13_tick` 0x425A90 (FBI agents 0x13; leaders 0x14 through `Person14_tick`).
//! docs/systems/patrols.md "Goal engine". The decided pieces are in [`super::engine`] (verified), the noticing
//! rules in [`super::notice`]; this module walks the world: the seen list (`+0x2C` links, count = their number),
//! the pending person (`+0x48`), the street scans over the hoods standing on street tiles, the target pick, the
//! reactions, the shoot goal's phases and the die goal.
//!
//! The tail goal runs `Hood_tail_tick` 0x5DE7D0 ([`crate::tick::hood_goals::hood_tail_tick`], run 30 E).
//! Not modelled (named stubs, counted in the tick's stub report): the
//! vehicle goal's get-in / get-out phases (car doors 0x615360 / 0x615240 / 0x615140 are not decoded), the speech
//! / sound virtual `+0x88`, the target's reaction to being shot at (its slot `+0x5C(shooter, 4)`), the corpse on
//! the tile (tile slots `+0x2C` / `+0x38`, game list `+0x24`) and the street arrest that follows
//! `Detective_stop` (marker, the hood's `+0x104` answer, chase /
//! escort). A scan finds the hoods on a tile through [`Street::at`], which reads the tile's entity list `+0x20`
//! head to tail (`World::tile_people`, as the original's iterator 0x61EF40 / 0x61EF60; run 49 b).


use super::engine::{self, phase, Force, Pace, PaceInput, ScanKind, WalkView};
use super::notice::{self, SeenList};
use crate::behaviour::Pos;
use crate::tick::goals::{self, Goal, GoalCtx};
use crate::tick::people::{self, handle, obj_of, Person, PeopleRun};
use crate::world::{Link, ObjData, ObjId, Ref, World};

/// Options of the officers' tick (original bugs reproduced by default).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OfficerOptions {
    /// BUGS.md GB2 for the police / FBI scans: a full seen list (3) takes no one more.
    pub fix_gb2: bool,
    /// Proposed GP4: the police re-acquire a lone hood with the FBI's test.
    pub fix_gp4: bool,
    /// BUGS.md GQ10: nested squad walks cannot move the outer squad tick's iterator.
    pub fix_gq10: bool,
}

/// The force of a class type byte: 0x11 / 0x12 police, 0x13 / 0x14 FBI.
pub fn force_of(class: u8) -> Option<Force> {
    match class {
        0x11 | 0x12 => Some(Force::Police),
        0x13 | 0x14 => Some(Force::Fbi),
        _ => None,
    }
}

// ------------------------------------------------------------------------------------------------------------
// The hoods on the street
// ------------------------------------------------------------------------------------------------------------

/// The hoods (types 0x1A..0x1F, not killed) on a tile, read from the live tile lists at each call. Inside a tile:
/// the tile entity list order (tile `+0x20`, head first, as the original's iterator 0x61EF40 / 0x61EF60 walks it in
/// `Detective_arrest_at_tile` 0x748C20 and the scans), i.e. [`World::tile_people`]; entities off the map (riders)
/// are on no list. Run 29 I: emulator dump of every tile list after loading "Week 25.011" equals `tile_people`
/// (`tests/run29_tile_order.rs`). Run 36 A3: was a snapshot built once per police / FBI tick; a gangster killed
/// during that pass is replaced by a new 0x1C object (`Gangster_die` 0x4C7700) that the original's scan
/// (`Police_scan_ring`) already finds on its tile in the same pass (busy sds.02 tick 6894: policeman 0x11EE picks
/// the promoted 0x1955 as his new target).
#[derive(Debug, Clone, Copy, Default)]
pub struct Street;

impl Street {
    pub fn build(_w: &World) -> Street {
        Street
    }

    pub fn at(&self, w: &World, x: i16, y: i16) -> Vec<ObjId> {
        w.tile_people
            .at(x, y)
            .iter()
            .copied()
            .filter(|&id| {
                !w.is_removed(id)
                    && w.obj(id).data.entity().is_some_and(|e| (0x1A..0x20).contains(&e.kind))
                    && w.obj(id).data.life_state() != Some(2)
            })
            .collect()
    }
}

// ------------------------------------------------------------------------------------------------------------
// World access
// ------------------------------------------------------------------------------------------------------------

/// What the officer code reads of another person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct View {
    pub class: u8,
    pub pos: Pos,
    pub life: u8,
    /// `+0x84` (hoods: the flags). Officers 0x11..0x14 (run 49 b4): their ctors (0x5160D0, 0x4252E0) build the order
    /// queue (0x568EC0: vtable, head, cursor, count) at `+0x78`, so `+0x84` is its order count (bumped by 0x568F20 /
    /// `OrderQueue_append` 0x568FE0): the saved queue of a 0x11 / 0x12; 0x13 / 0x14 save no queue (taken as 0).
    /// Every reader tests bit 0x80 (count < 128) or first checks for a hood class, so the value changes no result.
    /// Other classes: 0.
    pub flags_84: u32,
    pub has_order: bool,
    /// Head goal kind and its `+8` handle.
    pub head: Option<(u8, u32)>,
    /// Object id `+0x40`.
    pub game_id: u32,
}

pub fn view(w: &World, id: ObjId) -> Option<View> {
    if id.index() >= w.objects.len() || w.is_removed(id) {
        return None;
    }
    let o = w.obj(id);
    let c = o.data.civilian()?;
    let e = &c.base.base.base;
    // run 73 d: through people::head_goal (a resident's live entry)
    let head = people::head_goal(w, id).map(|(k, t, _)| (k, t));
    Some(View {
        class: e.kind,
        pos: Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 },
        life: c.base.base.bits_24b,
        flags_84: match &o.data {
            crate::world::ObjData::T11(t) => t.routes.len() as u32,
            crate::world::ObjData::T12(t) => t.base.routes.len() as u32,
            d => d.hood_base().map_or(0, |h| h.flags),
        },
        has_order: c.base.route.is_some(),
        head,
        game_id: c.base.base.game_id,
    })
}

fn is_hood(class: u8) -> bool {
    (0x1A..0x20).contains(&class)
}

/// The combat bytes `+0x70..+0x73` of an officer (0x70 roll, 0x71 shooting, 0x72 dodge, 0x73 weapon).
pub fn law_bytes(w: &World, id: ObjId) -> [u8; 4] {
    match &w.obj(id).data {
        ObjData::T11(p) => [p.f_70, p.f_71, p.f_72, p.f_73],
        ObjData::T12(p) => [p.base.f_70, p.base.f_71, p.base.f_72, p.base.f_73],
        ObjData::T13(p) => [p.f_70, p.f_71, p.f_72, p.f_73],
        ObjData::T14(p) => [p.base.f_70, p.base.f_71, p.base.f_72, p.base.f_73],
        _ => [0; 4],
    }
}

/// The bit field `+0x90` (police: payroll bits 0–3; FBI: "in gang g's territory" bits 0–3, last check 4–7,
/// cool-down counters 8–23).
pub fn bits_90(w: &World, id: ObjId) -> u32 {
    match &w.obj(id).data {
        ObjData::T11(p) => u32::from(p.bits_90),
        ObjData::T12(p) => u32::from(p.base.bits_90),
        ObjData::T13(p) => u32::from_le_bytes([p.bits_90[0], p.bits_90[1], p.bits_90[2], 0]),
        ObjData::T14(p) => u32::from_le_bytes([p.base.bits_90[0], p.base.bits_90[1], p.base.bits_90[2], 0]),
        _ => 0,
    }
}

pub fn set_bits_90(w: &mut World, id: ObjId, v: u32) {
    let b = v.to_le_bytes();
    match &mut w.obj_mut(id).data {
        ObjData::T11(p) => p.bits_90 = b[0],
        ObjData::T12(p) => p.base.bits_90 = b[0],
        ObjData::T13(p) => p.bits_90 = [b[0], b[1], b[2]],
        ObjData::T14(p) => p.base.bits_90 = [b[0], b[1], b[2]],
        _ => {}
    }
}

/// The actor's attitude bytes towards gang `g` (0–3): hostility `+0x18 + g`, fear `+0x1C + g`.
pub fn attitude(w: &World, id: ObjId, g: u32) -> (u8, u8) {
    match w.obj(id).data.actor() {
        Some(a) if (g as usize) < crate::gang_slots::MAX_GANGS => (a.hostility[g as usize], a.fear[g as usize]),
        _ => (0, 0),
    }
}

pub fn link_obj(w: &World, id: ObjId, field: &str) -> Option<ObjId> {
    w.obj(id).link(field).and_then(Ref::obj).filter(|&t| t.index() < w.objects.len() && !w.is_removed(t))
}

pub fn set_link(w: &mut World, id: ObjId, field: &'static str, target: Option<ObjId>) {
    let o = w.obj_mut(id);
    o.links.retain(|l| !(l.field == field && l.at == [0; 3]));
    if let Some(t) = target {
        o.links.push(Link { field, at: [0; 3], target: Ref::To(t) });
    }
}

/// The detective / leader of a squad member (`+0x88`).
pub fn boss(w: &World, id: ObjId) -> Option<ObjId> {
    link_obj(w, id, "+0x88")
}

/// The seen list of an officer: the `+0x2C` links in slot order; the count is their number.
pub fn seen(w: &World, id: ObjId) -> SeenList<ObjId> {
    let mut v: Vec<(u32, ObjId)> = w.obj(id).links.iter().filter(|l| l.field == "+0x2C").filter_map(|l| Some((l.at[1], l.target.obj()?))).collect();
    v.sort_by_key(|x| x.0);
    let mut s = SeenList::default();
    for (k, (_, t)) in v.into_iter().take(3).enumerate() {
        s.slots[k] = Some(t);
        s.count = k as u8 + 1;
    }
    s
}

/// The seen-list part of `HoodBase_week` 0x460300 step 1 (`docs/systems/hoods.md`): `+0x28` bits 5-6, the seen-list
/// **count**, are cleared, so from the week on the list is empty (the `+0x2C` array entries stay stale in the
/// original; nothing reads them with a count of 0). The port keeps the list as its `+0x2C` links, so they go. Without
/// this a hood retired later in the same week still told every seen target "gang g lost me" (the ticked loop, week 2
/// end: one gangster's list held one id where the original's was empty, and one gang's `+0x520` was 4 lower).
pub fn week_clears_seen_links(links: &mut Vec<Link>) {
    links.retain(|l| l.field != "+0x2C");
}

pub fn set_seen(w: &mut World, id: ObjId, s: &SeenList<ObjId>) {
    let o = w.obj_mut(id);
    o.links.retain(|l| l.field != "+0x2C");
    for (k, t) in s.listed().collect::<Vec<_>>().into_iter().enumerate() {
        o.links.push(Link { field: "+0x2C", at: [0, k as u32, 0], target: Ref::To(t) });
    }
}

/// The pending person `+0x48` and its code byte `+0x4C`.
pub fn pending(w: &World, id: ObjId) -> Option<(ObjId, u8)> {
    let t = link_obj(w, id, "+0x48")?;
    let code = w.obj(id).data.actor().map_or(0, |a| a.f_4c);
    Some((t, code))
}

// ------------------------------------------------------------------------------------------------------------
// Officer queue (`+0x78`) and the start of the head goal (slot +0x80)
// ------------------------------------------------------------------------------------------------------------

pub fn queue_routes(d: &mut ObjData) -> Option<&mut Vec<formats::save::objects::person::Route>> {
    match d {
        ObjData::T11(p) => Some(&mut p.routes),
        ObjData::T12(p) => Some(&mut p.base.routes),
        ObjData::T13(p) => Some(&mut p.routes),
        ObjData::T14(p) => Some(&mut p.base.routes),
        _ => None,
    }
}

/// `OrderQueue_push_front` 0x568F20: the current order (its goals deleted) goes to the front of the officer's
/// queue (`+0x78`, saved routes); its target link `+0x1C` goes with it.
pub fn queue_push_front(p: &mut Person, w: &mut World) {
    let Some(head) = p.order.take() else { return };
    crate::tick::goal_pool::free_list(p.id, &p.goals);
    p.goals.clear();
    let o = w.obj_mut(p.id);
    let Some(q) = queue_routes(&mut o.data) else { return };
    q.insert(0, formats::save::objects::person::Route { head, steps: Vec::new() });
    for l in o.links.iter_mut().filter(|l| l.field == "routes_78.step" || l.field == "routes_78.+0x1C") {
        l.at[0] += 1;
    }
    for l in o.links.iter_mut().filter(|l| l.field == "route.+0x1C") {
        l.field = "routes_78.+0x1C";
    }
    o.links.retain(|l| l.field != "route.step");
}

/// `OrderQueue_pop` 0x5691A0: the first queued order becomes the current one (with its goals and links); `None`
/// when the queue is empty. The current order must be gone already.
pub fn queue_pop(p: &mut Person, w: &mut World) {
    p.order = None;
    p.goals.clear();
    let o = w.obj_mut(p.id);
    o.links.retain(|l| l.field != "route.+0x1C" && l.field != "route.step");
    let Some(q) = queue_routes(&mut o.data) else { return };
    if q.is_empty() {
        return;
    }
    let route = q.remove(0);
    let mut gl: goals::GoalQueue = route.steps.iter().map(people::goal_from_step).collect();
    for l in o.links.iter().filter(|l| l.field == "routes_78.step" && l.at[0] == 0) {
        if let (Some(g), Some(t)) = (gl.get_mut(l.at[1] as usize), l.target.obj()) {
            if let Some(off) = people::goal_ref_offset(g.kind()) {
                g.set_u32(off, handle(t));
            }
        }
    }
    o.links.retain(|l| !(l.field == "routes_78.step" && l.at[0] == 0));
    for l in o.links.iter_mut().filter(|l| l.field == "routes_78.+0x1C" && l.at[0] == 0) {
        l.field = "route.+0x1C";
    }
    for l in o.links.iter_mut().filter(|l| l.field == "routes_78.step" || l.field == "routes_78.+0x1C") {
        l.at[0] = l.at[0].saturating_sub(1);
    }
    p.order = Some(route.head);
    p.goals = gl;
}

/// Slot `+0x80` of the officers (0x519470 / 0x4279C0): with an order and a head goal, a shoot goal first sets
/// the body set `+0x58` to the weapon `+0x73`; then `Person_start_goal` 0x5D7110.
pub fn start_goal(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if p.order.is_none() || p.goals.is_empty() {
        return;
    }
    if p.goals.front().map(Goal::kind) == Some(3) {
        p.body.body = law_bytes(w, p.id)[3];
    }
    let mut ctx = r.ctx(w);
    goals::start_goal(&mut p.body, &mut p.goals, true, &mut ctx);
}

/// `GoalList_push_stop` 0x565C30(mode, ticks).
pub fn push_stop(p: &mut Person, mode: u8, ticks: i16) {
    let mut g = Goal::new(1);
    g.b[0xA] = mode;
    g.set_i16(8, ticks);
    p.goals.push_front(g);
}

/// `GoalList_push_watch` 0x565790(mode, ticks, target): a watch goal (kind 12) at the front.
pub fn push_watch(p: &mut Person, mode: u8, ticks: i16, target: ObjId) {
    let mut g = Goal::new(12);
    g.b[0xA] = mode;
    g.set_i16(8, ticks);
    g.set_u32(0xC, crate::tick::people::handle(target));
    p.goals.push_front(g);
}

/// `GoalList_plan_to_first_walk` 0x565E40(from): the first walk goal (also inside a tail goal's own list) — a path
/// from `from` to its destination (`+0xA`, run byte `+0x10`) is planned in front of the list.
pub fn replan_to_first_walk(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let mut dest = None;
    for g in &p.goals {
        if g.kind() == 2 {
            dest = Some((g.pos(0xA), g.b[0x10]));
            break;
        }
        if g.kind() == 6 {
            if let Some(s) = g.sub.iter().find(|s| s.kind() == 2) {
                dest = Some((s.pos(0xA), s.b[0x10]));
                break;
            }
        }
    }
    if let Some((to, run)) = dest {
        let from = p.body.pos;
        people::plan_path(r.d.map, &mut w.rng, &mut p.goals, from, to, run, 0);
    }
}

/// Pop the head goal, re-plan to the next walk ([`replan_to_first_walk`]), slot `+0x80` — the shoot goal's
/// "done" exit.
fn finish_goal(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    p.goals.pop_front();
    replan_to_first_walk(p, w, r);
    start_goal(p, w, r);
}

// ------------------------------------------------------------------------------------------------------------
// Noticing on the world
// ------------------------------------------------------------------------------------------------------------

fn tiles_apart(a: Pos, b: Pos) -> (i32, i32) {
    (i32::from(b.x) - i32::from(a.x), i32::from(b.y) - i32::from(a.y))
}

/// Virtual `+0x44` (`Police_can_see` 0x5199B0 / 0x427FE0) from `from` on person `t`.
pub fn can_see(w: &mut World, r: &mut PeopleRun, from: Pos, t: ObjId) -> bool {
    let Some(v) = view(w, t) else { return false };
    let (dx, dy) = tiles_apart(from, v.pos);
    if v.life != 0 || v.flags_84 & 0x80 != 0 || dx.abs() >= 10 || dy.abs() >= 10 {
        return false;
    }
    let ctx = r.ctx(w);
    goals::line_of_sight(&ctx, from, v.pos, false)
}

/// Virtual `+0xB4` (0x5DE530; gangsters / lieutenants 0x4E0A20 also ask their hoods `+0x114`): the gang of the
/// hood he is shooting at, 0xF for another target, −1 when not shooting.
pub fn shooting_at(w: &World, id: ObjId) -> i32 {
    let own = |id: ObjId| -> i32 {
        let Some(v) = view(w, id) else { return -1 };
        match v.head {
            Some((3, t)) if t != 0 => match obj_of(t).and_then(|t| view(w, t)) {
                Some(tv) if is_hood(tv.class) => (tv.flags_84 & 0x1F) as i32,
                _ => 0xF,
            },
            _ => -1,
        }
    };
    let v = own(id);
    if v != -1 {
        return v;
    }
    if matches!(w.obj(id).class.type_id(), Some(0x1C | 0x1F)) {
        for &h in w.obj(id).child_list("hoods") {
            let v = own(h);
            if v != -1 {
                return v;
            }
        }
    }
    -1
}

/// The scan for the head goal (`Officer_scan_for_goal` 0x51A430 / 0x4289C0, also inlined in the engine): ring
/// or cone scan ([`notice::ring_scan_order`] / [`notice::cone_scan_order`]); every hood on a street tile goes
/// through [`notice::consider`] (FBI: [`notice::consider_fbi`]) and into the list.
pub fn scan(p: &Person, w: &mut World, r: &mut PeopleRun, st: &Street, list: &mut SeenList<ObjId>, o: OfficerOptions) {
    if p.order.is_none() {
        return;
    }
    let Some(head) = p.goals.front() else { return };
    let offs = match engine::scan_kind(head.kind()) {
        ScanKind::Ring => std::borrow::Cow::Borrowed(notice::ring_scan_order_static()),
        ScanKind::Cone => notice::cone_scan_order_cached(i16::from(head.i8(8)), i16::from(head.i8(9))),
        ScanKind::None => return,
    };
    // bits 4..7: gangs 4..7 of a game of more gangs (run 82 z, crate::gang_bits; 0 in a game of up to four gangs)
    let payroll = crate::gang_bits::officer_mask(w, p.id);
    let me = p.body.pos;
    for &(dx, dy) in offs.iter() {
        let (x, y) = (me.x.wrapping_add(dx), me.y.wrapping_add(dy));
        let street = r.d.map.kind_at(x.into(), y.into()) == Some(0);
        if !street {
            continue;
        }
        for h in st.at(w, x, y) {
            let Some(v) = view(w, h) else { continue };
            let listed = list.listed().any(|q| q == h);
            let in_sight = {
                let ctx = r.ctx(w);
                goals::line_of_sight(&ctx, me, v.pos, false)
            };
            let s = notice::Seen {
                alive: v.life == 0,
                shooting_at: shooting_at(w, h),
                flags_84: v.flags_84,
                shoot_goal: v.head.is_some_and(|(k, _)| k == 3),
                listed,
                in_sight,
            };
            let take = match force_of(p.body.class) {
                Some(Force::Fbi) => notice::consider_fbi(&s),
                _ => notice::consider(payroll, &s),
            };
            if take {
                list.add(h, o.fix_gb2);
            }
        }
    }
}

/// Virtual `+0x48` (`Actor_prune_seen` 0x5A3F10) on the officer's list. The dropped get their vt `+0x94` with the
/// officer's 2-bit tag of `+0x51` for the slot (run 50 b): the officers' add 0x519A30 writes no tag and
/// `Actor_ctor` 0x5A1580 zeroes `+0x51`, so the tag is 0 and a dropped hood is un-counted for gang 0
/// (`Hood_unseen_by_gang` 0x462620, the same as BUGS.md GB3; with `fix_gb3` no gang is un-counted: an officer's
/// add never counted one). Before run 50 b the dropped were not told.
pub fn prune(p: &Person, w: &mut World, r: &mut PeopleRun, list: &mut SeenList<ObjId>) {
    let me = p.body.pos;
    let mut keep = Vec::new();
    for t in list.listed().collect::<Vec<_>>() {
        if can_see(w, r, me, t) {
            keep.push(t);
        }
    }
    for d in list.prune(|t| keep.contains(&t)) {
        if !r.opts.fix_gb3 {
            crate::tick::hood_goals::unseen_by_gang(w, d, 0);
        }
    }
}

/// `Police_pick_target` 0x51A8E0 / `Fbi_pick_target` 0x428E70 on the world (`given` = re-acquire around this
/// person; see [`notice::pick_target`], [`notice::group_leader`], [`notice::lone_hood_listed`]).
pub fn pick_target(p: &Person, w: &mut World, r: &mut PeopleRun, st: &Street, given: Option<ObjId>, force: Force, o: OfficerOptions) -> Option<ObjId> {
    let me = p.body.pos;
    let mut list = seen(w, p.id);
    if let Some(g) = given {
        list.count = 0;
        let gv = view(w, g);
        let gt = gv.map_or(0, |v| v.class);
        let self_led = link_obj(w, g, "+0xC0") == Some(g);
        let lead = link_obj(w, g, "+0xBC");
        let mut cands = Vec::new();
        match notice::group_leader(gt, self_led, lead.is_some()) {
            notice::GroupLead::Alone => {
                let visible = can_see(w, r, me, g);
                if notice::lone_hood_listed(force, visible, gt, gv.map_or(0, |v| v.flags_84), o.fix_gp4) {
                    cands.push(g);
                }
            }
            l => {
                let leader = if l == notice::GroupLead::Himself { g } else { lead.unwrap_or(g) };
                if can_see(w, r, me, leader) && view(w, leader).is_some_and(|v| v.flags_84 & 0x80 == 0) {
                    cands.push(leader);
                }
                for h in w.obj(leader).child_list("hoods").to_vec() {
                    if cands.len() >= 10 {
                        break;
                    }
                    if can_see(w, r, me, h) && view(w, h).is_some_and(|v| v.flags_84 & 0x80 == 0) {
                        cands.push(h);
                    }
                }
            }
        }
        for c in cands.into_iter().take(4) {
            list.add(c, o.fix_gb2);
        }
    }
    prune(p, w, r, &mut list);
    scan(p, w, r, st, &mut list, o);
    set_seen(w, p.id, &list);
    if let Some((t, code)) = pending(w, p.id) {
        let ok = code == 0 && view(w, t).is_some_and(|v| matches!(v.class, 0x1C | 0x1D | 0x1F)) && can_see(w, r, me, t);
        if ok {
            set_link(w, p.id, "+0x48", None);
            return Some(t);
        }
    }
    let cands: Vec<notice::Candidate<ObjId>> = list
        .listed()
        .filter_map(|t| {
            let v = view(w, t)?;
            let (dx, dy) = tiles_apart(me, v.pos);
            Some(notice::Candidate { id: t, distance: dx.abs() + dy.abs(), alive: v.life == 0 })
        })
        .collect();
    notice::pick_target(None, &cands)
}

// ------------------------------------------------------------------------------------------------------------
// Reactions
// ------------------------------------------------------------------------------------------------------------

/// `Police_open_fire` 0x516770 / `Fbi_open_fire` 0x425790 on the officer in memory: alive, a target, and not
/// already shooting (`+0xB4` = −1) → a new order of type 3 on the target (its shoot goal, `0x5658B0`); the old
/// order goes to the front of the queue; slot `+0x80`.
pub fn open_fire(p: &mut Person, w: &mut World, r: &mut PeopleRun, t: Option<ObjId>) {
    // run 74 f: the order head is a local `ReportObject_ctor(0, 1)` made first, so the serial (global 0x79D59C) is
    // taken also without a target, dead or already shooting (emulator: busy week 0 tick 1856)
    let mut head = people::new_order(r.next_order_id);
    let Some(t) = t else { return };
    if p.body.life != 0 {
        return;
    }
    let busy = matches!(p.goals.front(), Some(g) if g.kind() == 3 && g.u32(8) != 0) && p.order.is_some();
    if busy {
        return;
    }
    // the new order's own `Order_ctor` 0x568670 takes the next serial; `Order_reset` gives it the template's id
    // (as `police_week::template_order`)
    *r.next_order_id = r.next_order_id.wrapping_add(1);
    head.g_79d59c = *r.next_order_id;
    head.f_10 = 3;
    // the shoot goal is made (`Order_plan` on the new order) before the old order's goals are deleted (emulator
    // X probes 0x5614D0 / 0x568F20 / 0x56BAB0, run 57 b)
    let old = std::mem::take(&mut p.goals);
    if p.order.is_some() {
        crate::tick::goal_pool::alloc_then_free(p.id, &old);
    } else {
        crate::tick::goal_pool::alloc(p.id);
    }
    queue_push_front(p, w);
    set_link(w, p.id, "route.+0x1C", Some(t));
    p.order = Some(head);
    p.goals.clear();
    let mut g = Goal::new(3);
    g.set_u32(8, handle(t));
    p.goals.push_front(g);
    start_goal(p, w, r);
}

/// Open fire on `t` with the whole squad: the detective's slot `+0xFC` (0x7457B0) and the leader's `+0x100`
/// (0x582EE0) — the boss himself, then every squad member's own open-fire slot.
pub fn squad_open_fire(p: &mut Person, w: &mut World, r: &mut PeopleRun, t: Option<ObjId>) {
    // without a target 0x7457B0 / 0x582EE0 do nothing (run 74 f: not even the boss's 0x516770 / 0x425790, whose
    // local order head would take an order serial)
    if t.is_none() {
        return;
    }
    open_fire(p, w, r, t);
    let ms = w.obj(p.id).child_list("members").to_vec();
    for &m in &ms {
        if let Some(mut mp) = Person::load(w, m) {
            open_fire(&mut mp, w, r, t);
            mp.store(w);
        }
    }
    // the walk uses the squad list's shared cursor (detective `+0xA0` / `+0xB4`, leader `+0x9C` / `+0xB0`) and
    // leaves it at the end: a squad tick of this boss in progress stops after the member being ticked (run 53 c);
    // the started flag is set even for an empty squad (run 54 b, emulator: tests/run54b_goldens.rs of_0..of_3)
    crate::tick::people::squad_cursor_to_end(p.id);
}

/// The officer's "shoot at him" slot: police `+0xFC` (0x516770; detective 0x7457B0 with his squad), FBI `+0x100`
/// (0x425790; leader 0x582EE0 with his squad).
pub fn fire_slot(p: &mut Person, w: &mut World, r: &mut PeopleRun, t: Option<ObjId>) {
    match p.body.class {
        0x12 | 0x14 => squad_open_fire(p, w, r, t),
        _ => open_fire(p, w, r, t),
    }
}

/// Push a message on a detective's / leader's queue (`Detective_queue_message` 0x745E30 / 0x5833C0 → 0x514AF0):
/// not to himself, only while alive. The queue is a stack (pushed and popped at the front); it is not saved and
/// is kept as `patrol.msgq` links of the boss (`at` = [sequence, code, 0]).
pub fn queue_message(w: &mut World, boss: ObjId, from: ObjId, code: u8) {
    if boss == from || w.obj(boss).data.life_state().unwrap_or(0) != 0 {
        return;
    }
    let o = w.obj_mut(boss);
    let seq = o.links.iter().filter(|l| l.field == "patrol.msgq").map(|l| l.at[0] + 1).max().unwrap_or(0);
    o.links.push(Link { field: "patrol.msgq", at: [seq, u32::from(code), 0], target: Ref::To(from) });
}

/// Pop the newest queued message (0x514AB0).
pub fn pop_message(w: &mut World, boss: ObjId) -> Option<(ObjId, u8)> {
    let o = w.obj_mut(boss);
    let k = o.links.iter().enumerate().filter(|(_, l)| l.field == "patrol.msgq").max_by_key(|(_, l)| l.at[0]).map(|(k, _)| k)?;
    let l = o.links.remove(k);
    Some((l.target.obj()?, l.at[1] as u8))
}

/// The report slot of the police: policeman `+0x100` (0x51AFF0: to his detective as message 7 when he has no
/// order or a patrol order; returns 0), detective `+0x100` (`Detective_stop` 0x7496F0, [`super::arrest::stops`];
/// the arrest itself is a stub). Returns the slot's result (non-zero: the walk does not go on this tick).
pub fn report(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street, t: ObjId) -> bool {
    match p.body.class {
        0x11 => {
            if let Some(b) = boss(w, p.id) {
                if p.order.as_ref().is_none_or(|o| o.f_10 == 0xE) {
                    queue_message(w, b, t, 7);
                }
            }
            false
        }
        0x12 => detective_stop(p, w, r, st, t),
        _ => false,
    }
}

/// `Detective_stop` 0x7496F0 on the world: the decision of [`super::arrest::stops`]; an arrest (marker, the
/// hood's `+0x104` answer, chase / escort) is a stub. Returns whether it did not ignore him.
pub fn detective_stop(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street, t: ObjId) -> bool {
    let Some(v) = view(w, t) else { return false };
    let g = v.flags_84 & 0x1F;
    let (hostility, fear) = attitude(w, p.id, g);
    let suspicion = w.obj(t).data.hood_base().map_or(0, |h| h.suspicion as i16);
    let i = super::arrest::StopInput {
        distance: super::point::distance(p.body.pos, v.pos),
        has_prisoner: link_obj(w, p.id, "+0xBC").is_some(),
        order_type: p.order.as_ref().map(|o| o.f_10),
        hood_type: v.class,
        flags_84: v.flags_84,
        suspicion,
        on_payroll: g < 8 && crate::gang_bits::officer_has(w, p.id, g as usize),
        hostility,
        fear,
    };
    match super::arrest::stops(&i) {
        super::arrest::Stop::Ignore => false,
        super::arrest::Stop::WhistleOnly => {
            crate::tick::sounds::say1(w, p.id, p.body.pos, 10); // "Freeze" (any gang)
            false
        }
        super::arrest::Stop::Arrest => {
            crate::tick::sounds::say1(w, p.id, p.body.pos, 10);
            super::steps::arrest(p, w, r, st, t, true)
        }
    }
}

/// `FbiLeader_stop` 0x5867D0 (slot `+0x104` of the FBI leader, 2073 bytes, decompile-read and diffed against
/// `Detective_stop` 0x7496F0, run 9 "run9_tick2"): no distance, order or attitude test — a gang hood (classes
/// 0x1A..0x1F, gang ≠ 0xF) not yet arrested, while the leader has no prisoner (`+0xB8`), gets the whistle (sound
/// 10) and the arrest of [`super::steps::arrest_fbi_stop`]; anyone else is ignored (no whistle). Returns whether
/// the arrest handled him.
pub fn fbi_leader_stop(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street, t: ObjId) -> bool {
    let Some(v) = view(w, t) else { return false };
    if link_obj(w, p.id, "+0xB8").is_some() || !is_hood(v.class) || v.flags_84 & 0x80 != 0 || v.flags_84 & 0x1F == 0xF {
        return false;
    }
    crate::tick::sounds::say1(w, p.id, p.body.pos, 10); // "Freeze"
    super::steps::arrest_fbi_stop(p, w, r, st, t)
}

// ------------------------------------------------------------------------------------------------------------
// Message handlers of policemen / agents and deliveries
// ------------------------------------------------------------------------------------------------------------

/// `+0x44`-visible sender test and the officer types.
fn is_officer(class: u8) -> bool {
    matches!(class, 0x11..=0x14)
}

/// The policeman's message handler `+0x5C` (0x516450; FBI agent 0x4255A0). Codes: 0 / 10 (someone attacks):
/// shoot back (police: unless the sender shoots at a hood of a gang that has him on its payroll); 1: release a
/// waiting stop / kind-12 goal (`+8` = 1); 4 (shot at): shoot back, and his detective / leader hears of it
/// (its handler, code 3). "Shoot back" = the force's fire slot ([`fire_slot`]) on the sender when he can be seen —
/// or, when the sender is an officer himself, on the pick ([`pick_target`]; police: around the sender's own shoot
/// target when he is shooting at someone).
pub fn officer_message(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street, from: ObjId, code: u8, o: OfficerOptions) {
    let Some(force) = force_of(p.body.class) else { return };
    if p.body.life != 0 || from == p.id {
        return;
    }
    // slot +0xA4 = `Person_in_car` 0x5DDD60 for all four officer classes (VtSlot, run 9): busy in a car → ignored
    if crate::tick::messages::busy_in_car(p) {
        return;
    }
    let me = p.body.pos;
    let sv = view(w, from);
    let sclass = sv.map_or(0, |v| v.class);
    match code {
        0 | 10 => {
            if force == Force::Police {
                // the sender shoots at a hood whose gang pays this officer: ignored
                if let Some(v) = sv.filter(|v| is_hood(v.class)) {
                    if let Some((3, th)) = v.head {
                        if let Some(tv) = obj_of(th).and_then(|t| view(w, t)).filter(|tv| is_hood(tv.class)) {
                            let _ = tv;
                            let g = v.flags_84 & 0x1F;
                            if g < 8 && crate::gang_bits::officer_has(w, p.id, g as usize) {
                                return;
                            }
                        }
                    }
                }
            }
            let head = if p.order.is_some() { p.goals.front().map(Goal::kind) } else { None };
            let responds = head.is_none_or(|k| matches!(k, 1 | 2 | 6 | 7));
            if !responds {
                return;
            }
            if is_officer(sclass) {
                let around = if force == Force::Police && head.is_some() {
                    sv.and_then(|v| v.head).filter(|&(k, t)| k == 3 && t != 0).and_then(|(_, t)| obj_of(t)).filter(|&t| view(w, t).is_some_and(|tv| is_hood(tv.class)))
                } else {
                    None
                };
                let t = pick_target(p, w, r, st, around, force, o);
                fire_slot(p, w, r, t);
            } else if can_see(w, r, me, from) {
                fire_slot(p, w, r, Some(from));
            }
        }
        1 => {
            if let Some(g) = p.goals.front_mut() {
                if g.kind() == 1 || g.kind() == 12 {
                    g.set_i16(8, 1);
                }
            }
        }
        4 => {
            if force == Force::Police {
                if is_officer(sclass) {
                    let t = pick_target(p, w, r, st, None, force, o);
                    fire_slot(p, w, r, t);
                } else if can_see(w, r, me, from) {
                    fire_slot(p, w, r, Some(from));
                }
            }
            if let Some(b) = boss(w, p.id) {
                // the boss's handler can change this member in place (a chase order copied to the squad,
                // `Detective_squad_copy_order` 0x747F90: order, goals): he is written back first and reloaded
                // after (run 39 A: busy week sadasd.01 tick 9252, policeman 0x112B kept his old shoot goal)
                r.store(w, p);
                if let Some(mut bp) = Person::load(w, b) {
                    super::messages::boss_message(&mut bp, w, r, st, from, 3, o);
                    bp.store(w);
                }
                if let Some(np) = r.load(w, p.id) {
                    *p = np;
                }
            }
        }
        _ => {}
    }
}

/// Virtual `+0x58`: policemen / agents (0x516A40 / 0x425A60) deliver the pending person `+0x48` (with its code
/// `+0x4C`) to their own handler and clear it; detectives / leaders (0x745DE0 / 0x583370) empty their message
/// stack into theirs.
pub fn deliver(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street, o: OfficerOptions) {
    if p.body.life != 0 {
        return;
    }
    match p.body.class {
        0x12 | 0x14 => {
            while let Some((from, code)) = pop_message(w, p.id) {
                super::messages::boss_message(p, w, r, st, from, code, o);
            }
        }
        _ => {
            if let Some((t, code)) = pending(w, p.id) {
                set_link(w, p.id, "+0x48", None);
                officer_message(p, w, r, st, t, code, o);
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------------------
// The engine
// ------------------------------------------------------------------------------------------------------------

fn prune_and_scan(p: &Person, w: &mut World, r: &mut PeopleRun, st: &Street, o: OfficerOptions) {
    let mut list = seen(w, p.id);
    prune(p, w, r, &mut list);
    scan(p, w, r, st, &mut list, o);
    set_seen(w, p.id, &list);
}

/// `Officer_keep_pace` 0x51AB90 / 0x429120 on the world ([`engine::keep_pace`]).
fn keep_pace(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let b = boss(w, p.id);
    let mine = engine::walking_goal(&p.goals).filter(|g| g.kind() == 2).map(WalkView::of);
    let Some(bid) = b else { return };
    let Some(bp) = Person::load(w, bid) else { return };
    let i = PaceInput {
        active: p.body.life == 0 && p.order.is_some(),
        action: p.body.action,
        me: p.body.pos,
        mine,
        boss: bp.body.pos,
        boss_has_order: bp.order.is_some(),
        boss_goal: engine::walking_goal(&bp.goals).map(|g| (g.kind(), WalkView::of(g))),
        on_pavement: r.d.map.on_pavement(p.body.pos),
    };
    match engine::keep_pace(&i) {
        Pace::Nothing => {}
        Pace::Action(a) => {
            p.body.action = a;
            p.body.anim = people::anim_index(r.d.actions, p.body.body, a);
        }
        Pace::Stop => {
            push_stop(p, 0, 0x14);
            start_goal(p, w, r);
        }
    }
}

/// FBI agents every 32 ticks (0x429690): bit g of `+0x90` when the agent stands in gang g's territory (the
/// gang's grid `+0x54C`, blocks of 5 × 5 tiles).
fn fbi_territory_bits(p: &Person, w: &mut World) {
    let (bx, by) = (i32::from(p.body.pos.x / 5), i32::from(p.body.pos.y / 5));
    let mut v = bits_90(w, p.id);
    let mut wide = Vec::new();
    for g in 0..w.gang_count() {
        let boss = w.gangs[g].boss;
        if let ObjData::Gang(gang) = &w.obj(boss).data {
            if crate::territory::bit(crate::week::territory_grid(gang), bx, by) {
                // gangs 4..7 of a game of more gangs: beside the record (run 82 z; `1 << g` would hit bits 4..7)
                if g < 4 {
                    v |= 1 << g;
                } else {
                    wide.push(g);
                }
            }
        }
    }
    set_bits_90(w, p.id, v);
    for g in wide {
        crate::gang_bits::set_officer_bit(w, p.id, g, true);
    }
}

/// `Person11_tick` 0x516A70 / `Person13_tick` 0x425A90 on an officer in memory (the caller loads and stores
/// him). See the module documentation and patrols.md for each goal kind.
pub fn engine(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street, o: OfficerOptions) {
    let Some(force) = force_of(p.body.class) else { return };
    let dirs = r.d.anims.dirs(p.body.anim);
    crate::tick::civilian_wrap_frames(&mut p.body.dir, &mut p.body.dir2, dirs);
    if p.body.life == 2 {
        return;
    }
    if p.order.is_none() {
        start_goal(p, w, r);
        return;
    }
    if force == Force::Fbi && p.body.counter & 0x1F == 0 {
        fbi_territory_bits(p, w);
    }
    let Some(head) = p.goals.front().cloned() else {
        push_stop(p, 1, 0);
        if let Some(ord) = p.order.as_mut() {
            ord.f_10 = 4;
        }
        start_goal(p, w, r);
        return;
    };
    let speed = w.game.city.g_16d8.max(1);
    match head.kind() {
        1 => {
            p.body.counter = p.body.counter.wrapping_add(1);
            let s = engine::schedule(force, 1, p.body.counter, speed);
            if s.scan {
                prune_and_scan(p, w, r, st, o);
            }
            let walk_on = if !s.deliver {
                true
            } else {
                // run 57 b: 0x516A70 compares the head goal POINTER read before slot +0x58: a new head goal in the
                // old head's block passes too ([`crate::tick::goal_pool`]; busy v2 week 4 tick 4426, detective
                // 0x1214: his stop goal's block goes to a member's shoot goal, back to the pool with the squad copy
                // of a chase order, and to his own shoot goal of the next message -> Civilian_tick on it)
                // An emptied list fails (a NULL head; newcity hum2 week 9 tick 13126, detective 0x1212: chase order).
                let before = crate::tick::goal_pool::watch(p.id);
                deliver(p, w, r, st, o);
                let reused = crate::tick::goal_pool::finish(before);
                let kept = p.goals.front().map(Goal::kind) == Some(1);
                let same = match force {
                    Force::Police => reused && !p.goals.is_empty() || kept && p.goals.front() == Some(&head),
                    Force::Fbi => kept,
                };
                p.order.is_some() && same
            };
            if walk_on {
                people::civilian_tick(p, w, r);
            }
        }
        2 => walk(p, w, r, st, force, speed, o),
        3 => shoot(p, w, r, st, force, o),
        4 => die(p, w, r),
        6 => {
            let s = engine::schedule(force, 6, p.body.counter, speed);
            if s.scan {
                prune_and_scan(p, w, r, st, o);
            }
            if s.keep_pace {
                keep_pace(p, w, r);
            }
            if s.deliver {
                deliver(p, w, r, st, o);
            }
            if p.order.is_some() && p.goals.front() == Some(&head) {
                // Hood_tail_tick 0x5DE7D0 (emulator run 30 E, cases t_ht*)
                crate::tick::hood_goals::hood_tail_tick(p, w, r);
            }
        }
        10 => vehicle(p, w, r, st, force, &head, o),
        _ => people::civilian_tick(p, w, r),
    }
}

fn walk(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street, force: Force, speed: u8, o: OfficerOptions) {
    let s = engine::schedule(force, 2, p.body.counter, speed);
    if s.scan {
        prune_and_scan(p, w, r, st, o);
    }
    if s.keep_pace {
        keep_pace(p, w, r);
    }
    if s.deliver {
        deliver(p, w, r, st, o);
    }
    if s.react {
        if let Some(t) = pick_target(p, w, r, st, None, force, o) {
            let tv = view(w, t);
            let copkiller = tv.is_some_and(|v| matches!(v.class, 0x1A..=0x1D | 0x1F) && v.flags_84 & 0x20 != 0);
            match force {
                Force::Police => {
                    if copkiller {
                        fire_slot(p, w, r, Some(t));
                        return;
                    }
                    if report(p, w, r, st, t) {
                        return;
                    }
                }
                Force::Fbi => {
                    if copkiller {
                        fire_slot(p, w, r, Some(t));
                        return;
                    }
                }
            }
        }
    }
    let before = (p.body.pos.x, p.body.pos.y);
    people::civilian_tick(p, w, r);
    if (p.body.pos.x, p.body.pos.y) != before {
        // slot +0x88(1, 1, 9, 0) = Person_alarm_area 0x5DD630 (Person11_tick 0x516D27): code 9 on the 3 x 3 tiles
        crate::tick::squad_enter::alarm_area(w, r, p.id, p.body.pos, 1, 1, 9);
    }
}

/// The die goal (kind 4) of an officer: the fall slides him along the goal's direction (the animation's step
/// table, run 35 M), the frame runs to the last one; then the first time the body lies down
/// ([`engine::fall_facing`], action 0xD); the second time (or at once when burning, body set 0xC) he is killed.
fn die(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let speed = w.game.city.g_16d8.max(1);
    p.body.counter = p.body.counter.wrapping_add(1);
    p.body.frame = p.body.frame.wrapping_add(speed);
    // run 35 M (Person11_tick 0x516A70 case 4, 0x5176xx; Person13_tick the same): the body moves by the animation's
    // step x speed along the goal's (dx, dy), as the hoods' die goal (hood_goals::die_slide). Run 36 F: 48 emulator
    // cases of the whole tick (`melee_golden::officer_die_slide_golden`, 0x11 and 0x13) equal in position, frame,
    // facing and goals
    let step = i32::from(r.d.anims.step(p.body.anim, p.body.dir, p.body.frame)) * i32::from(speed);
    if let Some(g) = p.goals.front() {
        let (gx, gy) = (i32::from(g.i8(8)), i32::from(g.i8(9)));
        let np = goals::pos_add(p.body.pos, (gx * step) as i16, (gy * step) as i16);
        if (np.x, np.y) != (p.body.pos.x, p.body.pos.y) {
            w.walk_onto_tile(p.id);
        }
        p.body.pos = np;
    }
    let n = r.d.anims.frames(p.body.anim, p.body.dir);
    if i32::from(p.body.frame) < i32::from(n) - 1 {
        return;
    }
    p.body.frame = n.wrapping_sub(1);
    let fallen = p.goals.front().is_some_and(|g| g.b[0xA] != 0);
    if !fallen && p.body.body != 0xC {
        let (d, d2) = engine::fall_facing(p.body.dir, p.body.action);
        if let Some(g) = p.goals.front_mut() {
            g.b[0xA] = 1;
        }
        p.body.dir = d;
        p.body.dir2 = d2;
        p.body.action = 0xD;
        p.body.anim = people::anim_index(r.d.actions, p.body.body, 0xD);
        p.body.frame = 0;
        return;
    }
    killed(p, w, r);
}

/// An officer is killed (end of the die goal): life state 2, seen count 0, off the police / FBI lists and his
/// boss's squad, goals and queued orders deleted, `+0x88` = 0; a detective / leader also drops his squad list
/// and `+0xBC` / `+0xC0` (`+0xB8` / `+0xBC`). The corpse: on the tile under him slot `+0x2C(+0x28() | 2)`, slots
/// `+0x34` / `+0x38` ([`World::lay_body`]), then the game list `+0x24` (append unique; 0x516A70 at 0x517794 /
/// 0x517935, 0x425A90 at 0x4264xx, both inlined), before the list removals. The `+0x28` bits 5-6 cleared there
/// are not modelled (as for the hoods).
fn killed(p: &mut Person, w: &mut World, _r: &mut PeopleRun) {
    p.body.life = 2;
    let id = p.id;
    if w.tile_base_mut(p.body.pos.x, p.body.pos.y).is_some() {
        w.lay_body(id, p.body.pos.x, p.body.pos.y);
        w.list_add_unique(crate::world::GameList::Objects, id);
    }
    let o = w.obj_mut(id);
    o.links.retain(|l| l.field != "+0x2C");
    for list in [w.lists.t21, w.lists.t22].into_iter().flatten() {
        for c in &mut w.obj_mut(list).children {
            c.ids.retain(|&x| x != id);
        }
    }
    if let Some(b) = boss(w, id) {
        for c in &mut w.obj_mut(b).children {
            if c.field == "members" {
                c.ids.retain(|&x| x != id);
            }
        }
    }
    p.goals.clear();
    // the current order `+0x54` STAYS on the body: its head and serial are what the original's save holds for a dead
    // officer (`route` steps empty, the head unchanged), and `Person::store` writes the route from the order. It was
    // cleared here, so a dead detective's route vanished (the ticked loop, week 2 ticks 3008-3072: one route of one
    // chunk-15 object on the port's side vs the original's).
    let o = w.obj_mut(id);
    if let Some(q) = queue_routes(&mut o.data) {
        q.clear();
    }
    o.links.retain(|l| !l.field.starts_with("routes_78") && !l.field.starts_with("route."));
    set_link(w, id, "+0x88", None);
    if matches!(p.body.class, 0x12 | 0x14) {
        for c in &mut w.obj_mut(id).children {
            if c.field == "members" {
                c.ids.clear();
            }
        }
        let (a, b) = if p.body.class == 0x12 { ("+0xBC", "+0xC0") } else { ("+0xB8", "+0xBC") };
        set_link(w, id, a, None);
        set_link(w, id, b, None);
    }
}

/// The vehicle goal (kind 10): phase 2 (riding) counts, scans and delivers like a stop goal and a squad
/// policeman rides at his detective's car's position; phases 1 (getting in) and 3 (getting out) are stubs (car
/// doors not decoded); any other phase ends the goal.
fn vehicle(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street, force: Force, head: &Goal, o: OfficerOptions) {
    match head.b[0xC] {
        1 => {
            // get in: the door part `+0x16` of the car (goal `+8`) open -> phase 2 (and off the map, 0x712810)
            let part = head.b[0x16];
            if let Some(car) = people::obj_of(head.u32(8)).filter(|c| c.index() < w.objects.len() && !w.is_removed(*c)) {
                if super::car_doors::door_open(w, r.d.vehicle_anims, car, part) {
                    if let Some(g) = p.goals.front_mut() {
                        g.b[0xC] = 2;
                    }
                    w.unlink_from_map(p.id);
                } else {
                    super::car_doors::request(w, car, part);
                }
            }
        }
        2 => {
            p.body.counter = p.body.counter.wrapping_add(1);
            let speed = w.game.city.g_16d8.max(1);
            let s = engine::schedule(force, 10, p.body.counter, speed);
            if s.scan {
                prune_and_scan(p, w, r, st, o);
            }
            if s.deliver {
                deliver(p, w, r, st, o);
            }
            if p.body.class == 0x11 {
                if let Some(car) = boss(w, p.id).and_then(|b| w.obj(b).child_list("vehicle").first().copied()) {
                    if let Some(e) = w.obj(car).data.entity() {
                        p.body.pos = Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 };
                    }
                }
            }
        }
        3 => {
            // get out: door open -> he stands at the door and the goal ends (no new goal starts here). The door
            // position goes through his vtable `+4`: `Civilian_set_pos` 0x5D1E50 for both classes (policeman 0x11:
            // 0x51B640 calls it; FBI agent 0x13: Person13_tick 0x42769B, emulator run 37 A2), so `+0x6C` becomes the
            // door tile's street kind (busy week sds.02 tick 8910: the riders kept the kind of the tile they got in
            // on, and at tick 8912 the walk rules saw a kerb that is not there)
            let part = head.b[0x16];
            if let Some(car) = people::obj_of(head.u32(8)).filter(|c| c.index() < w.objects.len() && !w.is_removed(*c)) {
                if super::car_doors::door_open(w, r.d.vehicle_anims, car, part) {
                    if let Some(d) = super::car_doors::door_pos(w, r.d.vehicle_anims, car, part) {
                        people::civilian_set_pos(&mut p.body, r.d.map, d);
                    }
                    w.place_on_map(p.id);
                    p.goals.pop_front();
                } else {
                    super::car_doors::request(w, car, part);
                }
            }
        }
        _ => {
            p.goals.pop_front();
            start_goal(p, w, r);
        }
    }
}

// ------------------------------------------------------------------------------------------------------------
// the shooting goal
// ------------------------------------------------------------------------------------------------------------

fn set_phase(p: &mut Person, w: &World, r: &PeopleRun, ph: u8) {
    let weapon = law_bytes(w, p.id)[3];
    let ctx = AnimView(r.d);
    let is_shoot = p.order.is_some() && p.goals.front().is_some_and(|g| g.kind() == 3);
    let g = if is_shoot { p.goals.front_mut() } else { None };
    engine::set_shoot_phase(&mut p.body, g, ph, weapon, &ctx);
}

/// The animation part of a goal context (the phase setter needs nothing else).
struct AnimView<'a, 'b>(&'a people::TickData<'b>);

impl GoalCtx for AnimView<'_, '_> {
    fn rng(&mut self) -> &mut crate::rng::GameRng {
        unreachable!("the phase setter draws nothing")
    }
    fn speed(&self) -> u8 {
        1
    }
    fn sin(&self) -> &[i32] {
        self.0.sin
    }
    fn dir_count(&self, anim: u8) -> u8 {
        self.0.anims.dirs(anim)
    }
    fn frame_count(&self, anim: u8, dir: u8) -> u8 {
        self.0.anims.frames(anim, dir)
    }
    fn anim_index(&self, body: u8, action: u8) -> u8 {
        people::anim_index(self.0.actions, body, action)
    }
    fn other(&self, _h: u32) -> Option<goals::Other> {
        None
    }
    fn with_other_head(&mut self, _h: u32, _f: &mut dyn FnMut(&mut Goal)) {}
    fn other_face(&mut self, _h: u32, _to: Pos) {}
    fn other_start_goal(&mut self, _h: u32) {}
    fn message(&mut self, _to: u32, _from: u32, _code: u32) {}
    fn call(&mut self, _on: u32, _slot: u16, _arg: u32) {}
    fn tile(&self, x: i16, y: i16) -> Option<(u8, u8, u8)> {
        self.0.map.tile(x.into(), y.into()).map(|t| (t.kind, t.street_kind, t.flags28))
    }
    fn change_tile(&mut self, _me: u32, _from: (i16, i16), _to: (i16, i16)) {}
    fn on_network(&self, x: i16, y: i16) -> bool {
        crate::path::on_network(self.0.map, x, y)
    }
    fn spiral_to_street(&mut self, _p: &mut Pos) {}
    fn random_street_pos(&mut self) -> Pos {
        crate::path::NONE
    }
    fn plan_path(&mut self, _goals: &mut goals::GoalQueue, _from: Pos, _to: Pos, _run: u8, _look: u8) {}
    fn melee_attack(&mut self, _me: &mut goals::Body, _goal: &mut Goal) {}
    fn release_held(&mut self, _me: u32) {}
    fn step_back(&mut self, _me: &mut goals::Body, _goals: &mut goals::GoalQueue) {}
}

fn target_of(p: &Person) -> Option<ObjId> {
    p.goals.front().and_then(|g| obj_of(g.u32(8)))
}

fn set_target(p: &mut Person, t: Option<ObjId>) {
    if let Some(g) = p.goals.front_mut() {
        g.set_u32(8, t.map_or(0, handle));
    }
}

fn goal_phase(p: &Person) -> u8 {
    p.goals.front().map_or(0, |g| g.b[0xC])
}

/// Virtual `+0xC0` on the world (0x51B220 / 0x429930).
pub fn reach(p: &Person, w: &mut World, r: &mut PeopleRun, to: Pos) -> bool {
    let weapon = law_bytes(w, p.id)[3];
    let in_sight = {
        let ctx = r.ctx(w);
        goals::line_of_sight(&ctx, p.body.pos, to, false)
    };
    engine::can_shoot_with_tables(&w.tables, weapon, super::point::distance(p.body.pos, to), in_sight)
}

/// After a new target was found: phases 0–2 stay; 3, 4 → AIM; 5 → DRAW; anything else ends the goal (`true`).
fn retarget_phase(p: &mut Person, w: &mut World, r: &mut PeopleRun) -> bool {
    match goal_phase(p) {
        0..=2 => false,
        3 | 4 => {
            set_phase(p, w, r, phase::AIM);
            false
        }
        5 => {
            set_phase(p, w, r, phase::DRAW);
            false
        }
        _ => {
            finish_goal(p, w, r);
            true
        }
    }
}

/// Moves the officer by `(vx, vy)` sub-units (carry into the tile), facing the new spot, running (action 1), the
/// frame advanced — the step of phases 0 (stepping aside from his detective) and 4 (approach).
fn step_to(p: &mut Person, w: &mut World, r: &mut PeopleRun, np: Pos) {
    let speed = w.game.city.g_16d8.max(1);
    p.body.action = 1;
    p.body.anim = people::anim_index(r.d.actions, p.body.body, 1);
    {
        let ctx = AnimView(r.d);
        let (d, d2) = goals::face_dirs(ctx.dir_count(p.body.anim), p.body.pos, np);
        p.body.dir = d;
        p.body.dir2 = d2;
    }
    p.body.frame = p.body.frame.wrapping_add(speed);
    if r.d.anims.frames(p.body.anim, p.body.dir) <= p.body.frame {
        p.body.frame = 0;
    }
    // run 35 B2 (Person11_tick 0x516A70 phases 0 / 4, 0x516D9x / 0x5170xx): a tile change only leaves / joins the
    // tile lists (slots +0x34 / +0x30); the street kind +0x6C keeps the value of his last walk, so a detective who
    // walks on after a shot does not take the "run on this street" start (busy week 0 tick 3394); someone taken off
    // the map is listed again by that tile change ([`World::walk_onto_tile`])
    if (np.x, np.y) != (p.body.pos.x, p.body.pos.y) {
        w.walk_onto_tile(p.id);
    }
    p.body.pos = np;
}

/// The position `len` sub-units from `from` at the angle from `a` to `b` (`Pos_angle_to` 0x60A970,
/// `Angle_vec_x/_y` 0x60AC10 / 0x60AC50, carried by `Pos_carry` 0x609A00).
fn moved(r: &PeopleRun, from: Pos, a: Pos, b: Pos, len: i32) -> Pos {
    let ang = goals::angle_to(r.d.sin, a, b) as u8;
    let vx = goals::vec_x(r.d.sin, ang, len);
    let vy = goals::vec_y(r.d.sin, ang, len);
    goals::pos_add(from, vx as i16, vy as i16)
}

/// The shoot goal (kind 3) of 0x516A70 / 0x425A90 (patrols.md "Shoot goal"): re-acquire the target, then the
/// phase step ([`engine::phase`]).
fn shoot(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street, force: Force, o: OfficerOptions) {
    p.body.counter = p.body.counter.wrapping_add(1);
    let mut t = target_of(p);
    if t.is_none() {
        let n = pick_target(p, w, r, st, None, force, o);
        set_target(p, n);
        if n.is_some() && retarget_phase(p, w, r) {
            return;
        }
    } else if p.body.counter & 7 == 0 {
        let cur = t.unwrap();
        let mut n = Some(cur);
        if view(w, cur).is_none_or(|v| v.life != 0) {
            // Game_object_by_id 0x664E30 on his id +0x40: a replaced hood's successor (run 36 A2: a gangster
            // promoted from the target's squad; busy sds.02 tick 6894, the original's policeman shot on at the new
            // object, the port's dropped him and ended the goal)
            w.refresh_index();
            n = if w.is_removed(cur) { None } else { crate::fix_refs::lookup_self(w, cur) };
            if let Some(x) = n {
                if view(w, x).is_none_or(|v| v.life != 0) {
                    n = pick_target(p, w, r, st, Some(x), force, o);
                }
            }
            set_target(p, n);
        }
        if let Some(x) = n {
            if !can_see(w, r, p.body.pos, x) {
                let m = pick_target(p, w, r, st, Some(x), force, o);
                set_target(p, m);
                if m.is_some() && retarget_phase(p, w, r) {
                    return;
                }
            }
        }
    }
    t = target_of(p);
    if t.is_none() {
        match goal_phase(p) {
            1..=3 => set_phase(p, w, r, phase::HOLSTER),
            5 => {}
            _ => {
                finish_goal(p, w, r);
                return;
            }
        }
    }
    shoot_phase(p, w, r, st, force, o);
}

fn shoot_phase(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street, force: Force, o: OfficerOptions) {
    let speed = w.game.city.g_16d8.max(1);
    let weapon = law_bytes(w, p.id)[3];
    let t = target_of(p);
    let tpos = t.and_then(|t| view(w, t)).map(|v| v.pos);
    match goal_phase(p) {
        phase::START => {
            let Some(to) = tpos else { return };
            let in_sight = {
                let ctx = r.ctx(w);
                goals::line_of_sight(&ctx, p.body.pos, to, false)
            };
            if !in_sight {
                set_target(p, None);
                return;
            }
            let squad_class = if force == Force::Police { 0x11 } else { 0x13 };
            let close_boss = (p.body.class == squad_class)
                .then(|| boss(w, p.id))
                .flatten()
                .and_then(|b| view(w, b))
                .filter(|b| super::point::distance(p.body.pos, b.pos) < 0x10);
            if let Some(b) = close_boss {
                // too close to his detective: a step at the angle from him to his detective (decided run 48 b,
                // disassembly 0x5173EF..0x5173FE: `this` of 0x60A970 = his own `+4`, argument = the detective's `+4`)
                let np = moved(r, p.body.pos, b.pos, p.body.pos, i32::from(speed) * 4);
                if r.d.map.on_pavement(np) {
                    step_to(p, w, r, np);
                    return;
                }
            }
            let ph = if reach(p, w, r, to) { phase::DRAW } else { phase::APPROACH };
            set_phase(p, w, r, ph);
        }
        phase::DRAW => {
            p.body.frame = p.body.frame.wrapping_add(speed);
            if r.d.anims.frames(p.body.anim, p.body.dir) <= p.body.frame {
                set_phase(p, w, r, phase::AIM);
            }
        }
        phase::AIM => {
            let Some(to) = tpos else { return };
            if turn_towards(p, r, to) {
                set_phase(p, w, r, phase::FIRE);
            }
        }
        phase::FIRE => {
            let Some(tid) = t else { return };
            p.body.frame = p.body.frame.wrapping_add(speed);
            if p.body.counter & 0xF == 0 {
                // slot +0x88(10, 3, 0, 0) = Person_alarm_area 0x5DD630 (0x51729C): code 0 on 21 x 21 tiles
                crate::tick::squad_enter::alarm_area(w, r, p.id, p.body.pos, 10, 3, 0);
            }
            if r.d.anims.frames(p.body.anim, p.body.dir) <= p.body.frame {
                p.body.frame = 0;
            }
            if engine::fire_frame(p.body.body, p.body.action, p.body.frame) {
                // the `+0x74` shot counter (the ambient scan's shot sounds)
                w.count_shot(p.id);
            }
            if p.body.frame != 0 {
                return;
            }
            if fire(p, w, r, tid) {
                // the target's slot +0x30 (its death; run 35 B: was a stub, busy week Week 25.011 tick 5280: a
                // detective's shot killed a gangster)
                r.store(w, p);
                crate::tick::hood_goals::die(w, r, tid);
                if let Some(np) = r.load(w, p.id) {
                    *p = np;
                }
                let n = pick_target(p, w, r, st, Some(tid), force, o);
                set_target(p, n);
                if let Some(nv) = n.and_then(|n| view(w, n)) {
                    let ph = if reach(p, w, r, nv.pos) { phase::AIM } else { phase::HOLSTER };
                    set_phase(p, w, r, ph);
                }
                return;
            }
            let range = tpos.map_or(i32::MAX, |to| super::point::distance(p.body.pos, to) / 0x60);
            let ph = if crate::combat::keeps_shooting(weapon, range) { phase::AIM } else { phase::APPROACH };
            set_phase(p, w, r, ph);
        }
        phase::APPROACH => {
            let Some(to) = tpos else { return };
            let np = moved(r, p.body.pos, p.body.pos, to, i32::from(speed) * 4);
            if !crate::path::walkable(r.d.map, np.x, np.y, 1) {
                let cur = t;
                let n = pick_target(p, w, r, st, cur, force, o);
                if n == cur {
                    finish_goal(p, w, r);
                    return;
                }
                set_target(p, n);
                if n.is_none() {
                    return;
                }
            } else {
                step_to(p, w, r, np);
                if let Some(g) = p.goals.front_mut() {
                    g.b[0xD] = g.b[0xD].saturating_sub(speed);
                }
            }
            let to = target_of(p).and_then(|t| view(w, t)).map(|v| v.pos);
            let in_reach = to.is_some_and(|to| reach(p, w, r, to));
            if !in_reach {
                if let Some(g) = p.goals.front_mut() {
                    g.b[0xD] = 0;
                }
            } else if p.goals.front().is_some_and(|g| g.b[0xD] == 0) {
                let ph = if p.body.body == 0 || p.body.body == 7 { phase::DRAW } else { phase::AIM };
                set_phase(p, w, r, ph);
            }
        }
        phase::HOLSTER => match force {
            Force::Police => {
                if t.is_some() {
                    set_phase(p, w, r, phase::APPROACH);
                    return;
                }
                put_away(p, w, r, law_bytes(w, p.id)[3]);
            }
            Force::Fbi => {
                p.body.frame = p.body.frame.wrapping_add(speed);
                if p.body.frame < r.d.anims.frames(p.body.anim, p.body.dir) {
                    return;
                }
                if t.is_some() {
                    set_phase(p, w, r, phase::APPROACH);
                    return;
                }
                let bs = if p.body.flags & 0x40000 != 0 { 7 } else { 0 };
                put_away(p, w, r, bs);
            }
        },
        _ => {
            let bs = match force {
                Force::Police => law_bytes(w, p.id)[3],
                Force::Fbi => {
                    if p.body.flags & 0x40000 != 0 {
                        7
                    } else {
                        0
                    }
                }
            };
            put_away(p, w, r, bs);
        }
    }
}

/// The end of the shoot goal: body set `bs` (police: the weapon stays out — the body set becomes the weapon
/// `+0x73`; FBI: 7 or 0 by `+0x64` bit 0x40000), action 2, frame 0, the goal is done.
fn put_away(p: &mut Person, w: &mut World, r: &mut PeopleRun, bs: u8) {
    p.body.body = bs;
    p.body.action = 2;
    p.body.anim = people::anim_index(r.d.actions, bs, 2);
    p.body.frame = 0;
    finish_goal(p, w, r);
}

/// `Person_turn_towards` 0x5D7BE0: one facing step towards `to` (16 or 8 directions by the animation); true when
/// already facing it.
fn turn_towards(p: &mut Person, r: &PeopleRun, to: Pos) -> bool {
    let dirs = r.d.anims.dirs(p.body.anim);
    let ux = goals::sub_dx(p.body.pos, to);
    let uy = goals::sub_dy(p.body.pos, to);
    if dirs != 8 {
        let sx: i32 = if ux < 0 { -1 } else { i32::from(ux != 0) };
        let sy: i32 = if uy < 0 { -1 } else { 1 };
        let (ay, ax) = (uy.abs(), ux.abs());
        let (k, kx);
        if ax < ay {
            kx = 0;
            k = if ux == 0 {
                0
            } else {
                let q = ay >> 2;
                if ax < q * 3 {
                    if q * 2 - ax == 0 || q * 2 < ax {
                        sx * 3
                    } else if q <= ax {
                        sx * 2
                    } else {
                        sx
                    }
                } else {
                    sx * 4
                }
            };
            let want = goals::FACING[((k + kx + 8) * sy + 0x969 - 0x948) as usize];
            return step_facing16(p, want);
        }
        let v = if uy == 0 {
            sx * 4
        } else {
            let q = ax >> 2;
            if ay < q * 3 {
                if q * 2 - ay != 0 && ay <= q * 2 {
                    if ay < q {
                        sx * 3
                    } else {
                        sx * 2
                    }
                } else {
                    sx
                }
            } else {
                0
            }
        };
        let want = goals::FACING[((v + sx * 4 + 8) * sy + 0x969 - 0x948) as usize];
        return step_facing16(p, want);
    }
    let ay = uy.abs();
    let mut x = ux;
    let mut y = uy;
    if x.abs() < ay / 2 {
        x = 0;
    }
    if ay < x.abs() / 2 {
        y = 0;
    }
    let vx = if x != 0 { x / x.abs() } else { 0 };
    let vy = if y != 0 { y / y.abs() } else { 0 };
    let want = goals::FACING[((vx * 3 + vy) + 0x94C - 0x948) as usize];
    if want == p.body.dir {
        return true;
    }
    let d = i32::from(p.body.dir) - i32::from(want);
    let up = if d < 0 { d.abs() < 5 } else { d.abs() > 4 };
    let nd = if up { p.body.dir.wrapping_add(1) } else { p.body.dir.wrapping_sub(1) } & 7;
    p.body.dir = nd;
    p.body.dir2 = nd.wrapping_add(4) & 7;
    false
}

fn step_facing16(p: &mut Person, want: u8) -> bool {
    if want == p.body.dir {
        return true;
    }
    let d = i32::from(p.body.dir) - i32::from(want);
    let up = if d < 0 { d.abs() < 9 } else { d.abs() > 8 };
    let nd = if up { p.body.dir.wrapping_add(1) } else { p.body.dir.wrapping_sub(1) } & 0xF;
    p.body.dir = nd;
    p.body.dir2 = nd.wrapping_add(8) & 0xF;
    false
}

/// One shot (`Police_shoot` 0x516860 / `Fbi_shoot` 0x425880, [`crate::combat::shoot`]): the target's slot
/// `+0x5C(shooter, 4)` first ([`crate::tick::messages`]), then the hit roll with the officer's weapon `+0x73` and shooting `+0x71`
/// against the target's defence. Returns true when the target is brought down.
fn fire(p: &Person, w: &mut World, r: &mut PeopleRun, t: ObjId) -> bool {
    crate::tick::messages::send(w, r, t, Some(p.id), 4);
    let Some(tv) = view(w, t) else { return false };
    let lb = law_bytes(w, p.id);
    let defender = match tv.class {
        0x11 | 0x13 => crate::combat::Defender::Law { f70: law_bytes(w, t)[0], dodge: law_bytes(w, t)[2] },
        0x1C | 0x1D | 0x1F => crate::combat::Defender::Hood { stealth: hood_skills(&w.obj(t).data).map_or(0, |s| s[4]) },
        _ => crate::combat::Defender::Other,
    };
    let range = super::point::distance(p.body.pos, tv.pos) / 0x60;
    let hit = w.tables.hit_table.clone();
    let dmg = w.tables.damage_table.clone();
    let shot = crate::combat::shoot(&hit, &dmg, lb[3], lb[1], defender, range, (tv.pos.sx, tv.pos.sy), &mut w.rng);
    if let Some(puff) = shot.puff {
        // Tile_impact_puff 0x6201F0 on the target's tile: a type-7 animation (list +0x164, crate::puffs)
        crate::puffs::add(w, tv.pos.x, tv.pos.y, puff);
    }
    shot.down
}

/// The ten skills `+0xAC` of a hood 0x1C / 0x1D / 0x1F.
pub fn hood_skills(d: &ObjData) -> Option<[u8; 10]> {
    match d {
        ObjData::Hood(h) => Some(h.skills),
        ObjData::T1C(t) => Some(t.base.skills),
        ObjData::T1F(t) => Some(t.base.base.skills),
        _ => None,
    }
}

/// Runs the goal engine on one officer of the world (load, [`engine`], store).
pub fn tick(w: &mut World, r: &mut PeopleRun, st: &Street, id: ObjId, o: OfficerOptions) {
    if w.is_removed(id) {
        return;
    }
    // run 65 a: a pooled person (no fresh goal list / order head per officer per tick)
    let Some(mut p) = crate::tick::people::PersonPool::load(w, id) else { return };
    engine(&mut p, w, r, st, o);
    p.store(w);
    crate::tick::people::PersonPool::put(w, p);
}

#[cfg(test)]
mod week_seen_tests {
    use super::*;
    use crate::world::ObjId;

    /// `HoodBase_week` 0x460300 step 1 clears the seen-list count: the `+0x2C` links go, every other link stays.
    #[test]
    fn hood_base_week_clears_the_seen_list() {
        let link = |field: &'static str, at: [u32; 3]| Link { field, at, target: Ref::To(ObjId(7)) };
        let mut links = vec![
            link("+0x2C", [0, 0, 0]),
            link("+0x2C", [0, 1, 0]),
            link("+0x2C", [0, 2, 0]),
            link("+0x88", [0, 0, 0]),
            link("+0x74", [0, 0, 0]),
            link("+0xBC", [0, 0, 0]),
            link("route.step", [0, 0, 0]),
        ];
        week_clears_seen_links(&mut links);
        let left: Vec<&str> = links.iter().map(|l| l.field).collect();
        assert_eq!(left, ["+0x88", "+0x74", "+0xBC", "route.step"]);
    }
}
