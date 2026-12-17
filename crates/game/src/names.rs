// SPDX-License-Identifier: GPL-3.0-or-later
//! People's names from `Data/Names/Names.dat` (`Name_get` 0x58DEC0: (index, group, which 1 first / 2 surname /
//! 3 nickname, sex) → lists `[sex]`, `[2]` of the group, or the nickname list; docs/systems/world.md "Name pool").

use formats::{names::Names, GameDir};
use sim::world::{ObjId, World};
use std::sync::OnceLock;

static NAMES: OnceLock<Option<Names>> = OnceLock::new();

pub fn init(g: &GameDir) {
    NAMES.get_or_init(|| {
        // the pack's name pools when it has them, else the install's (formats::names::load)
        formats::names::load(g).ok().map(|(n, _)| n)
    });
}

/// The loaded `Names.dat` (for `sim::news`).
pub fn all() -> Option<&'static Names> {
    NAMES.get()?.as_ref()
}

/// `Name_get` 0x58DEC0.
pub fn get(index: u8, group: u8, which: u8, sex: u8) -> Option<&'static str> {
    let n = NAMES.get()?.as_ref()?;
    let s = match which {
        1 => n.groups.get(usize::from(group))?.lists.get(usize::from(sex.min(1)))?.get(usize::from(index))?,
        2 => n.groups.get(usize::from(group))?.lists[2].get(usize::from(index))?,
        3 => n.nicknames.get(usize::from(index))?,
        _ => return None,
    };
    Some(s.as_str())
}

/// "First Last" of a person: first name `+0x3C`, surname `+0x3D`, group bits 1–4 and sex bit 0 of `+0x28`
/// (saved bytes 12 and 11 of the actor bit fields, `Actor_load` 0x5A3140; scenario bytes 11 and 10).
pub fn person(w: &World, id: ObjId) -> Option<String> {
    let a = w.obj(id).data.actor()?;
    let (sex, group) = sim::new_game::sex_and_group(w.layout, a)?;
    Some(format!("{} {}", get(a.face, group, 1, sex)?, get(a.face_part, group, 2, sex)?))
}

/// (first name, nickname, surname) of a hood-like person (the three lines of the organiser's lieutenant card,
/// `Org_lt_slots_build` 0x5FF5E0: virtuals +0x70(0xF), +0x12C, +0x74(0xF); nickname index `+0x70`).
pub fn parts(w: &World, id: ObjId) -> Option<(&'static str, &'static str, &'static str)> {
    let o = w.obj(id);
    let a = o.data.actor()?;
    let nick = o.data.hood_base()?.nickname;
    let (sex, group) = sim::new_game::sex_and_group(w.layout, a)?;
    Some((get(a.face, group, 1, sex)?, get(nick, group, 3, sex)?, get(a.face_part, group, 2, sex)?))
}

/// (first name, surname) of a person (virtuals +0x70(0xF) / +0x74(0xF)), the two parts of [`person`].
pub fn first_last(w: &World, id: ObjId) -> Option<(&'static str, &'static str)> {
    let a = w.obj(id).data.actor()?;
    let (sex, group) = sim::new_game::sex_and_group(w.layout, a)?;
    Some((get(a.face, group, 1, sex)?, get(a.face_part, group, 2, sex)?))
}
