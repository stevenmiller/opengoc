// SPDX-License-Identifier: GPL-3.0-or-later
//! The message handler of the plain actors (type 0x0F, vtable 0x780118 slot `+0x5C` = `Actor_on_message`
//! 0x5A3C90; run 9 helper "run9_tick"). The actors stand on a building tile (`+0x3E` / `+0x3F`) and are told by
//! the alarm messages (`Person_alarm_tile` 0x5DD420 posts through slot `+0x60`; `Actor_deliver_pending` 0x5A3C70
//! hands the pending sender `+0x48` / code `+0x4C` over every 64th tick). Two codes (disassembly
//! 0x5A3C90..0x5A3F01, docs/systems/tick_stubs.md "Run 9"):
//!
//! - **9** (a person walks onto a tile near him): only for gang hoods (0x1C / 0x1D / 0x1F). The "list full" test
//!   `(+0x28 & 0x60) < 0x80` can never fail (BUGS.md GB2). One game draw: `(rand() & 0xFF) <= stealth (+0xB0)` →
//!   unnoticed. Then (a) when the hood stands **on the actor's own tile**, the tile is a business (class 3 / 9)
//!   with an owner (slot `+0xB0`) and the hood is not of the owner's gang (`+0x74` gang object's `+0xF8`; no gang
//!   object counts as different): the owner's log gets "I've just seen X" (0x481000). (b) Already linked (slot
//!   `+0x40` = `Actor_is_linked` 0x5A4060: in slots `0..count`) → done. Else, with the same tile tests (the hood's
//!   own tile does not matter here): the 2-bit tag `owner gang << 2·count` is or-ed into `+0x51`, the hood goes
//!   into slot `count` (count + 1, wrapping), he is told (`+0x98(g)` = `Hood_seen_by_gang` 0x462720), a second
//!   draw `rand() % 7 == 0` → `HoodBase_mark_known(g)` 0x4615A0 (`+0x84 |= 0x100 << g`), and the log message again.
//! - **0x16** (a raid): on a business tile with an owner, the owner's log gets the police-raid line
//!   (sender a detective 0x12, 0x480A90) or the F.B.I. raid line (anyone else, 0x480C60).
//!
//! Anything else (and a message from himself) is ignored.

use crate::patrol::notice::SeenList;
use crate::rng::GameRng;

/// What the handler reads (all of it from the World in [`on_message_world`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActorMsg {
    pub code: u8,
    /// The sender's class byte (`+0x0A`).
    pub from_class: u8,
    /// The sender's stealth `+0xB0` (hoods).
    pub stealth: u8,
    /// `+0xF8` of the sender's gang object `+0x74` (`None`: no gang object).
    pub from_gang: Option<u8>,
    /// The sender's tile (`+4` / `+6`).
    pub from_tile: (i16, i16),
    /// The actor's tile (`+0x3E` / `+0x3F`).
    pub tile: (u16, u16),
    /// The class (slot `+0x20`) of the actor's tile and the `+0xF8` of its owner (slot `+0xB0`; `None` = no owner);
    /// `None` = off the map.
    pub tile_info: Option<(u8, Option<u8>)>,
}

/// One call the handler makes, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorEffect {
    /// `MessageLog_make_seen` 0x481000 on the log of gang g (actor, sender).
    LogSeen(u8),
    /// Sender slot `+0x98(g)` (`Hood_seen_by_gang` 0x462720).
    SeenByGang(u8),
    /// `HoodBase_mark_known(g)` 0x4615A0 on the sender.
    MarkKnown(u8),
    /// 0x480A90 on the log of gang g (about the actor).
    LogPoliceRaid(u8),
    /// 0x480C60 on the log of gang g (about the actor).
    LogFbiRaid(u8),
}

/// The owner gang of a business tile (class 3 / 9 with an owner), else `None`.
fn business_owner(m: &ActorMsg) -> Option<u8> {
    match m.tile_info {
        Some((3 | 9, Some(g))) => Some(g),
        _ => None,
    }
}

/// `Actor_on_message` 0x5A3C90 on a sender `from` (≠ the actor). `list` is the seen list `+0x2C` / count, `f51`
/// the tag byte `+0x51`. `fix_gb2`: a full list (count 3) ignores code 9 before the draw (the original's test can
/// never fail, GB2).
pub fn on_message<T: Copy + PartialEq>(m: &ActorMsg, from: T, list: &mut SeenList<T>, f51: &mut u8, rng: &mut GameRng, fix_gb2: bool) -> Vec<ActorEffect> {
    on_message_wide(m, from, list, f51, &mut 0, 4, rng, fix_gb2)
}

/// [`on_message`] in a game of `gangs` gang bytes (run 82 z, `World::gang_bytes`): the tag of a gang 4..7 in play is
/// its low two bits in `f51` and a "plus 4" bit n in `hi` ([`crate::gang_bits::seen_tags_hi`]); 4 = the original.
#[allow(clippy::too_many_arguments)]
pub fn on_message_wide<T: Copy + PartialEq>(m: &ActorMsg, from: T, list: &mut SeenList<T>, f51: &mut u8, hi: &mut u8, gangs: usize, rng: &mut GameRng, fix_gb2: bool) -> Vec<ActorEffect> {
    let mut out = Vec::new();
    match m.code {
        9 => {
            if !matches!(m.from_class, 0x1C | 0x1D | 0x1F) {
                return out;
            }
            if fix_gb2 && list.count & 3 == 3 {
                return out;
            }
            if rng.next() & 0xFF <= i32::from(m.stealth) {
                return out;
            }
            let owner = business_owner(m).filter(|&g| m.from_gang != Some(g));
            if let Some(g) = owner {
                if m.from_tile == ((m.tile.0 as i16), (m.tile.1 as i16)) {
                    out.push(ActorEffect::LogSeen(g));
                }
            }
            if list.listed().any(|q| q == from) {
                return out;
            }
            let Some(g) = owner else { return out };
            let n = list.count & 3;
            if (4..gangs).contains(&usize::from(g)) {
                *f51 |= (g & 3) << (2 * n);
                *hi |= 1 << n;
            } else {
                *f51 |= g.wrapping_shl(u32::from(n) * 2);
            }
            list.slots[usize::from(n)] = Some(from);
            list.count = (n + 1) & 3;
            out.push(ActorEffect::SeenByGang(g));
            if rng.next() % 7 == 0 {
                out.push(ActorEffect::MarkKnown(g));
            }
            out.push(ActorEffect::LogSeen(g));
        }
        0x16 => {
            if let Some(g) = business_owner(m) {
                out.push(if m.from_class == 0x12 { ActorEffect::LogPoliceRaid(g) } else { ActorEffect::LogFbiRaid(g) });
            }
        }
        _ => {}
    }
    out
}

/// [`on_message`] on the World: actor `id`, sender `from`. The tag byte `+0x51` is [`World::actor_tags`] (not
/// saved; read by [`drop_dead_links`]).
///
/// [`World::actor_tags`]: crate::world::World::actor_tags
pub fn on_message_world(w: &mut crate::world::World, r: &mut super::people::PeopleRun, id: crate::world::ObjId, from: crate::world::ObjId, code: u8) {
    use crate::world::ObjData;
    if from == id {
        return;
    }
    let Some(a) = w.obj(id).data.actor() else { return };
    let tile = (a.f_3e, a.f_3f);
    let Some(e) = w.obj(from).data.entity() else { return };
    let from_class = e.kind;
    let from_tile = (e.pos.x, e.pos.y);
    let stealth = super::hood_goals::hood(&w.obj(from).data).map_or(0, |h| h.skills[4]);
    let gang_no = |w: &crate::world::World, g: crate::world::ObjId| match &w.obj(g).data {
        ObjData::Gang(d) => Some(d.gang_index),
        _ => None,
    };
    let from_gang = crate::patrol::officer::link_obj(w, from, "+0x74").and_then(|g| gang_no(w, g));
    let tile_info = super::order_business::idx(w, i16::from(tile.0), i16::from(tile.1)).map(|(bi, k)| {
        // slots +0x20 / +0xB0 (the tile's class and owner +0x30): a linked part of a kind-3 / 9 business (vtable
        // 0x781260) forwards both to its anchor (run 34 AE: an actor on a part saw a busy week's hood the original
        // logged and tagged, the owner being the anchor's)
        let (bi, k) = crate::tile_sale::virtual_tile(w, bi, k);
        let owner = w.tile_links.find(bi, k).and_then(|l| l.f_30.obj());
        (super::order_business::kind(w, bi, k), owner.and_then(|o| gang_no(w, o)))
    });
    let m = ActorMsg { code, from_class, stealth, from_gang, from_tile, tile: (tile.0.0, tile.1.0), tile_info };
    let mut list = crate::patrol::officer::seen(w, id);
    let mut f51 = w.actor_tags.get(&id).copied().unwrap_or(0);
    let mut hi = crate::gang_bits::seen_tags_hi(w, id);
    let gangs = w.gang_bytes();
    let fx = on_message_wide(&m, from, &mut list, &mut f51, &mut hi, gangs, &mut w.rng, r.opts.fix_gb2);
    set_tag(w, id, f51);
    crate::gang_bits::set_seen_tags_hi(w, id, hi);
    if fx.iter().any(|f| matches!(f, ActorEffect::SeenByGang(_))) {
        crate::patrol::officer::set_seen(w, id, &list);
    }
    let apos = crate::message_log::pos_of(w, id);
    for f in fx {
        match f {
            ActorEffect::LogSeen(g) => crate::message_log::seen(w, id, u32::from(g), from),
            ActorEffect::SeenByGang(g) => super::hood_goals::seen_by_gang(w, from, g),
            ActorEffect::MarkKnown(g) => {
                crate::gang_bits::hood_mark(w, from, usize::from(g));
                if g < 4 {
                    if let Some(h) = crate::actions::hb_mut(&mut w.obj_mut(from).data) {
                        h.flags |= 0x100 << g;
                    }
                }
            }
            ActorEffect::LogPoliceRaid(g) | ActorEffect::LogFbiRaid(g) => {
                let kind = if matches!(f, ActorEffect::LogPoliceRaid(_)) { crate::message_log::KIND_POLICE_RAID } else { crate::message_log::KIND_FBI_RAID };
                if let Some(p) = apos {
                    crate::incidents::raid(w, id, from, g, p);
                    crate::message_log::simple(w, kind, id, u32::from(g), p);
                }
            }
        }
    }
}

/// Writes [`World::actor_tags`](crate::world::World::actor_tags) of `id` (0 is kept as "absent").
pub fn set_tag(w: &mut crate::world::World, id: crate::world::ObjId, tag: u8) {
    if tag == 0 {
        w.actor_tags.remove(&id);
    } else {
        w.actor_tags.insert(id, tag);
    }
}

/// `Actor_drop_dead_links` 0x5A3F10 (slot `+0x48` of the actors; officers: [`SeenList::prune`]) on the seen list
/// and the tag byte `+0x51`: for `i` in `0..count` (count re-read each time) a slot that is empty, not alive or
/// fails the looker's slot `+0x44` (`keep` false) is dropped: its person gets slot `+0x94` with the slot's 2-bit tag
/// (returned in order), the later slots move down (slot 3 keeps its value), the tags move
/// ([`crate::fix_refs_people::seen_tags_remove`]), the count drops — and the walk goes on at `i + 1` (the person
/// moved into slot `i` is not checked this time, GP2). Emulator golden `tools/tick2cases.py drop`.
pub fn drop_dead_links<T: Copy>(list: &mut SeenList<T>, tag: &mut u8, keep: impl FnMut(T) -> bool) -> Vec<(T, u8)> {
    drop_dead_links_wide(list, tag, &mut 0, keep)
}

/// The 2-bit gang tag for one slot of `+0x51`, shared by list pruning and `Actor_dtor`.
pub(crate) fn seen_slot_tag(tag: u8, slot: usize) -> u8 {
    (tag >> (2 * slot)) & 3
}

/// [`drop_dead_links`] with the "plus 4" bits of the tags (run 82 z): a dropped slot's gang is its 2-bit tag plus 4
/// when its bit of `hi` is set.
pub fn drop_dead_links_wide<T: Copy>(list: &mut SeenList<T>, tag: &mut u8, hi: &mut u8, mut keep: impl FnMut(T) -> bool) -> Vec<(T, u8)> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < usize::from(list.count & 3) {
        let p = list.slots[i];
        if p.is_some_and(&mut keep) {
            i += 1;
            continue;
        }
        if let Some(p) = p {
            out.push((p, seen_slot_tag(*tag, i) | ((*hi >> i) & 1) << 2));
        }
        for k in i..3 {
            list.slots[k] = list.slots[k + 1];
        }
        *tag = crate::fix_refs_people::seen_tags_remove(*tag, i);
        *hi = crate::gang_bits::seen_hi_remove(*hi, i);
        list.count = list.count.wrapping_sub(1) & 3;
        i += 1;
    }
    out
}

/// `Actor_can_see_near` 0x5A4000 (slot `+0x44` of the actors): alive and less than 4 tiles away on both axes (from
/// the actor's own position `+4` / `+6`).
pub fn can_see_near(me: (i16, i16), them: (i16, i16), alive: bool) -> bool {
    let (dx, dy) = (i32::from(them.0) - i32::from(me.0), i32::from(them.1) - i32::from(me.1));
    dx.abs() < 4 && dy.abs() < 4 && alive
}

/// [`drop_dead_links`] on actor `id` of the World (`Actor_tick` 0x5A40A0 every 64th tick): slot `+0x44` =
/// [`can_see_near`], slot `+0x94` of the dropped = `Hood_unseen_by_gang` 0x462620 for the hood classes (nothing for
/// civilians; only hoods are put into an actor's list). Returns how many were dropped.
pub fn drop_dead_links_world(w: &mut crate::world::World, id: crate::world::ObjId) -> usize {
    let mut list = crate::patrol::officer::seen(w, id);
    if list.count & 3 == 0 {
        return 0;
    }
    let Some(me) = w.obj(id).data.entity().map(|e| (e.pos.x, e.pos.y)) else { return 0 };
    let mut tag = w.actor_tags.get(&id).copied().unwrap_or(0);
    let mut hi = crate::gang_bits::seen_tags_hi(w, id);
    let dropped = drop_dead_links_wide(&mut list, &mut tag, &mut hi, |t| {
        let alive = !w.is_removed(t) && w.obj(t).data.life_state() == Some(0);
        w.obj(t).data.entity().is_some_and(|e| can_see_near(me, (e.pos.x, e.pos.y), alive))
    });
    if dropped.is_empty() {
        return 0;
    }
    crate::patrol::officer::set_seen(w, id, &list);
    set_tag(w, id, tag);
    crate::gang_bits::set_seen_tags_hi(w, id, hi);
    for &(t, g) in &dropped {
        super::hood_goals::unseen_by_gang(w, t, g);
    }
    dropped.len()
}
