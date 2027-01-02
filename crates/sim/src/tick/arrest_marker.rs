// SPDX-License-Identifier: GPL-3.0-or-later
//! The markers of game list `+0x2A8` made by `ArrestMarker_ctor` 0x5212C0 (a 0x68-byte object, vtable 0x77F6B0;
//! save chunk 20 kinds 0 / 3, and 1 for the street order's; empty in every shipped file, so the markers are kept outside the World here, in the tick
//! state; a mid-week save writes them, [`Markers::to_saved`], run 76 b).
//!
//! Layout: `+0x04` a spot iterator (0x18 bytes: position `+0..+5`, `+8`, size `+0xC`, `+0x10`, sign `+0x14`;
//! 0x60BE10 / 0x60BE90 / 0x60C0C0), `+0x1C` done flag, `+0x20` serial (0x5214F0 takes it from the global
//! 0x79D000), byte `+0x24` mode (3 = body marker), `+0x28` the people list (head / tail / cursor / count /
//! advance flag `+0x44`), `+0x48` a second list (never used by the marker's own code).
//!
//! Vtable: slot 0 0x523B80 destructor, `+4` 0x5219D0 remove a person (list remove 0x523E30), `+8` 0x521BE0 add a
//! person (`List_add_unique`), `+0xC` 0x521DF0 nothing, `+0x10` 0x521E10 [`Markers::tick`]. Callers that may hold
//! either marker kind use the dispatchers [`Markers::slot_remove`], [`Markers::slot_add`] and [`slot_return`].
//! For classes 0x12 / 0x14 / 0x1C / 0x1F slots `+4` / `+8` also walk the object's member list (`+0x98` / `+0x94`
//! / `+0x114`) but pass the person himself again per member (disassembly 0x521A4B / 0x521C5B, BUGS.md GQ4, run 34
//! piece I: see [`Marker::remove`]), so only the object itself counts. The street-order subclass 0x521F90 (vtable 0x77F6D0) has its
//! own slots: [`SquadParts`].
//!
//! Made by: the civilian's death (0x5D3EA7.., body marker: the old marker at `+0x68` loses him, mode 3, he is
//! added) and the detective / FBI arrest (0x748C20: the old marker at `+0x68` is marked done 0x521E00 and loses
//! him, the new one is placed at the hood 0x5214F0, the detective is added). Not ported: the other creators
//! (0x450000.., 0x4D0000.. ×3, 0x580000.. ×2), the free-spot search 0x608B00 in 0x5214F0 (a map search; the spot
//! is only used by mode-3 markers). Done markers stay listed until the weekly cleanup (run 50 a, code-read: the
//! users of game `+0x2A8` in the decompile are the creators, the tick walk, `Game_save` 0x65D320 / the chunk-12
//! reference walks 0x65EBC0 / 0x65F460 and the cleanup below; none unlinks a done marker). The weekly turn:
//! [`Markers::week_before`] / [`Markers::week_after`] (the retired leave their markers) and [`Markers::week_cleanup`]
//! (`World_cleanup_week` 0x663A00 deletes list `+0x2A8`), run by `tick::week_turn::end_week` (run 30 M).

use crate::behaviour::Pos;
use crate::rng::GameRng;
use crate::world::{ObjId, World};
use std::collections::BTreeMap;

use super::people::Stubs;

/// The spot iterator at marker `+0x04` (0x18 bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Spot {
    pub pos: Pos,
    pub f_8: i32,
    /// `+0xC` (0x60C0C0).
    pub size: i32,
    pub f_10: i32,
    pub sign: i32,
}

impl Default for Spot {
    /// 0x60BE10: position (−1, −1, 0x30, 0x30), the rest 0.
    fn default() -> Spot {
        Spot { pos: Pos { x: -1, y: -1, sx: 0x30, sy: 0x30 }, f_8: 0, size: 0, f_10: 0, sign: 0 }
    }
}

impl Spot {
    /// 0x60BE90(at, n): three `rand()` draws (two when the size is 0, which cannot happen here): size =
    /// `rand & 1` + 2n, sign ±1, a start point on the square ring of that size around `at` (sub-tile steps of
    /// 0x10).
    pub fn reset(&mut self, at: Pos, n: i32, rng: &mut GameRng) {
        let size = (rng.next() & 1) + n * 2;
        *self = Spot { pos: at, f_8: 0, size: 0, f_10: 0, sign: 0 };
        self.sign = if rng.next() & 1 == 0 { 1 } else { -1 };
        if size == 0 {
            return;
        }
        self.size = size;
        let r = rng.next() % (size * 2);
        self.f_8 = r;
        let half = (size >> 1) as i8;
        let (dx, dy);
        if size & 1 == 0 {
            if r < size {
                self.f_10 = 1;
                (dx, dy) = ((r as i8).wrapping_sub(half), half);
            } else {
                self.f_8 = r - size;
                self.f_10 = 0;
                (dx, dy) = (half, half.wrapping_sub((r - size) as i8));
            }
        } else if r < size {
            self.f_10 = 1;
            (dx, dy) = (half.wrapping_sub(r as i8), half.wrapping_neg());
        } else {
            self.f_8 = r - size;
            self.f_10 = 0;
            (dx, dy) = ((-((size + 1) >> 1)) as i8, ((r - size) as i8).wrapping_sub(half));
        }
        self.pos.sx = dx.wrapping_mul(16).wrapping_add(at.sx);
        self.pos.sy = dy.wrapping_mul(16).wrapping_add(at.sy);
    }
}

/// One marker.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Marker {
    pub spot: Spot,
    /// `+0x1C`.
    pub done: bool,
    /// `+0x20` (0 unless placed by 0x5214F0).
    pub serial: u32,
    /// Byte `+0x24` (3 = body marker).
    pub mode: u8,
    /// The people list `+0x28`.
    pub people: Vec<ObjId>,
    /// The 0x94-byte subclass made by the street orders (`0x521F90`, vtable 0x77F6D0; `sim::street_order`).
    pub squad: Option<Box<SquadParts>>,
    /// Made by the constructor alone (0x4DC340 for a head without a marker): not in game list `+0x2A8`, never
    /// ticked; spot (-1, -1), serial 0.
    pub unlisted: bool,
}

/// The parts of the street-order marker `0x521F90` (vtable 0x77F6D0) beyond the base marker: the old orders of the
/// squad it keeps (`+0x6C` = the leader's queue `+0x88`, `+0x7C` = his `+0x140`), `+0x8C` the largest manpower of
/// `+0x6C` (0x523140: crime table `+4`, game `+0x16FC + 0x20 type`, of each queued type), `+0x68` its leader (0 from
/// the constructor; set by slot `+0xC` [`squad_return`]) and `+0x90` the car handed to the leader at the end.
///
/// Slots: `+4` 0x522570 ([`Markers::squad_remove`]), `+8` 0x522510 (`sim::street_order`), `+0xC` 0x5226D0
/// ([`squad_return`]), `+0x10` 0x522EA0 ([`Markers::squad_tick`]). Emulator golden: `tools/markercase.py`,
/// `crates/sim/tests/run25_marker_golden.rs` (run 25 piece B).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct SquadParts {
    pub orders_6c: Vec<formats::save::objects::person::Route>,
    pub orders_7c: Vec<formats::save::objects::person::Route>,
    /// The target `+0x1C` of each order of `+0x6C` / `+0x7C` (`Order_copy` keeps it; in the World it is the person's
    /// link `routes_88.+0x1C` / `routes_140.+0x1C`, so it is carried here while the orders are in the marker).
    pub targets_6c: Vec<Option<ObjId>>,
    pub targets_7c: Vec<Option<ObjId>>,
    pub f_8c: i32,
    pub leader: Option<ObjId>,
    /// `+0x90`: the last car (`+0x154`) of a person who came back (slot `+0xC`), the leader's car at the end.
    pub car: Option<ObjId>,
}

/// Crime table manpower of an order type (game `+0x16FC + 0x20 type`; 0 past the table).
pub fn manpower(w: &World, ty: u8) -> i32 {
    w.tables.crimes.get(usize::from(ty)).map_or(0, |c| c.manpower)
}

/// Game list `+0x2A8` (only markers of 0x5212C0 here), the people's `+0x68` and the serial counter 0x79D000.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Markers {
    pub list: Vec<Marker>,
    /// GQ4: corrected squad membership for the generic arrest/body marker.
    pub(crate) fix_gq4: bool,
    /// `+0x68` of the people: the index of their marker.
    pub at_68: BTreeMap<ObjId, usize>,
    /// Global 0x79D000 (disassembly run 47 V): 0 from `Game_ctor` (0x651CAA, `XOR EDX,EDX`); saved and loaded only
    /// as the last field of each chunk-20 object (writer 0x521530 / reader `Chunk20Object_read` 0x5215B7 and the
    /// object reader in `Game_load` 0x45221D), and chunk 20 is empty in every shipped file, so a load of those
    /// leaves it as it was (0 for a new game object). Only an id; nothing in the port reads it but the goldens.
    pub next_serial: u32,
    /// Not a marker: the gangsters' / lieutenants' message stacks `+0x158` (0x4C9A20 pushes `(from, code)`,
    /// 0x4C99D0 pops), kept here because they are, like the markers, not saved (empty after a load). Last pushed
    /// = last in the vector (delivered first).
    pub gangster_msgs: BTreeMap<ObjId, Vec<(ObjId, u8)>>,
    /// Not a marker either: the order objects with `+0x50` = 1, as (person, order id `+4`) of the person's
    /// order at the time (not saved: 0 after a load, as `Order_ctor` 0x568670 leaves it and the loader 0x5687E0
    /// does not read it). `Order_plan` 0x568870 sets it and, when it is already set, first clears the order's
    /// goals; 0x568810 (clear the goals, copy a head) sets it to 0. `Order_copy` 0x567220 / `Order_copy_goals`
    /// 0x568CF0 do not touch it, so a squad hood's order filled by `copy_order_to_squad` keeps its own value
    /// (emulator, run 28 piece C: after the street orders 0x6DA6D0 / 0x6DA370 every copied order has 0):
    /// [`Markers::order_copied`] moves the entry to the copied id. A new order object gets a new id, so it reads
    /// 0 without any bookkeeping (a new object that takes over an older id by `Order_copy` is cleared with
    /// [`Markers::set_planned`]); an order coming back from the queue `+0x88` keeps its id and so its value.
    /// Run 29 H (re/notes/run29_orderplan_handover.md): most callers write `+0x50` = 0 just before the call, so
    /// only `Hood1C_tick` state 1 ([`street_meeting`], the squad's stop goal) and patrol 0x584C30 / 0x747B30
    /// (`crate::patrol`, not recorded there) can lose goals; the other non-zeroing callers (`Civilian_behave`
    /// phase 1, `Walker24_tick` phase 1, the kill step 0x4D6E40) run with an empty goal list.
    /// `Lieutenant_order_done` 0x495770 writes `+0x50` = 1 on a week copy `+0x258` (never planned itself), not
    /// recorded.
    pub order_planned: std::collections::BTreeSet<(ObjId, i16)>,
}

impl Markers {
    /// `+0x50` of `who`'s current order object (`order` = its head).
    pub fn planned(&self, who: ObjId, order: &formats::save::objects::person::RouteHead) -> bool {
        self.order_planned.contains(&(who, order.f_04))
    }

    /// Writes `+0x50` of `who`'s current order object.
    pub fn set_planned(&mut self, who: ObjId, order: &formats::save::objects::person::RouteHead, on: bool) {
        if on {
            self.order_planned.insert((who, order.f_04));
        } else {
            self.order_planned.remove(&(who, order.f_04));
        }
    }

    /// `Order_plan` 0x568870 on `who`'s current order: returns the old `+0x50` (set: the caller clears the goals
    /// first) and sets it. No order: false.
    pub fn plan(&mut self, who: ObjId, order: Option<&formats::save::objects::person::RouteHead>) -> bool {
        let Some(o) = order else { return false };
        !self.order_planned.insert((who, o.f_04))
    }

    /// `Order_copy` 0x567220 into `who`'s existing order object (old id `from`, the copy's id `to`): `+0x50`
    /// stays with the object.
    pub fn order_copied(&mut self, who: ObjId, from: i16, to: i16) {
        let on = self.order_planned.remove(&(who, from));
        if on {
            self.order_planned.insert((who, to));
        } else {
            self.order_planned.remove(&(who, to));
        }
    }

    /// Run 30 L: what [`Self::week_after`] needs, taken just before a step that may retire people with a marker
    /// on the World alone (`Lieutenant_week` 0x48E140, the whole weekly turn, `order_run::reschedule` in a tick, the
    /// AI gangs' week start): the people with a marker `+0x68` and the object count.
    pub fn week_before(&self, w: &World) -> WeekMarks {
        WeekMarks { at_68: self.at_68.iter().map(|(&p, &k)| (p, k)).collect(), objects: w.objects.len() }
    }

    /// Run 30 L: the markers after that step. The person's vt `+8` (`actions::retire`: life state 3, or the object
    /// removed) takes him off his marker: out of its people list, `+0x68` = 0. A copy of a retired hood-family
    /// person made in that step (`Hood_copy_from_gangster` 0x40172B / `Hood_copy_from_lieutenant` back to a plain
    /// hood, `Hood_copy_from` 0x4D9C20 / 0x499F80 up to a gangster / lieutenant: the civilian part 0x5DC7C0 copies
    /// `+0x68`) keeps the marker without being on its people list (emulator, `run25_marker` cases `lt_week*`; run 30
    /// M: the newest living hood / gangster / lieutenant with the same game id made since [`Self::week_before`]).
    pub fn week_after(&mut self, w: &World, b: WeekMarks) {
        use crate::world::Class;
        let family = |c: Class| matches!(c, Class::Hood | Class::T1C | Class::T1F);
        for (p, k) in b.at_68 {
            let gone = w.is_removed(p) || w.obj(p).data.life_state() == Some(3);
            if !gone || self.at_68.get(&p) != Some(&k) {
                continue;
            }
            self.at_68.remove(&p);
            if let Some(m) = self.list.get_mut(k) {
                m.people.retain(|&x| x != p);
            }
            if !family(w.obj(p).class) {
                continue;
            }
            let id = w.obj(p).data.game_id();
            let copy = (b.objects..w.objects.len()).rev().map(|i| ObjId(i as u32)).find(|&o| {
                !w.is_removed(o)
                    && family(w.obj(o).class)
                    && w.obj(o).data.life_state() != Some(3)
                    && w.obj(o).data.game_id() == id
                    && !self.at_68.contains_key(&o)
            });
            if let Some(c) = copy {
                self.at_68.insert(c, k);
            }
        }
    }

    /// Run 30 M: a hood-family person `old` copied into `new` (the copy constructor's civilian part 0x5DC7C0 copies
    /// `+0x68`), then `old` retired (vt `+8`: off his marker's people list, `+0x68` = 0). `new` keeps the marker
    /// without being on its people list. Used where the caller holds the markers (`patrol::answer` promotion on
    /// arrest); see [`Self::week_after`] for the steps on the World alone.
    pub fn retired_into(&mut self, old: ObjId, new: ObjId) {
        if let Some(k) = self.at_68.remove(&old) {
            if let Some(m) = self.list.get_mut(k) {
                m.people.retain(|&x| x != old);
            }
            self.at_68.insert(new, k);
        }
    }

    /// Run 30 M: the markers' part of `World_cleanup_week` 0x663A00 (Week_end step 25). Decoded
    /// (re/notes/run30_markerweek_handover.md):
    /// 1. every marker of game list `+0x2A8` gets `+0x20` (serial) = -1 (0x663A1F..);
    /// 2. `Week_fix_references` 0x6635D0 runs (again): the civilian step `Civilian_week_fix_refs` 0x5DD6B0 of every
    ///    person it reaches clears `+0x68` when that marker's `+0x20` is -1 (the step-4 call of `Week_end` finds no
    ///    -1: serials come from the counter 0x79D000);
    /// 3. list `+0x2A8` is emptied, every marker deleted (vtable slot 0 with 1: 0x523B80 frees its two lists, the
    ///    people are not touched).
    ///
    /// A marker made by the constructor alone ([`Marker::unlisted`], 0x4DC340) is not in the list: it keeps its
    /// serial 0 and its people, and so do the people's `+0x68`. Returns the number of `+0x68` cleared.
    /// A person with a listed marker the fix walk does not reach (lists `+0x27C`, `+0x144`, `+0xE4`, `+0x104`,
    /// `+0x44`, `+0x64`, `+0x124`, the mayor / police / FBI / gang members) keeps a pointer to the freed marker in
    /// the original; here every such `+0x68` is cleared. Run 50 a2 (decompile): the retired cannot hold one (every
    /// person class's vt `+8` ends in `Civilian_retire` 0x5DC040: marker slot `+4`, `+0x68` = 0) and `Person_die`
    /// 0x5DB940 clears it too, but the death on the street (0x5D3EA7..) then gives the body a **new** body marker
    /// (mode 3, [`Self::body`]) and moves it from `+0x04` / `+0xE4` / `+0x104` / `+0x124` / `+0x144` into list `+0x24`
    /// only: every body still lying at the week end keeps a dangling `+0x68`. Bodies stay on their street tile into
    /// the next week (`World_cleanup_week` ages the dead of `+0x24` for two weeks; only building tiles empty their
    /// body lists, 0x61F290), where a walker's `Walk_find_stop_object` 0x5DD9D0 finds them and
    /// `Civilian_board_object` 0x5DD910 joins the freed marker (its vtable slot `+8`, spot iterator): a
    /// use-after-free in the original. The port keeps the cleared pointer (no join), which is what the original does
    /// after a load (the body lists are not saved, the loaders take list `+0x24` off the map). Not oracle-checkable
    /// (the outcome depends on the real game's heap): BUGS.md GQ9 (run 51 a).
    pub fn week_cleanup(&mut self) -> usize {
        let keep: Vec<usize> = (0..self.list.len()).filter(|&k| self.list[k].unlisted).collect();
        let before = self.at_68.len();
        let at_68 = std::mem::take(&mut self.at_68);
        for (p, k) in at_68 {
            if let Some(n) = keep.iter().position(|&x| x == k) {
                self.at_68.insert(p, n);
            }
        }
        let old = std::mem::take(&mut self.list);
        self.list = old.into_iter().filter(|m| m.unlisted).collect();
        before - self.at_68.len()
    }
}

impl Markers {
    /// Save chunk 20 (`Game_save` 0x65D320, run 76 b): per marker of game list `+0x2A8` in list order (the markers
    /// made by the constructor alone, [`Marker::unlisted`], are not in it) the mode byte `+0x24` and the base writer
    /// 0x521530: the spot iterator, done `+0x1C`, serial `+0x20` and the counter 0x79D000. Empty between weeks
    /// ([`Self::week_cleanup`]).
    pub fn to_saved(&self) -> formats::save::misc::Chunk20 {
        let entries = self
            .list
            .iter()
            .filter(|m| !m.unlisted)
            .map(|m| formats::save::misc::Chunk20Entry {
                // the street-order marker 0x521F90 has mode 1
                kind: if m.squad.is_some() { 1 } else { m.mode },
                x: m.spot.pos.x,
                y: m.spot.pos.y,
                sx: m.spot.pos.sx as u8,
                sy: m.spot.pos.sy as u8,
                f_8: m.spot.f_8 as u32,
                size: m.spot.size as u32,
                f_10: m.spot.f_10 as u32,
                sign: m.spot.sign as u32,
                done: u32::from(m.done),
                serial: m.serial,
                global: self.next_serial,
            })
            .collect();
        formats::save::misc::Chunk20 { entries, people: Vec::new() }
    }

    /// The people ids that `Save_write_refs` 0x65F460 writes for the listed markers into chunk 12 (0x5215D0: per
    /// marker the ids `+0x40` of its people list `+0x28`, then of list `+0x48`, which no code fills here; no counts):
    /// `Chunk20::people` (docs/tick-compare.md E; a mid-week save of a shipped save holds 2). For the save writer, after
    /// [`Self::to_saved`].
    pub fn saved_people(&self, game_id: impl Fn(ObjId) -> Option<u32>) -> Vec<u32> {
        self.list.iter().filter(|m| !m.unlisted).flat_map(|m| m.people.iter().map(|&p| game_id(p).unwrap_or(0))).collect()
    }

    /// The markers of a loaded save's chunk 20 (`Game_load_saved` 0x657D90 loop at 0x658880 and the reader 0x521580 per
    /// entry, run 78 c, decompiled): the saved kind byte only picks the class, `0` and `3` both the plain marker
    /// (`ArrestMarker_ctor` 0x5212C0, mode byte `+0x24` = 0), `1` the 0x94-byte street-order marker (0x521F90, mode
    /// 1), `2` the 0x68-byte 0x5231B0 (mode 2); the reader then reads only the spot, done `+0x1C`, serial `+0x20` and
    /// the counter 0x79D000 (the mode is not read), so a saved body marker (kind 3) comes back as an arrest marker
    /// (mode 0: no spot re-roll). The people list is empty (not saved; every person's `+0x68` is written as not
    /// present by `Civilian_write_refs` 0x5D2560), the counter = the last entry's. Shipped files and the port's
    /// week-end saves have none: nothing changes for them. Kind 1 is in a save made while a street order runs; kind 2
    /// was never seen. Both load as plain markers with that mode (the loader gives them no
    /// people; their own tick, vtable 0x77F6D0 / 0x77F6F0, is not ported for a loaded one). A loaded street order has
    /// nothing in the original to compare with: the hood's `+0x68` is not in the file and his tick reads through it
    /// (docs/formats/save_state.md). The game list's cursor `+0x2B0` / flag `+0x2C4` (set on the
    /// first entry) is not modelled for this list.
    pub fn from_saved(c: &formats::save::misc::Chunk20) -> Markers {
        let mut m = Markers::default();
        for e in &c.entries {
            m.list.push(Marker {
                spot: Spot {
                    pos: Pos { x: e.x, y: e.y, sx: e.sx as i8, sy: e.sy as i8 },
                    f_8: e.f_8 as i32,
                    size: e.size as i32,
                    f_10: e.f_10 as i32,
                    sign: e.sign as i32,
                },
                done: e.done != 0,
                serial: e.serial,
                mode: if e.kind == 1 || e.kind == 2 { e.kind } else { 0 },
                ..Marker::default()
            });
            m.next_serial = e.global;
        }
        m
    }

    /// `Civilian_write_refs` 0x5D2560 in `Save_write_refs` 0x65F460 (run 76 b): every saved person's `+0x68` is
    /// cleared (and written as not present). The markers keep their people lists.
    pub fn saved_refs(&mut self, w: &World) {
        self.at_68.retain(|&p, _| w.is_removed(p));
    }
}

/// [`Markers::week_before`].
#[derive(Clone)]
pub struct WeekMarks {
    at_68: Vec<(ObjId, usize)>,
    objects: usize,
}

impl Marker {
    /// Slot `+4` (0x5219D0): the person leaves the list. For a detective (0x12), an FBI leader (0x14) or a squad
    /// leader (0x1C / 0x1F) the original then walks his squad (lists `+0x98` / `+0x94` / `+0x114`, with that
    /// list's own cursor and advance flag) and calls the list remove once per member, but with the person again
    /// (`LEA EAX,[ESP+0x14]` at 0x521A4B: the member loaded into ECX at 0x521A46 is overwritten): the members never
    /// leave, the repeated removes find nothing (BUGS.md GQ4). Only the squad list's cursor is left at its end, which
    /// the World does not keep (run 34 piece I; was a counted stub "member walk").
    pub fn remove(&mut self, w: &World, _stubs: &mut Stubs, id: ObjId) {
        self.remove_opt(w, id, false);
    }

    fn remove_opt(&mut self, w: &World, id: ObjId, fix_gq4: bool) {
        marker_remove_people(&mut self.people, id, &marker_squad_members(w, id), fix_gq4);
    }

    /// Slot `+8` (0x521BE0): the person joins the list (once). The same member walk as [`Marker::remove`] adds the
    /// person again instead of each member (0x521C5B, `List_add_unique` finds him: BUGS.md GQ4).
    pub fn add(&mut self, w: &World, _stubs: &mut Stubs, id: ObjId) {
        self.add_opt(w, id, false);
    }

    fn add_opt(&mut self, w: &World, id: ObjId, fix_gq4: bool) {
        marker_add_people(&mut self.people, id, &marker_squad_members(w, id), fix_gq4);
    }

    /// Slot `+0x10` (0x521E10). Empty list → done. Otherwise the people list is walked with its own cursor `+0x30`
    /// and advance flag `+0x44` (one added during the walk is visited too when the cursor gets there): killed (life
    /// state 2) → a body marker (mode 3) re-rolls its spot (0x60BE90(pos, 2)) when the count ≤ size·(size − 1)/2
    /// (never with the spot of the constructor: size 0), any other marker drops him; replaced (life state 3) → he is
    /// dropped and the object now holding his id (`Game_object_by_id` 0x664E30) joins at the end.
    ///
    /// The cursor as the list code moves it: removing the person under the cursor (0x523E30) steps it back to the
    /// previous entry, or, at the head, to the new head with the advance flag cleared (the next round does not
    /// step); `List_add_unique` 0x434660 puts an empty cursor on the head with the flag set. So when a lone
    /// replaced person's id finds himself again (a life-state-3 copy still in a live list, e.g. a police pool
    /// policeman copied from a retired officer), he is put back and the walk ends; he is handled again next tick.
    /// With more people on the list the walk reaches him again at the end, forever: **original bug GQ3**
    /// (`docs/BUGS.md`, code-read); here the walk stops there and a counted stub is hit.
    pub fn tick(&mut self, w: &mut World, stubs: &mut Stubs, fix_gq4: bool) {
        if self.people.is_empty() {
            self.done = true;
            return;
        }
        // cursor +0x30 (an index into the people list, None = 0) and advance flag +0x44
        let (mut cur, mut adv) = (Some(0usize), true);
        while let Some(i) = cur {
            let id = self.people[i];
            match w.obj(id).data.life_state() {
                Some(2) if self.mode == 3 => {
                    let n = self.spot.size;
                    if self.people.len() as i32 <= ((n - 1) * n) >> 1 {
                        let at = crate::patrol::officer::view(w, id).map(|v| v.pos).unwrap_or(self.spot.pos);
                        self.spot.reset(at, 2, &mut w.rng);
                    }
                }
                Some(2) => {
                    self.remove_opt(w, id, fix_gq4);
                    (cur, adv) = removed_at(i, self.people.len(), adv);
                }
                Some(3) => {
                    let gid = w.obj(id).data.game_id();
                    self.remove_opt(w, id, fix_gq4);
                    (cur, adv) = removed_at(i, self.people.len(), adv);
                    w.refresh_index();
                    if let Some(new) = gid.and_then(|g| w.lookup(g)).filter(|&x| !w.is_removed(x)) {
                        self.add_opt(w, new, fix_gq4);
                        if cur.is_none() {
                            (cur, adv) = (Some(0), true);
                        }
                        if new == id && self.people.len() > 1 {
                            stubs.hit("arrest marker 0x521E10: a replaced person found himself again with others on the list (original bug GQ3: endless walk)");
                            return;
                        }
                    }
                }
                _ => {}
            }
            if adv {
                cur = cur.map(|c| c + 1).filter(|&c| c < self.people.len());
            } else {
                adv = true;
                if self.people.is_empty() {
                    cur = None;
                }
            }
        }
    }
}

/// The people-list cursor after 0x523E30 removed the entry under it (at `i`, `len` entries left): the previous
/// entry, or at the head the new head (None when the list is now empty) with the advance flag cleared.
fn marker_add_people(people: &mut Vec<ObjId>, id: ObjId, members: &[ObjId], fix_gq4: bool) {
    add_marker_person(people, id);
    if fix_gq4 {
        for &member in members {
            add_marker_person(people, member);
        }
    }
}

fn marker_remove_people(people: &mut Vec<ObjId>, id: ObjId, members: &[ObjId], fix_gq4: bool) {
    people.retain(|&x| x != id && (!fix_gq4 || !members.contains(&x)));
}

fn add_marker_person(people: &mut Vec<ObjId>, id: ObjId) {
    if !people.contains(&id) {
        people.push(id);
    }
}

fn marker_squad_members(w: &World, leader: ObjId) -> Vec<ObjId> {
    let field = match w.obj(leader).data.entity().map(|e| e.kind) {
        Some(0x12 | 0x14) => "members",
        Some(0x1C | 0x1F) => "hoods",
        _ => return Vec::new(),
    };
    w.obj(leader).child_list(field).to_vec()
}

fn removed_at(i: usize, len: usize, adv: bool) -> (Option<usize>, bool) {
    if i > 0 {
        (Some(i - 1), adv)
    } else {
        ((len > 0).then_some(0), false)
    }
}

impl Markers {
    fn push(&mut self, m: Marker) -> usize {
        self.list.push(m);
        self.list.len() - 1
    }

    /// The civilian's death (0x5D3EA7..0x5D49B0): his old marker loses him, a new body marker (mode 3) with him in
    /// it goes on the list and to his `+0x68`; then `ArrestMarker_place` 0x5214F0 at his position `at` (the spot,
    /// the free-spot search 0x608B00 = `Pos_spiral_to_street`, the serial) and `Spot_reset` 0x60BE90(at, 2) on the
    /// marker's spot (three draws). Run 35 B: both were missing (busy week Week 25.011 tick 5212, a burnt man's
    /// body: five draws).
    pub fn body(&mut self, w: &mut World, _stubs: &mut Stubs, map: &crate::map::Map, id: ObjId, at: Pos) {
        if let Some(old) = self.at_68.get(&id).copied() {
            self.list[old].remove_opt(w, id, self.fix_gq4);
        }
        let mut m = Marker { mode: 3, ..Marker::default() };
        m.add_opt(w, id, self.fix_gq4);
        m.spot.pos = at;
        crate::path::spiral_to_street(map, &mut w.rng, &mut m.spot.pos);
        m.serial = self.next_serial;
        self.next_serial = self.next_serial.wrapping_add(1);
        m.spot.reset(at, 2, &mut w.rng);
        let k = self.push(m);
        self.at_68.insert(id, k);
    }

    /// The detective's / FBI agent's arrest (0x748C20): his old marker is done and loses him, a new marker
    /// goes on the list and to his `+0x68`, placed at the hood (0x5214F0: spot position, serial) with him in it.
    pub fn arrest(&mut self, w: &mut World, _stubs: &mut Stubs, map: &crate::map::Map, officer: ObjId, at: Pos) {
        if let Some(old) = self.at_68.get(&officer).copied() {
            self.list[old].done = true;
            self.list[old].remove_opt(w, officer, self.fix_gq4);
        }
        let mut m = Marker::default();
        m.spot.pos = at;
        crate::path::spiral_to_street(map, &mut w.rng, &mut m.spot.pos);
        m.serial = self.next_serial;
        self.next_serial = self.next_serial.wrapping_add(1);
        m.add_opt(w, officer, self.fix_gq4);
        let k = self.push(m);
        self.at_68.insert(officer, k);
    }

    /// Game list `+0x2A8` on a slow tick (`Game_tick` 0x66471A): slot `+0x10` of the markers due
    /// ([`super::list_2a8_due`]): 0x521E10 ([`Marker::tick`]) or, for a street-order marker, 0x522EA0
    /// ([`Self::squad_tick`]).
    pub fn tick_all(&mut self, w: &mut World, stubs: &mut Stubs, next_order_id: &mut i16, tick: u8) {
        for k in 0..self.list.len() {
            if self.list[k].unlisted || !super::list_2a8_due(tick, self.list[k].serial) {
                continue;
            }
            if self.list[k].squad.is_some() {
                self.squad_tick(w, next_order_id, k);
            } else {
                self.list[k].tick(w, stubs, self.fix_gq4);
            }
        }
    }

    /// Slot `+8` of any marker: 0x521BE0 ([`Marker::add`]) or, for a street-order marker, 0x522510
    /// ([`Self::squad_add`]).
    pub fn slot_add(&mut self, w: &World, _stubs: &mut Stubs, k: usize, id: ObjId) {
        if self.list[k].squad.is_some() {
            self.squad_add(w, k, id);
        } else {
            self.list[k].add_opt(w, id, self.fix_gq4);
        }
    }

    /// Slot `+8` of the street-order marker (0x522510): the person joins the people list (`List_add_unique`) unless
    /// he is on its list `+0x48` (never filled), is its leader `+0x68` or is in the leader's squad `+0x114`.
    pub fn squad_add(&mut self, w: &World, k: usize, id: ObjId) {
        let m = &mut self.list[k];
        if let Some(l) = m.squad.as_ref().and_then(|q| q.leader) {
            if l == id || crate::street_order::hoods(w, l).contains(&id) {
                return;
            }
        }
        if !m.people.contains(&id) {
            m.people.push(id);
        }
    }

    /// Slot `+4` of any marker: 0x5219D0 ([`Marker::remove`]) or, for a street-order marker, 0x522570
    /// ([`Self::squad_remove`]).
    pub fn slot_remove(&mut self, w: &mut World, _stubs: &mut Stubs, k: usize, id: ObjId) {
        if self.list[k].squad.is_some() {
            self.squad_remove(w, k, id);
        } else {
            self.list[k].remove_opt(w, id, self.fix_gq4);
        }
    }

    /// Slot `+4` of the street-order marker (0x522570): the person leaves the people list; when he was not on it,
    /// the marker has a leader `+0x68` and he is a plain hood (0x1D), he leaves the leader's squad `+0x114`
    /// (`List_remove`; his `+0xBC` is left as it is). The World keeps one owner list per person: he goes back to
    /// his lieutenant's hoods `+0x1A0` (`hoods_a`), where the original still has him (at his old place:
    /// `crate::lt_squad::keep`).
    pub fn squad_remove(&mut self, w: &mut World, k: usize, id: ObjId) {
        crate::lt_squad::keep(w, |w| self.squad_remove_lists(w, k, id))
    }

    fn squad_remove_lists(&mut self, w: &mut World, k: usize, id: ObjId) {
        let m = &mut self.list[k];
        if let Some(i) = m.people.iter().position(|&x| x == id) {
            m.people.remove(i);
            return;
        }
        let leader = m.squad.as_ref().and_then(|q| q.leader);
        if let Some(l) = leader {
            if crate::street_order::kind(w, id) == 0x1D && w.obj(id).owner == Some((l, "hoods")) {
                match crate::patrol::officer::link_obj(w, id, "+0xC0") {
                    Some(lt) => crate::actions::attach(w, id, lt, "hoods_a"),
                    None => crate::actions::detach(w, id),
                }
            }
        }
    }

    /// Slot `+0x10` of the street-order marker (0x522EA0):
    /// 1. the dead (`+0x24 & 0x38000000`) leave the people list (also when the marker is done);
    /// 2. not done: with n = the people left + (a leader: 1 + his squad `+0x114` count), when `+0x8C` > n every
    ///    queued order of `+0x6C` whose manpower is > n is dropped and `+0x8C` = the largest manpower left (-1 for
    ///    none);
    /// 3. nobody left: the leader (if any) loses his order `+0x54`, gets `+0x6C` / `+0x7C` back as his queues
    ///    `+0x88` / `+0x140` (`OrderQueue_copy` 0x407BE4: replaced; a new order object per order, one order id
    ///    each, the old id copied over it, the target `+0x1C` kept; goals not copied), `+0x68` = 0, `+0x154` =
    ///    `+0x90`, the hoods of his squad `+0x68` = 0, `+0x150` &= ~0xC; the marker's leader = 0, both its lists
    ///    freed, done.
    pub fn squad_tick(&mut self, w: &mut World, next_order_id: &mut i16, k: usize) {
        let m = &mut self.list[k];
        m.people.retain(|&x| w.obj(x).data.life_state().unwrap_or(0) == 0);
        if m.done {
            return;
        }
        let people = m.people.len() as i32;
        let Some(q) = m.squad.as_mut() else { return };
        let mut n = people;
        if let Some(l) = q.leader {
            n += 1 + crate::street_order::hoods(w, l).len() as i32;
        }
        if q.f_8c > n {
            let keep: Vec<bool> = q.orders_6c.iter().map(|o| manpower(w, o.head.f_10) <= n).collect();
            let mut it = keep.iter();
            q.orders_6c.retain(|_| *it.next().unwrap_or(&false));
            let mut it = keep.iter();
            q.targets_6c.retain(|_| *it.next().unwrap_or(&false));
            q.f_8c = q.orders_6c.iter().map(|o| manpower(w, o.head.f_10)).max().unwrap_or(-1);
        }
        if people != 0 {
            return;
        }
        if let Some(l) = q.leader.take() {
            let back = |v: &[formats::save::objects::person::Route]| {
                v.iter().map(|o| formats::save::objects::person::Route { head: o.head.clone(), steps: Vec::new() }).collect::<Vec<_>>()
            };
            let (q88, q140, car) = (back(&q.orders_6c), back(&q.orders_7c), q.car);
            let (t88, t140) = (q.targets_6c.clone(), q.targets_7c.clone());
            for _ in 0..q88.len() + q140.len() {
                let _ = super::people::new_order(next_order_id);
            }
            crate::street_order::drop_order(w, l);
            crate::tick::order_steps4::clear_queue_88(w, l);
            if let Some(h) = super::people::hood_base_mut(&mut w.obj_mut(l).data) {
                h.routes = q88;
            }
            match &mut w.obj_mut(l).data {
                crate::world::ObjData::T1C(t) => t.routes = q140,
                crate::world::ObjData::T1F(t) => t.base.routes = q140,
                _ => {}
            }
            let o = w.obj_mut(l);
            o.links.retain(|x| !x.field.starts_with("routes_140."));
            put_targets(o, "routes_88.+0x1C", &t88);
            put_targets(o, "routes_140.+0x1C", &t140);
            self.at_68.remove(&l);
            crate::patrol::officer::set_link(w, l, "+0x154", car);
            for h in crate::street_order::hoods(w, l) {
                self.at_68.remove(&h);
            }
            if let Some(b) = crate::street_order::b150(&mut w.obj_mut(l).data) {
                *b &= !0xC;
            }
        }
        let m = &mut self.list[k];
        m.people.clear();
        m.done = true;
    }
}

/// The queued orders' target links (`field`, index `at[0]`) from a list of targets.
pub(crate) fn put_targets(o: &mut crate::world::Object, field: &'static str, t: &[Option<ObjId>]) {
    for (i, x) in t.iter().enumerate() {
        if let Some(x) = x {
            o.links.push(crate::world::Link { field, at: [i as u32, 0, 0], target: crate::world::Ref::To(*x) });
        }
    }
}

/// The queued orders' targets from the links `field` (index `at[0]`), `n` orders.
pub(crate) fn get_targets(o: &crate::world::Object, field: &str, n: usize) -> Vec<Option<ObjId>> {
    (0..n).map(|i| o.links.iter().find(|l| l.field == field && l.at[0] == i as u32).and_then(|l| l.target.obj())).collect()
}

/// Slot `+0xC` of any marker (`k`): nothing for the base marker (0x521DF0), [`squad_return`] for a street-order
/// marker.
pub fn slot_return(w: &mut World, r: &mut super::people::PeopleRun, k: usize, id: ObjId) {
    if r.markers.list[k].squad.is_some() {
        squad_return(w, r, k, id);
    }
}

/// Slot `+0xC` of the street-order marker (0x5226D0, `k`): the person `id` comes back to it (called by the
/// gangster's tick 0x4C3DD0 state 2 on himself with `+0x150 |= 0xC`, and by `Gangster_die` 0x4C7700 / the dying
/// lieutenant 0x496FF0 for the successor when `+0x150 & 0xC` = 0xC). He leaves the people list; a dead leader
/// (`+0x24 & 0x38000000`) is forgotten. Then:
/// - a leader, `id` is not him:
///   - `id` a gangster (0x1C): his car `+0x154` (if any) to `+0x90`; a plain-hood copy of him
///     (`Hood_copy_from_gangster` 0x6F8B60) joins the leader's squad (`+0xBC` = leader); he leaves his
///     lieutenant's `+0x1C0`; his squad moves to the leader's (`+0xBC` = leader, out of the people list); he is
///     retired (vtable `+8`);
///   - `id` a plain hood (0x1D): **original bug GQ2** (`docs/BUGS.md`): `List_add_unique` of an uninitialised stack
///     slot (0x522AF2) into the leader's squad and the leader written to its `+0xBC`; here a counted stub;
///   - `id` a lieutenant (0x1F): `+0x90` = his car, the leader's squad moves to him (`+0xBC` = him), `+0x90` = the
///     leader's car (if any), a plain-hood copy of the leader joins his squad (`+0xBC` = him), the leader leaves
///     his lieutenant's `+0x1C0` (0x4A24D0, when he has a `+0xC0`) and is retired, `id` is the new leader and his
///     squad leaves the people list;
/// - no leader:
///   - `id` a gangster / lieutenant: he is the leader, `+0x90` = his car, his squad leaves the people list;
///   - `id` a plain hood: a new gangster made from him (`Hood1C_ctor` + `Gangster_from_hood` 0x4D9C20; in no
///     lieutenant's list) is the leader, his queue `+0x88` cleared and his order deleted; the hood leaves the squad
///     of his `+0xBC` (if any) and is retired.
pub fn squad_return(w: &mut World, r: &mut super::people::PeopleRun, k: usize, id: ObjId) {
    crate::lt_squad::keep(w, |w| squad_return_lists(w, r, k, id))
}

fn squad_return_lists(w: &mut World, r: &mut super::people::PeopleRun, k: usize, id: ObjId) {
    use crate::actions;
    use crate::patrol::officer::{link_obj, set_link};
    use crate::street_order::{hood_copy, hoods, kind, retire};
    r.markers.list[k].people.retain(|&x| x != id);
    let Some(q) = r.markers.list[k].squad.as_mut() else { return };
    if q.leader.is_some_and(|l| w.obj(l).data.life_state().unwrap_or(0) != 0) {
        q.leader = None;
    }
    let leader = q.leader;
    let car_of = |w: &World, x: ObjId| link_obj(w, x, "+0x154");
    fn set_car(r: &mut super::people::PeopleRun, k: usize, c: Option<ObjId>) {
        if let (Some(c), Some(q)) = (c, r.markers.list[k].squad.as_mut()) {
            q.car = Some(c);
        }
    }
    fn set_leader(r: &mut super::people::PeopleRun, k: usize, l: ObjId) {
        if let Some(q) = r.markers.list[k].squad.as_mut() {
            q.leader = Some(l);
        }
    }
    fn out_of_people(r: &mut super::people::PeopleRun, k: usize, v: &[ObjId]) {
        r.markers.list[k].people.retain(|x| !v.contains(x));
    }
    // he leaves his lieutenant's gangster list +0x1C0 (0x4A24D0 / the inline list remove)
    fn out_of_lt(w: &mut World, x: ObjId) {
        if let Some(lt) = crate::patrol::officer::link_obj(w, x, "+0xC0") {
            if w.obj(x).owner == Some((lt, "type1c")) {
                crate::actions::detach(w, x);
            }
        }
    }
    match leader {
        Some(l) if l == id => {}
        Some(l) => match kind(w, id) {
            0x1C => {
                set_car(r, k, car_of(w, id));
                let Some(nh) = hood_copy(w, r, id) else { return };
                out_of_lt(w, id);
                actions::attach(w, nh, l, "hoods");
                set_link(w, nh, "+0xBC", Some(l));
                let sq = hoods(w, id);
                for &h in &sq {
                    actions::attach(w, h, l, "hoods");
                    set_link(w, h, "+0xBC", Some(l));
                }
                out_of_people(r, k, &sq);
                retire(w, r, id);
                w.sync_tile(nh);
            }
            0x1D => r.stubs.hit("street-order marker slot +0xC: a hood back with a leader (original bug GQ2: uninitialised pointer added)"),
            0x1F => {
                set_car(r, k, car_of(w, id));
                for h in hoods(w, l) {
                    actions::attach(w, h, id, "hoods");
                    set_link(w, h, "+0xBC", Some(id));
                }
                set_car(r, k, car_of(w, l));
                let Some(nh) = hood_copy(w, r, l) else { return };
                actions::attach(w, nh, id, "hoods");
                set_link(w, nh, "+0xBC", Some(id));
                out_of_lt(w, l);
                retire(w, r, l);
                w.sync_tile(nh);
                set_leader(r, k, id);
                let sq = hoods(w, id);
                out_of_people(r, k, &sq);
            }
            _ => {}
        },
        None => match kind(w, id) {
            0x1C | 0x1F => {
                set_leader(r, k, id);
                set_car(r, k, car_of(w, id));
                let sq = hoods(w, id);
                out_of_people(r, k, &sq);
            }
            0x1D => {
                let Some(n) = crate::street_order::from_hood(w, r, id) else { return };
                set_leader(r, k, n);
                crate::tick::order_steps4::clear_queue_88(w, n);
                crate::street_order::drop_order(w, n);
                if let Some(bc) = link_obj(w, id, "+0xBC") {
                    if w.obj(id).owner == Some((bc, "hoods")) {
                        actions::detach(w, id);
                    }
                }
                retire(w, r, id);
            }
            _ => {}
        },
    }
}

// ------------------------------------------------------------------------------------------------------------
// Hood1C_tick 0x4C3DD0: the street-order states of a gangster / lieutenant (`+0x150` bits 2..3)
// ------------------------------------------------------------------------------------------------------------

fn state_150(w: &mut World, id: ObjId) -> u8 {
    crate::street_order::b150(&mut w.obj_mut(id).data).map_or(0, |b| (*b >> 2) & 3)
}

fn set_150(w: &mut World, id: ObjId, f: impl FnOnce(u8) -> u8) {
    if let Some(b) = crate::street_order::b150(&mut w.obj_mut(id).data) {
        *b = f(*b);
    }
}

/// `Hood1C_tick` with an order (0x4C3EF6..0x4C3FA2): in state 3 (he came back to his street marker) when the
/// marker is done, every queued order of `+0x88` moves to the end of `+0x140` with flag 0x40
/// (`OrderQueue_remove` / `OrderQueue_append`, the same objects: their target and goal links follow), his order's
/// goals are cleared, its type becomes 0x10 (return) to his gang's nearest base (0x6E1350 on `+0x74` from his
/// position), `+0x150 &= ~0xC`, `+0x68` = 0; then the tick ends (no squad tick). Returns whether it ran.
pub fn street_done_with_order(p: &mut super::people::Person, w: &mut World, r: &mut super::people::PeopleRun) -> bool {
    if state_150(w, p.id) != 3 {
        return false;
    }
    let Some(k) = r.markers.at_68.get(&p.id).copied() else { return false };
    if !r.markers.list[k].done {
        return false;
    }
    let o = w.obj_mut(p.id);
    let moved = super::people::hood_base_mut(&mut o.data).map(|h| std::mem::take(&mut h.routes)).unwrap_or_default();
    let n140 = match &mut o.data {
        crate::world::ObjData::T1C(t) => &mut t.routes,
        crate::world::ObjData::T1F(t) => &mut t.base.routes,
        _ => return false,
    };
    let base = n140.len() as u32;
    for mut q in moved {
        let f = super::people::order_flags(&q.head) | 0x40;
        super::people::set_order_flags(&mut q.head, f);
        n140.push(q);
    }
    for l in o.links.iter_mut() {
        let to = match l.field {
            "routes_88.step" => "routes_140.step",
            "routes_88.+0x1C" => "routes_140.+0x1C",
            _ => continue,
        };
        l.field = to;
        l.at[0] += base;
    }
    o.links.retain(|l| !l.field.starts_with("routes_88."));
    // GoalList_clear on the order, type 0x10, place = the gang's nearest base
    p.goals.clear();
    w.obj_mut(p.id).links.retain(|l| l.field != "route.step");
    let gang = crate::patrol::officer::link_obj(w, p.id, "+0x74");
    let home = gang.and_then(|g| super::pace::gang_nearest_base(w, g, p.body.pos));
    if home.is_none() {
        r.stubs.hit("Hood1C_tick: street marker done, no gang base (0x6E1350 on a null gang)");
    }
    if let Some(o) = p.order.as_mut() {
        o.f_10 = 0x10;
        if let Some(h) = home {
            o.pos_14 = formats::save::objects::Pos { x: h.x, y: h.y, f_4: h.sx as u8, f_5: h.sy as u8 };
        }
    }
    set_150(w, p.id, |b| b & !0xC);
    r.markers.at_68.remove(&p.id);
    true
}

/// `Hood1C_tick` state 1 without an order (0x4C4DAB..0x4C4F5E; the street order is done):
/// 1. 0x4DC340 ([`crate::street_order::regroup`]): the squad regrouped by marker;
/// 2. `+0x150` = (& ~4) | 8 (state 2);
/// 3. a new order (`Order_ctor`: one order id) of type 0 with flags | 0xB0 to the next spot of his marker's spot
///    iterator (`Pos_spiral_spot` 0x60BAB0 on `+0x68`+4, [`crate::spot::next_spot`]), `Order_plan` from his
///    position (a path, run 1, look 0);
/// 4. each hood of `+0x114` (no life test): an order if he has none (one order id), its goals cleared, a stop goal
///    (1, 0) at the head, the next spot of the iterator, type 0, flags | 0x10, `Order_plan` from his position (an
///    order planned before, `+0x50` = 1 ([`Markers::planned`]), loses the stop goal again), his slot `+0x80`;
/// 5. his own slot `+0x80`.
pub fn street_meeting(p: &mut super::people::Person, w: &mut World, r: &mut super::people::PeopleRun) {
    use super::people::{new_order, order_flags, set_order_flags};
    r.store(w, p);
    let still = crate::street_order::regroup(w, r, p.id);
    let Some(np) = r.load(w, p.id) else { return };
    *p = np;
    if !still {
        r.stubs.hit("Hood1C_tick state 1: the leader was remade by 0x4DC340 (the original goes on with the old object)");
        return;
    }
    set_150(w, p.id, |b| (b & !4) | 8);
    let Some(k) = r.markers.at_68.get(&p.id).copied() else {
        r.stubs.hit("Hood1C_tick state 1 without a marker (+0x68 null: the original reads its spot at 4)");
        return;
    };
    let to_head = |s: Pos| formats::save::objects::Pos { x: s.x, y: s.y, f_4: s.sx as u8, f_5: s.sy as u8 };
    let mut o = new_order(r.next_order_id);
    o.f_10 = 0;
    let f = order_flags(&o) | 0xB0;
    set_order_flags(&mut o, f);
    let place = crate::spot::next_spot(&mut r.markers.list[k].spot, r.d.map, &mut w.rng);
    o.pos_14 = to_head(place);
    p.order = Some(o);
    p.goals.clear();
    w.obj_mut(p.id).links.retain(|l| !l.field.starts_with("route."));
    let from = p.body.pos;
    r.markers.plan(p.id, p.order.as_ref()); // a new object: +0x50 was 0
    super::people::plan_path(r.d.map, &mut w.rng, &mut p.goals, from, place, ((f >> 4) & 1) as u8, ((f >> 3) & 1) as u8);
    r.store(w, p);
    for h in crate::street_order::hoods(w, p.id) {
        let Some(mut q) = r.load(w, h) else { continue };
        if q.order.is_none() {
            q.order = Some(new_order(r.next_order_id));
        }
        q.goals.clear();
        w.obj_mut(h).links.retain(|l| l.field != "route.step");
        crate::patrol::officer::push_stop(&mut q, 1, 0);
        let s = crate::spot::next_spot(&mut r.markers.list[k].spot, r.d.map, &mut w.rng);
        let o = q.order.as_mut().unwrap();
        o.pos_14 = to_head(s);
        o.f_10 = 0;
        let f = order_flags(o) | 0x10;
        set_order_flags(o, f);
        if r.markers.plan(h, q.order.as_ref()) {
            q.goals.clear();
        }
        let from = q.body.pos;
        super::people::plan_path(r.d.map, &mut w.rng, &mut q.goals, from, s, ((f >> 4) & 1) as u8, ((f >> 3) & 1) as u8);
        super::hood_goals::start_goal(&mut q, w, r);
        r.store(w, &q);
    }
    let Some(np) = r.load(w, p.id) else { return };
    *p = np;
    super::hood_goals::start_goal(p, w, r);
}

/// `Hood1C_tick` without an order (0x4C4BCD..): nothing when `+0x84` bit 7 is set; a done marker `+0x68` is
/// dropped (`+0x68` = 0, `+0x150 &= ~0xC`); then by the state `+0x150` bits 2..3:
/// - 0: `Gangster_next_order` and the walk home ([`super::order_steps::no_order`]);
/// - 1 (the street order done): [`street_meeting`] (state 2);
/// - 2: `+0x150 |= 0xC` (state 3), slot `+0xC` of his marker on himself ([`slot_return`]: he comes back to it),
///   then the stand order;
/// - 3: the stand order: a new order of type 4 (one order id), `Order_plan`: one stop goal (mode 1, 0 ticks);
///   slot `+0xC8` ([`super::gangster_orders::copy_order_to_squad`]) and slot `+0x80`.
pub fn street_no_order(p: &mut super::people::Person, w: &mut World, r: &mut super::people::PeopleRun) {
    if p.body.f_84 & 0x80 != 0 {
        return;
    }
    if let Some(k) = r.markers.at_68.get(&p.id).copied() {
        if r.markers.list[k].done {
            r.markers.at_68.remove(&p.id);
            set_150(w, p.id, |b| b & !0xC);
        }
    }
    match state_150(w, p.id) {
        0 => super::order_steps::no_order(p, w, r),
        1 => street_meeting(p, w, r),
        st => {
            if st == 2 {
                set_150(w, p.id, |b| b | 0xC);
                match r.markers.at_68.get(&p.id).copied() {
                    Some(k) => {
                        r.store(w, p);
                        slot_return(w, r, k, p.id);
                        let Some(np) = r.load(w, p.id) else { return };
                        *p = np;
                    }
                    None => r.stubs.hit("Hood1C_tick state 2 without a marker (+0x68 null: the original calls through 0)"),
                }
            }
            p.order = Some(super::people::new_order(r.next_order_id));
            if let Some(o) = p.order.as_mut() {
                o.f_10 = 4;
            }
            // Order_plan: the new object's +0x50 = 0, then 1
            r.markers.plan(p.id, p.order.as_ref());
            p.goals.clear();
            w.obj_mut(p.id).links.retain(|l| !l.field.starts_with("route."));
            let mut g = super::goals::Goal::new(1);
            g.b[0xA] = 1;
            p.goals.push_back(g);
            super::gangster_orders::copy_order_to_squad(p, w, r);
            super::hood_goals::start_goal(p, w, r);
        }
    }
}

#[cfg(test)]
mod tests {
    /// GQ4: correction adds and removes each squad member; original mode touches only the leader.
    #[test]
    fn gq4_marker_membership_switch() {
        let (leader, a, b) = (ObjId(1), ObjId(2), ObjId(3));
        let members = [a, b, a];
        let mut people = Vec::new();
        marker_add_people(&mut people, leader, &members, false);
        assert_eq!(people, vec![leader]);
        marker_add_people(&mut people, leader, &members, true);
        assert_eq!(people, vec![leader, a, b]);
        marker_remove_people(&mut people, leader, &members, false);
        assert_eq!(people, vec![a, b]);
        marker_remove_people(&mut people, leader, &members, true);
        assert!(people.is_empty());
    }

    /// 0x5215D0: the people of the listed markers, in list order, flat; an unlisted marker writes nothing.
    #[test]
    fn saved_people_of_the_listed_markers() {
        let mut m = Markers::default();
        m.list.push(Marker { people: vec![ObjId(4), ObjId(9)], ..Marker::default() });
        m.list.push(Marker { people: vec![ObjId(7)], unlisted: true, ..Marker::default() });
        m.list.push(Marker { people: vec![ObjId(2)], ..Marker::default() });
        assert_eq!(m.saved_people(|p| Some(p.0 + 100)), vec![104, 109, 102]);
        assert!(Markers::default().saved_people(|_| None).is_empty());
    }

    use super::*;

    /// Run 76 b: chunk 20 of the listed markers only (mode byte, spot, done, serial, counter), and a load of it gives
    /// the same markers back with empty people lists; the save clears the saved people's `+0x68`.
    #[test]
    fn chunk20_save_and_load() {
        let mut m = Markers { next_serial: 7, ..Markers::default() };
        let spot = Spot { pos: Pos { x: 150, y: 37, sx: 79, sy: 115 }, f_8: 2, size: 4, f_10: 1, sign: -1 };
        m.list.push(Marker { spot, serial: 5, mode: 3, people: vec![ObjId(1)], ..Marker::default() });
        m.list.push(Marker { unlisted: true, people: vec![ObjId(2)], ..Marker::default() });
        m.list.push(Marker { serial: 6, done: true, ..Marker::default() });
        m.at_68.insert(ObjId(1), 0);
        let c = m.to_saved();
        assert_eq!(c.entries.len(), 2);
        assert_eq!((c.entries[0].kind, c.entries[0].sign, c.entries[0].sx, c.entries[0].global), (3, u32::MAX, 79, 7));
        assert_eq!((c.entries[1].done, c.entries[1].serial, c.entries[1].x, c.entries[1].sx), (1, 6, -1, 0x30));
        let back = Markers::from_saved(&c);
        // the loader makes a saved body marker (kind 3) a plain arrest marker (mode 0, run 78 c)
        let mut want = c.clone();
        want.entries[0].kind = 0;
        assert_eq!(back.to_saved(), want);
        assert_eq!((back.list[0].spot, back.list[0].people.len(), back.list[0].mode, back.next_serial), (spot, 0, 0, 7));
        // a running street order's marker is kind 1
        let street = Markers { list: vec![Marker { squad: Some(Box::default()), ..Marker::default() }], ..Markers::default() };
        assert_eq!(street.to_saved().entries[0].kind, 1);
        // kinds 1 / 2 keep their mode
        let mut c12 = c.clone();
        c12.entries[0].kind = 1;
        c12.entries[1].kind = 2;
        let b12 = Markers::from_saved(&c12);
        assert_eq!((b12.list[0].mode, b12.list[1].mode), (1, 2));
        assert_eq!(b12.to_saved(), c12);
        assert_eq!(Markers::from_saved(&Default::default()), Markers::default());
    }

    #[test]
    fn spot_default_and_reset() {
        let s = Spot::default();
        assert_eq!((s.pos.x, s.pos.y, s.pos.sx, s.pos.sy, s.size), (-1, -1, 0x30, 0x30, 0));
        // the constructor's spot never re-rolls: count 1 > (0 − 1)·0 / 2 = 0
        assert!(1 > ((s.size - 1) * s.size) >> 1);
        let mut rng = GameRng::new(1);
        let mut s = Spot::default();
        let at = Pos { x: 10, y: 20, sx: 0x30, sy: 0x30 };
        s.reset(at, 2, &mut rng);
        assert!(s.size == 4 || s.size == 5);
        assert!(s.sign == 1 || s.sign == -1);
        assert_eq!((s.pos.x, s.pos.y), (10, 20));
    }

    /// Emulator oracle (EmuCall 0x60BE90, this = fake spot, at = (10, 20, 0x30, 0x30), n = 2, seed 0x9008E4).
    #[test]
    fn spot_reset_matches_the_original() {
        let at = Pos { x: 10, y: 20, sx: 0x30, sy: 0x30 };
        for (seed, (sx, sy, f8, size, f10, sign)) in [
            (1u32, (16, 16, 4, 5, 1, -1)),
            (0x3039, (64, 80, 3, 4, 1, 1)),
            (0x7A69_F00D, (16, 16, 4, 5, 1, 1)),
        ] {
            let mut rng = GameRng::new(seed);
            let mut s = Spot::default();
            s.reset(at, 2, &mut rng);
            assert_eq!((s.pos.x, s.pos.y), (10, 20), "seed {seed:#x}");
            assert_eq!((s.pos.sx, s.pos.sy, s.f_8, s.size, s.f_10, s.sign), (sx, sy, f8, size, f10, sign), "seed {seed:#x}");
        }
    }

    /// Run 30 M: `World_cleanup_week` deletes the markers of list `+0x2A8` and clears the `+0x68` pointing at them;
    /// a marker made by the constructor alone (not listed) and its people's `+0x68` stay.
    #[test]
    fn week_cleanup_keeps_only_unlisted_markers() {
        let mut m = Markers::default();
        let p = |i: u32| ObjId(i);
        m.list.push(Marker { serial: 5, people: vec![p(1), p(2)], ..Marker::default() });
        m.list.push(Marker { unlisted: true, people: vec![p(3)], ..Marker::default() });
        m.list.push(Marker { serial: 6, done: true, people: vec![p(4)], ..Marker::default() });
        for (who, k) in [(1, 0), (2, 0), (3, 1), (4, 2), (5, 1)] {
            m.at_68.insert(p(who), k);
        }
        assert_eq!(m.week_cleanup(), 3);
        assert_eq!(m.list.len(), 1);
        assert!(m.list[0].unlisted && m.list[0].people == vec![p(3)]);
        assert_eq!(m.at_68.iter().map(|(&a, &k)| (a.0, k)).collect::<Vec<_>>(), vec![(3, 0), (5, 0)]);
    }

    #[test]
    fn retired_into_hands_the_marker_to_the_copy() {
        let mut m = Markers::default();
        m.list.push(Marker { people: vec![ObjId(1), ObjId(2)], ..Marker::default() });
        m.at_68.insert(ObjId(1), 0);
        m.retired_into(ObjId(1), ObjId(9));
        assert_eq!(m.list[0].people, vec![ObjId(2)]);
        assert_eq!(m.at_68.get(&ObjId(9)), Some(&0));
        assert!(!m.at_68.contains_key(&ObjId(1)));
    }
}
