// SPDX-License-Identifier: GPL-3.0-or-later
//! The weekly election step `Election_week` 0x4BD310 (called from `Week_end`, this = game `+0x2554`) with its
//! refresh `Election_refresh` 0x4BD090 (docs/systems/election.md). [`election_week`] is written against
//! [`RaceWorld`] so the emulator oracle (tools/electweekcase.py, test `election_week_golden`) can run it on fabricated
//! candidates; [`week_world`] is the World adapter (the week-6 winner: a gang's `+0x4CC`, or a judge who becomes the
//! new mayor).

use crate::world::{Class, GameList, ObjData, ObjId, Ref, World};

/// The election object as 0x4BD310 sees it, with candidates of type `T`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Race<T> {
    /// `+0x00` (cleared with the rest).
    pub b0: u8,
    /// `+0x01` week: 0 = none, 1..6 running, 7 = ends.
    pub week: u8,
    /// `+0x04`: the next step clears it instead of advancing the week.
    pub hold: bool,
    /// `+0x08` number of candidates.
    pub count: u8,
    /// `+0x0C`, `+0x10` the civilian candidates (judges, or the mayor's civilian part).
    pub civ: [Option<T>; 2],
    /// `+0x14..+0x20` the gang candidates (gang objects).
    pub gangs: [Option<T>; 4],
    /// `+0x24..+0x38` shares in percent.
    pub shares: [i32; 6],
}

impl<T> Default for Race<T> {
    fn default() -> Self {
        Race { b0: 0, week: 0, hold: false, count: 0, civ: [None, None], gangs: [None, None, None, None], shares: [0; 6] }
    }
}

impl<T: Copy + PartialEq> Race<T> {
    /// Candidate of slot `s` (0x4BC170): 1 / 2 the civilians, 3..6 the gang slots.
    pub fn candidate(&self, s: usize) -> Option<T> {
        match s {
            1 | 2 => self.civ[s - 1],
            3..=6 => self.gangs[s - 3],
            _ => None,
        }
    }

    fn others(&self, k: usize) -> u8 {
        u8::from(self.civ[1 - k].is_some()) + self.gangs.iter().filter(|g| g.is_some()).count() as u8
    }
}

/// What 0x4BD310 reads of the people and the game.
pub trait RaceWorld {
    type Id: Copy + PartialEq;
    /// Life state `+0x24 & 0x38000000` != 0.
    fn dead(&self, c: Self::Id) -> bool;
    /// Game list `+0xE4` (judges), in order.
    fn judges(&self) -> Vec<Self::Id>;
    /// Judge byte `+0x80` (already a candidate once; set to 1 by 0x4BCD00 / 0x4BD090 / 0x4BD310, never cleared: run 34 V).
    fn judge_flag(&self, j: Self::Id) -> u8;
    fn set_judge_flag(&mut self, j: Self::Id);
    /// `Two_candidate_shares` 0x4BC1D0 (count 2) or `Gang_election_shares` 0x4BC3F0 (count > 2): the new six shares.
    fn shares(&mut self, r: &Race<Self::Id>) -> [i32; 6];
}

/// What one weekly step ended with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeekEnd<T> {
    /// No election, or a week other than 6.
    Nothing,
    /// Week 6: the candidate with the strictly highest share (first slot on ties).
    Winner(T),
    /// Week 6 with every share 0 (or the winning slot empty): the original reads through a null pointer. Only with
    /// fewer than 2 candidates (run 49 b: with count >= 2 the shares are percentages summing to at least 100,
    /// `election::to_percent` puts the rest into slot 1, so one is > 0). That needs a candidate dropped by
    /// [`refresh`] with no judge of `+0xE4` left whose `+0x80` is 0 to refill the slot (each refill uses one up), so
    /// it is a long-game corner case; here the week simply ends without a winner.

    NoWinner,
    /// Week 7: the object was cleared.
    Cleared,
}

/// An empty civilian slot `k` takes the first judge of `+0xE4` whose `+0x80` is 0 (flag set to 1, count = 1 + the
/// other civilian + the gang slots in use). Used by the refresh and by the week < 6 refill (same code).
fn refill<W: RaceWorld>(r: &mut Race<W::Id>, w: &mut W, k: usize) {
    if r.civ[k].is_some() {
        return;
    }
    if let Some(j) = w.judges().into_iter().find(|&j| w.judge_flag(j) == 0) {
        r.civ[k] = Some(j);
        r.count = 1 + r.others(k);
        w.set_judge_flag(j);
    }
}

/// `Election_shares` 0x4BC130: count < 2 → all six 0, else the share function.
fn shares<W: RaceWorld>(r: &mut Race<W::Id>, w: &mut W) {
    if r.count < 2 {
        r.shares = [0; 6];
    } else {
        r.shares = w.shares(r);
    }
}

/// `Election_refresh` 0x4BD090: a civilian whose life state is set is dropped (count − 1); the gang slots are
/// compacted, dropping dead gangs (count − 1 each; empty slots stay in place), the rest zeroed; then each empty
/// civilian slot is refilled ([`refill`]).
pub fn refresh<W: RaceWorld>(r: &mut Race<W::Id>, w: &mut W) {
    for k in 0..2 {
        if r.civ[k].is_some_and(|c| w.dead(c)) {
            r.civ[k] = None;
            r.count = r.count.wrapping_sub(1);
        }
    }
    let mut out = [None; 4];
    let mut n = 0;
    for g in r.gangs {
        match g {
            Some(c) if w.dead(c) => r.count = r.count.wrapping_sub(1),
            _ => {
                out[n] = g;
                n += 1;
            }
        }
    }
    r.gangs = out;
    refill(r, w, 0);
    refill(r, w, 1);
}

/// `Election_week` 0x4BD310. Week 0: nothing. Else [`refresh`], the shares (0x4BC130 inline), hold ? hold = 0 :
/// week + 1; then week < 6: the civilian slots refilled again; week 6: the shares once more (0x4BC130) and the
/// winner = the first slot 1..=count with the strictly highest share (the caller applies it: [`week_world`]); week
/// > 6: the whole object cleared. Emulator golden 18 cases (`election_week_golden`).
pub fn election_week<W: RaceWorld>(r: &mut Race<W::Id>, w: &mut W) -> WeekEnd<W::Id> {
    if r.week == 0 {
        return WeekEnd::Nothing;
    }
    refresh(r, w);
    shares(r, w);
    if r.hold {
        r.hold = false;
    } else {
        r.week = r.week.wrapping_add(1);
    }
    match r.week {
        0..=5 => {
            refill(r, w, 0);
            refill(r, w, 1);
            WeekEnd::Nothing
        }
        6 => {
            shares(r, w);
            let (mut best, mut slot) = (0, 0);
            for s in 1..=usize::from(r.count) {
                // the original reads +0x20 + 4 s, past the six shares for a count above 6
                let v = r.shares.get(s - 1).copied().unwrap_or(0);
                if best < v {
                    best = v;
                    slot = s;
                }
            }
            r.candidate(slot).map_or(WeekEnd::NoWinner, WeekEnd::Winner)
        }
        _ => {
            *r = Race::default();
            WeekEnd::Cleared
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// World adapter

fn dead(w: &World, id: ObjId) -> bool {
    crate::election_shares::actor_of(w, id).is_some_and(|a| a.bits_24b != 0)
}

/// The election of chunk 23 and its candidate references as a [`Race`] of objects (the mayor slot holds the T20
/// object, standing for its civilian part `+0x48`).
pub fn load(w: &World) -> Race<ObjId> {
    let c = &w.game.chunk23;
    let s = crate::election_shares::candidate_slots(w);
    let mut r = Race {
        b0: c.g_2554,
        week: c.g_2555,
        hold: c.packed & 0x80 != 0,
        count: c.packed & 0x7F,
        civ: [s[0], s[1]],
        gangs: [s[2], s[3], s[4], s[5]],
        shares: [0; 6],
    };
    for k in 0..6 {
        r.shares[k] = i32::from_le_bytes(c.g_2578[4 * k..4 * k + 4].try_into().unwrap());
    }
    r
}

/// Writes a [`Race`] back (chunk 23 and the `g_2554` references; a removed object is stored as null).
pub fn store(w: &mut World, r: &Race<ObjId>) {
    let c = &mut w.game.chunk23;
    c.g_2554 = r.b0;
    c.g_2555 = r.week;
    c.packed = if r.hold { 0x80 } else { 0 } | (r.count & 0x7F);
    for k in 0..6 {
        c.g_2578[4 * k..4 * k + 4].copy_from_slice(&r.shares[k].to_le_bytes());
    }
    let slots = [r.civ[0], r.civ[1], r.gangs[0], r.gangs[1], r.gangs[2], r.gangs[3]];
    for (k, s) in slots.iter().enumerate() {
        let target = s.filter(|&o| !w.is_removed(o)).map_or(Ref::Null, Ref::To);
        match w.game_links.iter_mut().find(|l| l.field == "g_2554" && l.at[0] as usize == k) {
            Some(l) => l.target = target,
            None => w.game_links.push(crate::world::Link { field: "g_2554", at: [k as u32, 0, 0], target }),
        }
    }
}

struct WorldRace<'a> {
    w: &'a mut World,
}

impl RaceWorld for WorldRace<'_> {
    type Id = ObjId;
    fn dead(&self, c: ObjId) -> bool {
        dead(self.w, c)
    }
    fn judges(&self) -> Vec<ObjId> {
        self.w.lists.t15.clone()
    }
    fn judge_flag(&self, j: ObjId) -> u8 {
        match &self.w.obj(j).data {
            ObjData::T15(t) => t.f_80,
            _ => 0,
        }
    }
    fn set_judge_flag(&mut self, j: ObjId) {
        if let ObjData::T15(t) = &mut self.w.obj_mut(j).data {
            t.f_80 = 1;
        }
    }
    /// [`shares_of`] on the race, which is stored first so the share functions see it.
    fn shares(&mut self, r: &Race<ObjId>) -> [i32; 6] {
        store(self.w, r);
        shares_of(self.w, r)
    }
}

/// Mayor's civilian slot +0x30 (0x4C3280). Retire him before testing the
/// candidates. An existing race gets new shares without advancing the week.
pub(crate) fn mayor_die(w: &mut World, id: ObjId) -> Result<(), &'static str> {
    w.lists.t20 = None;
    crate::actions::retire(w, id);
    if w.game.chunk23.g_2555 == 0 {
        crate::election_shares::start_world(w)?;
    } else {
        let mut r = load(w);
        let mut world = WorldRace { w };
        refresh(&mut r, &mut world);
        shares(&mut r, &mut world);
        store(w, &r);
    }
    Ok(())
}

/// The share function of a race with count ≥ 2 on the World. Count 2: `Two_candidate_shares` 0x4BC1D0 into shares
/// 0 / 1 (an empty civilian slot 1 — the original reads through null — leaves them as they are); count > 2:
/// [`crate::election_shares::shares_world`] (`Gang_election_shares` 0x4BC3F0; left as they are when a civilian
/// candidate is missing). Reads the candidates of `r`, the gangs' territories and the attitudes; draws nothing.
pub fn shares_of(w: &World, r: &Race<ObjId>) -> [i32; 6] {
    let mut out = r.shares;
    if r.count == 2 {
        if let Some((a, b)) = r.civ[0].and_then(|c1| crate::gang_ai_handlers9::two_candidate_shares_world(w, c1)) {
            out[0] = a;
            out[1] = b;
        }
    } else {
        let gi = |o: Option<ObjId>| o.and_then(|o| w.gangs.iter().position(|g| g.boss == o)).map(|i| i as u8);
        let e = crate::election::Election {
            week: r.week,
            hold: r.hold,
            count: r.count,
            civilians: [r.civ[0].map(|o| o.0), r.civ[1].map(|o| o.0)],
            gangs: [gi(r.gangs[0]), gi(r.gangs[1]), gi(r.gangs[2]), gi(r.gangs[3])],
            votes: r.shares,
        };
        if let Some(s) = crate::election_shares::shares_world(w, &e) {
            out = s;
        }
    }
    out
}

/// `Election_leader` 0x4BCC50 on the World's election (this = game `+0x2554`), as `News_build`'s election generator
/// 0x599780 calls it in week 6: the shares recomputed first (count < 2: all six 0, else [`shares_of`] on the
/// candidates as `Election_week` left them), then the first slot `1..=count` with the strictly highest share (0 when
/// every share is 0). Returns the new shares (the original writes them into the election, `+0x24..+0x38`; see
/// [`store_leader_shares`]) and the slot.
///
/// The slots are the World's: after a judge won in week 6 the winner's slot still holds the retired judge, as in the
/// original (his attitudes are the new mayor's copy; [`week_world`]).
pub fn leader_world(w: &World) -> ([i32; 6], u8) {
    let r = load(w);
    let shares = if r.count < 2 { [0; 6] } else { shares_of(w, &r) };
    let (mut slot, mut best) = (0u8, 0i32);
    for s in 1..=r.count {
        // the original reads +0x20 + 4 s, past the six shares for a count above 6
        let v = shares.get(usize::from(s) - 1).copied().unwrap_or(0);
        if best < v {
            best = v;
            slot = s;
        }
    }
    (shares, slot)
}

/// Writes the shares of [`leader_world`] into the World's election (chunk 23 `+0x24..+0x38`; nothing else changes).
pub fn store_leader_shares(w: &mut World, shares: &[i32; 6]) {
    let c = &mut w.game.chunk23;
    for (k, s) in shares.iter().enumerate() {
        c.g_2578[4 * k..4 * k + 4].copy_from_slice(&s.to_le_bytes());
    }
}

/// What [`week_world`] did at week 6.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Elected {
    /// Gang `i` won: its `+0x4CC` = 1 (its boss is mayor).
    Gang(usize),
    /// The mayor was re-elected (nothing changes).
    MayorKept,
    /// A judge became the new mayor (the new T20 object).
    NewMayor(ObjId),
}

/// [`election_week`] on the World, with the week-6 winner applied:
/// - a gang object (type 0x1E) → that gang's `+0x4CC` = 1;
/// - the mayor's civilian part → nothing;
/// - else (a judge): the old mayor (game `+0x2A4`) is deleted (its civilian part's vt `+8`), a new type-0x20 object
///   (`Type20_ctor` 0x4C2E20, 0xBC bytes) gets the person's civilian part (0x4C32D0 = `Civilian_copy` 0x5DC340, then
///   type `+0x52` = 0x20), becomes game `+0x2A4`; the person is removed from list `+0xE4` (0x4BEB50) and deleted (vt
///   `+8`); when the tile at game `+0x23FC` (civic slot k0, city hall: `city.recs_23f0[2]`) is of kind 1..9, its
///   controller (vt `+0xAC`) = the new mayor and the mayor moves there (vt `+4` with that Pos).
///
/// The new T20 is a copy of the person's civilian part with the bits 0x5DC340 does not copy reset to the Civilian
/// ctor's (emulator-checked field set), type byte 0x20, `+0xB8` = 4, an empty Garage part (`+4` = 0); the game id is
/// the person's. Verified run 50 c2: emulator case `mayor` (tests/run50c2_week_cases.rs, sadasd.01 with the week byte
/// 5, a judge wins in this `Week_end`): every saved field equals the original's, once the city-hall tile got its
/// controller through `Tile_set_controller` 0x525710 (its `+0x28` low bits 0x0F; the link alone left 7).
///
/// The election slots are not touched (0x4BD310 writes none): the winner's slot keeps pointing at the judge, who is
/// retired (vt `+8`, life state 3, list `+0x24`), not freed: `World_cleanup_week` ages him out two weeks later at the
/// earliest, after the week-7 clear. So the week-6 paper (`leader_world`) reads the judge's attitudes (the same bytes
/// as the new mayor's copy), and the week-7 `Election_refresh` 0x4BD090 drops him as dead and refills the slot with
/// the next judge whose `+0x80` is 0, setting that judge's flag before the object is cleared (an old mayor who was a
/// candidate goes the same way): bug GL4, fixed by [`set_fix_gl4`] (the winner's slot re-pointed at the new mayor,
/// who stays in the race to the clear, so no further judge is flagged; Rust's behaviour before run 34 R).
/// The lost candidacy is permanent (run 34 V): nothing ever clears a judge's `+0x80` (its only writers are
/// `Person15_ctor` 0x486F90 = 0, the two loaders = the saved byte, and `Election_start` 0x4BCD00 /
/// `Election_refresh` 0x4BD090 / `Election_week` 0x4BD310 = 1), so the flagged judge is never again taken by a
/// refill; only `Election_start`'s own search is unaffected (a flagged judge anywhere makes it create a new judge,
/// `election_shares::judge_pick`).
/// The controller is set on the city-hall tile itself (`tile_controller::set_controller`, no forwarding of a linked
/// part).
pub fn week_world(w: &mut World) -> (WeekEnd<ObjId>, Option<Elected>) {
    let mut r = load(w);
    let end = election_week(&mut r, &mut WorldRace { w: &mut *w });
    let mut elected = None;
    if let WeekEnd::Winner(c) = end {
        if let Some(gi) = w.gangs.iter().position(|g| g.boss == c) {
            crate::week::gang_data_mut(w, gi).f_4cc = 1;
            elected = Some(Elected::Gang(gi));
        } else if w.lists.t20 == Some(c) {
            elected = Some(Elected::MayorKept);
        } else {
            // the slots are not written (0x4BD310): the winner's slot keeps the retired judge (run 34 R); bug GL4's fix
            // puts the new mayor there instead, so week 7 refills nothing for him
            let m = install_mayor(w, c);
            if FIX_GL4.load(std::sync::atomic::Ordering::Relaxed) {
                for s in r.civ.iter_mut().chain(r.gangs.iter_mut()) {
                    if *s == Some(c) {
                        *s = m;
                    }
                }
            }
            elected = m.map(Elected::NewMayor);
        }
    }
    store(w, &r);
    (end, elected)
}

static FIX_GL4: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets the fix of bug GL4 (docs/BUGS.md) used by [`week_world`]: the winning judge's slot points at the new mayor.
pub fn set_fix_gl4(on: bool) {
    FIX_GL4.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// The civilian-winner branch of week 6 (see [`week_world`]). Returns the new mayor (`None` when the person has no
/// civilian part; nothing is changed then).
fn install_mayor(w: &mut World, person: ObjId) -> Option<ObjId> {
    use formats::save::objects::person::Type20;
    use formats::save::objects::vehicle::Garage;
    let mut civ = w.obj(person).data.civilian()?.clone();
    if let Some(old) = w.lists.t20.take() {
        // its civilian part's vt +8 (vtable 0x77EE00 slot +8 = Civilian 0x5DC040 -> Entity 0x7127B0): retired (life
        // state 3, game list +0x24), not freed (run 14, was `remove_object`)
        crate::actions::retire(w, old);
    }
    // Civilian_copy 0x5DC340 (emulator, helper run9_court): Entity +0x0C..+0x11 (so +0x0E/+0x0F are the person's,
    // not the T20 ctor's 0), Actor and Person fields, route, +0x5C/+0x60/+0x6C copied; NOT copied (the Civilian
    // ctor's value stays): +0x24 bits 20-23 / 30-31 and +0x28 bit 7 (saved bit bytes 8, 9, 10 = 0), +0x64 bits other
    // than 0x1 / 0xE000 / 0x10000 (saved bytes 1..5 and 8..11 = ctor 0x00080018: [_, 0, 6, 0, 0, 0, _, _, 0, 0, 1, 0]).
    {
        let a = &mut civ.base.base;
        a.base.kind = 0x20;
        let n = a.bits_24.0.len();
        if n == 13 {
            for i in 8..=10 {
                a.bits_24.0[i] = 0;
            }
        }
        let d = [0u8, 0, 6, 0, 0, 0, 0, 0, 0, 0, 1, 0];
        for i in [1, 2, 3, 4, 5, 8, 9, 10, 11] {
            civ.bits_64[i] = d[i];
        }
    }
    // run 35 K4: `Person_copy` (inside 0x5DC340) deep-copies the route `+0x54` with `Order_ctor` 0x568670: one order
    // serial (emulator serial trace of `Week_end` on sadasd.01's fourth played week: the copy of judge 0x10A6, caller
    // 0x4A4683, right before `Police_week`; tests/run35_chain.rs sadasd01_4)
    if civ.base.route.is_some() {
        w.order_serial = w.order_serial.wrapping_add(1);
    }
    let t20 = Type20 { garage: Garage { f_4: 0, cars: vec![], trucks: vec![] }, base: civ, f_b8: 4 };
    // Civilian_copy (0x5DC340) preserves the pending sender and seen actors alongside the saved fields.
    let links = crate::actions::copied_links(w, person, &[]);
    let id = w.add_object(Class::T20, ObjData::T20(Box::new(t20)), None);
    w.obj_mut(id).links.extend(links);
    w.lists.t20 = Some(id);
    w.list_remove(GameList::T15, person);
    // vt +8 (type 0x15 vtable 0x77E6F8 slot +8 = Civilian 0x5DC040): retired, not freed (run 14)
    crate::actions::retire(w, person);
    let hall = w.game.city.recs_23f0.get(2).copied().unwrap_or_default();
    let (x, y) = (hall.a as i16, hall.b as i16);
    let kind = crate::gang_ai_recruit::saved_tile(w, x.into(), y.into()).map_or(0, |t| t.kind);
    if (1..=9).contains(&kind) {
        let bw = w.game.city.blocks_w as i32;
        let (xi, yi) = (i32::from(x), i32::from(y));
        // vt +0xAC = `Tile_set_controller` 0x525710 (a T20 controller: owner none, `+0x28` low bits = 0x0F; run 50 c2,
        // emulator case `mayor` of tests/run50c2_week_cases.rs: the port wrote only the link, bits 7 instead of 15)
        let (bi, k) = (((yi / 5) * bw + xi / 5) as usize, ((yi % 5) * 5 + xi % 5) as usize);
        crate::tile_controller::set_controller(w, bi, k, Some(id));
        if let ObjData::T20(t) = &mut w.obj_mut(id).data {
            let a = &mut t.base.base.base;
            a.base.pos.x = x;
            a.base.pos.y = y;
            a.base.pos.f_4 = hall.c;
            a.base.pos.f_5 = hall.d;
            t.base.street_kind = 0x29;
        }
    }
    Some(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::patrol::notice::SeenList;
    use crate::patrol::officer::{pending, seen, set_link, set_seen};

    #[test]
    fn elected_mayor_keeps_the_judges_sender_and_seen_people() {
        let Some(dir) = formats::test_game_dir() else {
            eprintln!("skipped mayor copy test without the installed scenario");
            return;
        };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let judge = w.lists.t15[0];
        let (sender, other) = (w.gangs[0].boss, w.gangs[1].boss);
        set_link(&mut w, judge, "+0x48", Some(sender));
        w.obj_mut(judge).data.actor_mut().unwrap().f_4c = 1;
        let mut people = SeenList::default();
        people.add(other, false);
        people.add(sender, false);
        set_seen(&mut w, judge, &people);

        let mayor = install_mayor(&mut w, judge).unwrap();
        assert_eq!(pending(&w, mayor), Some((sender, 1)));
        assert_eq!(seen(&w, mayor).listed().collect::<Vec<_>>(), [other, sender]);
    }
}
