// SPDX-License-Identifier: GPL-3.0-or-later
//! The last-week report's death records (run 22, helper "reports"; `g_last_week_report` 0x7C0038, save chunk 18,
//! `formats::save::report`). No random numbers are drawn by any of them.
//!
//! - `LastWeekReport_dead` 0x438480(person): unless the person is of gang 0xF (`+0x84 & 0x1F`), a kind-1 entry
//!   {`+0` his game id `+0x40`, `+8` the person (not saved), `+0xD/+0xE` the low bytes of his x / y `+4/+6`} is
//!   appended to the main list (`+0x43C`, count `+0x428`). Called by the die goal of `Hood_tick` 0x6F22D0 (fallen
//!   and the burning body 0xC), the die goal of `Civilian_behave` 0x5D2740 (only for a hood type 0x1A..0x1F,
//!   `Person_is_hood_class` 0x712D30), `Gang_die` 0x6D9C20 (the boss) and the lieutenant die extra 0x496FF0.
//! - `LastWeekReport_burned` 0x43AB60(person, flag): unless a kind-6 entry for his id is already there, a kind-6
//!   entry with a 0x20-byte person record (ctor 0x5A48F0, see [`kind6`]). A gang boss (0x1E) carries his three
//!   name strings: virtual `+0x70(0xF)` 0x6DE960 = `+0x7F4` (first), `+0x12C` 0x6DE980 = `+0x810` (nickname),
//!   `+0x74(0xF)` 0x6DE970 = `+0x802` (surname), each copied with its NUL (`strlen + 1` bytes), and bit 7 of
//!   record byte 0. Called with flag 2 by the die goals (unless life state 4) and `Gang_die`, with
//!   `impact != 1` by `Building_attacked`.
//!
//! Emulator golden: `tests/run22_reports.rs` (EmuSteps on "Week 25.011").

use crate::world::{ObjId, World};
use formats::save::report::{Entry, EntryData};

/// `LastWeekReport_dead` 0x438480 for person `who` with game id `game_id`, flags `+0x84` and position `x` / `y`.
/// The entry's `+8` is the person: the game link `report.+8` (the chunk-12 writer saves his id from it; without
/// the link it saved 0, the gap run 30 B fixed for the leave entries of `add_found_report`).
pub fn report_dead(w: &mut World, who: ObjId, game_id: u32, f84: u32, x: i16, y: i16) {
    crate::incidents::death(w, who);
    if f84 & 0x1F == 0xF {
        return;
    }
    w.game.report.entries.push(Entry { kind: 1, v0: game_id, data: EntryData::Plain { d: w.map_size().wrap_pos(i32::from(x)), e: w.map_size().wrap_pos(i32::from(y)) } });
    let k = (w.game.report.entries.len() - 1) as u32;
    w.game_links.push(crate::world::Link { field: "report.+8", at: [k, 0, 0], target: crate::world::Ref::To(who) });
}

/// [`report_dead`] for an object of the World (its actor part; the gang flags `+0x84` of the hood part, 0xF
/// for a plain civilian whose saved `+0x84` the caller does not pass).
pub fn report_dead_obj(w: &mut World, id: ObjId, f84: u32) {
    let Some(a) = w.obj(id).data.actor() else { return };
    let (gid, x, y) = (a.game_id, a.base.pos.x, a.base.pos.y);
    report_dead(w, id, gid, f84, x, y);
}

/// A C string from a fixed char array, with its NUL (what `strlen + 1` copies).
fn c_string(b: &[u8]) -> Vec<u8> {
    let mut s: Vec<u8> = b.iter().copied().take_while(|&c| c != 0).collect();
    s.push(0);
    s
}

/// The kind-6 entry data of 0x43AB60 for `id` with `flag`: record `+0` sex (`+0x28` bit 0) with bit 7 for a boss,
/// `+1` name group (`+0x28` bits 1–4), `+2/+3` face `+0x3C/+0x3D`, `+4` the flag, `+5` the nickname `+0x70`
/// (0x1C / 0x1D / 0x1F, else 0), `+8` class, `+0xC` bits 0–14 of `+0x24` with bit 15 for 0x1C..0x1F, `+0x10` his
/// game id `+0x40` (`id10`, not saved), the boss's strings; then his x / y bytes.
pub fn kind6(w: &World, id: ObjId, flag: u8) -> Option<EntryData> {
    let o = w.obj(id);
    let a = o.data.actor()?;
    let class = a.base.kind;
    let (sex, group) = crate::new_game::sex_and_group(w.layout, a).unwrap_or((0, 0));
    let b = &a.bits_24.0;
    let bit = |i: usize| b.get(i).copied().unwrap_or(0);
    let hood = matches!(class, 0x1C | 0x1D | 0x1F);
    let nick = if hood { o.data.hood_base().map_or(0, |h| h.nickname) } else { 0 };
    let boss = class == 0x1E;
    let strings = match &o.data {
        crate::world::ObjData::Gang(g) if boss => {
            Some([c_string(&g.first_name), c_string(&g.nick_name), c_string(&g.second_name)])
        }
        _ => None,
    };
    Some(EntryData::Kind6 {
        b0: [sex, u8::from(boss)],
        b1: [group, a.face, a.face_part, flag, nick],
        v8: u32::from(class),
        bits_c: [bit(0), bit(1), bit(2), bit(3), bit(4), u8::from(hood || boss)],
        d: crate::map_size::coord_of(a.base.pos.x).0,
        e: crate::map_size::coord_of(a.base.pos.y).0,
        strings,
        id10: a.game_id,
    })
}

/// `LastWeekReport_burned` 0x43AB60(person, flag): a kind-6 entry unless one for his game id is already listed.
pub fn report_kind6(w: &mut World, id: ObjId, flag: u8) {
    let Some(gid) = w.obj(id).data.actor().map(|a| a.game_id) else { return };
    if w.game.report.entries.iter().any(|e| e.kind == 6 && e.v0 == gid) {
        return;
    }
    if let Some(data) = kind6(w, id, flag) {
        w.game.report.entries.push(Entry { kind: 6, v0: gid, data });
    }
}
